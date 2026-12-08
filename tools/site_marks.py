"""Generates the ZENKO wordmark + 善狐 seal SVG paths (run once; output pasted into index.html)."""
import sys, json
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.boundsPen import BoundsPen
src = sys.argv[1]
f = instancer.instantiateVariableFont(TTFont(src + "/BodoniModa[opsz,wght].ttf"), {"opsz": float(sys.argv[2]), "wght": float(sys.argv[3])})
gs = f.getGlyphSet(); cmap = f.getBestCmap(); upm = f["head"].unitsPerEm
cap = 0
bp = BoundsPen(gs); gs[cmap[ord("E")]].draw(bp); cap = bp.bounds[3]
track = 0.30 * upm; x = 0; parts = []
for ch in "ZENK":
    g = cmap[ord(ch)]; sp = SVGPathPen(gs)
    tp = TransformPen(sp, (1, 0, 0, -1, x, cap)); gs[g].draw(tp)
    parts.append(sp.getCommands()); x += gs[g].width + track
# O: the moon with Inari's jewel. Didone-contrast ring built from two offset ellipses.
R = cap / 2; cx = x + R * 1.02; cy = cap / 2
o_outer = R * 1.02; thick = R * 0.20; thin = R * 0.035
def ell(cx, cy, rx, ry, sweep):
    return "M%.1f %.1fA%.1f %.1f 0 1 %d %.1f %.1fA%.1f %.1f 0 1 %d %.1f %.1fZ" % (cx - rx, cy, rx, ry, sweep, cx + rx, cy, rx, ry, sweep, cx - rx, cy)
ring = ell(cx, cy, o_outer * 0.94, o_outer, 1) + ell(cx, cy, o_outer * 0.94 - thick, o_outer - thin, 0)
jr = R * 0.17
jewel = "M%.1f %.1fL%.1f %.1fL%.1f %.1fL%.1f %.1fZ" % (cx, cy - jr * 1.25, cx + jr, cy, cx, cy + jr * 1.25, cx - jr, cy)
W = cx + o_outer
print(json.dumps({"vb": [0, -0, round(W, 1), round(cap, 1)], "letters": parts, "ring": ring, "jewel": jewel, "o": [cx, cy, o_outer]}))
# seal: 善狐 from Shippori Mincho B1 Bold, stacked vertically (python3 site_marks.py <src> seal)
