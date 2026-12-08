"""Builds the Zenko Shrine typefaces (OFL-derived, renamed) with ZENKO punctuation.
Usage: python3 tools/site_fonts.py <dir with source TTFs> <out dir>
Sources: Bodoni Moda + Jost (google/fonts, SIL OFL 1.1). Modified Versions renamed
'Zenko Display' / 'Zenko Sans' as the OFL asks."""
import sys, math, os
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.boundsPen import BoundsPen
from fontTools import subset

SRC, OUT = sys.argv[1], sys.argv[2]

def contours(font, name):
    gs = font.getGlyphSet(); rp = DecomposingRecordingPen(gs); gs[name].draw(rp)
    out, cur = [], []
    for op, args in rp.value:
        cur.append((op, args))
        if op in ("closePath", "endPath"): out.append(cur); cur = []
    if cur: out.append(cur)
    return out

def bbox(c):
    pts = [p for op, a in c for p in a]
    xs = [p[0] for p in pts]; ys = [p[1] for p in pts]
    return min(xs), min(ys), max(xs), max(ys)

def replay(pen, c):
    for op, a in c: getattr(pen, op)(*a)

def diamond(pen, cx, cy, w, h):
    # seal dot: lozenge with slightly concave optical sides (drawn as straight + tiny pinch)
    pen.moveTo((cx, cy + h / 2)); pen.lineTo((cx - w / 2, cy)); pen.lineTo((cx, cy - h / 2)); pen.lineTo((cx + w / 2, cy)); pen.closePath()

def comma(pen, cx, cy, w, h, depth, stem):
    # diamond head + brush tail that sweeps down-left like the end of a stroke
    t = h / 2
    pen.moveTo((cx, cy + t)); pen.lineTo((cx - w / 2, cy))
    pen.curveTo((cx - w * 0.30, cy - t * 0.55), (cx - w * 0.05, cy - t * 0.9), (cx + w * 0.02, cy - t * 1.05))
    pen.curveTo((cx - w * 0.10, cy - depth * 0.45), (cx - w * 0.55, cy - depth * 0.85), (cx - w * 0.95, cy - depth))
    pen.curveTo((cx - w * 0.30, cy - depth * 0.80), (cx + w * 0.42, cy - depth * 0.40), (cx + w / 2, cy - t * 0.25))
    pen.lineTo((cx + w / 2, cy)); pen.closePath()

def setglyph(font, name, draw):
    pen = TTGlyphPen(font.getGlyphSet()); draw(Cu2QuPen(pen, 1.0, reverse_direction=False))
    g = pen.glyph(); font["glyf"][name] = g
    if "gvar" in font and name in font["gvar"].variations: del font["gvar"].variations[name]

def zenkoify(font, scale_w=1.0):
    cmap = font.getBestCmap(); gname = lambda ch: cmap.get(ord(ch))
    per = gname(".")
    b = bbox(contours(font, per)[0]); dw, dh = b[2] - b[0], b[3] - b[1]
    size = max(dw, dh)
    W, H = size * 1.02 * scale_w, size * 1.28           # slightly tall lozenge: optical match to round dot
    def is_dot(c):
        x0, y0, x1, y1 = bbox(c); w, h = x1 - x0, y1 - y0
        return 0.6 * size < w < 1.5 * size and 0.6 * size < h < 1.5 * size and abs(w - h) < 0.45 * size
    targets = [".", ":", ";", "!", "?", "…", "·", "•", "¡", "¿"]
    for ch in targets:
        n = gname(ch)
        if not n: continue
        cs = contours(font, n)
        def draw(pen, cs=cs):
            for c in cs:
                if is_dot(c):
                    x0, y0, x1, y1 = bbox(c); diamond(pen, (x0 + x1) / 2, (y0 + y1) / 2, W, H)
                else: replay(pen, c)
        setglyph(font, n, draw)
    # comma + semicolon tail
    cn = gname(",")
    if cn:
        cb = BoundsPen(font.getGlyphSet()); font.getGlyphSet()[cn].draw(cb)
        x0, y0, x1, y1 = cb.bounds; cx = (x0 + x1) / 2 + size * 0.05
        setglyph(font, cn, lambda pen: comma(pen, cx, b[1] + dh / 2, W, H, abs(y0) + dh / 2, size))
    sn = gname(";")
    if sn:
        cs = contours(font, sn); dots = [c for c in cs if is_dot(c)]
        top = max(dots, key=lambda c: bbox(c)[1]) if dots else None
        def draw(pen):
            if top:
                x0, y0, x1, y1 = bbox(top); cx = (x0 + x1) / 2
                diamond(pen, cx, (y0 + y1) / 2, W, H)
                comma(pen, cx + size * 0.05, b[1] + dh / 2, W, H, size * 1.25, size)
        setglyph(font, sn, draw)

def rename(font, family, style, full=None):
    full = full or (family + ("" if style == "Regular" else " " + style))
    ps = (family + "-" + style).replace(" ", "")
    nt = font["name"]
    for rec in list(nt.names):
        if rec.nameID in (1, 2, 3, 4, 6, 16, 17, 21, 22, 25): nt.removeNames(nameID=rec.nameID)
    for i, v in ((1, family), (2, style), (3, ps + ";zenko"), (4, full), (6, ps)):
        nt.setName(v, i, 3, 1, 0x409)
    nt.setName("Modified from an SIL OFL 1.1 font for Zenko Shrine: ZENKO punctuation (lozenge seal dots, brush comma).", 10, 3, 1, 0x409)
    if "STAT" in font: del font["STAT"]

def build(src, axes, family, style, outname, scale_w=1.0):
    f = TTFont(os.path.join(SRC, src))
    f = instancer.instantiateVariableFont(f, axes, updateFontNames=False)
    zenkoify(f, scale_w); rename(f, family, style)
    opts = subset.Options(); opts.flavor = "woff2"; opts.layout_features = ["*"]; opts.name_IDs = ["*"]; opts.notdef_outline = True
    s = subset.Subsetter(opts)
    s.populate(unicodes=list(range(0x20, 0x7f)) + list(range(0xa0, 0x180)) + [0x2013, 0x2014, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2026, 0x2032, 0x2033, 0x2039, 0x203a, 0x20ac, 0x2122, 0x2190, 0x2192, 0x2212, 0x00d7])
    s.subset(f)
    f.flavor = "woff2"; f.save(os.path.join(OUT, outname)); print(outname, os.path.getsize(os.path.join(OUT, outname)))

build("BodoniModa[opsz,wght].ttf", {"opsz": 72, "wght": 420}, "Zenko Display", "Regular", "zenko-display.woff2")
build("BodoniModa-Italic[opsz,wght].ttf", {"opsz": 72, "wght": 420}, "Zenko Display", "Italic", "zenko-display-italic.woff2")
build("BodoniModa[opsz,wght].ttf", {"opsz": 16, "wght": 520}, "Zenko Display Text", "Medium", "zenko-display-text.woff2")
for w, st in ((300, "Light"), (400, "Regular"), (500, "Medium")):
    build("Jost[wght].ttf", {"wght": w}, "Zenko Sans", st, "zenko-sans-%d.woff2" % w, 0.96)
