"""golden/shrine.json: zenko24's Shrine sync (ZenkoShrine.shrine_doc / shrine_store, shrine_apply, tt_repeats_on,
tt_today with weekday/weekly blocks, url_page) run on a made-up data folder. Also writes data/shrine.json (the gym
days' exercise names and the subject colours the sync document carries). Run with TZ=UTC."""
import sys
sys.dont_write_bytecode = True
import json, os, tempfile, datetime, time, copy
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", ".."))
os.environ["APPDATA"] = tempfile.mkdtemp()
import zenko as Z  # noqa: E402

HERE = os.path.dirname(__file__)
today = datetime.date.today()
T = today.isoformat()
D = lambda n: (today + datetime.timedelta(days=n)).isoformat()
NOW = time.mktime(datetime.datetime(today.year, today.month, today.day, 12, 0).timetuple())


def put(name, v):
    with open(os.path.join(Z.DATA_DIR, name), "w", encoding="utf-8") as f:
        json.dump(v, f)


os.makedirs(Z.DATA_DIR, exist_ok=True)
FILES = {
    "timetable.json": [
        {"task": "Bio revision", "start": "16:00", "mins": 60, "daily": False, "date": T, "done": [], "zid": "t1"},
        {"task": "Stretch", "start": "21:30", "mins": 15, "daily": True, "date": D(-3), "done": [D(-1), T], "zid": "t2"},
        {"task": "Study: Chem IA", "start": "18:00", "mins": 45, "daily": False, "date": D(1), "done": [], "plan": "p9", "zid": "t3"},
        {"task": "Gym", "start": "17:00", "mins": 75, "daily": False, "date": D(-7), "done": [], "repeat": "weekdays", "cat": "training", "zid": "t4"},
        {"task": "Piano", "start": "19:00", "mins": 30, "daily": False, "date": D(-5), "done": [D(-5)], "repeat": "weekly", "cat": "life", "zid": "t5"}],
    "deadlines.json": [
        {"title": "Chem IA due", "date": D(4), "time": "", "kind": "Deadline", "zid": "d1"},
        {"title": "Maths test", "date": D(9), "time": "09:00", "kind": "Exam", "done": True, "zid": "d2"}],
    "stats.json": {D(-1): 3000, T: 1500, D(-400): 900, D(-2): 30},
    "shrine.json": {"name": "Anya", "objectives": {T: [{"id": "o1", "text": "Read", "done": False}]},
                    "books": [{"id": "b1", "title": "Campbell", "subj": "bio", "pages": 900, "read": 120}],
                    "notes": [], "subjects": [{"id": "phys", "name": "Physics", "goal": 2, "color": "#888888"}],
                    "sessions": [{"id": "w1", "kind": "study", "subj": "bio", "start": NOW * 1000 - 864e5, "mins": 20},
                                 {"id": "w2", "kind": "focus", "start": NOW * 1000, "mins": 25, "leaves": 1}],
                    "reflect": {"entries": {D(-1): {"wins": "IA intro", "challenges": ""}}, "habits": [{"id": "h1", "name": "Stretch", "days": {T: True}}]},
                    "gym": {"routines": [{"id": "r1", "name": "Push", "ex": ["Bench"]}],
                            "logs": [{"id": "l1", "date": D(-2), "routine": "r1", "sets": [{"ex": "Bench", "w": 60, "r": 8}]}],
                            "goal": {"weight": 70, "sessions": 3}},
                    "ward": {"leaves": [], "env": "moon", "mins": 25, "sessions": 2}, "badges": {"first": 1},
                    "_credited": {"w1": [D(-1), "bio", 1200]}},
}
LIFE = {"slog": {D(-1): {"bio": 4800, "chem": 50}, T: {"math": 1800}},
        "journal": [{"date": D(-1), "mood": "good", "note": "fine", "t": int(NOW) - 86400},
                    {"date": T, "mood": "rough", "note": "", "t": int(NOW)}],
        "goals": {"bio": 4, "chem": 3.5}, "subject_names": {"psych": "Psychology"},
        "ema": [{"id": "e1", "text": "Call mum", "at": NOW + 7200, "repeat": None, "done": False, "rang": False, "made": NOW - 50, "seed": 3},
                {"id": "e2", "text": "Return library book", "at": None, "repeat": None, "done": False, "rang": False, "made": NOW - 40, "seed": 4},
                {"id": "e3", "text": "Old one", "at": NOW - 86400 * 3, "repeat": "weekly", "done": True, "rang": True, "made": NOW - 900000, "seed": 5}],
        "gym": {"next": 1, "log": [{"date": D(-3), "day": 0}, {"date": D(-1), "day": 3}], "weights": [{"date": D(-6), "kg": 70.4}, {"date": D(-1), "kg": 70.1}],
                "food": {}, "checks": {}, "profile": {"age": 17}, "water": {}, "sleep": {}, "day_v2": 1, "food_v2": 1}}
