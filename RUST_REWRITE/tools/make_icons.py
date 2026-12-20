"""Draws the three Zenko icons (Dec 2026 redesign): ZenkoRust (the app), Zenko Browser and the Android phone app.

    python3 tools/make_icons.py            (run from RUST_REWRITE/; needs Pillow)

Every icon uses the real handmade fox (assets/framefox/master.png, the same pixels the app animates), shown at
whole-pixel scale so she stays crisp, inside a detailed painted scene that says what the program is:

  * ZenkoRust  - Zenko sitting on a stack of study books, a full moon behind her inside a gold focus-timer ring,
                 shrine roofs and sakura at dusk. "The fox that keeps you studying."
  * Browser    - Zenko sitting on top of a blue and green globe with a vermilion orbit ribbon. "Zenko's window on
                 the web."
  * Phone      - a phone showing her bedside clock: night sky, moon, big time and Zenko on her cushion under it, on Zenko
                 vermilion. "Zenko on your phone."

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
MASTER = os.path.join(RR, "assets", "framefox", "master.png")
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


def fox_full(scale):
    m = Image.open(MASTER).convert("RGBA")
    m = m.crop(m.getbbox())
    return m.resize((m.width * scale, m.height * scale), Image.NEAREST)


def fox_head(scale):
    """Ears to bell: the head of the master sprite, with the tail fluff at the bottom-left cut away."""
    m = Image.open(MASTER).convert("RGBA").crop((58, 0, 113, 54))
    px = m.load()
    for y in range(m.height):
        for x in range(m.width):
            if x < 8 and y > 33:  # tail fluff below the left cheek
                px[x, y] = (0, 0, 0, 0)
    m = m.crop(m.getbbox())
    return m.resize((m.width * scale, m.height * scale), Image.NEAREST)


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


def hq(draw_fn, S, k=2):
    """Draw at k x size and scale down (anti-aliasing for the vector parts)."""
    return draw_fn(S * k).resize((S, S), Image.LANCZOS)


# ---------------------------------------------------------------- ZenkoRust (the app)

def app_scene(S, small=False):
    base, inner, rim, line, bg = frame_tile(S, [(0, (22, 24, 70)), (0.55, (70, 44, 112)), (0.82, (196, 92, 110)),
                                               (1, (250, 160, 110))])
    sc = bg.copy()
    d = ImageDraw.Draw(sc)
    if small:
        sc.alpha_composite(radial(S, S * 0.5, S * 0.42, S * 0.5, (255, 236, 190), 120))
        head = fox_head(max(1, int(S * 0.82 / 55)))
        if head.width > S * 0.86:
            head = head.resize((int(S * 0.86), int(S * 0.86 * head.height / head.width)), Image.LANCZOS)
        sc.alpha_composite(head, ((S - head.width) // 2, S - head.height - int(S * 0.06)))
        return finish(S, sc, base, rim, line, inner)

    # stars
    import random
    rnd = random.Random(7)
    for _ in range(40):
        x, y = rnd.uniform(0.08, 0.92) * S, rnd.uniform(0.06, 0.5) * S
        r = rnd.uniform(0.002, 0.005) * S
        d.ellipse((x - r, y - r, x + r, y + r), fill=(255, 250, 230, rnd.randint(120, 230)))
    for (x, y, r) in [(0.14, 0.14, 0.022), (0.86, 0.6, 0.016), (0.22, 0.4, 0.012)]:
        sparkle(d, x * S, y * S, r * S, (255, 240, 200, 230))

    # moon + glow, with a gold focus-timer ring around it
    mx, my, mr = S * 0.62, S * 0.36, S * 0.215
    sc.alpha_composite(radial(S, mx, my, mr * 2.1, (255, 220, 170), 150))
    moon = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    md = ImageDraw.Draw(moon)
    md.ellipse((mx - mr, my - mr, mx + mr, my + mr), fill=(255, 244, 214, 255))
    for (ox, oy, rr, a) in [(-0.35, -0.2, 0.2, 40), (0.3, 0.25, 0.26, 34), (0.1, -0.45, 0.12, 36), (-0.2, 0.45, 0.14, 30)]:
        md.ellipse((mx + ox * mr - rr * mr, my + oy * mr - rr * mr, mx + ox * mr + rr * mr, my + oy * mr + rr * mr),
                   fill=(226, 200, 160, a))
    sc.alpha_composite(moon)
    rr0 = mr * 1.28
    w = S * 0.022
    d.arc((mx - rr0, my - rr0, mx + rr0, my + rr0), 0, 360, fill=(255, 230, 170, 70), width=int(w))
    d.arc((mx - rr0, my - rr0, mx + rr0, my + rr0), -90, 180, fill=GOLD + (255,), width=int(w))
    for i in range(12):
        a = -math.pi / 2 + i * math.pi / 6
        r1, r2 = rr0 + w * 0.9, rr0 + w * (2.0 if i % 3 == 0 else 1.5)
        d.line((mx + r1 * math.cos(a), my + r1 * math.sin(a), mx + r2 * math.cos(a), my + r2 * math.sin(a)),
               fill=GOLD_HI + (255,), width=max(1, int(S * 0.008)))
    ex, ey = mx + rr0 * math.cos(math.pi), my + rr0 * math.sin(math.pi)
    d.ellipse((ex - w * 1.1, ey - w * 1.1, ex + w * 1.1, ey + w * 1.1), fill=GOLD_HI + (255,))

    # far hills and two shrine roofs at the horizon
    hy = S * 0.66
    d.polygon([(0, hy), (S * 0.18, hy - S * 0.07), (S * 0.36, hy - S * 0.02), (S * 0.55, hy - S * 0.09),
               (S * 0.78, hy - S * 0.03), (S, hy - S * 0.08), (S, S), (0, S)], fill=(96, 56, 120, 255))
    for (cx, wd) in [(0.16, 0.18), (0.86, 0.15)]:
        cx *= S
        wd *= S
        top = hy - S * 0.11
        d.rectangle((cx - wd * 0.34, top + S * 0.05, cx + wd * 0.34, hy), fill=(70, 34, 84, 255))
        d.polygon([(cx - wd * 0.6, top + S * 0.055), (cx - wd * 0.3, top), (cx + wd * 0.3, top), (cx + wd * 0.6, top + S * 0.055)],
                  fill=(58, 26, 70, 255))
        for k in range(3):
            lx = cx - wd * 0.2 + k * wd * 0.2
            d.rectangle((lx - S * 0.006, top + S * 0.07, lx + S * 0.006, top + S * 0.085), fill=(255, 196, 110, 255))
    d.polygon([(0, S * 0.74), (S * 0.3, S * 0.70), (S * 0.7, S * 0.73), (S, S * 0.69), (S, S), (0, S)], fill=(124, 62, 112, 255))

    # wooden desk
    desk_y = S * 0.80
    sc.alpha_composite(vgrad(S, int(S - desk_y), [(0, (140, 82, 52)), (1, (86, 46, 32))]), (0, int(desk_y)))
    d.line((0, desk_y, S, desk_y), fill=(214, 150, 96, 255), width=max(1, int(S * 0.008)))
    for k in range(4):
        y = desk_y + S * (0.04 + k * 0.045)
        d.line((0, y, S, y + S * 0.01), fill=(110, 62, 40, 120), width=max(1, int(S * 0.004)))

    # stack of books: (colour, light, width, height, x shift)
    books = [((40, 110, 150), (90, 170, 205), 0.70, 0.058, 0.00), ((178, 50, 48), (230, 100, 86), 0.64, 0.05, 0.035),
             ((222, 168, 70), (255, 214, 130), 0.60, 0.046, -0.025)]
    cx = S * 0.52
    y = desk_y + S * 0.035
    tops = []
    for col, lit, bw, bh, shift in books:
        bw, bh = bw * S, bh * S
        x0 = cx - bw / 2 + shift * S
        y0 = y - bh
        d.rounded_rectangle((x0, y0, x0 + bw, y), radius=S * 0.01, fill=col + (255,))
        d.rectangle((x0 + S * 0.012, y0 + bh * 0.18, x0 + bw - S * 0.03, y0 + bh * 0.42), fill=(252, 246, 230, 255))  # pages
        d.line((x0 + S * 0.012, y0 + bh * 0.3, x0 + bw - S * 0.03, y0 + bh * 0.3), fill=(214, 204, 186, 255), width=1)
        d.rectangle((x0, y0 + bh * 0.55, x0 + bw, y0 + bh * 0.68), fill=lit + (255,))
        d.rectangle((x0 + bw * 0.08, y0 + bh * 0.48, x0 + bw * 0.13, y), fill=GOLD + (255,))  # spine band
        d.line((x0, y, x0 + bw, y), fill=(30, 18, 30, 140), width=max(1, int(S * 0.005)))
        tops.append(y0)
        y = y0
    # ribbon bookmark hanging from the top book
    bx = cx + S * 0.22
    d.polygon([(bx, y + S * 0.01), (bx + S * 0.025, y + S * 0.01), (bx + S * 0.025, y + S * 0.12),
               (bx + S * 0.0125, y + S * 0.10), (bx, y + S * 0.12)], fill=VERM + (255,))

    # Zenko sitting on the books
    scale = max(1, int(S * 0.74 / 114))
    fox = fox_full(scale)
    fx = int(S * 0.47 - fox.width / 2)
    fy = int(y - fox.height + S * 0.012)
    paste_sprite(sc, fox, fx, fy)

    # falling sakura
    for (x, y2, r, a) in [(0.1, 0.56, 0.018, 0.5), (0.9, 0.32, 0.015, 1.3), (0.82, 0.78, 0.017, 2.2), (0.2, 0.24, 0.012, 0.9),
                          (0.94, 0.5, 0.011, 2.8)]:
        petal(d, x * S, y2 * S, r * S, a, (255, 190, 210, 235))
    return finish(S, sc, base, rim, line, inner)


# ---------------------------------------------------------------- Browser

CONTINENTS = [
    # rough continents in globe space (-1..1), the Americas on the left, Europe/Africa on the right
    [(-0.62, -0.62), (-0.36, -0.72), (-0.18, -0.6), (-0.26, -0.42), (-0.4, -0.3), (-0.46, -0.12), (-0.36, 0.0),
     (-0.48, 0.06), (-0.62, -0.1), (-0.74, -0.34)],
    [(-0.36, 0.06), (-0.18, 0.12), (-0.08, 0.3), (-0.16, 0.52), (-0.28, 0.78), (-0.36, 0.66), (-0.42, 0.36), (-0.46, 0.16)],
    [(0.18, -0.66), (0.4, -0.72), (0.56, -0.6), (0.48, -0.44), (0.3, -0.38), (0.22, -0.46)],
    [(0.2, -0.3), (0.46, -0.32), (0.62, -0.14), (0.6, 0.12), (0.5, 0.42), (0.38, 0.62), (0.3, 0.44), (0.22, 0.14), (0.12, -0.04)],
    [(0.66, -0.52), (0.92, -0.42), (0.96, -0.2), (0.8, -0.18), (0.7, -0.3)],
]


def globe(S, cx, cy, R):
    lay = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    m = Image.new("L", (S, S), 0)
    ImageDraw.Draw(m).ellipse((cx - R, cy - R, cx + R, cy + R), fill=255)
    ocean = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ocean.alpha_composite(vgrad(S, S, [(0, (60, 170, 236)), (1, (20, 84, 170))]))
    od = ImageDraw.Draw(ocean)
    for poly in CONTINENTS:
        pts = [(cx + x * R, cy + y * R) for x, y in poly]
        od.polygon(pts, fill=(96, 186, 96, 255))
        inner = [(cx + x * R * 0.92 + 0.02 * R, cy + y * R * 0.92 + 0.03 * R) for x, y in poly]
        od.polygon(inner, fill=(126, 204, 104, 255))
    # grid lines (latitude ellipses + longitude arcs)
    gl = max(1, int(R * 0.018))
    for k in (-0.6, -0.3, 0, 0.3, 0.6):
        yy = cy + k * R
        hw = R * math.sqrt(1 - k * k)
        od.arc((cx - hw, yy - hw * 0.12, cx + hw, yy + hw * 0.12), 0, 180, fill=(255, 255, 255, 110), width=gl)
    for k in (0.3, 0.65):
        od.ellipse((cx - R * k, cy - R, cx + R * k, cy + R), outline=(255, 255, 255, 110), width=gl)
    od.line((cx, cy - R, cx, cy + R), fill=(255, 255, 255, 110), width=gl)
    lay.alpha_composite(ocean)
    # sphere shading: dark limb bottom-right, highlight top-left
    sh = radial(S, cx - R * 0.35, cy - R * 0.4, R * 1.9, (0, 0, 0), 0, 1)
    shade = Image.new("L", (S, S), 0)
    spx = shade.load()
    for y in range(int(cy - R), int(cy + R) + 1):
        for x in range(int(cx - R), int(cx + R) + 1):
            if 0 <= x < S and 0 <= y < S:
                dd = math.hypot(x - (cx - R * 0.3), y - (cy - R * 0.35)) / (R * 1.6)
                spx[x, y] = int(170 * min(1, max(0, dd - 0.25)) ** 1.4)
    dark = Image.new("RGBA", (S, S), (6, 16, 60, 0))
    dark.putalpha(shade)
    lay.alpha_composite(dark)
    lay.alpha_composite(radial(S, cx - R * 0.38, cy - R * 0.42, R * 0.5, (255, 255, 255), 150))
    lay.putalpha(ImageChops.multiply(lay.getchannel("A"), m))
    rimd = ImageDraw.Draw(lay)
    rimd.ellipse((cx - R, cy - R, cx + R, cy + R), outline=(16, 40, 96, 255), width=max(1, int(R * 0.025)))
    return lay


def ribbon(S, cx, cy, R, front):
    """A tilted vermilion orbit: the back half is drawn before the globe, the front half after."""
    lay = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(lay)
    a, b, tilt = R * 1.32, R * 0.36, -0.32
    w = R * 0.09
    pts = []
    for i in range(361):
        t = math.radians(i)
        x, y = a * math.cos(t), b * math.sin(t)
        X = cx + x * math.cos(tilt) - y * math.sin(tilt)
        Y = cy + x * math.sin(tilt) + y * math.cos(tilt)
        pts.append((X, Y, math.sin(t) > 0))
    for i in range(360):
        x0, y0, f0 = pts[i]
        x1, y1, _ = pts[i + 1]
        if f0 == front:
            col = VERM if front else VERM_LO
            d.line((x0, y0, x1, y1), fill=col + (255,), width=int(w))
            d.line((x0, y0 - w * 0.25, x1, y1 - w * 0.25), fill=(VERM_HI if front else VERM) + (255,), width=max(1, int(w * 0.3)))
    if front:  # little gold comet at the front of the orbit
        X, Y, _ = pts[60]
        sparkle(d, X, Y, w * 1.6, GOLD_HI + (255,))
    return lay


def browser_scene(S, small=False):
    base, inner, rim, line, bg = frame_tile(S, [(0, (120, 200, 255)), (0.6, (64, 150, 214)), (1, (30, 92, 160))])
    sc = bg.copy()
    d = ImageDraw.Draw(sc)
    if small:
        cx, cy, R = S * 0.5, S * 0.58, S * 0.36
        sc.alpha_composite(globe(S, cx, cy, R))
        head = fox_head(1)
        hw = int(S * 0.52)
        head = head.resize((hw, int(hw * head.height / head.width)), Image.LANCZOS)
        sc.alpha_composite(head, (int(cx - hw / 2), int(cy - R - head.height * 0.55)))
        return finish(S, sc, base, rim, line, inner)

    # clouds and sun glow
    sc.alpha_composite(radial(S, S * 0.2, S * 0.18, S * 0.4, (255, 250, 220), 170))
    for (x, y, r) in [(0.16, 0.3, 0.06), (0.24, 0.28, 0.08), (0.32, 0.31, 0.05), (0.78, 0.2, 0.05), (0.85, 0.18, 0.07),
                      (0.92, 0.21, 0.045)]:
        d.ellipse(((x - r) * S, (y - r * 0.7) * S, (x + r) * S, (y + r * 0.7) * S), fill=(255, 255, 255, 200))
    for (x, y, r) in [(0.1, 0.12, 0.02), (0.9, 0.62, 0.018), (0.12, 0.7, 0.015)]:
        sparkle(d, x * S, y * S, r * S, (255, 255, 255, 230))

    cx, cy, R = S * 0.5, S * 0.66, S * 0.29
    sc.alpha_composite(radial(S, cx, cy, R * 1.45, (255, 255, 255), 90))
    sc.alpha_composite(ribbon(S, cx, cy, R, False))
    sc.alpha_composite(globe(S, cx, cy, R))
    # Zenko sitting on top of the world
    scale = max(1, int(S * 0.46 / 114))
    fox = fox_full(scale)
    fx = int(cx - fox.width * 0.56)
    fy = int(cy - R - fox.height + S * 0.045)
    paste_sprite(sc, fox, fx, fy)
    sc.alpha_composite(ribbon(S, cx, cy, R, True))
    return finish(S, sc, base, rim, line, inner)


# ---------------------------------------------------------------- Phone

def phone_fg(S, with_shadow=True):
    """The phone itself on a transparent S x S canvas, sized to sit inside Android's 66/108 safe zone."""
    k = 3
    B = S * k
    lay = Image.new("RGBA", (B, B), (0, 0, 0, 0))
    pw, ph = B * 0.40, B * 0.66
    x0, y0 = (B - pw) / 2, (B - ph) / 2
    d = ImageDraw.Draw(lay)
    rad = pw * 0.16
    d.rounded_rectangle((x0, y0, x0 + pw, y0 + ph), radius=rad, fill=(28, 26, 40, 255))
    d.rounded_rectangle((x0 + B * 0.004, y0 + B * 0.004, x0 + pw - B * 0.004, y0 + ph - B * 0.004), radius=rad * 0.95,
                        outline=(120, 116, 150, 255), width=int(B * 0.004))
    # side buttons
    d.rounded_rectangle((x0 + pw - B * 0.002, y0 + ph * 0.2, x0 + pw + B * 0.008, y0 + ph * 0.32), radius=B * 0.004, fill=(70, 66, 90, 255))
    bez = pw * 0.055
    sx0, sy0, sx1, sy1 = x0 + bez, y0 + bez, x0 + pw - bez, y0 + ph - bez
    sw, sh = int(sx1 - sx0), int(sy1 - sy0)
    scr = vgrad(sw, sh, [(0, (14, 18, 58)), (0.6, (44, 36, 104)), (1, (98, 58, 128))])
    sd = ImageDraw.Draw(scr)
    import random
    rnd = random.Random(3)
    for _ in range(26):
        x, y = rnd.uniform(0.05, 0.95) * sw, rnd.uniform(0.04, 0.55) * sh
        r = rnd.uniform(0.004, 0.009) * sw
        sd.ellipse((x - r, y - r, x + r, y + r), fill=(255, 250, 230, rnd.randint(130, 240)))
    # crescent moon
    mx, my, mr = sw * 0.74, sh * 0.13, sw * 0.11
    scr.alpha_composite(_radial_rect(sw, sh, mx, my, mr * 2.6, (255, 230, 180), 110))
    sd.ellipse((mx - mr, my - mr, mx + mr, my + mr), fill=(255, 238, 196, 255))
    sd.ellipse((mx - mr * 0.45, my - mr * 1.15, mx + mr * 1.55, my + mr * 0.85), fill=(22, 24, 64, 255))
    # the time
    try:
        f = ImageFont.truetype(FONT, int(sw * 0.34))
        try:
            f.set_variation_by_axes([600])
        except Exception:
            pass
        fs = ImageFont.truetype(FONT, int(sw * 0.085))
    except Exception:
        f = ImageFont.load_default()
        fs = f
    t = "7:30"
    bb = sd.textbbox((0, 0), t, font=f)
    tx = (sw - (bb[2] - bb[0])) / 2 - bb[0]
    ty = sh * 0.24 - bb[1]
    sd.text((tx, ty + sw * 0.012), t, font=f, fill=(0, 0, 0, 90))
    sd.text((tx, ty), t, font=f, fill=CREAM + (255,))
    sub = "WED  ·  Zenko"
    bb2 = sd.textbbox((0, 0), sub, font=fs)
    sd.text(((sw - (bb2[2] - bb2[0])) / 2 - bb2[0], ty + bb[3] + sw * 0.05), sub, font=fs, fill=(255, 214, 160, 255))
    # Zenko at the bottom of the screen, on a cushion
    cy = sh * 0.9
    sd.ellipse((sw * 0.08, cy - sh * 0.05, sw * 0.92, cy + sh * 0.06), fill=(178, 52, 58, 255))
    sd.ellipse((sw * 0.1, cy - sh * 0.055, sw * 0.9, cy + sh * 0.035), fill=(218, 78, 72, 255))
    fox = fox_full(1)
    fwid = int(sw * 0.86)
    fox = fox.resize((fwid, int(fwid * fox.height / fox.width)), Image.NEAREST if fwid >= fox.width * 2 else Image.LANCZOS)
    scr.alpha_composite(fox, (int((sw - fwid) / 2), int(cy - fox.height + sh * 0.01)))
    smask = Image.new("L", (sw, sh), 0)
    ImageDraw.Draw(smask).rounded_rectangle((0, 0, sw - 1, sh - 1), radius=rad * 0.75, fill=255)
    scr.putalpha(ImageChops.multiply(scr.getchannel("A"), smask))
    lay.alpha_composite(scr, (int(sx0), int(sy0)))
    # camera dot + screen glare
    d.ellipse((B / 2 - B * 0.008, sy0 + B * 0.012, B / 2 + B * 0.008, sy0 + B * 0.028), fill=(10, 10, 16, 255))
    glare = Image.new("RGBA", (B, B), (255, 255, 255, 0))
    gd = ImageDraw.Draw(glare)
    gd.polygon([(sx0, sy0), (sx0 + sw * 0.55, sy0), (sx0, sy0 + sh * 0.45)], fill=(255, 255, 255, 26))
    lay.alpha_composite(glare)
    lay = lay.rotate(-8, resample=Image.BICUBIC, center=(B / 2, B / 2))
    if with_shadow:
        a = lay.getchannel("A").point(lambda v: 110 if v > 0 else 0)
        sh_ = Image.new("RGBA", (B, B), (40, 0, 0, 0))
        sh_.putalpha(a)
        sh_ = sh_.transform(sh_.size, Image.AFFINE, (1, 0, -B * 0.02, 0, 1, -B * 0.03)).filter(ImageFilter.GaussianBlur(B * 0.018))
        sh_.alpha_composite(lay)
        lay = sh_
    return lay.resize((S, S), Image.LANCZOS)


