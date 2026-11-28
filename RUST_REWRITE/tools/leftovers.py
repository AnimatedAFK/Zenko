"""Stage 6 check: which zenko.py functions/methods the Rust code never names (in code or in its /// zenko.py notes).
A name that appears is not proof of a full port, and a missing one may be folded into another function; this is a
map of where to look. Run from anywhere: python3 RUST_REWRITE/tools/leftovers.py -> RUST_REWRITE/docs/LEFTOVERS.md"""
import ast, os, re, sys
sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
src = open(os.path.join(ROOT, "zenko.py"), encoding="utf-8").read()
rs = ""
for d, _, fs in os.walk(os.path.join(ROOT, "RUST_REWRITE", "crates")):
    if "/target" in d:
        continue
    for f in fs:
        if f.endswith(".rs"):
            rs += open(os.path.join(d, f), encoding="utf-8").read() + "\n"
words = set(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", rs))
items = []
for n in ast.parse(src).body:
    if isinstance(n, ast.FunctionDef):
        items.append(("", n))
    elif isinstance(n, ast.ClassDef):
        for m in n.body:
            if isinstance(m, ast.FunctionDef):
                items.append((n.name, m))
miss, seen = {}, 0
for cls, f in items:
    nm = f.name
    if nm.startswith("__") or nm.lstrip("_") in words or nm in words:
        seen += 1
        continue
    miss.setdefault(cls or "(module)", []).append("%s (%d lines, L%d)" % (nm, f.end_lineno - f.lineno + 1, f.lineno))
tot = sum(len(v) for v in miss.values())
lines = ["# What the Rust code never names", "",
         "Made by `tools/leftovers.py`: %d of %d zenko.py functions and methods are named somewhere in the Rust code; "
         "these %d are not." % (seen, len(items), tot), "",
         "Triage (2026-11-28, after 5b and the leftovers):",
         "- **Done since 5d:** 5b (web search and summaries, Ollama and the online brain, the study-book tutor, the food "
         "lookup online, screenshot and screen reading), the reMarkable link (helper install, pairing, browser, notebook "
         "reading with strokes and typed text, My notes window), the timetable PDF export, files dropped on her or "
         "attached in chat (deadlines review card), open_app's Start-menu search and the tutor-brain download "
         "(brain_pull with its progress). Many of those keep zenko.py's names inside differently named Rust modules.",
         "- **Known gaps:** the chat's inline picture of an attached image (the Text port has no embedded images; the "
         "attachment chip and thumbnail are there), pdf_text is our own extractor (close to pypdf, not byte-exact on odd "
         "PDFs), nb_start_test does nothing visible in zenko.py either, zenko.py's own code updater (code_*, "
         "run_code_update: the Rust exe updates itself instead).",
         "- **The rest** are mostly ported under other names (Tk event plumbing, cards built inside a page module, "
         "helpers folded into callers); tools/leftovers.py only checks names.", ""]
for cls, v in sorted(miss.items(), key=lambda kv: -len(kv[1])):
    lines.append("- **%s** (%d): %s" % (cls, len(v), ", ".join(v)))
open(os.path.join(ROOT, "RUST_REWRITE", "docs", "LEFTOVERS.md"), "w", encoding="utf-8").write("\n".join(lines) + "\n")
print(seen, len(items), tot)
for cls, v in sorted(miss.items(), key=lambda kv: -len(kv[1]))[:30]:
    print(cls, len(v), sum(int(x.split("(")[1].split()[0]) for x in v))