for k, v in FILES.items():
    put(k, v)
put("zenko_life.json", LIFE)


class F(Z.ZenkoShrine):
    def __init__(s):
        s.tt = Z.load_tt()
        s.life = Z.load_life()
        s.cfg = {"user_name": "Anya Fox"}
        s.credited = []

    def subjects(s):
        return Z.subject_defs(s.life)

    def ema_list(s):
        return s.life.setdefault("ema", [])

    def ema_save(s):
        s.life_save()

    def gym(s):
        return s.life.setdefault("gym", {})

    def life_save(s):
        Z.save_life(s.life)

    def tt_changed(s):
        pass

    def hub_refresh_page(s, name):
        pass

    def credit_minutes(s, sid, mins):
        s.credited.append([sid, mins])


def files():
    L = Z.load_life()
    out = {k: json.load(open(os.path.join(Z.DATA_DIR, k), encoding="utf-8")) for k in ("timetable.json", "deadlines.json", "shrine.json")}
    out["life"] = {k: L.get(k) for k in ("slog", "journal", "goals", "subject_names", "ema")}
    out["life"]["weights"] = L.get("gym", {}).get("weights")
    return out


f = F()
g = {"today": T, "now": NOW, "files_in": FILES, "life_in": LIFE, "steps": []}
doc = f.shrine_doc()
g["doc0"] = copy.deepcopy(doc)
STEPS = [
    [{"p": ["blocks", "#t1", "title"], "o": "set", "v": "Bio past paper"},
     {"p": ["blocks", "#t1", "done", T], "o": "set", "v": True},
     {"p": ["blocks", "#t2"], "o": "del"},
     {"p": ["blocks", "#nb1"], "o": "set", "v": {"id": "nb1", "title": "Run", "cat": "training", "start": 390, "dur": 40, "repeat": "weekly", "date": D(2), "done": {}}},
     {"p": ["goals", "#d1", "done"], "o": "set", "v": True},
     {"p": ["goals", "#d1", "text"], "o": "set", "v": "Chem IA final"},
     {"p": ["goals", "#g2"], "o": "set", "v": {"id": "g2", "text": "Lit essay draft", "date": D(6), "done": False}},
     {"p": ["goals", "#ema-e1", "done"], "o": "set", "v": True},
     {"p": ["goals", "#ema-e2", "date"], "o": "set", "v": D(2)},
     {"p": ["goals", "#ema-e3"], "o": "del"},
     {"p": ["subjects", "#psych", "name"], "o": "set", "v": "Psychology SL"},
     {"p": ["subjects", "#chem", "goal"], "o": "set", "v": 5},
     {"p": ["subjects", "#hist"], "o": "set", "v": {"id": "hist", "name": "History", "goal": 1, "color": "#aa6633"}},
     {"p": ["sessions", "#s9"], "o": "set", "v": {"id": "s9", "kind": "study", "subj": "chem", "start": NOW * 1000, "mins": 35}},
     {"p": ["sessions", "#s10"], "o": "set", "v": {"id": "s10", "kind": "study", "subj": "hist", "start": NOW * 1000, "mins": 15}},
     {"p": ["reflect", "entries", T], "o": "set", "v": {"mood": 5, "text": "great day", "wins": "IA done", "challenges": "", "at": NOW * 1000}},
     {"p": ["reflect", "entries", D(-2)], "o": "set", "v": {"mood": 2, "text": "tired", "wins": "", "challenges": "sleep", "at": NOW * 1000 - 2 * 864e5}},
     {"p": ["objectives", D(1), "#o5"], "o": "set", "v": {"id": "o5", "text": "Plan week", "done": False}},
     {"p": ["gym", "weights"], "o": "set", "v": [{"date": D(-6), "kg": 70.4}, {"date": T, "kg": 69.85}]},
     {"p": ["gym", "logs", "#l2"], "o": "set", "v": {"id": "l2", "date": T, "routine": "r1", "sets": []}},
     {"p": ["name"], "o": "set", "v": "Anya"},
     {"p": ["ward", "sessions"], "o": "set", "v": 3}],
    [{"p": ["sessions", "#w1"], "o": "del"},
     {"p": ["sessions", "#s9", "mins"], "o": "set", "v": 50},
     {"p": ["subjects", "#psych", "name"], "o": "set", "v": "Psychology SL"},
     {"p": ["subjects", "#psych", "name"], "o": "set", "v": "Psychology SL"},
     {"p": ["reflect", "entries", D(-2)], "o": "del"},
     {"p": ["goals", "#g2"], "o": "del"},
     {"p": ["bad"], "o": "nope"}, {"p": [], "o": "set", "v": 1}],
]
for ops in STEPS:
    f.credited = []
    doc = f.shrine_doc()
    before = copy.deepcopy(doc)
    Z.shrine_apply(doc, copy.deepcopy(ops))
    applied = copy.deepcopy(doc)
    f.shrine_store(doc, before)
    f.tt = Z.load_tt()
    f.life = Z.load_life()
    g["steps"].append({"ops": ops, "applied": applied, "files": files(), "credited": f.credited, "doc": f.shrine_doc()})

