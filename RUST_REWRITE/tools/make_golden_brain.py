"""golden/brain.json: zenko.py's web lookups and smart brains (stage 5b) against a stub internet.

A local HTTP server plays every website (FOX_WEB_BASE), Ollama (OLLAMA) and the online brains (zenko.py's _NET opener is
pointed at it). Part "pure": web_route / wants_lookup / clean_query / json_latex_fix / parse_brain / pick_model / ...
Part "calls": research, weather, time, news, wiki, convert, define, wiki_long, flashcards, online_chat, online_test.
Part "chat": a Zenko23 app answers a scripted conversation with the real ask_llm / start_web / run_action flow (worker
threads run at once, so random is drawn in a fixed order). Every request is recorded with its answer, so the Rust test
can serve the same answers and check it asks the same things.
Run: xvfb-run -a /usr/bin/python3.12 tools/make_golden_brain.py"""
import sys
sys.dont_write_bytecode = True
import json, os, tempfile, types, random, threading, urllib.parse, urllib.request
os.environ["TZ"] = "UTC"
for k in list(os.environ):
    if k.lower().endswith("_proxy"):
        del os.environ[k]
import time  # noqa: E402
time.tzset()
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler  # noqa: E402

LOG, LOCK = [], threading.Lock()
PAGES = {
    "volcano1": "<html><head><title>How volcanoes work</title></head><body><nav>Home | About | Contact us today for more</nav>"
                "<p>A volcano is an opening in the Earth's crust where molten rock, gases and ash escape from below the surface. "
                "Magma rises because it is less dense than the solid rock around it, collecting in a magma chamber.</p>"
                "<p>When the pressure from gases dissolved in the magma becomes too great, an eruption happens and lava "
                "flows out over the land. Explosive eruptions throw ash high into the atmosphere for many kilometres.</p>"
                "<script>var x = '<p>not text</p>';</script><footer>Copyright 2025 all rights reserved by the site</footer>"
                "<div>Most volcanoes form at the boundaries of tectonic plates, where plates pull apart or one plate sinks "
                "beneath another in a subduction zone, melting rock in the mantle.</div></body></html>",
    "volcano2": "<html><title>Volcano facts &amp; types</title><body><article><h2>Types</h2><p>Shield volcanoes such as "
                "Mauna Loa have gentle slopes built by runny basaltic lava flowing a long way before it cools.</p>"
                "<p>Stratovolcanoes like Mount Fuji are steep and made of layers of ash and lava from many eruptions "
                "over thousands of years, and they can be very dangerous.</p><p>Accept all cookies to keep reading this page "
                "about volcanoes and other natural hazards around the world today.</p></article></body></html>",
}


def page(name, base):
    return PAGES[name].replace("BASE", base)


BRAIN = {   # what the stub brain answers to each typed line (JSON actions)
    "can you start a session for chemistry 30 min please": {"action": "start_session", "args": {"task": "chemistry", "minutes": 30}, "reply": ""},
    "i feel kinda meh about school": {"action": "chat", "args": {}, "reply": "Aww~ that's okay! Small steps today, ne~?"},
    "who won the big quiz in 2031": {"action": "chat", "args": {}, "reply": "I'm not sure, I can't browse the web."},
    "put a block in for piano at 5pm for 40 min tomorrow": {"action": "add_item", "args": {"task": "piano", "time": "17:00", "minutes": 40, "tomorrow": True}, "reply": ""},
    "bio exam is on 2025-12-20": {"action": "add_deadline", "args": {"title": "Bio exam", "date": "2025-12-20", "time": ""}, "reply": "Noted!"},
    "nudge me about the oven later tonight at 9pm": {"action": "add_reminder", "args": {"text": "check the oven", "when": "at 9pm"}, "reply": ""},
    "play something chill": {"action": "music", "args": {"do": "play", "query": "lofi"}, "reply": ""},
    "how much is 50 euros in yen these days": {"action": "convert", "args": {"amount": 50, "from": "EUR", "to": "JPY"}, "reply": "Checking!"},
    "any headlines about space": {"action": "news", "args": {"topic": "space"}, "reply": ""},
    "give me a short break please friend": {"action": "break", "args": {"minutes": 7}, "reply": ""},
    "how long have i got left on this": {"action": "time_left", "args": {}, "reply": ""},
    "do something weird for me": {"action": "dance", "args": {}, "reply": ""},
    "explain $\\frac{a}{b}$ please": None,      # raw text with a LaTeX backslash
}
RAW = {"explain $\\frac{a}{b}$ please": '{"action": "chat", "args": {}, "reply": "It is \\frac{a}{b}, a over b~"}'}


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        self.go("GET")

    def do_POST(self):
        self.go("POST")

    def go(self, method):
        n = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(n).decode("utf-8", "replace") if n else ""
        st, ct, out = route(method, self.path, body, "http://%s" % self.headers.get("Host"))
        data = out.encode("utf-8") if isinstance(out, str) else out
        with LOCK:
            LOG.append([method, self.path, body, st, ct, data.decode("utf-8", "replace")])
        self.send_response(st)
        if ct:
            self.send_header("Content-Type", ct)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def jsn(v):
    return 200, "application/json", json.dumps(v)


