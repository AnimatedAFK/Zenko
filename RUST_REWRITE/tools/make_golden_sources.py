"""golden/sources.json: zenko.py's study-book sources engine (ZenkoBooks.src_passages, src_rank, src_key_sentences,
src_local, src_llm against a stub Ollama, cards_from_text). Every Ollama request is recorded.
Run: cd /tmp/claude-0/x && xvfb-run -a python3 RUST_REWRITE/tools/make_golden_sources.py"""
import sys
sys.dont_write_bytecode = True
import json, os, tempfile, threading, types
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

LOG = []
MODELS = {"models": [{"name": "llama3.2:3b"}, {"name": "qwen2.5:7b"}]}


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        b = json.dumps(MODELS).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        body = json.loads(self.rfile.read(n).decode())
        LOG.append([self.path, body])
        msgs = body.get("messages") or []
        last = msgs[-1]["content"] if msgs else ""
        if body.get("format") == "json":
            c = json.dumps({"cards": [{"q": "What is osmosis?", "a": "Water moving across a membrane"}, {"q": 5, "a": "five"},
                                      {"q": "", "a": "skip"}]})
        else:
            c = "  ## Notes %d\n- point from %d chars  " % (len(LOG), len(last))
        b = json.dumps({"message": {"role": "assistant", "content": c}}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)


srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
os.environ["APPDATA"] = tempfile.mkdtemp()
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, ROOT)
import zenko as Z  # noqa: E402

BIO = """CELL BIOLOGY
1.1 Introduction to cells
Cell theory states that living organisms are composed of cells. Cells are the smallest units of life, and they come only from pre-existing cells.
Osmosis: the passive movement of water molecules across a partially permeable membrane from lower to higher solute concentration.
Diffusion - the net movement of particles from a region of higher concentration to a region of lower concentration.
Active transport is the movement of substances against a concentration gradient using energy from ATP.

Membrane Structure And Function
The fluid mosaic model describes membranes as a phospholipid bilayer with embedded proteins. Cholesterol is a component of animal cell membranes that regulates fluidity.
• Endocytosis: the bulk intake of material by infolding of the membrane to form a vesicle.
Mitosis is the division of the nucleus into two genetically identical daughter nuclei. The stages of mitosis are prophase, metaphase, anaphase and telophase.
""" + ("Enzymes are biological catalysts that speed up reactions by lowering the activation energy needed for the reaction to happen. " * 12)
CHEM = """Stoichiometry notes
The mole is the amount of substance that contains 6.02 x 10^23 particles, which is Avogadro's constant.
Molar mass: the mass of one mole of a substance in grams per mole.
Limiting reactant - the reactant that is completely used up first and limits the amount of product formed.

A2.1 Atomic structure
Isotopes are atoms of the same element with different numbers of neutrons in the nucleus of the atom.
"""
ITEMS = [{"id": "a1", "name": "bio notes.pdf", "text": BIO}, {"id": "a2", "name": "chem.docx", "text": CHEM}]
BIG = [{"id": "b1", "name": "long.txt", "text": "\n\n".join(("Paragraph %d about photosynthesis and light reactions in the chloroplast. " % i) * 30 for i in range(14))}]


class Fake:
    pass


f = Fake()
f.life = {}
f.cfg = {"subject_models": True}
f._src_job = {"msg": ""}
f.sname = lambda sid, short=True: Z.subject_name(sid, f.life, short)
f.subject_model = types.MethodType(Z.ZenkoBooks.subject_model, f)
f.src_key_sentences = Z.ZenkoBooks.src_key_sentences
f.src_rank = Z.ZenkoBooks.src_rank
f.src_passages = Z.ZenkoBooks.src_passages
B = Z.ZenkoBooks
out = {"items": ITEMS, "big": BIG}
out["passages"] = [B.src_passages(ITEMS), B.src_passages(ITEMS, 300), B.src_passages(BIG, 5200)]
P = B.src_passages(ITEMS)
out["rank"] = [[q, B.src_rank(P, q, 6)] for q in ["what is osmosis?", "stages of mitosis", "the and of", "moles avogadro",
                                                   "enzymes catalysts activation", "isotopes neutrons", "photosynthesis"]]
out["key"] = [B.src_key_sentences(BIO, 10), B.src_key_sentences(CHEM, 8), B.src_key_sentences("short.", 3)]
out["local"] = [[k, q, Z.ZenkoBooks.src_local(f, "bio", k, ITEMS, q)] for k, q in
                [("notes", None), ("brief", None), ("ask", "what is osmosis?"), ("ask", "zebra quantum"), ("notes", None)]]
out["local"][-1] = ["notes1", None, Z.ZenkoBooks.src_local(f, "chem", "notes", ITEMS[1:], None)]
Z.OLLAMA = "http://127.0.0.1:%d" % srv.server_address[1]
llm = []
for sid, kind, items, q in [("bio", "notes", ITEMS, None), ("bio", "brief", ITEMS, None), ("bio", "ask", ITEMS, "what is osmosis?"),
                            ("bio", "notes", BIG, None), ("chem", "notes", ITEMS[1:], None)]:
    LOG.clear()
    Pq = B.src_rank(B.src_passages(items), q, 6) if kind == "ask" else None
    r = Z.ZenkoBooks.src_llm(f, sid, kind, items, q, "llama3.2:3b", Pq)
    llm.append({"sid": sid, "kind": kind, "items": items is BIG and "big" or len(items), "q": q, "res": r, "log": list(LOG),
                "msg": f._src_job["msg"]})
out["llm"] = llm
LOG.clear()
c1 = Z.ZenkoStudy.cards_from_text(f, BIO, "llama3.2:3b", "bio")
out["cards_llm"] = {"cards": c1, "log": list(LOG)}
Z.OLLAMA = "http://127.0.0.1:1"
out["cards_local"] = [Z.ZenkoStudy.cards_from_text(f, BIO, None, "bio"), Z.ZenkoStudy.cards_from_text(f, CHEM, None, "chem")]
json.dump(out, open(os.path.join(ROOT, "RUST_REWRITE", "golden", "sources.json"), "w"), indent=1, ensure_ascii=False)
print(len(out["llm"]), [len(x["log"]) for x in llm], len(c1))
