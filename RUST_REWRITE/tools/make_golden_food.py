"""golden/food.json: zenko.py's online food lookup (food_portion, food_online, food_lookup_part) against a stub of
USDA FoodData Central and Open Food Facts (FOX_FOOD_BASE). Every request and its answer is recorded.
Run: cd /tmp/claude-0/x && xvfb-run -a python3 RUST_REWRITE/tools/make_golden_food.py"""
import sys
sys.dont_write_bytecode = True
import json, os, tempfile, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse, parse_qs

LOG = []
USDA = {
    "chicken biryani": [{"description": "CHICKEN BIRYANI, home style", "dataType": "Survey (FNDDS)",
                         "foodNutrients": [{"nutrientName": "Protein", "unitName": "G", "value": 9.8},
                                           {"nutrientName": "Energy", "unitName": "KCAL", "value": 165},
                                           {"nutrientName": "Energy", "unitName": "kJ", "value": 690}]},
                        {"description": "Rice, white", "dataType": "SR Legacy",
                         "foodNutrients": [{"nutrientName": "Energy", "unitName": "KCAL", "value": 130}, {"nutrientName": "Protein", "unitName": "G", "value": 2.7}]}],
    "quinoa": [{"description": "Quinoa, cooked", "dataType": "SR Legacy",
                "foodNutrients": [{"nutrientName": "Energy", "unitName": "KCAL", "value": "120"}, {"nutrientName": "Protein", "unitName": "G", "value": "4,4"}]}],
    "weird thing": [{"description": "Weird", "foodNutrients": [{"nutrientName": "Energy", "unitName": "KCAL", "value": 50},
                                                               {"nutrientName": "Protein", "unitName": "G", "value": 40}]}],
}
OFF = {
    "kurkure masala munch": [{"product_name": "Kurkure Masala Munch", "brands": "PepsiCo,Lays", "serving_quantity": "30",
                              "nutriments": {"energy_100g": 2310, "proteins_100g": 6.2}},
                             {"product_name": "Other snack", "nutriments": {"energy-kcal_100g": 500, "proteins_100g": 5}}],
    "quinoa": [{"product_name": "Organic Quinoa Seeds", "nutriments": {"energy-kcal_100g": 368, "proteins_100g": 14.1}}],
    "protein bar": [{"product_name": "Choco Protein Bar", "brands": "", "serving_quantity": 60,
                     "nutriments": {"energy-kcal_100g": 350.04, "proteins_100g": 33.35}}],
}


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        u = urlparse(self.path)
        qs = parse_qs(u.query)
        if u.path == "/usda":
            body = json.dumps({"foods": USDA.get(qs.get("query", [""])[0], [])})
        elif u.path == "/off":
            body = json.dumps({"products": OFF.get(qs.get("search_terms", [""])[0], [])})
        else:
            body = "nope"
        LOG.append([self.path, body])
        b = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)


srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
os.environ["FOX_FOOD_BASE"] = "http://127.0.0.1:%d" % srv.server_address[1]
os.environ["APPDATA"] = tempfile.mkdtemp()
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, ROOT)
import zenko as Z  # noqa: E402

PORT = ["2 bowls of chicken biryani", "150 g quinoa", "a large plate of pasta", "half cup rice", "1/2 kg chicken",
        "3 eggs 50g each", "some small cookies", "1,5 l milk", "a couple of rotis for dinner", "I ate 2 slices pizza",
        "30 oz steak", "25 pieces", "0 apples", "homemade dal", "a few tbsp ghee", "big mug coffee"]
g = {"portion": [[p, list(Z.food_portion(p))] for p in PORT], "parts": []}
for part in ["2 bowls of chicken biryani", "150 g quinoa", "1 packet kurkure masala munch", "2 protein bar", "weird thing",
             "nothing known", "x", "quinoa"]:
    del LOG[:]
    r = Z.food_lookup_part(part)
    g["parts"].append({"part": part, "out": list(r) if r else None, "log": list(LOG)})
g["cache"] = Z._food_cache()
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "golden", "food.json"), "w", encoding="utf-8") as f:
    json.dump(g, f, ensure_ascii=False, indent=0)
for p in g["parts"]:
    print(p["part"], "->", p["out"], len(p["log"]))