def route(method, path, body, base):
    u = urllib.parse.urlparse(path)
    qs = urllib.parse.parse_qs(u.query)
    p = u.path
    q1 = lambda k: (qs.get(k) or [""])[0]
    if p == "/ddg_html":
        q = urllib.parse.parse_qs(body).get("q", [""])[0]
        if "volcano" in q:
            res = ('<div class="result results_links"><a class="result__a" href="//duckduckgo.com/l/?uddg=%s&amp;rut=x">How <b>volcanoes</b> work</a>'
                   '<a class="result__snippet" href="x">Volcanoes are openings in the crust where <b>magma</b> escapes, and they form at plate boundaries.</a></div>'
                   '<div class="result result--ad"><a class="result__a" href="http://ads.example/">Buy lava lamps</a></div>'
                   '<div class="result"><a href="%s" class="result__a">Volcano facts</a><td class="result__snippet">Shield and strato volcanoes differ in shape, lava and danger to people.</td></div>'
                   '<div class="result"><a class="result__a" href="https://www.youtube.com/watch?v=1">Volcano video</a></div>') % (
                urllib.parse.quote(base + "/page/volcano1", safe=""), base.replace("127.0.0.1", "localhost") + "/page/volcano2")
            return 200, "text/html; charset=utf-8", "<html><body>" + res + "</body></html>"
        if "zzzz" in q:
            return 200, "text/html", "<html><body>no results</body></html>"
        return 200, "text/html", "<html><body></body></html>"
    if p == "/bing":
        q = q1("q")
        if "black holes" in q:
            return 200, "text/html", ('<ol><li class="b_algo"><h2><a href="https://en.wikipedia.org/wiki/Black_hole" h="x">Black hole - '
                                      'Wikipedia</a></h2><p>A black hole is a region of spacetime where gravity is so strong that nothing can escape.</p></li></ol>')
        return 200, "text/html", "<html></html>"
    if p == "/ddg_api":
        q = q1("q")
        if q == "define blorpt" or "zzzz" in q:
            return jsn({"Heading": "", "AbstractText": ""})
        if "volcano" in q:
            return jsn({"Heading": "Volcano", "AbstractText": "A volcano is a rupture in the crust of a planetary-mass object.", "AbstractURL": "https://en.wikipedia.org/wiki/Volcano"})
        return jsn({"Heading": "", "Answer": ""})
    if p == "/wiki_api":
        if q1("list") == "search":
            s = q1("srsearch")
            if "zzzz" in s or "blorpt" in s:
                return jsn({"query": {"search": []}})
            title = {"black holes": "Black hole", "photosynthesis": "Photosynthesis", "Paris": "Paris"}.get(s, s.title())
            return jsn({"query": {"search": [{"title": title, "snippet": "<span>%s</span> is a thing people study a lot in school" % title}]}})
        if q1("prop") == "extracts":
            t = q1("titles")
            return jsn({"query": {"pages": {"1": {"title": t, "extract":
                "Photosynthesis is the process by which green plants use sunlight to make glucose from carbon dioxide and water. "
                "It takes place in the Chloroplasts of plant cells, which contain the green pigment Chlorophyll. "
                "The process releases oxygen as a by-product, and about 70 percent of the oxygen in the air comes from it. "
                "Jan Ingenhousz discovered in 1779 that light is needed for plants to make oxygen in this way. "
                "The light-dependent reactions happen in the thylakoid membranes and make ATP and NADPH for the cycle. "
                "The Calvin cycle then fixes carbon dioxide into sugars in the stroma, using the energy from those molecules."}}}})
    if p.startswith("/wiki_sum/"):
        t = urllib.parse.unquote(p[len("/wiki_sum/"):])
        if t == "Mercury":
            return jsn({"type": "disambiguation", "title": "Mercury", "extract": "Mercury may refer to"})
        return jsn({"type": "standard", "title": t.replace("_", " "), "extract": "%s is a well known topic. It has a long history! "
                    "People have written about it for centuries. More facts follow here." % t.replace("_", " "),
                    "content_urls": {"desktop": {"page": "https://en.wikipedia.org/wiki/" + t}}})
    if p == "/geo":
        n = q1("name")
        if n == "Atlantis":
            return jsn({"results": []})
        return jsn({"results": [{"name": n, "country": "France", "country_code": "FR", "admin1": "Ile-de-France", "latitude": 48.85341,
                                 "longitude": 2.3488}, {"name": n, "country": "United States", "country_code": "US", "admin1": "Texas",
                                 "latitude": 33.66, "longitude": -95.55}]})
    if p == "/forecast":
        if q1("current") == "temperature_2m":
            return jsn({"timezone": "Europe/Paris", "current": {"time": "2025-12-11T09:05", "temperature_2m": 4.5}})
        unit = "°F" if q1("temperature_unit") == "fahrenheit" else "°C"
        return jsn({"current_units": {"temperature_2m": unit}, "current": {"time": "2025-12-11T09:00", "temperature_2m": 4.5,
                    "apparent_temperature": 2.5, "relative_humidity_2m": 81, "weather_code": 61, "wind_speed_10m": 13.5},
                    "daily": {"time": ["2025-12-11", "2025-12-12"], "weather_code": [61, 3], "temperature_2m_max": [6.5, 8.49],
                              "temperature_2m_min": [1.5, -0.5], "precipitation_probability_max": [80, None]}})
    if p.startswith("/rates/"):
        c = p[len("/rates/"):]
        if c == "XXX":
            return jsn({"result": "error"})
        return jsn({"result": "success", "time_last_update_utc": "Thu, 11 Dec 2025 00:02:31 +0000",
                    "rates": {"USD": 1.0, "EUR": 0.85912, "JPY": 155.123456, "GBP": 0.7501, "INR": 89.5}})
    if p.startswith("/news"):
        tq = urllib.parse.unquote_plus(p[len("/news_q"):]) if p.startswith("/news_q") else ""
        if tq == "nothing":
            return 200, "application/rss+xml", "<rss><channel></channel></rss>"
        if tq == "broken":
            return 200, "text/plain", "this is not xml"
        return 200, "application/rss+xml", ("<?xml version='1.0'?><rss><channel><title>Feed</title><item><title>Big &amp; small news</title></item>"
                                             "<item><title><![CDATA[Space probe <b>lands</b>]]></title></item><item><title></title></item>"
                                             "<item><title>Third story</title></item></channel></rss>")
    if p.startswith("/dict/"):
        w = urllib.parse.unquote(p[len("/dict/"):])
        if w == "serendipity":
            return jsn([{"word": "serendipity", "phonetics": [{"audio": "x"}, {"text": "/ˌsɛr.ənˈdɪp.ɪ.ti/"}], "meanings": [
                {"partOfSpeech": "noun", "definitions": [{"definition": "Finding good things by chance.", "example": "It was pure serendipity."},
                                                         {"definition": "A lucky find."}, {"definition": "third, not shown"}],
                 "synonyms": ["chance", "luck", "fluke"]},
                {"partOfSpeech": "adjective", "definitions": [{"definition": "made-up sense"}], "synonyms": ["fortunate"]}]}])
        return 404, "application/json", json.dumps({"title": "No Definitions Found"})
    if p.startswith("/page/"):
        n = p[len("/page/"):]
        return 200, "text/html; charset=utf-8", page(n, base)
    if p == "/ollama/api/tags":
        if STATE.get("novision"):
            return jsn({"models": [{"name": "llama3.2:3b"}]})
        return jsn({"models": [{"name": "llama3.2:3b"}, {"name": "qwen2.5vl:3b"}, {"name": "nomic-embed-text:latest"}]})
    if p == "/ollama/api/chat":
        d = json.loads(body)
        msgs = d.get("messages") or []
        sysm = msgs[0]["content"] if msgs and msgs[0]["role"] == "system" else ""
        user = msgs[-1]["content"] if msgs else ""
        if sysm.startswith("You are Zenko, a friendly fox assistant. Answer"):
            return jsn({"message": {"role": "assistant", "content": "<think>hmm</think>Volcanoes erupt when magma pressure builds up~ kon!"}})
        if "flashcards about" in user:
            return jsn({"message": {"role": "assistant", "content": json.dumps({"cards": [{"q": "Where does it happen?", "a": "Chloroplasts"},
                        {"q": "What gas is made?", "a": "Oxygen"}, {"q": "Pigment?", "a": "Chlorophyll"}, {"q": "", "a": "x"}]})}})
        if user in RAW:
            return jsn({"message": {"role": "assistant", "content": RAW[user]}})
        if user in BRAIN:
            return jsn({"message": {"role": "assistant", "content": json.dumps(BRAIN[user])}})
        return jsn({"message": {"role": "assistant", "content": json.dumps({"action": "chat", "args": {}, "reply": "Kon kon~ (%s)" % user[:30]})}})
    if p.startswith("/gemini/"):
        d = json.loads(body)
        if "gemini-2.5-flash" in p and STATE.get("gem404"):
            return 404, "application/json", json.dumps({"error": {"message": "model not found"}})
        last = d["contents"][-1]["parts"][0]["text"]
        if STATE.get("gem429"):
            return 429, "application/json", json.dumps({"error": {"message": "quota"}})
        if last == "Reply with just: kon kon":
            return jsn({"candidates": [{"content": {"parts": [{"text": "thinking...", "thought": True}, {"text": "kon kon"}]}}]})
        txt = json.dumps(BRAIN.get(last) or {"action": "chat", "args": {}, "reply": "Online kon~ (%s)" % last[:30]})
        return jsn({"candidates": [{"content": {"parts": [{"text": txt}]}, "groundingMetadata": {"groundingChunks": [{"web": {"uri": "https://a.example", "title": "A"}}]}}]})
    if p.startswith("/openai/"):
        if STATE.get("groq401"):
            return 401, "application/json", json.dumps({"error": {"message": "Invalid API Key"}})
        return jsn({"choices": [{"message": {"content": "kon kon from %s" % p.split("/")[-1]}}]})
    return 404, "text/plain", "not found"


