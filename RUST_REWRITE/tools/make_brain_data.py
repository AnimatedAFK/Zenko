"""crates/zenko-desktop/data/brain.json: zenko.py's brain and web constants (prompts, model lists, providers) so the Rust port uses them
exactly. Run: python3 RUST_REWRITE/tools/make_brain_data.py"""
import sys
sys.dont_write_bytecode = True
import json, os, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", ".."))
os.environ.setdefault("APPDATA", tempfile.mkdtemp())
import zenko as Z  # noqa: E402

NAMES = ["BRAIN_PROMPT", "FOX_VOICE", "IB_RULE", "SHOT_READ", "VISION_FAMILIES", "VISION_PULL", "GEMINI_MODELS", "OPENAI_LIKE",
         "ONLINE_PROVIDERS", "ONLINE_SIGNUP", "FALLBACK", "NO_BRAIN", "OLLAMA",
         # the study brain (nb_answer, ib_recheck, nb_compose)
         "IB_NOTES", "COMMAND_TERMS", "SUBJECT_STYLE", "NB_MODE_PROMPT", "SUBJECT_QUERY", "SUBJECT_WIKI_HINT", "SYLLABUS_2027",
         "IB_CHECK", "SUBJECT_MODELS", "SCREEN_PROMPT", "DEADLINE_PROMPT"]
d = {n: getattr(Z, n) for n in NAMES if hasattr(Z, n)}
d["SUBJECT_SITES"] = {x[0]: list(x[6]) for x in Z.SUBJECT_DEFS}
d["NOTE_COMMON"] = sorted(Z._NOTE_COMMON)
d["COMMAND_TERM_ORDER"] = sorted(Z.COMMAND_TERMS, key=len, reverse=True)   # command_term's search order (stable sort)
missing = [n for n in NAMES if not hasattr(Z, n)]
out = os.path.join(os.path.dirname(__file__), "..", "crates", "zenko-desktop", "data", "brain.json")
with open(out, "w", encoding="utf-8") as f:
    json.dump(d, f, ensure_ascii=False, indent=1)
print("ok", sorted(d), "missing", missing)
