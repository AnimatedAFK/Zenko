"""Draws the Zenko app icon and its sibling, the Zenko Browser icon, as multi-size .ico files.

    cargo run --release -p zenko-desktop --example icon_sprite -- fox.rgba 4
    python3 tools/make_icons.py fox.rgba OUTDIR

Both icons share one tile: a night-shrine squircle (snow theme colours), a gold rim, a soft
moon glow and a few gold stars. The app icon has Zenko herself (the real HD sprite, happy pose,
holding her ema); the browser has a vermilion torii in front of a globe-moon. Small sizes
(16-40 px) are drawn separately with a simpler, bolder picture so they stay readable.
"""
import math
import struct
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFilter

NIGHT_TOP = (16, 21, 50)
NIGHT_BOT = (38, 33, 88)
ACC = (111, 182, 255)
GOLD_HI = (255, 226, 150)
GOLD = (233, 196, 106)
GOLD_LO = (176, 128, 52)
VERM = (232, 62, 44)
VERM_HI = (255, 112, 82)
VERM_LO = (150, 30, 30)
INK = (20, 14, 30)
SIZES = [256, 128, 64, 48, 40, 32, 24, 20, 16]


def load_fox(path):
    b = open(path, "rb").read()
    w, h = struct.unpack("<II", b[:8])
    im = Image.frombytes("RGBA", (w, h), b[8:])
    return im.crop(im.getbbox())


def squircle_mask(S, inset, n=4.6):
    """A superellipse (iOS/Windows 11 style tile), anti-aliased by drawing at 4x."""
    k = 4
    big = Image.new("L", (S * k, S * k), 0)
    d = ImageDraw.Draw(big)
    c = S * k / 2
    a = c - inset * k
    pts = []
    for i in range(720):
        t = 2 * math.pi * i / 720
        ct, st = math.cos(t), math.sin(t)
        pts.append((c + a * math.copysign(abs(ct) ** (2 / n), ct), c + a * math.copysign(abs(st) ** (2 / n), st)))
    d.polygon(pts, fill=255)
    return big.resize((S, S), Image.LANCZOS)


def vgrad(S, top, bot):
    g = Image.new("RGB", (1, S))
    for y in range(S):
        t = y / max(1, S - 1)
        g.putpixel((0, y), tuple(int(top[i] + (bot[i] - top[i]) * t) for i in range(3)))
    return g.resize((S, S)).convert("RGBA")


def radial(S, cx, cy, r, col, alpha):
    m = Image.new("L", (S, S), 0)
    ImageDraw.Draw(m).ellipse((cx - r, cy - r, cx + r, cy + r), fill=alpha)
    m = m.filter(ImageFilter.GaussianBlur(r * 0.45))
    layer = Image.new("RGBA", (S, S), col + (0,))
    layer.putalpha(m)
    return layer


def sparkle(d, x, y, r, col):
    w = max(1, r * 0.28)
    d.polygon([(x, y - r), (x + w, y - w), (x + r, y), (x + w, y + w), (x, y + r), (x - w, y + w), (x - r, y), (x - w, y - w)], fill=col)


def tile(S, small=False):
    """The shared night-shrine tile: gradient, glow, stars, seigaiha waves, gold rim."""
    inset = S * (0.035 if not small else 0.0)
    mask = squircle_mask(S, inset)
    base = vgrad(S, NIGHT_TOP, NIGHT_BOT)
    base.alpha_composite(radial(S, S * 0.5, S * 0.40, S * 0.42, ACC, 95))
    if not small:
        # gentle seigaiha waves along the bottom (Zenko's pattern), barely there
        waves = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        wd = ImageDraw.Draw(waves)
        R = S * 0.075
        for row in range(4):
            y = S * 0.80 + row * R * 0.55
            off = (row % 2) * R
            x = -R + off
            while x < S + R:
                for k in range(3):
                    rr = R * (1 - k * 0.3)
                    wd.arc((x - rr, y - rr, x + rr, y + rr), 180, 360, fill=ACC + (34,), width=max(1, int(S / 128)))
                x += 2 * R
        base.alpha_composite(waves)
        d = ImageDraw.Draw(base)
        for (fx, fy, fr, a) in [(0.17, 0.19, 0.030, 235), (0.84, 0.15, 0.020, 200), (0.80, 0.33, 0.012, 170),
                                (0.12, 0.42, 0.012, 150), (0.27, 0.10, 0.009, 160)]:
            sparkle(d, fx * S, fy * S, fr * S, GOLD_HI + (a,))
    out = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    out.paste(base, (0, 0), mask)
    # gold rim: outer ring with a top-lit gradient, then a thin dark line inside it for depth
    rim_w = max(1, round(S * 0.028))
    inner = squircle_mask(S, inset + rim_w)
    ring = ImageChops.subtract(mask, inner)
    gold = vgrad(S, GOLD_HI, GOLD_LO)
    out.paste(gold, (0, 0), ring)
    if S >= 48:
        hair = ImageChops.subtract(inner, squircle_mask(S, inset + rim_w + max(1, S / 128)))
        shade = Image.new("RGBA", (S, S), (10, 8, 26, 255))
        out.paste(shade, (0, 0), hair.point(lambda v: v * 0.55))
    return out, inner