STATE = {}
srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
PORT = srv.server_address[1]
BASE = "http://127.0.0.1:%d" % PORT
threading.Thread(target=srv.serve_forever, daemon=True).start()
os.environ["FOX_WEB_BASE"] = BASE
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ["APPDATA"] = tempfile.mkdtemp()
sys.path.insert(0, ROOT)
import zenko as Z  # noqa: E402
import datetime as _dt  # noqa: E402

NOW = [1765443600.0]     # 2025-12-11 09:00 UTC


class FDT(_dt.datetime):
    @classmethod
    def now(cls, tz=None):
        return cls.utcfromtimestamp(NOW[0]) if tz is None else _dt.datetime.fromtimestamp(NOW[0], tz)


class FD(_dt.date):
    @classmethod
    def today(cls):
        return _dt.datetime.utcfromtimestamp(NOW[0]).date()


fake = types.ModuleType("datetime")
fake.__dict__.update(_dt.__dict__)
fake.datetime, fake.date = FDT, FD
Z.datetime = fake
Z.ui_sound = lambda *a, **k: None
Z.beep = lambda *a, **k: None
_sleep = time.sleep
time.time = lambda: NOW[0]


class Net:
    """zenko.py's _NET (the online brain's opener), pointed at the stub"""
    def open(self, req, timeout=None):
        u = req.full_url
        u = u.replace("https://generativelanguage.googleapis.com", BASE + "/gemini")
        for prov, (url, _a, _b) in Z.OPENAI_LIKE.items():
            u = u.replace(url, BASE + "/openai/" + prov)
        req.full_url = u
        return urllib.request.urlopen(req, timeout=timeout)


