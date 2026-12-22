"""Draws the three Zenko icons: ZenkoRust (the app), Zenko Browser and the Android phone app.

    python3 tools/make_icons.py            (run from RUST_REWRITE/; needs Pillow)

Each icon has its own shape, palette and a DIFFERENT Zenko pose, taken from the frames the desktop fox plays
(assets/framefox/frames.bin), shown at whole-pixel scale so she stays crisp:

  * ZenkoRust  - an ema plaque (wood, gable roof, red-white cord): Zenko "happy" under a full moon in a gold
                 focus-timer ring, a paper lantern, Fuji at dusk, sakura, an open book and a 狐 seal.
  * Browser    - a round gold compass badge: Zenko "dive" dashing over the curve of the world, blue foxfire
                 behind her and browser windows floating past.
  * Phone      - a Zenko-red phone showing the bedside clock and alarm, Zenko "sleep" curled on her cushion,
                 on a starry night sky (Android adaptive layers).

16-32 px sizes are drawn separately (a bigger, simpler picture) so they read in Explorer and the taskbar.
Writes assets/icons/zenko.ico, assets/icons/zenko_browser.ico, ../browser/assets/zenko_browser.ico, the Android
launcher PNGs (../android/app/src/main/res/mipmap-*/) and a preview sheet into assets/icons/preview/.
"""
import math
import os
import struct
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
RR = os.path.dirname(HERE)
REPO = os.path.dirname(RR)
FONT = os.path.join(REPO, "browser", "ui", "fonts", "Outfit.ttf")

GOLD_HI = (255, 230, 160)
GOLD = (233, 192, 100)
GOLD_LO = (160, 112, 44)
VERM = (226, 58, 42)
VERM_HI = (255, 118, 86)
VERM_LO = (138, 26, 28)
INK = (24, 18, 44)
CREAM = (255, 246, 222)
ICO_SIZES = [256, 128, 64, 48, 40, 32, 24, 20, 16]
SMALL = 32  # this size and below use the simple picture


# ---------------------------------------------------------------- helpers

def lerp(a, b, t):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(len(a)))


def vgrad(w, h, stops):
    """Vertical gradient through [(t, colour), ...]."""
    g = Image.new("RGBA", (1, h))
    for y in range(h):
        t = y / max(1, h - 1)
        for i in range(len(stops) - 1):
            t0, c0 = stops[i]
            t1, c1 = stops[i + 1]
            if t <= t1 or i == len(stops) - 2:
                u = 0 if t1 == t0 else min(1, max(0, (t - t0) / (t1 - t0)))
                g.putpixel((0, y), lerp(c0, c1, u) + (255,))
                break
    return g.resize((w, h))


def radial(S, cx, cy, r, col, alpha, power=1.6):
    """A soft round glow as an RGBA layer."""
    m = Image.new("L", (S, S), 0)
    px = m.load()
    x0, x1 = max(0, int(cx - r)), min(S, int(cx + r) + 1)
    y0, y1 = max(0, int(cy - r)), min(S, int(cy + r) + 1)
    for y in range(y0, y1):
        for x in range(x0, x1):
            d = math.hypot(x - cx, y - cy) / r
            if d < 1:
                px[x, y] = int(alpha * (1 - d) ** power)
    lay = Image.new("RGBA", (S, S), col + (0,))
    lay.putalpha(m)
    return lay


def squircle(S, inset, n=4.6):
    k = 4
    big = Image.new("L", (S * k, S * k), 0)
    c = S * k / 2
    a = c - inset * k
    pts = []
    for i in range(1440):
        t = 2 * math.pi * i / 1440
        ct, st = math.cos(t), math.sin(t)
        pts.append((c + a * math.copysign(abs(ct) ** (2 / n), ct), c + a * math.copysign(abs(st) ** (2 / n), st)))
    ImageDraw.Draw(big).polygon(pts, fill=255)
    return big.resize((S, S), Image.LANCZOS)


def clip(layer, mask):
    out = layer.copy()
    out.putalpha(ImageChops.multiply(layer.getchannel("A"), mask))
    return out


def sparkle(d, x, y, r, col):
    d.polygon([(x, y - r), (x + r * 0.22, y - r * 0.22), (x + r, y), (x + r * 0.22, y + r * 0.22),
               (x, y + r), (x - r * 0.22, y + r * 0.22), (x - r, y), (x - r * 0.22, y - r * 0.22)], fill=col)


def petal(d, x, y, r, ang, col):
    pts = []
    for i in range(24):
        t = 2 * math.pi * i / 24
        rr = r * (0.55 + 0.45 * abs(math.cos(t))) * (0.82 if abs(math.sin(t)) > 0.9 else 1)
        px, py = rr * math.cos(t), rr * 0.6 * math.sin(t)
        ca, sa = math.cos(ang), math.sin(ang)
        pts.append((x + px * ca - py * sa, y + px * sa + py * ca))
    d.polygon(pts, fill=col)


def soft_shadow(sprite, blur, alpha, dx=0, dy=0):
    a = sprite.getchannel("A").point(lambda v: alpha if v > 0 else 0)
    sh = Image.new("RGBA", sprite.size, (10, 6, 24, 0))
    sh.putalpha(a)
    pad = blur * 3
    big = Image.new("RGBA", (sprite.width + pad * 2, sprite.height + pad * 2), (10, 6, 24, 0))
    big.paste(sh, (pad + dx, pad + dy))
    return big.filter(ImageFilter.GaussianBlur(blur)), pad