def _radial_rect(w, h, cx, cy, r, col, alpha):
    S = max(w, h)
    return radial(S, cx, cy, r, col, alpha).crop((0, 0, w, h))


def phone_bg(S, tile=False):
    """Zenko vermilion with a soft gold sunrise and the seigaiha wave pattern (Android's background layer)."""
    bg = vgrad(S, S, [(0, (240, 96, 70)), (0.55, (200, 48, 46)), (1, (128, 22, 34))])
    bg.alpha_composite(radial(S, S * 0.5, S * 0.42, S * 0.62, (255, 210, 140), 140))
    d = ImageDraw.Draw(bg)
    r = S * 0.09
    for row in range(5):
        y = S * 0.74 + row * r * 0.5
        for col in range(-1, int(S / r) + 2):
            x = col * r + (r / 2 if row % 2 else 0)
            for k in (1.0, 0.7, 0.4):
                d.arc((x - r * k, y - r * k, x + r * k, y + r * k), 180, 360, fill=(255, 220, 170, 60), width=max(1, int(S * 0.006)))
    for (x, y, rr) in [(0.18, 0.16, 0.026), (0.84, 0.22, 0.02), (0.82, 0.8, 0.016), (0.16, 0.66, 0.014)]:
        sparkle(d, x * S, y * S, rr * S, (255, 236, 200, 220))
    return bg


def phone_icon(S):
    base, inner, rim, line, _ = frame_tile(S, [(0, (0, 0, 0)), (1, (0, 0, 0))])
    sc = phone_bg(S)
    fg = phone_fg(int(S * 1.25))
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

    # Android: adaptive icon layers (108 dp, 72 dp visible) + legacy square/round icons, per density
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
        L = int(48 * mul)
        ph_big.resize((L, L), Image.LANCZOS).save(os.path.join(dd, "ic_launcher_legacy.png"))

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
