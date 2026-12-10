"""golden/emaedit.json: zenko.py's "Edit ema" window (ema_edit): what its When box starts with, and what Save does
(the error line, or the ema's new text / time / repeat), driven through the real Tk dialog with the clock pinned.
Run: xvfb-run -a -s "-screen 0 1920x1080x24" env PYTHONDONTWRITEBYTECODE=1 /usr/bin/python3.12 tools/make_golden_emaedit.py"""
import sys
sys.dont_write_bytecode = True
import json, os, tempfile, types
os.environ["TZ"] = "UTC"
import time  # noqa: E402
time.tzset()
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ["APPDATA"] = tempfile.mkdtemp()
sys.path.insert(0, ROOT)
import zenko as Z  # noqa: E402
import tkinter as tk  # noqa: E402
import datetime as _dt  # noqa: E402

NOW = [1765440000.0]          # Thursday 11 Dec 2025, 08:00 UTC


class FDT(_dt.datetime):
    @classmethod
    def now(cls, tz=None):
        return cls.utcfromtimestamp(NOW[0]) if tz is None else _dt.datetime.fromtimestamp(NOW[0], tz)

    @classmethod
    def fromtimestamp(cls, t, tz=None):
        return cls.utcfromtimestamp(t) if tz is None else _dt.datetime.fromtimestamp(t, tz)


class FD(_dt.date):
    @classmethod
    def today(cls):
        return _dt.datetime.utcfromtimestamp(NOW[0]).date()


fake = types.ModuleType("datetime")
fake.__dict__.update(_dt.__dict__)
fake.datetime, fake.date = FDT, FD
Z.datetime = fake
time.time = lambda: NOW[0]

H = 3600.0
# (the ema before, then what is typed: text, when, every day)
CASES = [
    ({"text": "Bio flashcards", "at": NOW[0] + 10.5 * H, "repeat": None}, ("Bio flashcards ch 4", "7pm", True)),
    ({"text": "Call mum", "at": NOW[0] + 23 * H + 300, "repeat": "daily"}, ("Call mum", "", False)),
    ({"text": "Chem IA draft", "at": NOW[0] + 4 * 24 * H + H, "repeat": None}, ("Chem IA draft", "friday at 4pm", False)),
    ({"text": "Water plants", "at": None, "repeat": None}, ("   ", "6pm", False)),
    ({"text": "Water plants", "at": None, "repeat": None}, ("Water plants", "blah", False)),
    ({"text": "Stretch", "at": NOW[0] - 20 * H, "repeat": None}, ("Stretch break", "in 20 min", False)),
    ({"text": "x", "at": NOW[0] + 2 * H, "repeat": None}, ("Long " * 50, "18:00", True)),
    ({"text": "French oral", "at": NOW[0] + 9 * 24 * H, "repeat": None}, ("French oral", "tomorrow 7:30am", False)),
    ({"text": "Read", "at": NOW[0] + 6 * H, "repeat": None}, ("Read", "25", False)),
]

out = []
for E0, (txt, when, daily) in CASES:
    root = tk.Tk()
    root.withdraw()

    class D:
        pass
    d = D()
    d.root = root
    d.hub = None
    saved = []
    d.ema_save = lambda: saved.append(1)
    d.hub_card = lambda parent, title, **k: tk.Frame(parent, bg=Z.T["card"])
    d.tt_btn = lambda parent, text, cmd, **k: tk.Button(parent, text=text, command=cmd)
    E = dict(E0, id="e1", done=False, rang=True)
    Z.Zenko.ema_edit(d, E)
    top = [w for w in root.winfo_children() if isinstance(w, tk.Toplevel)][-1]
    allw = []

    def walk(w):
        allw.append(w)
        for k in w.winfo_children():
            walk(k)
    walk(top)
    entries = [w for w in allw if isinstance(w, tk.Entry)]
    check = [w for w in allw if isinstance(w, tk.Checkbutton)][0]
    labels = [w for w in allw if isinstance(w, tk.Label)]
    err = labels[-1]
    save = [w for w in allw if isinstance(w, tk.Button) and w.cget("text") == "Save"][0]
    rec = {"before": E0, "typed": [txt, when, daily], "start_when": entries[1].get(),
           "start_daily": bool(root.getvar(check.cget("variable")))}
    entries[0].delete(0, "end")
    entries[0].insert(0, txt)
    entries[1].delete(0, "end")
    entries[1].insert(0, when)
    if bool(root.getvar(check.cget("variable"))) != daily:
        check.invoke()
    save.invoke()
    rec["error"] = err.cget("text") if not saved else ""
    rec["after"] = {"text": E["text"], "at": E["at"], "repeat": E["repeat"], "rang": E["rang"]} if saved else None
    out.append(rec)
    root.destroy()
with open(os.path.join(os.path.dirname(__file__), "..", "golden", "emaedit.json"), "w") as f:
    json.dump({"now": NOW[0], "cases": out}, f, indent=1)
print(json.dumps(out, indent=1)[:3000])