Z._NET = Net()
OLLAMA_ON, OLLAMA_OFF = BASE + "/ollama", "http://127.0.0.1:1"


class SyncThread:
    def __init__(self, target=None, args=(), kwargs=None, daemon=None, **k):
        self.t, self.a, self.k = target, args, kwargs or {}

    def start(self):
        self.t(*self.a, **self.k)


def take_log():
    with LOCK:
        out = list(LOG)
        del LOG[:]
    return out


def ex(fn, *a, **k):
    try:
        return ["ok", fn(*a, **k)]
    except Exception as e:
        return ["err", str(e)]


g = {"base": BASE, "pure": {}, "calls": [], "chat": []}
P = g["pure"]
ROUTE = ["weather in Paris", "weather", "what's the weather like in London today", "time in Tokyo", "what time is it in new york?",
         "look up black holes", "Look Up the Moon", "convert 100 usd to eur", "100 dollars to rupees", "5 apples to oranges",
         "convert 3,000.5 gbp in yen", "news", "news about space", "headlines", "search for volcano eruptions", "google cats",
         "wikipedia paris", "show me the forecast for berlin tomorrow", "hello there", "how are you", "temperature in Rome now",
         "can you check the news", "wthr paris", "serach volcanoes"]
P["web_route"] = [[t, Z.web_route(t)] for t in ROUTE]
WL = ["what is photosynthesis", "photosynthesis in green plants", "i am tired", "lol", "tell me about mars", "how to bake bread",
      "the capital of peru", "my homework is due", "ok cool", "x", "a b", "capital city of france please", "who's the best",
      "really boring stuff today", "😀 happy day here", "is it raining?", "explain quantum tunnelling to me", "thx for that one", "the french revolution causes"]
P["wants_lookup"] = [[t, Z.wants_lookup(t)] for t in WL]
CQ = ["hey can you search up how do volcanoes work?", "Zenko, please look up black holes!", "tell me about Mars",
      "could you google best pizza", "define serendipity", "...?", "  what is the capital of Peru?  ", "hi hey yo explain to me gravity"]
