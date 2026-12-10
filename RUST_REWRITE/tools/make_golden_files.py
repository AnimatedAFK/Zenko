"""golden/files.json: zenko.py's file reading for deadlines (extract_deadlines, read_any_file for text / csv / html /
rtf / ics / docx / pptx / xlsx, _ics_items, llm_deadlines' parsing) on sample files written here.
Run: cd /tmp/claude-0/x && xvfb-run -a python3 RUST_REWRITE/tools/make_golden_files.py"""
import sys
sys.dont_write_bytecode = True
import base64, datetime, json, os, tempfile, zipfile
os.environ["APPDATA"] = tempfile.mkdtemp()
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, ROOT)
import zenko as Z  # noqa: E402

TODAY = datetime.date(2025, 12, 11)
TEXTS = [
    "Biology exam: 12 Dec 9am\nChem test due 2025-12-20 14:30\nIrrelevant line\nEnglish essay | 3/1\n\nSubmit report by Friday 9th January 2026",
    "Exam timetable\n  Paper 1\t15/12/2025 09:00\nMaths\n12.1.26\nthe 3.5 grade boundary\nPsych IA draft - due tomorrow\nFrench oral next friday at 10:15am",
    "Dec 24 party\nDecember 24th, 2025 party\nproject on 31-12\n2/30/2026 bad\n13/05 swap\nx 2025-13-40\nab 1/2",
    "Week 3 –– quiz on March 3rd\nTOK essay;  due: 2026-03-14 –\nmeeting 5pm 1 Feb",
]
g = {"today": TODAY.isoformat(), "extract": [], "files": [], "ics": [], "llm": []}
for t in TEXTS:
    for df in (True, False):
        g["extract"].append([t, df, Z.extract_deadlines(t, df, TODAY)])
d = tempfile.mkdtemp()


def put(name, data):
    p = os.path.join(d, name)
    with open(p, "wb") as f:
        f.write(data if isinstance(data, bytes) else data.encode("utf-8"))
    return p


def zipf(name, parts):
    p = os.path.join(d, name)
    with zipfile.ZipFile(p, "w") as z:
        for k, v in parts.items():
            z.writestr(k, v)
    return p


files = [
    put("a.txt", TEXTS[0]), put("b.md", "# Plan\n- Bio exam 2025-12-18"), put("c.csv", "Subject,Date,Time\nBio,18/12/2025,09:00\nChem,19/12/2025,"),
    put("d.tsv", "x\t2026-01-05\ty"), put("e.html", "<p>Exam <b>Dec 15</b></p><br/>Essay due 2026-01-09<li>x</li>"),
    put("f.rtf", r"{\rtf1\ansi Bio exam \b 12 Dec\b0\par Chem 2025-12-19\par}"),
    put("g.ics", "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20251215\r\nSUMMARY:Bio exam\\, paper 1\r\nEND:VEVENT\r\n"
                 "BEGIN:VEVENT\r\nSUMMARY;LANGUAGE=en:Chem quiz with a long folded\r\n  title\r\nDTSTART:20251216T093000Z\r\nEND:VEVENT\r\n"
                 "BEGIN:VEVENT\r\nSUMMARY:no date\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"),
    zipf("h.docx", {"word/document.xml": '<w:document><w:body><w:p><w:r><w:t>Bio exam</w:t></w:r><w:r><w:tab/><w:t>12 Dec &amp; 9am</w:t></w:r></w:p>'
                                         '<w:tbl><w:tr><w:tc><w:p><w:t>Chem</w:t></w:p></w:tc><w:tc><w:p><w:t>2025-12-19</w:t></w:p></w:tc></w:tr></w:tbl></w:body></w:document>',
                    "word/header1.xml": "<w:hdr><w:p><w:t>Term 2 schedule</w:t></w:p></w:hdr>", "word/styles.xml": "<x>ignore 2025-01-01</x>"}),
    zipf("i.pptx", {"ppt/slides/slide10.xml": "<p:sld><a:p><a:t>Slide ten 2026-02-02</a:t></a:p></p:sld>",
                    "ppt/slides/slide2.xml": "<p:sld><a:p><a:t>Quiz</a:t></a:p><a:p><a:t>Jan 20</a:t></a:p></p:sld>"}),
    zipf("j.xlsx", {"xl/sharedStrings.xml": '<sst><si><t>Bio exam</t></si><si><r><t>Chem</t></r><r><t xml:space="preserve"> test</t></r></si><si><t>a &lt; b</t></si></sst>',
                    "xl/worksheets/sheet1.xml": '<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" s="3"><v>46005</v></c></row>'
                                                '<row r="2"><c t="s"><v>1</v></c><c t="inlineStr"><is><t>2025-12-22</t></is></c><c><v>12.5</v></c></row>'
                                                '<row r="3"><c t="s"><v>9</v></c><c t="s"><v>2</v></c></row><row r="4"></row></sheetData></worksheet>',
                    "xl/worksheets/sheet2.xml": '<worksheet><sheetData><row><c><v>46010</v></c><c s="1"><v>46010</v></c></row></sheetData></worksheet>'}),
    put("k.xyz", "nope"),
]
for p in files:
    try:
        r = ["ok", list(Z.read_any_file(p, ""))]
    except Exception as e:
        r = ["err", str(e)]
    g["files"].append([os.path.basename(p), base64.b64encode(open(p, "rb").read()).decode(), r])
LLM = ['{"items": [{"title": "Bio exam", "date": "2025-12-18", "time": "09:00", "kind": "Exam"}, {"title": " x ", "date": "2025-12-19T10:00", "time": "9am"},'
       ' {"title": "", "date": "2025-12-20"}, {"title": "bad", "date": "soon"}, "str", {"title": "Long kind here", "date": "2026-01-02", "kind": "AssignmentDeadlineX"}]}',
       "no json", '{"items": null}']
for raw in LLM:
    d0 = Z.parse_brain(raw)
    out = []
    for it in d0.get("items") or []:
        if not isinstance(it, dict):
            continue
        try:
            dt = datetime.date.fromisoformat(str(it.get("date", ""))[:10])
        except ValueError:
            continue
        title = str(it.get("title") or "").strip()[:90]
        if title:
            tm = str(it.get("time") or "")
            out.append({"title": title, "date": dt.isoformat(), "time": tm if Z.re.match(r"^\d\d:\d\d$", tm) else "",
                        "kind": str(it.get("kind") or Z.guess_kind(title))[:14]})
    g["llm"].append([raw, out])
g["prompt"] = Z.DEADLINE_PROMPT % TODAY.isoformat()
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "golden", "files.json"), "w", encoding="utf-8") as f:
    json.dump(g, f, ensure_ascii=False, indent=0)
for n, _, r in g["files"]:
    print(n, repr(r)[:160])
