"""golden/apps.json: zenko.py's open_app (APPS, the Start-menu search, SITES, the bare name) with os.startfile,
start_menu_apps and webbrowser stubbed, and ZenkoBooks.pull_text over download states.
Run: cd /tmp/claude-0/x && xvfb-run -a python3 RUST_REWRITE/tools/make_golden_apps.py"""
import sys
sys.dont_write_bytecode = True
import json, os
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, ROOT)
import zenko as Z  # noqa: E402

MENU = [("Spotify", "C:/sm/Spotify.lnk"), ("Microsoft Word", "C:/sm/Word.lnk"), ("Anki", "C:/sm/Anki.lnk"),
        ("reMarkable", "C:/sm/reMarkable.lnk"), ("Visual Studio Code", "C:/sm/Code.lnk"), ("GeoGebra Classic 6", "C:/sm/GG.lnk"),
        ("Steam", "C:/sm/Steam.url"), ("Obsidian", "C:/sm/Obsidian.lnk"), ("Desmos", "C:/sm/Desmos.url")]
FAIL = {"obsidian:", "notion:", "brave", "minecraft"}
NAMES = ["spotify", "the word app please", "anki", "remarkable", "geogebra", "geo", "steam for me", "desmos", "obsidian",
         "notion", "youtube", "google drive", "brave", "minecraft", "", "  the app ", "Open  WhatsApp Web!", "calc",
         "visual studio", "claude", "excel", "file explorer"]
LOG = []


def startfile(t):
    LOG.append(["start", t])
    if t in FAIL:
        raise OSError("nope")


Z.IS_WIN = True
Z.os.startfile = startfile
Z.start_menu_apps = lambda: dict(MENU)
Z.webbrowser.open = lambda u: LOG.append(["browse", u])
apps = []
for n in NAMES:
    LOG.clear()
    r = Z.open_app(n)
    apps.append({"name": n, "reply": r, "log": list(LOG)})


class P:
    pass


pulls = []
T = 1_700_000_000.0
STATES = [None, {"status": "pulling manifest", "total": 0, "done": 0, "end": None},
          {"status": "pulling abc", "total": 0, "done": 0, "end": None},
          {"status": "pulling abc", "total": 3.2e9, "done": 0, "end": None, "t0": T - 5},
          {"status": "pulling abc", "total": 3.2e9, "done": 1.1e9, "end": None, "t0": T - 600},
          {"status": "pulling abc", "total": 3.2e9, "done": 3.1999e9, "end": None, "t0": T - 600},
          {"status": "pulling abc", "total": 3.2e9, "done": 500, "end": None, "t0": T - 600},
          {"status": "verifying sha256 digest", "total": 0, "done": 0, "end": None},
          {"status": "success", "total": 1, "done": 1, "end": T, "err": None},
          {"status": "x", "total": 1, "done": 1, "end": T, "err": "pull model manifest: file does not exist, and some more words to clip it"}]
Z.time.time = lambda: T
for s in STATES:
    o = P()
    if s is not None:
        d = {"name": "qwen2.5vl:3b", "t0": T - 10, "said": 0}
        d.update(s)
        o._pull = d
    pulls.append({"state": s and dict(d), "text": Z.ZenkoBooks.pull_text(o)})
json.dump({"now": T, "apps": apps, "pulls": pulls}, open(os.path.join(ROOT, "RUST_REWRITE", "golden", "apps.json"), "w"), indent=1)
print(len(apps), len(pulls))
