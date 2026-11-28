"""golden/remarkable.json: zenko.py's reMarkable reader (rm_page_content through the real rmscene package, rm_pages,
render_strokes_png's pixels, rm_safe, rm_ls's parse, _check_windows_exe) on pages written here with rmscene.
Needs rmscene: pip install --target /tmp/claude-0/x/pylib rmscene. Run from /tmp/claude-0/x:
PYTHONPATH=/tmp/claude-0/x/pylib xvfb-run -a python3 RUST_REWRITE/tools/make_golden_rm.py"""
import sys
sys.dont_write_bytecode = True
import base64, io, json, os, re, tempfile, zipfile, zlib
os.environ["APPDATA"] = tempfile.mkdtemp()
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, ROOT)
import zenko as Z  # noqa: E402
import rmscene  # noqa: E402
from rmscene import scene_items as si  # noqa: E402
from rmscene.scene_stream import (RootTextBlock, SceneLineItemBlock, simple_text_document, write_blocks)  # noqa: E402
from rmscene.crdt_sequence import CrdtSequence, CrdtSequenceItem  # noqa: E402
from rmscene.tagged_block_common import CrdtId, LwwValue  # noqa: E402


def line(i, pts, tool=si.Pen.FINELINER_1, color=si.PenColor.BLACK):
    return SceneLineItemBlock(parent_id=CrdtId(0, 11), item=CrdtSequenceItem(
        item_id=CrdtId(0, 20 + i), left_id=CrdtId(0, 0), right_id=CrdtId(0, 0), deleted_length=0,
        value=si.Line(color=color, tool=tool, points=[si.Point(x, y, 3, 10, w, 100) for x, y, w in pts],
                      thickness_scale=1.0, starting_length=0.0)))


def page(text, lines=(), items=None, version="3.2"):
    bl = list(simple_text_document(text, author_uuid=__import__("uuid").UUID(int=1)))
    if items is not None:
        for k, b in enumerate(bl):
            if isinstance(b, RootTextBlock):
                b.value.items = CrdtSequence(items)
    bl += list(lines)
    buf = io.BytesIO()
    write_blocks(buf, bl, options={"version": version})
    return buf.getvalue()


It = CrdtSequenceItem
P = [
    page("Hello world\nSecond line\n\n  spaced  "),
    page("", [line(0, [(10, 20, 8), (30, 40, 8), (35.5, 41.25, 2)]), line(1, [(100, 100, 12)], tool=si.Pen.ERASER),
              line(2, [(0, 0, 4), (50, 300, 16)], tool=si.Pen.BALLPOINT_2, color=si.PenColor.BLUE)]),
    page("x", [line(0, [(1.5, 2.5, 9), (900, 1200, 30)])], version="2.9"),
    page("", items=[It(CrdtId(1, 20), CrdtId(0, 0), CrdtId(1, 30), 0, "ab"),
                    It(CrdtId(1, 30), CrdtId(1, 21), CrdtId(0, 0), 0, "\nnext para"),
                    It(CrdtId(1, 40), CrdtId(1, 20), CrdtId(1, 21), 0, "X"),
                    It(CrdtId(1, 50), CrdtId(1, 39), CrdtId(0, 0), 3, ""),
                    It(CrdtId(1, 60), CrdtId(1, 31), CrdtId(1, 32), 0, 1),
                    It(CrdtId(2, 5), CrdtId(1, 40), CrdtId(1, 21), 0, "Y")]),
    page("Bio exam notes", [line(0, [(5, 5, 4)])]),
    b"reMarkable .lines file, version=5          garbage",
    page("trunc")[:-7],
]
g = {"pages": []}
for b in P:
    typed, strokes = Z.rm_page_content(b)
    png = Z.render_strokes_png(strokes) if strokes else None
    px = None
    if png:
        w, h = int.from_bytes(png[16:20], "big"), int.from_bytes(png[20:24], "big")
        raw = zlib.decompress(png[33 + 8:png.index(b"IEND") - 8])
        px = [w, h, base64.b64encode(b"".join(raw[y * (w + 1) + 1:(y + 1) * (w + 1)] for y in range(h))).decode()]
    g["pages"].append({"rm": base64.b64encode(b).decode(), "typed": typed, "strokes": strokes, "png": px})
d = tempfile.mkdtemp()


def rmdoc(name, parts):
    p = os.path.join(d, name)
    with zipfile.ZipFile(p, "w") as z:
        for k, v in parts.items():
            z.writestr(k, v)
    return p


docs = [
    rmdoc("a.rmdoc", {"u.content": json.dumps({"cPages": {"pages": [{"id": "p2", "idx": {"value": "ba"}}, {"id": "p1", "idx": {"value": "aa"}},
                                                                   {"id": "p3", "idx": {"value": "ab"}, "deleted": {"value": 1}}]}}),
                      "u/p1.rm": P[0], "u/p2.rm": P[4], "u/p3.rm": P[1], "u/zz.rm": P[2], "u/p1-metadata.json": "{}"}),
    rmdoc("b.zip", {"x.content": json.dumps({"pages": ["q2", "q1"]}), "x/q1.rm": P[0], "x/q2.rm": P[2]}),
    rmdoc("c.zip", {"x/b.rm": P[4], "x/a.rm": P[0]}),
]
g["docs"] = []
for p in docs:
    g["docs"].append({"zip": base64.b64encode(open(p, "rb").read()).decode(),
                      "pages": [[i, base64.b64encode(x).decode()] for i, x in Z.rm_pages(p)]})
g["safe"] = [[n, Z.rm_safe(n)] for n in ["Bio: cells/1", "  ", "a*b?c<d>e|f\"g", "Plain name", "///"]]
LS = "[d]\tBiology\n[f]\tchem notes \n[d] archive\nnoise line\n[f]   Apple\n[x] bad\n"
g["ls"] = [LS, Z.rm_ls.__wrapped__(LS) if hasattr(Z.rm_ls, "__wrapped__") else None]
items = []
for line_ in LS.splitlines():
    m = re.match(r"\s*\[(d|f)\]\s+(.*\S)\s*$", line_)
    if m:
        items.append((m.group(1), m.group(2)))
g["ls"][1] = sorted(items, key=lambda x: (x[0] != "d", x[1].lower()))
import struct  # noqa: E402
pe = bytearray(512)
pe[0:2] = b"MZ"
struct.pack_into("<I", pe, 0x3C, 0x80)
pe[0x80:0x84] = b"PE\0\0"
EXES = []
for m in (0x8664, 0x14C, 0xAA64, 0x1C0):
    struct.pack_into("<H", pe, 0x84, m)
    EXES.append(bytes(pe))
EXES += [b"MZ", b"\x7fELF" + bytes(100)]
g["exe"] = [[base64.b64encode(e).decode(), Z._check_windows_exe(e)] for e in EXES]
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "golden", "remarkable.json"), "w", encoding="utf-8") as f:
    json.dump(g, f, ensure_ascii=False, indent=0)
for p in g["pages"]:
    print(repr(p["typed"]), [len(s) for s in p["strokes"]], p["png"][:2] if p["png"] else None)
for p in g["docs"]:
    print([i for i, _ in p["pages"]])