P["clean_query"] = [[t, Z.clean_query(t), Z.wiki_topic(t), Z.looks_like_question(t)] for t in CQ]
P["cur_code"] = [[t, Z._cur_code(t)] for t in ["usd", "Dollars", "ec dollars", "abc", "a b c", "rupee.", "", "euro coins", "zzzz"]]
LX = ['{"reply": "\\frac{1}{2} and \\times and \\n newline \\theta"}', '{"a": "\\\\ ok \\u00e9 \\" \\/ \\\'"}',
      '{"t": "\\text{x} \\tan \\to \\t tab \\b \\bf"}', 'trailing \\', "none here", '{"x": "\\rho \\right \\r"}']
P["latex_fix"] = [[t, Z.json_latex_fix(t)] for t in LX]
PB = ['{"action": "chat", "reply": "hi"}', 'Sure! {"action": "weather", "args": {"city": "Paris"}} ok', "just text", "", "[1, 2]",
      '{"reply": "\\frac{a}{b}"}', '{"a": 1} {"b": 2}', "  {bad json}  "]
P["parse_brain"] = [[t, Z.parse_brain(t)] for t in PB]
NAMES = [[], ["llama3.2:3b"], ["qwen2.5vl:3b", "llama3.1:8b"], ["gpt-oss:20b-cloud", "mistral:7b"], ["llava:7b", "nomic-embed-text"],
         ["gemma3:1b", "gemma3:4b"], ["minicpm-v:8b"]]
P["pick"] = [[n, w, Z.pick_model(n, w), Z.pick_vision(n, w)] for n in NAMES for w in ["", "llama3.2:3b", "llama3.1", "qwen2.5vl:7b"]]
P["ib_msgs"] = [Z.ib_msgs([{"role": "system", "content": "S"}, {"role": "user", "content": "u"}]),
                Z.ib_msgs([{"role": "user", "content": "u"}]), Z.ib_msgs([{"role": "system", "content": "Terminology rule: x"}])]
P["strip_think"] = [[t, Z._strip_think(t)] for t in ["<think>a</think> b ", "x</think>y", "plain", "<think>\nmulti\n</think>\n\nans"]]
P["trim"] = [[t, Z._trim_sentences(t, 2, 60)] for t in ["One. Two three. Four five six. Seven.", "No stop here at all " * 6, "A. b. C! D? 9 e."]]
P["text_grab"] = []
for n in PAGES:
    gr = Z._TextGrab()
    gr.feed(page(n, BASE))
    gr.close()
    P["text_grab"].append([page(n, BASE), gr.title, gr.out])

Z.OLLAMA = OLLAMA_OFF
C = g["calls"]


def call(name, fn, *a, **k):
    take_log()
    r = ex(fn, *a, **k)
    C.append({"name": name, "args": list(a), "out": r, "log": take_log()})


call("research", lambda: list(Z.research("how do volcanoes work")))
call("research_model", lambda: (setattr(Z, "OLLAMA", OLLAMA_ON), list(Z.research("volcano eruptions", "why do volcanoes erupt?", "llama3.2:3b", Z.FOX_VOICE)))[1])
Z.OLLAMA = OLLAMA_OFF
call("research_none", lambda: list(Z.research("zzzz qqqq")))
call("research_text", Z.research_text, "Ans.", [("A very long title that goes on and on and on for more than sixty chars", "http://x"), ("B", "http://y")])
call("weather", Z.weather_text, "Paris")
call("weather_us", Z.weather_text, "Paris, US", "F")
call("weather_none", Z.weather_text, "Atlantis")
call("time", Z.time_text, "Paris, fr")
call("wiki", Z.wiki_text, "Paris")
call("wiki_disamb", Z.wiki_text, "Mercury")
call("news", Z.news_text, "")
call("news_q", Z.news_text, "space")
call("news_empty", Z.news_text, "nothing")
call("news_broken", Z.news_text, "broken")
call("convert", Z.convert_text, 100.0, "usd", "eur")
call("convert_big", Z.convert_text, 1234567.5, "usd", "yen")
call("convert_bad", Z.convert_text, 5.0, "apples", "eur")
call("convert_err", Z.convert_text, 5.0, "xxx", "eur")
call("define", Z.define_word, "Serendipity")
call("define_none", Z.define_word, "blorpt")
call("define_ddg", Z.define_word, "volcano")
call("wiki_long", lambda: list(Z.wiki_long("photosynthesis")))
call("flashcards", lambda: Z.make_flashcards("photosynthesis", Z.wiki_long("photosynthesis")[1]))
call("page_text", lambda: list(Z.page_text(BASE + "/page/volcano1")))
call("page_skip", lambda: list(Z.page_text("https://www.youtube.com/watch?v=1")))
call("search", lambda: [Z.search_results("black holes")[1], Z.search_results("black holes")[0]])
call("ddg_instant", Z.ddg_instant, "volcano")
call("wiki_extract", Z.wiki_extract, "black holes")
Z.OLLAMA = OLLAMA_ON
call("ollama_models", Z.ollama_models)
call("brain_names", Z.brain_names)
call("summarise_llm", Z.summarise_llm, "q?", [{"title": "T", "text": "x" * 2000, "url": ""}, {"title": "U", "text": "y" * 4000, "url": ""},
                                              {"title": "V", "text": "", "url": ""}, {"title": "W", "text": "z" * 900, "url": ""}], "llama3.2:3b", "S")
