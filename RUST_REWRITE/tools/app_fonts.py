"""Builds the app's copies of the website typefaces (Zenko Display + Zenko Sans) as static TTFs for GDI.
Usage: python3 tools/app_fonts.py <dir with BodoniModa[opsz,wght].ttf and Jost[wght].ttf> assets/fonts
Same lozenge punctuation and OFL renaming as ../tools/site_fonts.py (its helpers are reused), but the whole glyph set
is kept (no subsetting) and each family gets a Regular and a Bold face so Tk's "bold" picks the heavier cut."""
import os, sys
here = os.path.dirname(os.path.abspath(__file__))
src = open(os.path.join(here, "..", "..", "tools", "site_fonts.py")).read()
src = src[:src.index("def build(")]
g = {"__name__": "site_fonts"}
sys_argv = sys.argv
sys.argv = [sys_argv[0], sys_argv[1], sys_argv[2]]
exec(src, g)
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
SRC, OUT = sys_argv[1], sys_argv[2]

def build(srcname, axes, family, style, outname, scale_w=1.0, bold=False):
    f = TTFont(os.path.join(SRC, srcname))
    f = instancer.instantiateVariableFont(f, axes, updateFontNames=False)
    g["zenkoify"](f, scale_w); g["rename"](f, family, style)
    os2 = f["OS/2"]
    os2.usWeightClass = 700 if bold else 400
    os2.fsSelection = (os2.fsSelection & ~0b1100001) | (0b100000 if bold else 0b1000000)
    f["head"].macStyle = 1 if bold else 0
    f.save(os.path.join(OUT, outname)); print(outname, os.path.getsize(os.path.join(OUT, outname)))

build("BodoniModa[opsz,wght].ttf", {"opsz": 28, "wght": 460}, "Zenko Display", "Regular", "zenko-display.ttf")
build("BodoniModa[opsz,wght].ttf", {"opsz": 28, "wght": 640}, "Zenko Display", "Bold", "zenko-display-bold.ttf", bold=True)
build("Jost[wght].ttf", {"wght": 400}, "Zenko Sans", "Regular", "zenko-sans.ttf", 0.96)
build("Jost[wght].ttf", {"wght": 560}, "Zenko Sans", "Bold", "zenko-sans-bold.ttf", 0.96, bold=True)