def clip(layer, mask):
    a = ImageChops.multiply(layer.getchannel("A"), mask)
    layer = layer.copy()
    layer.putalpha(a)
    return layer


def place(canvas, sprite, cx, bottom, width, mask):
    w = round(width)
    h = round(sprite.height * w / sprite.width)
    sp = sprite.resize((w, h), Image.LANCZOS)
    layer = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    x, y = round(cx - w / 2), round(bottom - h)
    # soft contact shadow + a faint rim light so she lifts off the tile
    sh = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    a = sp.getchannel("A").point(lambda v: 150 if v > 40 else 0)
    blk = Image.new("RGBA", sp.size, (6, 4, 20, 255))
    blk.putalpha(a)
    sh.alpha_composite(blk, (x + max(1, w // 60), y + max(1, w // 40)))
    sh = sh.filter(ImageFilter.GaussianBlur(max(1, w / 60)))
    layer.alpha_composite(sh)
    layer.alpha_composite(sp, (x, y))
    canvas.alpha_composite(clip(layer, mask))


def app_icon(S, fox, head):
    small = S <= 40
    out, inner = tile(S, small)
    if S <= 48:
        # just her face: big, bright and readable on a taskbar
        place(out, head, S * 0.5, S * 0.97, S * 0.98, inner)
    else:
        out.alpha_composite(radial(S, S * 0.40, S * 0.36, S * 0.26, (200, 225, 255), 70))
        place(out, fox, S * 0.53, S * 0.875, S * 0.74, inner)
    return out


def torii(d, S, cx, base, H, Wd):
    """A vermilion torii with black kasagi and gold kakuzuka, drawn as clean shapes."""
    pw = Wd * 0.085  # pillar width
    px = Wd * 0.30   # pillar offset from centre
    top = base - H
    # pillars (slightly tapered)
    for sgn in (-1, 1):
        x = cx + sgn * px
        d.polygon([(x - pw * 0.42, top + H * 0.18), (x + pw * 0.42, top + H * 0.18), (x + pw * 0.55, base), (x - pw * 0.55, base)], fill=VERM)
        d.rectangle((x - pw * 0.7, base - H * 0.07, x + pw * 0.7, base), fill=INK)
        d.rectangle((x - pw * 0.42, top + H * 0.18, x - pw * 0.18, base - H * 0.07), fill=VERM_HI)
    # nuki (lower beam)
    d.rectangle((cx - Wd * 0.44, top + H * 0.36, cx + Wd * 0.44, top + H * 0.36 + H * 0.075), fill=VERM)
    # gakuzuka (centre strut) with a gold plaque
    d.rectangle((cx - pw * 0.35, top + H * 0.20, cx + pw * 0.35, top + H * 0.37), fill=VERM_LO)
    d.rectangle((cx - pw * 0.55, top + H * 0.21, cx + pw * 0.55, top + H * 0.33), fill=GOLD)
    # shimaki + kasagi (top beams, upswept)
    def beam(y0, th, half, lift, col):
        pts = []
        n = 24
        for i in range(n + 1):
            t = i / n
            x = cx - half + 2 * half * t
            u = abs(t - 0.5) * 2
            pts.append((x, y0 - lift * u ** 2.4))
        bot = [(x, y + th) for (x, y) in reversed(pts)]
        d.polygon(pts + bot, fill=col)
    beam(top + H * 0.17, H * 0.07, Wd * 0.46, 0.0, VERM)
    beam(top + H * 0.07, H * 0.11, Wd * 0.52, H * 0.05, VERM)
    beam(top + H * 0.00, H * 0.09, Wd * 0.56, H * 0.06, INK)
    beam(top + H * 0.012, H * 0.02, Wd * 0.53, H * 0.055, (70, 60, 80))


def browser_icon(S, head):
    small = S <= 40
    out, inner = tile(S, small)
    k = 4
    B = S * k
    layer = Image.new("RGBA", (B, B), (0, 0, 0, 0))
    # globe-moon: a gold moon with soft glow and faint meridians (the web), sitting behind the torii
    mx, my, mr = B * 0.5, B * (0.40 if not small else 0.40), B * (0.24 if not small else 0.30)
    glow = radial(B, mx, my, mr * 1.5, GOLD, 120)
    layer.alpha_composite(glow)
    moon = Image.new("RGBA", (B, B), (0, 0, 0, 0))
    md = ImageDraw.Draw(moon)
    md.ellipse((mx - mr, my - mr, mx + mr, my + mr), fill=GOLD + (255,))
    mg = vgrad(B, GOLD_HI, (226, 170, 80))
    mm = Image.new("L", (B, B), 0)
    ImageDraw.Draw(mm).ellipse((mx - mr, my - mr, mx + mr, my + mr), fill=255)
    moon = Image.new("RGBA", (B, B), (0, 0, 0, 0))
    moon.paste(mg, (0, 0), mm)
    md = ImageDraw.Draw(moon)
    if not small:
        lw = max(2, int(B / 150))
        col = (190, 128, 50, 150)
        for f in (0.36, 0.72):
            md.ellipse((mx - mr * f, my - mr, mx + mr * f, my + mr), outline=col, width=lw)
        md.line((mx, my - mr, mx, my + mr), fill=col, width=lw)
        for f in (-0.5, 0, 0.5):
            yy = my + mr * f
            hw = math.sqrt(max(0, mr * mr - (mr * f) ** 2))
            md.line((mx - hw, yy, mx + hw, yy), fill=col, width=lw)
    moon.putalpha(ImageChops.multiply(moon.getchannel("A"), mm))
    layer.alpha_composite(moon)
    d = ImageDraw.Draw(layer)
    if small:
        torii(d, B, B * 0.5, B * 0.99, B * 0.66, B * 0.98)
    else:
        # mist across the torii's feet
        torii(d, B, B * 0.5, B * 0.92, B * 0.62, B * 0.72)
        mist = radial(B, B * 0.5, B * 0.92, B * 0.36, (190, 200, 255), 70)
        layer.alpha_composite(mist)
    layer = layer.resize((S, S), Image.LANCZOS)
    out.alpha_composite(clip(layer, inner))
    if S >= 64:
        # Zenko peeking through her gate: the sibling mark shared with the app icon
        place(out, head, S * 0.5, S * 0.975, S * 0.30, inner)
    return out


def dib(im):
    """A classic 32-bit icon entry (BITMAPINFOHEADER, bottom-up BGRA, then the 1-bit AND mask)."""
    w, h = im.size
    hdr = struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    px = im.load()
    xor = bytearray()
    for y in range(h - 1, -1, -1):
        for x in range(w):
            r, g, b, a = px[x, y]
            xor += bytes((b, g, r, a))
    stride = ((w + 31) // 32) * 4
    andm = bytearray()
    for y in range(h - 1, -1, -1):
        row = bytearray(stride)
        for x in range(w):
            if px[x, y][3] == 0:
                row[x // 8] |= 0x80 >> (x % 8)
        andm += row
    return hdr + bytes(xor) + bytes(andm)


def save_ico(imgs, path):
    """256 px as PNG, the rest as classic 32-bit bitmaps (what every part of Windows reads best)."""
    import io
    blobs = []
    for im in imgs:
        if im.width >= 256:
            b = io.BytesIO()
            im.save(b, "PNG", optimize=True)
            blobs.append((im.width, b.getvalue()))
        else:
            blobs.append((im.width, dib(im)))
    off = 6 + 16 * len(blobs)
    hdr = struct.pack("<HHH", 0, 1, len(blobs))
    ent = b""
    for w, data in blobs:
        ent += struct.pack("<BBBBHHII", w % 256, w % 256, 0, 0, 1, 32, len(data), off)
        off += len(data)
    with open(path, "wb") as f:
        f.write(hdr + ent + b"".join(d for _, d in blobs))


def main():
    fox = load_fox(sys.argv[1])
    outdir = sys.argv[2]
    # her head (ears to chin) for the small sizes: the top 54% of the sprite, left part
    hb = fox.crop((0, 0, int(fox.width * 0.56), int(fox.height * 0.56)))
    head = hb.crop(hb.getbbox())
    apps = [app_icon(s, fox, head) for s in SIZES]
    brs = [browser_icon(s, head) for s in SIZES]
    save_ico(apps, f"{outdir}/zenko.ico")
    save_ico(brs, f"{outdir}/zenko_browser.ico")
    apps[0].save(f"{outdir}/zenko_256.png")
    brs[0].save(f"{outdir}/zenko_browser_256.png")
    # a contact sheet for checking every size side by side
    W = sum(s for s in SIZES) + 10 * len(SIZES) + 10
    sheet = Image.new("RGBA", (W, 2 * 256 + 30), (243, 243, 243, 255))
    x = 10
    for a, b in zip(apps, brs):
        sheet.alpha_composite(a, (x, 10))
        sheet.alpha_composite(b, (x, 276))
        x += a.width + 10
    sheet.save(f"{outdir}/icon_sheet.png")


if __name__ == "__main__":
    main()