cfg = {"online_on": True, "online_provider": "gemini", "online_keys": {"gemini": " k1 ", "groq": "k2"}, "online_model": ""}
Z.online_set(cfg)
call("online_ready", Z.online_ready)
call("online_chat", lambda: list(Z.online_chat([{"role": "system", "content": "S1"}, {"role": "system", "content": "S2"},
                                                {"role": "user", "content": "hi"}, {"role": "user", "content": "again", "images": ["/9j/abc"]},
                                                {"role": "assistant", "content": ""}], json_mode=True, max_tokens=300)))
call("online_test", Z.online_test)
call("online_name", Z.online_name)
STATE["gem404"] = True
Z.ONLINE["gem_model"] = None
call("online_404", lambda: list(Z.online_chat([{"role": "user", "content": "x"}], search=True)))
call("online_name2", Z.online_name)
STATE.clear()
STATE["gem429"] = True
call("online_429", Z.online_test)
call("online_ready_cool", Z.online_ready)
STATE.clear()
Z.ONLINE["cool"] = 0
Z.online_set(dict(cfg, online_provider="groq"))
call("groq", lambda: list(Z.online_chat([{"role": "user", "content": "hi", "images": ["iVBOR"]}], json_mode=True)))
call("groq_name", Z.online_name)
STATE["groq401"] = True
call("groq_test", Z.online_test)
STATE.clear()
Z.online_set(dict(cfg, online_provider="nope", online_model=" m "))
call("bad_provider_name", Z.online_name)
Z.online_set({})
call("ollama_json_online_off", Z._ollama_json, "/api/chat", {"model": "llama3.2:3b", "online": True, "messages": [{"role": "user", "content": "plain"}]}, 30)

# ---- the chat ------------------------------------------------------------------------------------------------------
Z.threading = types.SimpleNamespace(**{k: getattr(threading, k) for k in dir(threading) if not k.startswith('__')})
Z.threading.Thread = SyncThread
_ema_tick = Z.Zenko.ema_tick
Z.Zenko.ema_tick = lambda self: None
app = Z.Zenko23()
app.cfg["ema_plan"] = False
app.root.update()
caught = []
app.chat_line = lambda who, text: (caught.append(["line", who, text]), app.chat_log.append((who, text)))
app.say = lambda *a, **k: None
app.speak = lambda *a, **k: None
CONVO = [  # (Ollama on?, online on?, line)
    (False, False, "weather in Paris"), (False, False, "weather"), (False, False, "home city Paris"), (False, False, "weather"),
    (False, False, "time in Tokyo"), (False, False, "convert 100 usd to eur"), (False, False, "news about space"),
    (False, False, "look up volcano eruptions"), (False, False, "look up volcano eruptions"),
    (False, False, "what makes volcanoes erupt so violently"), (False, False, "what makes volcanoes erupt so violently"),
    (False, False, "blah blah blah"), (False, False, "define serendipity"), (False, False, "define blorpt"),
    (False, False, "quiz me on photosynthesis"), (False, False, "stop quiz"),
    (True, False, "can you start a session for chemistry 30 min please"), (True, False, "how long have i got left on this"),
    (True, False, "stop"), (True, False, "i feel kinda meh about school"), (True, False, "who won the big quiz in 2031"),
    (True, False, "put a block in for piano at 5pm for 40 min tomorrow"), (True, False, "bio exam is on 2025-12-20"),
    (True, False, "nudge me about the oven later tonight at 9pm"), (True, False, "play something chill"),
    (True, False, "how much is 50 euros in yen these days"), (True, False, "any headlines about space"),
    (True, False, "give me a short break please friend"), (True, False, "end break"), (True, False, "do something weird for me"),
    (True, False, "explain $\\frac{a}{b}$ please"), (True, False, "quiz me on photosynthesis"), (True, False, "stop quiz"),
    (True, True, "i feel kinda meh about school"), (False, True, "can you start a session for chemistry 30 min please"),
    (False, True, "stop"),
]
for i, (oll, onl, q) in enumerate(CONVO):
    random.seed(2000 + i)
    NOW[0] += 11.0
    Z.OLLAMA = OLLAMA_ON if oll else OLLAMA_OFF
    app.cfg["online_on"] = onl
    app.cfg["online_provider"] = "gemini"
    app.cfg["online_keys"] = {"gemini": "k1"}
    Z.online_set(app.cfg)
    del caught[:]
    take_log()
    app.chat_send(q)
    # the worker threads ran at once; hand their results over the way poll_ext / poll_llm / poll_web do, without
    # running the app's other timers (animations draw random numbers too)
    _after = app.root.after
    app.root.after = lambda *a, **k: None
    try:
        for _ in range(6):
            app.poll_ext()
            app.poll_llm()
            app.poll_web()
    finally:
        app.root.after = _after
    s = app.session
    g["chat"].append({"q": q, "ollama": oll, "online": onl, "now": NOW[0], "out": list(caught), "log": take_log(),
                      "session": None if not s else {"task": s["task"], "planned": s["planned"]},
                      "brk": None if not app.brk else {"planned": app.brk["planned"]},
                      "quiz": None if not app.quiz else {"topic": app.quiz["topic"], "cards": app.quiz["cards"]},
                      "ema": [[e.get("text"), e.get("at")] for e in app.ema_list()],
                      "tt": [[x["start"], x["mins"], x["task"], x["daily"], x["date"]] for x in app.tt],
                      "deadlines": [[d.get("title"), d.get("date"), d.get("time"), d.get("source")] for d in Z.load_deadlines()],
                      "hist": list(app.llm_hist)})