def paste_sprite(canvas, sprite, x, y, shadow=True):
    if shadow:
        sh, pad = soft_shadow(sprite, max(2, sprite.width // 40), 120, sprite.width // 80, sprite.width // 50)
        canvas.alpha_composite(sh, (x - pad, y - pad))
    canvas.alpha_composite(sprite, (x, y))


def gold_rim(S, base_mask, inset):
    """A gold frame: the outer squircle minus an inner one, lit from the top, with a dark inner line."""
    inner = squircle(S, inset + S * 0.028)
    ring = ImageChops.subtract(base_mask, inner)
    g = vgrad(S, S, [(0, GOLD_HI), (0.45, GOLD), (1, GOLD_LO)])
    g.putalpha(ring)
    line = ImageChops.subtract(inner, squircle(S, inset + S * 0.034))
    dl = Image.new("RGBA", (S, S), (60, 30, 10, 0))
    dl.putalpha(line.point(lambda v: v * 150 // 255))
    return g, dl, inner


def frame_tile(S, stops):
    inset = S * 0.035
    base = squircle(S, inset)
    rim, line, inner = gold_rim(S, base, inset)
    bg = vgrad(S, S, stops)
    return base, inner, rim, line, bg


def finish(S, scene, base, rim, line, inner):
    out = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    # drop shadow under the tile
    sh = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    sh.putalpha(base.point(lambda v: v * 90 // 255))
    sh = sh.transform(sh.size, Image.AFFINE, (1, 0, 0, 0, 1, -S * 0.012)).filter(ImageFilter.GaussianBlur(S * 0.01))
    out.alpha_composite(sh)
    out.alpha_composite(clip(scene, inner))
    # glass sheen across the top
    sheen = vgrad(S, S, [(0, (255, 255, 255)), (1, (255, 255, 255))])
    sheen.putalpha(vgrad(S, S, [(0, (40, 40, 40)), (0.38, (0, 0, 0)), (1, (0, 0, 0))]).getchannel("R"))
    out.alpha_composite(clip(sheen, inner))
    out.alpha_composite(rim)
    out.alpha_composite(line)
    return out


# ---------------------------------------------------------------- Zenko's other poses (the app's own frames)

FRAMES = os.path.join(RR, "assets", "framefox", "frames.bin")


def pose(name, idx, scale=1):
    """One frame of one clip from assets/framefox/frames.bin (the frames the desktop fox plays), cropped."""
    import zlib
    b = open(FRAMES, "rb").read()
    assert b[:4] == b"ZFF1"
    p = 4
    n = struct.unpack("<H", b[p:p + 2])[0]
    p += 2
    for _ in range(n):
        L = b[p]
        nm = b[p + 1:p + 1 + L].decode()
        p += 1 + L
        _fps, fr = b[p], b[p + 1]
        p += 2
        for f in range(fr):
            _ox, _oy, w, h, ln = struct.unpack("<hhHHI", b[p:p + 12])
            p += 12
            if nm == name and f == idx:
                im = Image.frombytes("RGBA", (w, h), zlib.decompress(b[p:p + ln]))
                im = im.crop(im.getbbox())
                return im.resize((im.width * scale, im.height * scale), Image.NEAREST)
            p += ln
    raise KeyError(name)


def fit(im, width):
    """Scale a pixel sprite to about `width`: whole-pixel steps when it grows, smooth when it shrinks."""
    k = width / im.width
    if k >= 1:
        k = max(1, int(k))
        return im.resize((im.width * k, im.height * k), Image.NEAREST)
    return im.resize((max(1, int(im.width * k)), max(1, int(im.height * k))), Image.LANCZOS)


def head_of(im, x0, y0, x1, y1):
    """The head of a pose: a box given as fractions of the sprite."""
    w, h = im.size
    c = im.crop((int(x0 * w), int(y0 * h), int(x1 * w), int(y1 * h)))
    return c.crop(c.getbbox())


def jp_font(size, text):
    """A bundled font that really has these kanji (the repo's fonts are subsets)."""
    for f in ("browser/ui/fonts/ZenOldMincho-Bold.ttf", "browser/ui/fonts/ZenMaruGothic-Bold.ttf",
              "android/app/src/main/res/font/zenko_display.ttf"):
        try:
            ft = ImageFont.truetype(os.path.join(REPO, f), size)
        except Exception:
            continue
        if all(ft.getmask(ch).getbbox() for ch in text):
            return ft
    return ImageFont.load_default()


def ui_font(size, weight=600):
    try:
        f = ImageFont.truetype(FONT, size)
        try:
            f.set_variation_by_axes([weight])
        except Exception:
            pass
        return f
    except Exception:
        return ImageFont.load_default()


def poly_mask(S, pts, k=4):
    big = Image.new("L", (S * k, S * k), 0)
    ImageDraw.Draw(big).polygon([(x * S * k, y * S * k) for x, y in pts], fill=255)
    return big.resize((S, S), Image.LANCZOS)


def drop_shadow(mask, S, alpha=110, dy=0.014, blur=0.012):
    sh = Image.new("RGBA", (S, S), (20, 8, 10, 0))
    sh.putalpha(mask.point(lambda v: v * alpha // 255))
    return sh.transform(sh.size, Image.AFFINE, (1, 0, 0, 0, 1, -S * dy)).filter(ImageFilter.GaussianBlur(S * blur))


def blossom(d, x, y, r, col=(255, 196, 214), mid=(236, 120, 150)):
    for i in range(5):
        a = -math.pi / 2 + i * 2 * math.pi / 5
        px, py = x + r * 0.55 * math.cos(a), y + r * 0.55 * math.sin(a)
        d.ellipse((px - r * 0.5, py - r * 0.5, px + r * 0.5, py + r * 0.5), fill=col + (255,))
    d.ellipse((x - r * 0.22, y - r * 0.22, x + r * 0.22, y + r * 0.22), fill=mid + (255,))


# ---------------------------------------------------------------- ZenkoRust (the app): an ema plaque

EMA = [(0.07, 0.31), (0.5, 0.05), (0.93, 0.31), (0.93, 0.95), (0.07, 0.95)]
EMA_IN = [(0.15, 0.38), (0.5, 0.165), (0.85, 0.38), (0.85, 0.875), (0.15, 0.875)]


def wood(S, light=(232, 182, 120), dark=(186, 124, 70), seed=5):
    import random
    rnd = random.Random(seed)
    w = vgrad(S, S, [(0, light), (1, dark)])
    d = ImageDraw.Draw(w, "RGBA")
    for _ in range(70):
        x = rnd.uniform(0, S)
        amp = rnd.uniform(0.004, 0.012) * S
        ph = rnd.uniform(0, 6.28)
        col = (150, 92, 50, rnd.randint(30, 80))
        pts = [(x + amp * math.sin(ph + y / S * 9), y) for y in range(0, S, max(1, S // 128))]
        d.line(pts, fill=col, width=max(1, S // 400))
    for _ in range(3):  # knots
        x, y = rnd.uniform(0.2, 0.8) * S, rnd.uniform(0.4, 0.9) * S
        for k in range(4):
            r = S * (0.006 + k * 0.006)
            d.ellipse((x - r * 0.6, y - r, x + r * 0.6, y + r), outline=(140, 84, 46, 70), width=max(1, S // 500))
    return w


def app_scene(S, small=False):
    out = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    m_out = poly_mask(S, EMA)
    out.alpha_composite(drop_shadow(m_out, S))
    out.alpha_composite(clip(wood(S), m_out))
    d = ImageDraw.Draw(out, "RGBA")
    # the little gable roof along the top edges
    roof_in = [(0.07, 0.39), (0.5, 0.13), (0.93, 0.39)]
    for side in (0, 1):
        a, b = (EMA[0], EMA[1]) if side == 0 else (EMA[1], EMA[2])
        c, e = (roof_in[0], roof_in[1]) if side == 0 else (roof_in[1], roof_in[2])
        rm = poly_mask(S, [a, b, e, c])
        roof = vgrad(S, S, [(0, (150, 86, 46)), (1, (110, 60, 34))])
        out.alpha_composite(clip(roof, ImageChops.multiply(rm, m_out)))
    d.line([(EMA[0][0] * S, EMA[0][1] * S), (EMA[1][0] * S, EMA[1][1] * S), (EMA[2][0] * S, EMA[2][1] * S)],
           fill=(255, 214, 160, 200), width=max(1, int(S * 0.008)))
    # the painted panel
    m_in = poly_mask(S, EMA_IN)
    sc = vgrad(S, S, [(0, (20, 24, 72)), (0.5, (66, 44, 118)), (0.78, (176, 86, 122)), (1, (246, 150, 116))])
    sd = ImageDraw.Draw(sc, "RGBA")
    if small:
        sc.alpha_composite(radial(S, S * 0.5, S * 0.55, S * 0.34, (255, 230, 180), 170))
        h = head_of(pose("happy", 12), 0.55, 0.0, 1.0, 0.62)
        h = fit(h, S * 0.58)
        sc.alpha_composite(h, (int(S * 0.5 - h.width / 2), int(S * 0.875 - h.height)))
    else:
        import random
        rnd = random.Random(11)
        for _ in range(36):
            x, y = rnd.uniform(0.15, 0.85) * S, rnd.uniform(0.2, 0.55) * S
            r = rnd.uniform(0.0025, 0.005) * S
            sd.ellipse((x - r, y - r, x + r, y + r), fill=(255, 250, 230, rnd.randint(120, 230)))
        # moon inside a gold focus-timer ring
        mx, my, mr = S * 0.5, S * 0.47, S * 0.15
        sc.alpha_composite(radial(S, mx, my, mr * 2.2, (255, 222, 170), 160))
        sd.ellipse((mx - mr, my - mr, mx + mr, my + mr), fill=(255, 244, 214, 255))
        for (ox, oy, rr, a) in [(-0.35, -0.25, 0.2, 40), (0.32, 0.2, 0.25, 34), (0.05, -0.5, 0.12, 36)]:
            sd.ellipse((mx + (ox - rr) * mr, my + (oy - rr) * mr, mx + (ox + rr) * mr, my + (oy + rr) * mr), fill=(226, 200, 160, a))
        rr0, w = mr * 1.3, S * 0.016
        sd.arc((mx - rr0, my - rr0, mx + rr0, my + rr0), 0, 360, fill=(255, 230, 170, 60), width=int(w))
        sd.arc((mx - rr0, my - rr0, mx + rr0, my + rr0), -90, 150, fill=GOLD + (255,), width=int(w))
        for i in range(12):
            a = -math.pi / 2 + i * math.pi / 6
            r1, r2 = rr0 + w, rr0 + w * (2.4 if i % 3 == 0 else 1.7)
            sd.line((mx + r1 * math.cos(a), my + r1 * math.sin(a), mx + r2 * math.cos(a), my + r2 * math.sin(a)),
                    fill=GOLD_HI + (255,), width=max(1, int(S * 0.006)))
        a = math.radians(150)
        sparkle(sd, mx + rr0 * math.cos(a), my + rr0 * math.sin(a), w * 1.8, GOLD_HI + (255,))
        # Mount Fuji and the hills at dusk
        sd.polygon([(0.1 * S, 0.8 * S), (0.3 * S, 0.62 * S), (0.37 * S, 0.6 * S), (0.44 * S, 0.62 * S), (0.66 * S, 0.8 * S)],
                   fill=(84, 62, 130, 255))
        sd.polygon([(0.3 * S, 0.62 * S), (0.37 * S, 0.6 * S), (0.44 * S, 0.62 * S), (0.42 * S, 0.645 * S), (0.395 * S, 0.632 * S),
                    (0.37 * S, 0.65 * S), (0.345 * S, 0.633 * S), (0.32 * S, 0.648 * S)], fill=(236, 230, 250, 255))
        sd.polygon([(0.5 * S, 0.8 * S), (0.72 * S, 0.68 * S), (0.95 * S, 0.78 * S), (0.95 * S, S), (0.5 * S, S)], fill=(104, 60, 124, 255))
        sd.ellipse((0.05 * S, 0.78 * S, 0.95 * S, 1.02 * S), fill=(58, 92, 84, 255))
        sd.ellipse((0.1 * S, 0.8 * S, 0.9 * S, 1.0 * S), fill=(76, 120, 96, 255))
        # a sakura branch coming in from the right
        br = [(0.88, 0.36), (0.78, 0.33), (0.7, 0.34), (0.63, 0.3)]
        sd.line([(x * S, y * S) for x, y in br], fill=(84, 46, 40, 255), width=int(S * 0.012), joint="curve")
        sd.line([(0.78 * S, 0.33 * S), (0.75 * S, 0.27 * S)], fill=(84, 46, 40, 255), width=int(S * 0.008))
        for (x, y, r) in [(0.64, 0.3, 0.022), (0.7, 0.335, 0.02), (0.75, 0.27, 0.02), (0.8, 0.35, 0.018), (0.68, 0.29, 0.015),
                          (0.84, 0.33, 0.016), (0.73, 0.36, 0.014)]:
            blossom(sd, x * S, y * S, r * S)
        # a paper lantern hanging on the left
        lx, ly = 0.25 * S, 0.47 * S
        sd.line((lx, 0.35 * S, lx, ly - 0.06 * S), fill=(40, 24, 30, 255), width=max(1, int(S * 0.004)))
        sc.alpha_composite(radial(S, lx, ly, S * 0.12, (255, 160, 90), 170))
        sd.rounded_rectangle((lx - 0.035 * S, ly - 0.065 * S, lx + 0.035 * S, ly - 0.05 * S), radius=S * 0.004, fill=(40, 24, 30, 255))
        sd.ellipse((lx - 0.05 * S, ly - 0.06 * S, lx + 0.05 * S, ly + 0.06 * S), fill=VERM + (255,))
        sd.ellipse((lx - 0.03 * S, ly - 0.05 * S, lx + 0.02 * S, ly + 0.03 * S), fill=VERM_HI + (255,))
        for k in (-0.03, 0, 0.03):
            sd.arc((lx - 0.05 * S, ly + k * S - 0.012 * S, lx + 0.05 * S, ly + k * S + 0.012 * S), 0, 180, fill=VERM_LO + (255,), width=max(1, int(S * 0.003)))
        sd.rounded_rectangle((lx - 0.035 * S, ly + 0.05 * S, lx + 0.035 * S, ly + 0.065 * S), radius=S * 0.004, fill=(40, 24, 30, 255))
        f = jp_font(int(S * 0.04), "狐")
        sd.text((lx, ly), "狐", font=f, fill=(40, 16, 16, 255), anchor="mm")
        # an open book beside her
        bx, by = 0.69 * S, 0.84 * S
        sd.polygon([(bx - 0.09 * S, by - 0.02 * S), (bx, by), (bx, by + 0.035 * S), (bx - 0.09 * S, by + 0.015 * S)], fill=(250, 242, 224, 255))
        sd.polygon([(bx + 0.09 * S, by - 0.02 * S), (bx, by), (bx, by + 0.035 * S), (bx + 0.09 * S, by + 0.015 * S)], fill=(236, 226, 206, 255))
        sd.polygon([(bx - 0.095 * S, by + 0.016 * S), (bx, by + 0.037 * S), (bx + 0.095 * S, by + 0.016 * S), (bx + 0.095 * S, by + 0.026 * S),
                    (bx, by + 0.047 * S), (bx - 0.095 * S, by + 0.026 * S)], fill=(40, 110, 150, 255))
        for k in range(3):
            yy = by - 0.008 * S + k * 0.01 * S
            sd.line((bx - 0.075 * S, yy, bx - 0.015 * S, yy + 0.012 * S), fill=(160, 150, 140, 255), width=max(1, int(S * 0.003)))
            sd.line((bx + 0.015 * S, yy + 0.012 * S, bx + 0.075 * S, yy), fill=(160, 150, 140, 255), width=max(1, int(S * 0.003)))
        # Zenko, happy (heart and sparkle), sitting on the hill
        fox = fit(pose("happy", 12), S * 0.47)
        paste_sprite(sc, fox, int(S * 0.44 - fox.width / 2), int(S * 0.875 - fox.height - S * 0.02))
        for (x, y, r, a) in [(0.2, 0.62, 0.012, 0.5), (0.8, 0.55, 0.011, 1.4), (0.58, 0.24, 0.009, 2.4)]:
            petal(sd, x * S, y * S, r * S, a, (255, 190, 210, 235))
    out.alpha_composite(clip(sc, m_in))
    # gold edge round the panel, then a red seal
    edge = ImageChops.subtract(poly_mask(S, [(x + (0.5 - x) * -0.012, y + (0.6 - y) * -0.012) for x, y in EMA_IN]), m_in)
    g = vgrad(S, S, [(0, GOLD_HI), (1, GOLD_LO)])
    out.alpha_composite(clip(g, edge))
    if not small:
        sx, sy, ss = 0.79 * S, 0.81 * S, 0.075 * S
        d.rounded_rectangle((sx - ss / 2, sy - ss / 2, sx + ss / 2, sy + ss / 2), radius=ss * 0.12, fill=(196, 40, 36, 255))
        d.rounded_rectangle((sx - ss * 0.42, sy - ss * 0.42, sx + ss * 0.42, sy + ss * 0.42), radius=ss * 0.1, outline=(255, 226, 200, 255), width=max(1, int(S * 0.003)))
        d.text((sx, sy), "狐", font=jp_font(int(ss * 0.66), "狐"), fill=(255, 236, 214, 255), anchor="mm")
    # red-and-white cord tied through the roof
    hx, hy = 0.5 * S, 0.105 * S
    cw = max(1, int(S * (0.014 if not small else 0.03)))
    for side in (-1, 1):
        pts = [(hx + side * t * 0.13 * S, hy + 0.012 * S + t * t * 0.1 * S) for t in [i / 20 for i in range(21)]]
        d.line(pts, fill=(212, 40, 40, 255), width=cw)
        d.line([(x, y - cw * 0.35) for x, y in pts], fill=(255, 240, 236, 255), width=max(1, cw // 3))
        tx, ty = pts[-1]
        d.polygon([(tx - cw, ty), (tx + cw, ty), (tx + cw * 1.4, ty + cw * 3.4), (tx - cw * 1.4, ty + cw * 3.4)], fill=(212, 40, 40, 255))
    d.ellipse((hx - cw * 1.5, hy - cw * 0.6, hx + cw * 1.5, hy + cw * 2.2), fill=(212, 40, 40, 255))
    d.ellipse((hx - cw * 0.7, hy, hx + cw * 0.7, hy + cw * 1.2), fill=(255, 236, 230, 255))
    return out


# ---------------------------------------------------------------- Browser: a compass badge

def browser_scene(S, small=False):
    out = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    c = S / 2
    R_out, R_in = S * 0.47, S * 0.405
    m_out = Image.new("L", (S * 4, S * 4), 0)
    ImageDraw.Draw(m_out).ellipse((4 * (c - R_out), 4 * (c - R_out), 4 * (c + R_out), 4 * (c + R_out)), fill=255)
    m_out = m_out.resize((S, S), Image.LANCZOS)
    m_in = Image.new("L", (S * 4, S * 4), 0)
    ImageDraw.Draw(m_in).ellipse((4 * (c - R_in), 4 * (c - R_in), 4 * (c + R_in), 4 * (c + R_in)), fill=255)
    m_in = m_in.resize((S, S), Image.LANCZOS)
    out.alpha_composite(drop_shadow(m_out, S, 120))
    # scene: bright sky over the curve of the world
    sc = vgrad(S, S, [(0, (64, 150, 240)), (0.55, (150, 210, 255)), (1, (220, 240, 255))])
    sd = ImageDraw.Draw(sc, "RGBA")
    sc.alpha_composite(radial(S, S * 0.72, S * 0.22, S * 0.36, (255, 250, 220), 200))
    PX, PY, PR = S * 0.5, S * 1.42, S * 0.78
    sc.alpha_composite(radial(S, PX, PY, PR * 1.12, (200, 240, 255), 255, 0.8))
    planet = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    pd = ImageDraw.Draw(planet, "RGBA")
    pd.ellipse((PX - PR, PY - PR, PX + PR, PY + PR), fill=(36, 120, 206, 255))
    import random
    rnd = random.Random(21)
    for (x, y, rx, ry) in [(-0.45, -0.93, 0.22, 0.07), (-0.08, -0.975, 0.12, 0.04), (0.32, -0.92, 0.2, 0.08), (0.66, -0.72, 0.12, 0.1),
                           (-0.7, -0.66, 0.1, 0.1)]:
        for col, k in (((70, 160, 84), 1.0), ((120, 196, 104), 0.7)):
            pts = []
            for i in range(28):
                t = 2 * math.pi * i / 28
                j = rnd.uniform(0.7, 1.15)
                pts.append((PX + (x + rx * k * j * math.cos(t)) * PR, PY + (y + ry * k * j * math.sin(t)) * PR))
            pd.polygon(pts, fill=col + (255,))
    for k in (0.84, 0.92):
        pd.arc((PX - PR * k * 1.15, PY - PR * k, PX + PR * k * 1.15, PY + PR * k), 200, 340, fill=(255, 255, 255, 90), width=max(1, int(S * 0.004)))
    pd.ellipse((PX - PR, PY - PR, PX + PR, PY + PR), outline=(230, 250, 255, 255), width=max(1, int(S * 0.008)))
    sc.alpha_composite(planet)
    if small:
        h = head_of(pose("dive", 1), 0.5, 0.0, 1.0, 0.62)
        h = fit(h, S * 0.62)
        sc.alpha_composite(h, (int(S * 0.5 - h.width / 2), int(S * 0.72 - h.height)))
    else:
        for (x, y, r) in [(0.2, 0.62, 0.06), (0.27, 0.6, 0.075), (0.34, 0.63, 0.05), (0.7, 0.66, 0.05), (0.78, 0.64, 0.07), (0.85, 0.67, 0.045)]:
            sd.ellipse(((x - r) * S, (y - r * 0.6) * S, (x + r) * S, (y + r * 0.6) * S), fill=(255, 255, 255, 230))
        # two little browser windows floating by
        for (x, y, w, h, tilt, col) in [(0.17, 0.27, 0.2, 0.14, 8, VERM), (0.66, 0.45, 0.17, 0.12, -6, (60, 140, 220))]:
            card = Image.new("RGBA", (int(w * S) + 8, int(h * S) + 8), (0, 0, 0, 0))
            cd = ImageDraw.Draw(card, "RGBA")
            cw, ch = w * S, h * S
            cd.rounded_rectangle((2, 2, cw, ch), radius=S * 0.014, fill=(255, 255, 255, 240), outline=(40, 60, 110, 255), width=max(1, int(S * 0.004)))
            cd.rounded_rectangle((2, 2, cw, ch * 0.24), radius=S * 0.014, fill=col + (255,))
            for i in range(3):
                cd.ellipse((S * (0.012 + i * 0.016), ch * 0.06, S * (0.022 + i * 0.016), ch * 0.06 + S * 0.01), fill=(255, 255, 255, 230))
            for i in range(3):
                yy = ch * (0.4 + i * 0.17)
                cd.rounded_rectangle((S * 0.015, yy, cw * (0.85 - i * 0.18), yy + S * 0.01), radius=S * 0.005, fill=(170, 186, 214, 255))
            card = card.rotate(tilt, resample=Image.BICUBIC, expand=True)
            sc.alpha_composite(card, (int(x * S), int(y * S)))
        # foxfire trail behind her (her tail-tip blue)
        fox = fit(pose("dive", 1), S * 0.56)
        fx, fy = int(S * 0.49 - fox.width / 2), int(S * 0.5 - fox.height / 2)
        for i in range(14):
            t = i / 13
            x = S * (0.08 + t * 0.26)
            y = S * (0.74 - t * 0.2 - math.sin(t * math.pi) * 0.05)
            r = S * (0.008 + t * 0.026)
            sc.alpha_composite(radial(S, x, y, r * 2.6, (90, 170, 255), int(90 + 140 * t)))
            sd.ellipse((x - r * 0.5, y - r * 0.5, x + r * 0.5, y + r * 0.5), fill=(235, 246, 255, int(120 + 120 * t)))
        for (x, y, r) in [(0.13, 0.6, 0.016), (0.3, 0.72, 0.012), (0.4, 0.2, 0.014)]:
            sparkle(sd, x * S, y * S, r * S, (255, 255, 255, 240))
        paste_sprite(sc, fox, fx, fy)
    out.alpha_composite(clip(sc, m_in))
    # gold compass ring with ticks and N E S W diamonds
    ring = ImageChops.subtract(m_out, m_in)
    g = vgrad(S, S, [(0, GOLD_HI), (0.5, GOLD), (1, GOLD_LO)])
    out.alpha_composite(clip(g, ring))
    d = ImageDraw.Draw(out, "RGBA")
    d.ellipse((c - R_in, c - R_in, c + R_in, c + R_in), outline=(90, 50, 20, 220), width=max(1, int(S * 0.006)))
    d.ellipse((c - R_out, c - R_out, c + R_out, c + R_out), outline=(120, 70, 24, 200), width=max(1, int(S * 0.004)))
    if not small:
        for i in range(48):
            a = i * 2 * math.pi / 48
            r1, r2 = R_in + S * 0.012, R_in + S * (0.03 if i % 4 == 0 else 0.02)
            d.line((c + r1 * math.cos(a), c + r1 * math.sin(a), c + r2 * math.cos(a), c + r2 * math.sin(a)), fill=(110, 64, 22, 230), width=max(1, int(S * 0.004)))
    for i in range(4):
        a = -math.pi / 2 + i * math.pi / 2
        r = (R_in + R_out) / 2
        x, y = c + r * math.cos(a), c + r * math.sin(a)
        k = S * 0.038
        d.polygon([(x - k * math.cos(a) * 0.2 - k * math.sin(a), y - k * math.sin(a) * 0.2 + k * math.cos(a) * 0),
                   (x + k * math.cos(a), y + k * math.sin(a)), (x + k * math.sin(a) * 0.55, y - k * math.cos(a) * 0.55),
                   (x - k * math.cos(a), y - k * math.sin(a)), (x - k * math.sin(a) * 0.55, y + k * math.cos(a) * 0.55)],
                  fill=(VERM if i == 0 else (250, 244, 230)) + (255,))
    return out


# ---------------------------------------------------------------- Phone: Zenko asleep on the bedside clock

def _radial_rect(w, h, cx, cy, r, col, alpha):
    S = max(w, h)
    return radial(S, cx, cy, r, col, alpha).crop((0, 0, w, h))


def phone_fg(S, with_shadow=True):
    k = 3
    B = S * k
    lay = Image.new("RGBA", (B, B), (0, 0, 0, 0))
    pw, ph = B * 0.42, B * 0.68
    x0, y0 = (B - pw) / 2, (B - ph) / 2
    d = ImageDraw.Draw(lay, "RGBA")
    rad = pw * 0.17
    # Zenko-red case with a gold edge
    case = vgrad(int(pw), int(ph), [(0, (246, 96, 72)), (1, (168, 30, 40))])
    cm = Image.new("L", (int(pw), int(ph)), 0)
    ImageDraw.Draw(cm).rounded_rectangle((0, 0, int(pw) - 1, int(ph) - 1), radius=rad, fill=255)
    case.putalpha(cm)
    lay.alpha_composite(case, (int(x0), int(y0)))
    d.rounded_rectangle((x0, y0, x0 + pw, y0 + ph), radius=rad, outline=GOLD + (255,), width=int(B * 0.006))
    d.rounded_rectangle((x0 + pw - B * 0.002, y0 + ph * 0.22, x0 + pw + B * 0.01, y0 + ph * 0.34), radius=B * 0.004, fill=GOLD_LO + (255,))
    bez = pw * 0.07
    sx0, sy0 = x0 + bez, y0 + bez
    sw, sh = int(pw - 2 * bez), int(ph - 2 * bez)
    scr = vgrad(sw, sh, [(0, (12, 16, 52)), (0.6, (40, 34, 100)), (1, (86, 52, 120))])
    sd = ImageDraw.Draw(scr, "RGBA")
    import random
    rnd = random.Random(4)
    for _ in range(30):
        x, y = rnd.uniform(0.05, 0.95) * sw, rnd.uniform(0.04, 0.6) * sh
        r = rnd.uniform(0.004, 0.009) * sw
        sd.ellipse((x - r, y - r, x + r, y + r), fill=(255, 250, 230, rnd.randint(130, 240)))
    mx, my, mr = sw * 0.76, sh * 0.12, sw * 0.1
    scr.alpha_composite(_radial_rect(sw, sh, mx, my, mr * 2.8, (255, 230, 180), 120))
    sd.ellipse((mx - mr, my - mr, mx + mr, my + mr), fill=(255, 238, 196, 255))
    sd.ellipse((mx - mr * 0.45, my - mr * 1.15, mx + mr * 1.55, my + mr * 0.85), fill=(16, 20, 58, 255))
    f = ui_font(int(sw * 0.3), 650)
    sd.text((sw / 2, sh * 0.31 + sw * 0.012), "6:45", font=f, fill=(0, 0, 0, 100), anchor="mm")
    sd.text((sw / 2, sh * 0.31), "6:45", font=f, fill=CREAM + (255,), anchor="mm")
    # alarm chip under the time
    fs = ui_font(int(sw * 0.075), 600)
    cy0 = sh * 0.42
    sd.rounded_rectangle((sw * 0.22, cy0, sw * 0.78, cy0 + sw * 0.12), radius=sw * 0.06, fill=(255, 255, 255, 36))
    sd.text((sw / 2, cy0 + sw * 0.06), "alarm  6:45", font=fs, fill=(255, 214, 160, 255), anchor="mm")
    # Zenko curled up asleep on her cushion
    cy = sh * 0.86
    sd.ellipse((sw * 0.06, cy - sh * 0.06, sw * 0.94, cy + sh * 0.07), fill=(150, 30, 44, 255))
    sd.ellipse((sw * 0.08, cy - sh * 0.065, sw * 0.92, cy + sh * 0.04), fill=(214, 64, 66, 255))
    sd.ellipse((sw * 0.2, cy - sh * 0.055, sw * 0.6, cy - sh * 0.02), fill=(238, 110, 100, 255))
    for tx in (0.08, 0.92):
        sd.polygon([(sw * tx, cy), (sw * (tx - 0.025), cy + sh * 0.07), (sw * (tx + 0.025), cy + sh * 0.07)], fill=GOLD + (255,))
    fox = fit(pose("sleep", 0), sw * 0.8)
    scr.alpha_composite(fox, (int((sw - fox.width) / 2), int(cy - fox.height + sh * 0.012)))
    for i, (zx, zy, s_) in enumerate([(0.7, 0.62, 0.8), (0.79, 0.56, 1.0), (0.88, 0.49, 1.2)]):
        sd.text((sw * zx, sh * zy), "z", font=ui_font(int(sw * 0.07 * s_), 700), fill=(210, 224, 255, 240 - i * 40), anchor="mm")
    smask = Image.new("L", (sw, sh), 0)
    ImageDraw.Draw(smask).rounded_rectangle((0, 0, sw - 1, sh - 1), radius=rad * 0.7, fill=255)
    scr.putalpha(ImageChops.multiply(scr.getchannel("A"), smask))
    lay.alpha_composite(scr, (int(sx0), int(sy0)))
    d.rounded_rectangle((B / 2 - B * 0.03, sy0 + B * 0.01, B / 2 + B * 0.03, sy0 + B * 0.024), radius=B * 0.007, fill=(6, 6, 12, 255))
    glare = Image.new("RGBA", (B, B), (255, 255, 255, 0))
    ImageDraw.Draw(glare, "RGBA").polygon([(sx0, sy0), (sx0 + sw * 0.5, sy0), (sx0, sy0 + sh * 0.4)], fill=(255, 255, 255, 22))
    lay.alpha_composite(glare)
    lay = lay.rotate(7, resample=Image.BICUBIC, center=(B / 2, B / 2))
    if with_shadow:
        a = lay.getchannel("A").point(lambda v: 120 if v > 0 else 0)
        sh_ = Image.new("RGBA", (B, B), (4, 0, 20, 0))
        sh_.putalpha(a)
        sh_ = sh_.transform(sh_.size, Image.AFFINE, (1, 0, B * 0.02, 0, 1, -B * 0.03)).filter(ImageFilter.GaussianBlur(B * 0.02))
        sh_.alpha_composite(lay)
        lay = sh_
    return lay.resize((S, S), Image.LANCZOS)


def phone_bg(S, tile=False):
    """Night sky with a big moon glow, clouds and foxfire (Android's background layer)."""
    bg = vgrad(S, S, [(0, (34, 36, 104)), (0.6, (78, 50, 132)), (1, (150, 70, 130))])
    bg.alpha_composite(radial(S, S * 0.28, S * 0.26, S * 0.5, (255, 226, 170), 120))
    d = ImageDraw.Draw(bg, "RGBA")
    import random
    rnd = random.Random(9)
    for _ in range(60):
        x, y = rnd.uniform(0, 1) * S, rnd.uniform(0, 0.75) * S
        r = rnd.uniform(0.002, 0.005) * S
        d.ellipse((x - r, y - r, x + r, y + r), fill=(255, 250, 230, rnd.randint(110, 230)))
    for (x, y, r) in [(0.15, 0.78, 0.12), (0.32, 0.82, 0.1), (0.75, 0.8, 0.13), (0.9, 0.76, 0.09)]:
        d.ellipse(((x - r) * S, (y - r * 0.45) * S, (x + r) * S, (y + r * 0.45) * S), fill=(190, 150, 220, 90))
    for (x, y, rr) in [(0.17, 0.2, 0.024), (0.84, 0.24, 0.02), (0.8, 0.84, 0.016), (0.18, 0.62, 0.014)]:
        sparkle(d, x * S, y * S, rr * S, (255, 236, 200, 220))
    for (x, y) in [(0.86, 0.5), (0.12, 0.42)]:
        bg.alpha_composite(radial(S, x * S, y * S, S * 0.05, (130, 200, 255), 160))
    return bg


def phone_icon(S):
    base, inner, rim, line, _ = frame_tile(S, [(0, (0, 0, 0)), (1, (0, 0, 0))])
    sc = phone_bg(S)
    fg = phone_fg(int(S * 1.2))
    off = (S - fg.width) // 2
    sc.alpha_composite(fg, (off, off))
    return finish(S, sc, base, rim, line, inner)


# ---------------------------------------------------------------- output

def dib(im):
    w, h = im.size
    hdr = struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    px = im.convert("RGBA").transpose(Image.FLIP_TOP_BOTTOM).tobytes("raw", "BGRA")
    row = ((w + 31) // 32) * 4
    return hdr + px + b"\0" * (row * h)


def save_ico(imgs, path):
    import io
    blobs = []
    for im in imgs:
        if im.width >= 256:
            b = io.BytesIO()
            im.save(b, "PNG")
            blobs.append(b.getvalue())
        else:
            blobs.append(dib(im))
    out = struct.pack("<HHH", 0, 1, len(imgs))
    off = 6 + 16 * len(imgs)
    for im, bl in zip(imgs, blobs):
        w = im.width if im.width < 256 else 0
        out += struct.pack("<BBBBHHII", w, w, 0, 0, 1, 32, len(bl), off)
        off += len(bl)
    with open(path, "wb") as f:
        f.write(out + b"".join(blobs))


def render(fn, size):
    if size <= SMALL:
        return fn(size * 4, small=True).resize((size, size), Image.LANCZOS)
    big = 1024 if size >= 128 else 512
    return fn(big).resize((size, size), Image.LANCZOS)


def main():
    icons = os.path.join(RR, "assets", "icons")
    prev = os.path.join(icons, "preview")
    os.makedirs(prev, exist_ok=True)
    app_big = app_scene(1024)
    br_big = browser_scene(1024)
    ph_big = phone_icon(1024)
    app_big.save(os.path.join(prev, "zenko_app_1024.png"))
    br_big.save(os.path.join(prev, "zenko_browser_1024.png"))
    ph_big.save(os.path.join(prev, "zenko_phone_1024.png"))

    app_imgs, br_imgs = [], []
    for s in ICO_SIZES:
        if s <= SMALL:
            app_imgs.append(app_scene(s * 4, small=True).resize((s, s), Image.LANCZOS))
            br_imgs.append(browser_scene(s * 4, small=True).resize((s, s), Image.LANCZOS))
        else:
            app_imgs.append(app_big.resize((s, s), Image.LANCZOS))
            br_imgs.append(br_big.resize((s, s), Image.LANCZOS))
    save_ico(app_imgs, os.path.join(icons, "zenko.ico"))
    save_ico(br_imgs, os.path.join(icons, "zenko_browser.ico"))
    save_ico(br_imgs, os.path.join(REPO, "browser", "assets", "zenko_browser.ico"))

    # Android: adaptive icon layers (108 dp, 72 dp visible), per density (minSdk 28, so no legacy icons)
    res = os.path.join(REPO, "android", "app", "src", "main", "res")
    fg_big = Image.new("RGBA", (1296, 1296), (0, 0, 0, 0))
    ph = phone_fg(int(1296 * 0.8))  # whole phone inside the 66 dp safe circle
    fg_big.alpha_composite(ph, ((1296 - ph.width) // 2, (1296 - ph.height) // 2))
    bg_big = phone_bg(1296)
    for dens, mul in [("mdpi", 1), ("hdpi", 1.5), ("xhdpi", 2), ("xxhdpi", 3), ("xxxhdpi", 4)]:
        dd = os.path.join(res, "mipmap-" + dens)
        os.makedirs(dd, exist_ok=True)
        n = int(108 * mul)
        fg_big.resize((n, n), Image.LANCZOS).save(os.path.join(dd, "ic_launcher_foreground.png"))
        bg_big.convert("RGB").resize((n, n), Image.LANCZOS).save(os.path.join(dd, "ic_launcher_background.png"))

    # preview sheet: each icon big, then every size, plus how Android masks the phone icon
    sheet = Image.new("RGBA", (1500, 1000), (242, 240, 236, 255))
    sd = ImageDraw.Draw(sheet)
    try:
        lf = ImageFont.truetype(FONT, 30)
    except Exception:
        lf = ImageFont.load_default()
    rows = [("Zenko (ZenkoRust app)", app_big, app_imgs), ("Zenko Browser", br_big, br_imgs), ("Zenko phone", ph_big, None)]
    for i, (name, big, imgs) in enumerate(rows):
        y = 20 + i * 330
        sheet.alpha_composite(big.resize((280, 280), Image.LANCZOS), (30, y + 20))
        sd.text((340, y + 20), name, font=lf, fill=(40, 30, 50, 255))
        x = 340
        if imgs:
            for im in imgs:
                v = im if im.width <= 128 else im.resize((128, 128), Image.LANCZOS)
                sheet.alpha_composite(v, (x, y + 80 + (128 - v.width) // 2))
                x += v.width + 18
        else:
            comp = bg_big.copy()
            comp.alpha_composite(fg_big)
            comp = comp.crop((216, 216, 1080, 1080))
            for shape in ("circle", "squircle"):
                mm = Image.new("L", comp.size, 0)
                if shape == "circle":
                    ImageDraw.Draw(mm).ellipse((0, 0, comp.width - 1, comp.height - 1), fill=255)
                else:
                    mm = squircle(comp.width, 0)
                c2 = comp.copy()
                c2.putalpha(mm)
                for s in (192, 96, 48):
                    sheet.alpha_composite(c2.resize((s, s), Image.LANCZOS), (x, y + 80))
                    x += s + 18
    sheet.save(os.path.join(prev, "icon_sheet.png"))
    print("icons written")


if __name__ == "__main__":
    sys.exit(main())