# pure helpers
A = [{"a": {"x": [{"id": "1", "v": 1}]}}, [
    {"p": ["a", "x", "#1", "v"], "o": "set", "v": 2}, {"p": ["a", "x", "#2"], "o": "set", "v": {"id": "2"}},
    {"p": ["a", "y", "#9", "k"], "o": "set", "v": 1}, {"p": ["b", "c", "d"], "o": "set", "v": [1]},
    {"p": ["a", "x", "#1"], "o": "del"}, {"p": ["a", "zz"], "o": "del"}, {"p": ["b", "c", "d", "e"], "o": "set", "v": 1}]]
g["apply"] = [A[0], A[1], Z.shrine_apply(copy.deepcopy(A[0]), A[1])]
items = FILES["timetable.json"]
g["repeats"] = [[d, [i["zid"] for i in items if Z.tt_repeats_on(i, today + datetime.timedelta(days=d))]] for d in range(-9, 15)]
tt = Z.load_tt()
g["tt_today"] = [[(today + datetime.timedelta(days=d)).isoformat(), [i["zid"] for i in Z.tt_today(tt, today + datetime.timedelta(days=d))]] for d in range(-9, 15)]
g["url_page"] = [[u, Z.url_page(u)] for u in ["zenko://open/library", "zenko://open/path?x=1", "zenko://open", "zenko:", "zenko://ward",
                                             "zenko:///Pond/", "zenko://open/archive#t", "zenko://nope", "bad"]]
g["blocks"] = [[it, Z.shrine_tt_block(dict(it, zid=it.get("zid", "z")))] for it in tt] + \
              [[b, Z.shrine_block_tt(b, {"plan": "keep", "skip": ["x"]})] for b in [
                  {"id": "q", "title": "", "start": 2000, "dur": 1000, "repeat": "daily", "date": T, "done": {T: True, D(1): False}},
                  {"id": "r", "title": "x" * 200, "start": -5, "dur": 1, "repeat": "weekdays", "done": {}},
                  {"id": "s", "title": "y", "start": "abc", "dur": 30, "repeat": "none", "date": D(3)}]]
for b in g["blocks"][-3:]:
    b[1].pop("date", None) if b[0].get("date") is None else None
with open(os.path.join(HERE, "..", "golden", "shrine.json"), "w", encoding="utf-8") as fo:
    json.dump(g, fo, ensure_ascii=False, indent=0)
data = {"GYM_DAYS": [{"name": d["name"], "ex": [e[0] for e in d.get("ex", [])]} for d in Z.GYM_DAYS],
        "SUBJECT_COLS": {d[0]: d[3] for d in Z.SUBJECT_DEFS}, "SHRINE_MOODS": Z.SHRINE_MOODS,
        "URL_PAGES": Z.URL_PAGES, "SHRINE_HOME": Z.SHRINE_HOME, "SHRINE_PORTS": list(Z.SHRINE_PORTS)}
with open(os.path.join(HERE, "..", "crates", "zenko-desktop", "data", "shrine.json"), "w", encoding="utf-8") as fo:
    json.dump(data, fo, ensure_ascii=False, indent=1)
print("ok", len(g["steps"]), [len(s["doc"]["blocks"]) for s in g["steps"]])