# ---- the study books' tutor (nb_answer) and its helpers -----------------------------------------------------------
g["nb_pure"] = {
    "command_term": [[t, Z.command_term(t)] for t in ["Define osmosis", "explain why", "To what extent is it true", "Outline and evaluate",
                                                      "describe the shape", "Show that x = 2", "calculated value?", "hello", "Discuss" + " x" * 50 + " evaluate"]],
    "ib_notes_for": [[sid, q, Z.ib_notes_for(sid, q, n)] for sid, q, n in [
        ("bio", "what is osmosis and water potential", 2), ("bio", "explain how enzymes work", 2), ("chem", "ionisation energy trend", 2),
        ("psych", "multi-store model of memory", 3), (None, "hydrogen bonding in water", 2), ("math", "differentiation chain rule", 2),
        ("bio", "replicate dna", 2), ("english", "zzz", 2)]],
    "cards": [[sid, t, app.cards_from_text(t, None, sid)] for sid, t in [
        ("bio", "Osmosis: the movement of water across a membrane. Diffusion is the net movement of particles from high to low concentration.\n"
                "• Active transport - movement against the gradient using ATP\nThe mitochondrion is the site of aerobic respiration in cells."),
        (None, "Photosynthesis makes glucose from carbon dioxide and water using light energy in the chloroplasts. It releases oxygen."),
        ("chem", "Short.")]],
}
NB = [  # (sid, q, mode, model, web, hist, ollama, online)
    ("bio", "what is osmosis", "explain", "llama3.2:3b", True, [], False, False),
    ("bio", "explain how enzymes work", "explain", None, True, [], False, False),
    ("bio", "define the active site of enzymes", "exam", "llama3.2:3b", True, [], True, False),
    ("chem", "outline the trend in ionisation energy", "eli12", "llama3.2:3b", True, [], False, False),
    ("math", "2^10 + 5 =", "explain", "llama3.2:3b", True, [], True, False),
    ("french", "conjugate the verb parler", "explain", "llama3.2:3b", True, [], True, False),
    ("psych", "evaluate the multi-store model of memory", "exam", "llama3.2:3b", False, [], False, False),
    ("bio", "describe photosynthesis in plants", "explain", "llama3.2:3b", True, [], True, True),
    (None, "what is a black hole", "explain", "llama3.2:3b", True, [], True, False),
    ("english", "analyse the use of imagery", "eli12", "llama3.2:3b", True,
     [{"q": "what is tone", "a": "Tone is the writer's attitude. " * 60, "mode": "explain", "t": 1}], True, False),
    ("chem", "zzzz qqqq", "explain", "llama3.2:3b", False, [], False, False),
]
g["nb"] = []
Z.threading = types.SimpleNamespace(**{k: getattr(threading, k) for k in dir(threading) if not k.startswith('__')})
for sid, q, mode, model, web, hist, oll, onl in NB:
    Z.OLLAMA = OLLAMA_ON if oll else OLLAMA_OFF
    app.cfg["online_on"] = onl
    Z.online_set(app.cfg)
    take_log()
    prof = app.user_profile_text()
    r = ex(lambda: list(app.nb_answer(sid, q, mode, model, web, hist, prof)))
    g["nb"].append({"sid": sid, "q": q, "mode": mode, "model": model, "web": web, "hist": hist, "ollama": oll, "online": onl,
                    "prof": prof, "name": Z.subject_name(sid, app.life, False) if sid else "your subjects", "out": r, "log": take_log()})

