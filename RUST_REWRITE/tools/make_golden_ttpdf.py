"""golden/ttpdf.json: make_timetable_pdf bytes (base64) for two timetables. Run with python3.12 from a scratch folder."""
import sys, os, json, tempfile, base64
sys.dont_write_bytecode = True
os.environ["APPDATA"] = tempfile.mkdtemp()
sys.path.insert(0, "/home/user/repo")
import zenko as Z
out = []
cases = [("Timetable - Thursday 11 December 2025", [("08:00", "Biology: cell respiration revision (long title here!)", 45, True),
                                                  ("09:00", "Café (French) – vocab", 30, False), ("10:30", "Maths \\ (AA) 日本", 60.0, False)]),
         ("Timetable - Monday 01 January 2026", [("%02d:00" % i, "Task %d" % i, 20 + i, i % 2 == 0) for i in range(13)])]
for title, rows in cases:
    p = os.path.join(tempfile.mkdtemp(), "t.pdf")
    Z.make_timetable_pdf(p, title, rows)
    out.append({"title": title, "rows": [list(r) for r in rows], "pdf": base64.b64encode(open(p, "rb").read()).decode()})
json.dump(out, open("/home/user/repo/RUST_REWRITE/golden/ttpdf.json", "w"), ensure_ascii=False)
print("ok")