# ---- her eyes: chat_image (a screenshot in chat) and ask_screen (shot given, so it runs off Windows) ------------------
import base64 as _b64  # noqa: E402
RAW[Z.SHOT_READ] = "Line 1: 2x + 3 = 7\nSolve for x and show the working.\nThis is an exam question (maths)."
RAW["where is the save button?"] = '{"answer": "The save button is the floppy disk at the top left.", "point": [40, 30], "label": "Save button here ok"}'
RAW["what is this?"] = 'Sure! {"answer": "", "reply": "It is a chemistry worksheet.", "point": [900, 20]}'
RAW["read it"] = "plain words, no json at all"
RAW["spot?"] = '{"answer": "Over there.", "point": ["12.5", "8"], "label": null}'
PX = bytes((x * 7 + y * 13) % 256 for y in range(5) for x in range(6 * 3))
SHOT = Z.rgb_png(6, 5, PX)
JPG = bytes([0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc0, 0, 11, 8, 0, 120, 0, 200, 3, 1, 1, 1])
DIB = (__import__("struct").pack("<IiiHHIIiiII", 40, 3, 2, 1, 24, 0, 0, 0, 0, 0, 0) + bytes(range(1, 13)) +
       bytes(range(101, 113)))
DIB32 = (__import__("struct").pack("<IiiHHIIiiII", 40, 2, -2, 1, 32, 3, 0, 0, 0, 0, 0) + bytes(12) + bytes(range(50, 66)))
g["eyes_pure"] = {
    "shot": _b64.b64encode(SHOT).decode(),
    "dims": [[_b64.b64encode(b).decode(), Z.image_dims(b)] for b in [SHOT, JPG, b"GIF89a", b"\xff\xd8\xff", b""]],
    "dib": [[_b64.b64encode(d).decode(), _b64.b64encode(Z.dib_to_png(d)).decode()] for d in [DIB, DIB32]],
    "screen_prompt": [[pr, Z.SCREEN_PROMPT.replace("%s Answer", pr.replace("%", "%%") + " Answer") % (1280, 720)]
                      for pr in ["", "They study IB at 100% effort."]],
}
EYES = [  # (kind, q, ollama, online, llm_enabled, novision)
    ("shot", "solve this for me", False, False, True, False),
    ("shot", "solve this for me", True, False, True, False),
    ("shot", "What's in this screenshot? Help me with it.", True, False, False, False),
    ("shot", "help with this osmosis question", True, False, True, True),
    ("shot", "explain this enzyme diagram", True, True, True, False),
    ("screen", "where is the save button?", True, False, True, False),
    ("screen", "what is this?", True, False, True, False),
    ("screen", "read it", True, False, True, False),
    ("screen", "spot?", True, False, True, False),
    ("screen", "where is the save button?", False, False, True, False),
    ("screen", "where is the save button?", True, False, True, True),
]
g["eyes"] = []
Z.threading.Thread = SyncThread
pointed = []
app.show_pointer = lambda x, y, label="": pointed.append([x, y, label])
for i, (kind, q, oll, onl, llm, nov) in enumerate(EYES):
    NOW[0] += 11.0
    Z.OLLAMA = OLLAMA_ON if oll else OLLAMA_OFF
    STATE["novision"] = nov
    app.cfg["online_on"] = onl
    app.cfg["llm_enabled"] = llm
    Z.online_set(app.cfg)
    del caught[:]
    del pointed[:]
    app.screen_busy = False
    take_log()
    if kind == "shot":
        app.chat_image(q, {"data": SHOT, "name": "shot.png"})
    else:
        app.ask_screen(q, shot=(SHOT, (1280, 720), (2560, 1440)), typed=True)
    _after = app.root.after
    app.root.after = lambda *a, **k: None
    try:
        for _ in range(4):
            app.poll_ext()
    finally:
        app.root.after = _after
    g["eyes"].append({"kind": kind, "q": q, "ollama": oll, "online": onl, "llm": llm, "novision": nov, "now": NOW[0],
                      "out": list(caught), "pointer": list(pointed), "log": take_log()})
STATE["novision"] = False
app.cfg["llm_enabled"] = True
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "golden", "brain.json"), "w", encoding="utf-8") as f:
    json.dump(g, f, ensure_ascii=False, indent=0)
for c in g["calls"]:
    print(c["name"], "->", repr(c["out"])[:150])
for c in g["nb"]:
    print("nb", c["sid"], c["q"], "->", repr(c["out"])[:200])
for c in g["chat"]:
    print(repr(c["q"]), "->", [x[2][:90] for x in c["out"]])
for c in g["eyes"]:
    print("eyes", c["kind"], repr(c["q"]), "->", [x[2][:120] for x in c["out"]], c["pointer"], len(c["log"]))
