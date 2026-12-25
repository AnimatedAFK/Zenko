"""Draws the ten exam pictures of the French oral practice into crates/zenko-desktop/data/oral/<scene>.png.

  python3 tools/make_oral_scenes.py <work folder>      writes SVGs there; needs node + playwright (Chromium) and Pillow

Flat illustrations made for Zenko, so nothing here comes from a real exam or a photo library.
"""
import os, random, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.join(HERE, "..", "crates", "zenko-desktop", "data", "oral")
W, H = 912, 608
SK = ["#f2c9a5", "#c98d62", "#8d5a3b", "#e8b48c", "#6f452d"]
HAIR = {"k": "#2b2326", "b": "#6b4129", "y": "#d9a650", "g": "#c9c6c4", "r": "#a8502c"}


def dark(c, k=0.82):
    return "#" + "".join(f"{int(int(c[i:i+2], 16) * k):02x}" for i in (1, 3, 5))


def rect(x, y, w, h, c, r=0, extra=""):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{c}" {extra}/>'


def circ(x, y, r, c, extra=""):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}" {extra}/>'


def ell(x, y, rx, ry, c, extra=""):
    return f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="{c}" {extra}/>'


def poly(p, c, extra=""):
    return f'<polygon points="{" ".join(f"{a},{b}" for a, b in p)}" fill="{c}" {extra}/>'


def path(d, c="none", extra=""):
    return f'<path d="{d}" fill="{c}" {extra}/>'


def line(p, c, w):
    return (f'<polyline points="{" ".join(f"{a},{b}" for a, b in p)}" fill="none" stroke="{c}" stroke-width="{w}" '
            'stroke-linecap="round" stroke-linejoin="round"/>')


def grad(i, a, b, horiz=False):
    v = 'x2="1" y2="0"' if horiz else 'x2="0" y2="1"'
    return (f'<linearGradient id="{i}" x1="0" y1="0" {v}><stop offset="0" stop-color="{a}"/>'
            f'<stop offset="1" stop-color="{b}"/></linearGradient>')


def person(x, y, s=1.0, skin=0, hair="k", style="short", top="#c4473a", low="#34495e", la=None, ra=None, legs=None,
           face="smile", look=0, acc="", dress=False, shoes="#3a3030", sleeve=True, back=False):
    """a person whose hips are at (x, y); la / ra = [elbow, hand] of the left / right arm as seen, from the shoulder"""
    sk, hc = SK[skin], HAIR[hair]
    o = [f'<g transform="translate({x},{y}) scale({s})">']
    a = lambda t: o.append(t)
    la, ra = la or [(-10, 34), (-6, 66)], ra or [(10, 34), (6, 66)]
    if style == "long":
        a(path("M-29,-128 q-6,48 -4,66 q32,12 66,0 q2,-24 -4,-66 z", hc))
    if legs is None:
        legs = [[(-11, 0), (-12, 48), (-13, 94)], [(11, 0), (12, 48), (13, 94)]]
    if legs:
        for g in legs:
            a(line(g, low if not dress else sk, 21 if not dress else 13))
            fx, fy = g[-1]
            a(path(f"M{fx-10},{fy+10} q0,-14 12,-13 q14,2 {17 if look >= 0 else 10},13 z", shoes))
    if dress:
        a(path("M-22,-78 q22,-8 44,0 l12,98 q-34,12 -68,0 z", top))
    else:
        a(path("M-25,-74 q25,-12 50,0 q5,38 1,78 q-26,8 -52,0 q-4,-40 1,-78 z", top))
        a(path("M12,-80 q12,2 13,6 q5,38 1,78 q-6,3 -14,4 q6,-44 0,-88 z", dark(top, 0.9)))
    a(rect(-8, -94, 16, 20, dark(sk, 0.9), 6))
    hy = -114
    if not back:
        a(ell(0, hy, 23, 26, sk))
        a(circ(-23 + look * 3, hy + 3, 5, sk) if look >= 0 else "")
        a(circ(23 + look * 3, hy + 3, 5, sk) if look <= 0 else "")
    d = look * 7
    if back:
        a(ell(0, hy - 1, 25, 28, hc))
    elif style in ("short", "beard"):
        a(path(f"M-25,{hy+2} q-5,-34 25,-33 q32,1 25,33 q-3,-13 -9,-17 q-18,5 -34,-1 q-5,6 -7,18 z", hc))
    elif style == "long":
        a(path(f"M-26,{hy+14} q-8,-46 26,-44 q34,0 26,44 q-3,-20 -12,-28 q-14,6 -28,-2 q-9,10 -12,30 z", hc))
    elif style == "bun":
        a(circ(4, hy - 33, 12, hc))
        a(path(f"M-25,{hy+2} q-5,-34 25,-33 q32,1 25,33 q-4,-15 -13,-19 q-14,2 -26,0 q-8,5 -11,19 z", hc))
    elif style == "pony":
        a(path(f"M{-18*(look or 1)},{hy-12} q{-34*(look or 1)},4 {-28*(look or 1)},46 q{14*(look or 1)},-12 {24*(look or 1)},-30 z", hc))
        a(path(f"M-25,{hy+2} q-5,-34 25,-33 q32,1 25,33 q-4,-15 -13,-19 q-14,2 -26,0 q-8,5 -11,19 z", hc))
    elif style == "curly":
        for cx, cy, r in [(-20, -10, 12), (-14, -24, 13), (0, -29, 14), (14, -24, 13), (20, -10, 12)]:
            a(circ(cx, hy + cy, r, hc))
    elif style == "bald":
        a(path(f"M-25,{hy+4} q-3,-12 2,-18 q3,8 2,18 z M25,{hy+4} q3,-12 -2,-18 q-3,8 -2,18 z", hc))
    if not back:
        ink = "#3a2a28"
        if face == "down":
            for ex in (d - 9, d + 9):  # looking down: soft lids
                a(path(f"M{ex-5},{hy+1} q5,5 10,0", "none", f'stroke="{ink}" stroke-width="2.4" stroke-linecap="round"'))
        elif face == "closed":
            for ex in (d - 9, d + 9):
                a(path(f"M{ex-4},{hy+2} q4,-5 8,0", "none", f'stroke="{ink}" stroke-width="2.4" stroke-linecap="round"'))
        else:
            a(circ(d - 9, hy + 1, 2.8, ink)); a(circ(d + 9, hy + 1, 2.8, ink))
        a(line([(d + look * 2, hy + 5), (d + look * 2 + 1, hy + 8)], dark(sk, 0.78), 2.2))
        if face in ("smile", "closed"):
            a(path(f"M{d-7},{hy+12} q7,8 14,0", "none", f'stroke="{ink}" stroke-width="2.4" stroke-linecap="round"'))
        elif face == "open":
            a(path(f"M{d-7},{hy+11} q7,13 14,0 z", "#8f2f2c"))
        else:
            a(line([(d - 5, hy + 14), (d + 5, hy + 14)], ink, 2.2))
        a(circ(d - 14, hy + 9, 4, "#e58a77", 'opacity=".35"')); a(circ(d + 14, hy + 9, 4, "#e58a77", 'opacity=".35"'))
        if style == "beard":
            a(path(f"M-20,{hy+7} q2,22 20,22 q18,0 20,-22 q-8,8 -12,3 q-8,-3 -16,0 q-6,4 -12,-3 z", hc))
            a(path(f"M{d-5},{hy+14} q5,5 10,0", "none", 'stroke="#f3e3d8" stroke-width="2.4" stroke-linecap="round"'))
    for sx, arm, c in ((-22, la, dark(top, 0.93)), (22, ra, dark(top, 0.86))):
        pts = [(sx, -66)] + [(sx + p, -66 + q) for p, q in arm]
        if sleeve:
            a(line(pts, c, 14))
        else:
            a(line(pts, sk, 11))
            mx, my = (pts[0][0] + pts[1][0]) / 2, (pts[0][1] + pts[1][1]) / 2
            a(line([pts[0], (mx, my)], c, 15))
        a(circ(pts[-1][0], pts[-1][1], 7.5, sk))
    a(acc)
    o.append("</g>")
    return "".join(o)


def tree(x, y, s=1, c="#5f9a58", trunk="#7a5638"):
    return (f'<g transform="translate({x},{y}) scale({s})">' + rect(-7, -60, 14, 62, trunk, 4) + circ(0, -100, 44, c)
            + circ(-30, -78, 30, dark(c, .93)) + circ(30, -80, 31, dark(c, .9)) + circ(-10, -118, 24, "#ffffff", 'opacity=".1"') + "</g>")


def fir(x, y, s=1, snow=True):
    o = [f'<g transform="translate({x},{y}) scale({s})">', rect(-6, -20, 12, 22, "#6a4a32")]
    for i, (w, t) in enumerate([(46, -20), (38, -52), (28, -84)]):
        o.append(poly([(-w, t), (w, t), (0, t - 58)], ["#2f6350", "#38745d", "#438569"][i]))
        if snow:
            o.append(poly([(-w * .45, t - 32), (w * .45, t - 32), (0, t - 58)], "#f4f8fb"))
    return "".join(o) + "</g>"


def cloud(x, y, s=1, o=.9):
    return f'<g transform="translate({x},{y}) scale({s})" opacity="{o}">' + ell(0, 0, 50, 18, "#fff") + circ(-18, -12, 20, "#fff") + circ(14, -18, 26, "#fff") + "</g>"


def house(x, y, w, h, c, roof="#5d6875", rows=3, cols=3, shop=None, awn="#c4473a"):
    """a French town house: mansard roof, shutters, a shop below"""
    o = [rect(x, y - h, w, h, c), poly([(x - 6, y - h), (x + w + 6, y - h), (x + w - 12, y - h - 46), (x + 12, y - h - 46)], roof)]
    o.append(rect(x - 6, y - h - 4, w + 12, 8, dark(c, .88)))
    base = 104 if shop else 0
    fh = (h - base - 10) / rows
    cw = w / cols
    for r in range(rows):
        for k in range(cols):
            wx, wy = x + cw * k + cw / 2 - 13, y - h + 16 + fh * r
            wh = fh - 24
            o += [rect(wx, wy, 26, wh, "#a9c6d6"), rect(wx - 11, wy, 10, wh, "#6d8fa3"), rect(wx + 27, wy, 10, wh, "#6d8fa3"),
                  rect(wx + 12, wy, 2, wh, "#f5efe4"), rect(wx - 3, wy + wh, 32, 4, dark(c, .8))]
    for k in range(min(cols, 2)):
        o.append(rect(x + 26 + k * (w - 78), y - h - 38, 24, 28, "#c5d9e2", 3))
    if shop:
        o += [rect(x + 8, y - 92, w - 16, 92, "#41525c"), rect(x + 16, y - 66, w * .55, 58, "#f6dfa9"),
              rect(x + w * .55 + 26, y - 66, w * .3, 66, "#6b4a33")]
        n = int((w - 4) // 18)
        for k in range(n):
            o.append(path(f"M{x+4+k*18},{y-96} h18 v22 q-9,12 -18,0 z", awn if k % 2 == 0 else "#f7efe2"))
        o.append(f'<text x="{x+w/2}" y="{y-101}" font-family="Liberation Serif" font-weight="bold" font-size="17" fill="#4a3528" text-anchor="middle">{shop}</text>')
    return "".join(o)


def chair(x, y, c="#8a5a3a"):
    return rect(x - 26, y - 88, 52, 60, c, 8) + rect(x - 18, y - 80, 36, 44, dark(c, .85), 5)


def bottle(x, y, c="#3d6b4f", s=1):
    return f'<g transform="translate({x},{y}) scale({s})">' + rect(-7, -34, 14, 34, c, 4) + rect(-3, -48, 6, 16, c, 2) + rect(-7, -24, 14, 12, "#f3ead6") + "</g>"


def glass(x, y, c="#c9553f"):
    return poly([(x - 7, y - 22), (x + 7, y - 22), (x + 5, y), (x - 5, y)], "#e6f1f4", 'opacity=".9"') + poly([(x - 6, y - 14), (x + 6, y - 14), (x + 5, y), (x - 5, y)], c)


def repas():
    o = [grad("w", "#f3dfc0", "#ecd0a8"), rect(0, 0, W, H, "url(#w)"), rect(0, 430, W, 178, "#b98457")]
    for i in range(6):
        o.append(rect(0, 436 + i * 30, W, 2, "#a87446"))
    o += [rect(330, 50, 252, 190, "#fbf4e4", 6), rect(342, 62, 228, 166, "#a9d5e6"), circ(520, 104, 22, "#fbe9a8"),
          path("M342,190 q60,-46 120,-10 t108,-6 v54 h-228 z", "#7fb069"), rect(452, 62, 8, 166, "#fbf4e4"), rect(342, 140, 228, 8, "#fbf4e4"),
          path("M318,40 h50 q4,120 -34,216 h-16 z", "#c4574a"), path("M594,40 h-50 q-4,120 34,216 h16 z", "#c4574a"), rect(300, 32, 312, 12, "#7a5638", 6)]
    o += [rect(70, 90, 110, 84, "#8a5a3a", 4), rect(80, 100, 90, 64, "#dfe8dc"), poly([(84, 160), (118, 112), (140, 140), (152, 126), (168, 160)], "#7f9f86")]
    o += [rect(716, 120, 150, 310, "#96633f", 6), rect(726, 132, 130, 84, "#7a4f31"), rect(726, 226, 130, 84, "#7a4f31")]
    for i, c in enumerate(["#4f7ea0", "#f3ead6", "#d19a3f", "#7fa06a"]):
        o += [circ(746 + i * 30, 194, 14, c), rect(736 + i * 30, 262, 18, 42, c, 3)]
    o += [rect(454, 0, 4, 26, "#5a4030")]
    for x in (150, 300, 456, 612, 762):
        o.append(chair(x, 400))
    o += [person(150, 392, 1.12, 0, "g", "bun", "#8a6bb0", legs=[], la=[(-14, 32), (10, 60)], ra=[(16, 30), (20, 54)], look=1,
                 acc='<g fill="none" stroke="#5a4a48" stroke-width="2"><circle cx="-2" cy="-113" r="8"/><circle cx="16" cy="-113" r="8"/></g>'),
          person(300, 404, .92, 1, "k", "pony", "#e0a63c", legs=[], face="open", look=1, ra=[(16, 26), (28, 50)]),
          person(456, 392, 1.12, 1, "k", "beard", "#3f6f8f", legs=[], la=[(-18, 30), (-6, 56)], ra=[(22, 20), (44, 40)], look=0),
          person(612, 404, .92, 3, "b", "curly", "#5f9a58", legs=[], face="closed", look=-1, la=[(-18, 26), (-26, 48)]),
          person(762, 392, 1.12, 3, "b", "long", "#c4574a", legs=[], look=-1, la=[(-22, 26), (-40, 48)], ra=[(12, 34), (-6, 58)])]
    o += [path("M60,404 h792 l34,58 h-860 z", "#fdf8ec"), path("M26,462 h860 v34 q-20,16 -40,0 " + "q-20,16 -40,0 " * 0 + "h-780 q-20,14 -40,0 z", "#efe4cc")]
    for i in range(22):
        o.append(rect(30 + i * 40, 462, 18, 34, "#c4574a", 0, 'opacity=".28"'))
    o += [rect(96, 496, 22, 112, "#8a5a3a"), rect(794, 496, 22, 112, "#8a5a3a")]
    for x in (160, 306, 612, 756):
        o += [ell(x, 440, 40, 11, "#dbe5ea"), ell(x, 438, 30, 7, "#fff"), ell(x, 436, 17, 5, "#d79a55")]
    o += [ell(456, 438, 58, 15, "#a87446"), path("M410,434 q4,-34 46,-34 q42,0 46,34 z", "#6fa75a")]
    for x, y in ((430, 420), (452, 410), (478, 420), (462, 426)):
        o.append(circ(x, y, 7, "#d5473a"))
    o += [f'<g transform="translate(232,442) rotate(-9)">' + rect(-46, -14, 100, 18, "#d9a052", 9) + "".join(rect(-30 + i * 18, -13, 4, 13, "#f0cb8c", 2) for i in range(5)) + "</g>",
          poly([(540, 442), (590, 448), (586, 424)], "#f1cf62"), circ(570, 438, 3, "#d8b045"), circ(580, 432, 2.6, "#d8b045"),
          bottle(388, 440), glass(196, 442), glass(346, 444, "#e8a23c"), glass(528, 424, "#c9553f"), glass(660, 442, "#e8a23c"), glass(716, 442)]
    return o


def foot():
    o = [grad("s", "#8fcdea", "#d9f0f4"), rect(0, 0, W, H, "url(#s)"), circ(800, 82, 40, "#fff2b8"), cloud(200, 90), cloud(520, 64, .8), cloud(690, 140, .6)]
    for x, w, h, c in [(20, 110, 190, "#e9d3b0"), (134, 90, 230, "#d9bfa0"), (610, 120, 210, "#e4cba8"), (734, 92, 250, "#d8c0a4"), (830, 90, 190, "#ead6b6")]:
        o.append(house(x, 380, w, h, c, rows=4, cols=2))
    o += [path("M0,360 q220,-26 460,-6 t452,-8 v262 h-912 z", "#8cc26b"), path("M0,440 q300,-30 912,6 v162 h-912 z", "#7bb45c")]
    for x, s, c in [(290, 1.25, "#5f9a58"), (400, .95, "#74a85a"), (540, 1.3, "#558f55"), (30, 1.2, "#5a9455"), (888, 1.3, "#669f57")]:
        o.append(tree(x, 392, s, c))
    o += [line([(60, 470), (60, 380), (170, 380), (170, 470)], "#f7f5ee", 7)]
    for i in range(6):
        o.append(line([(60 + i * 22, 382), (60 + i * 22, 466)], "#ffffff", 1)); o.append(line([(62, 394 + i * 14), (168, 394 + i * 14)], "#ffffff", 1))
    o += [ell(430, 560, 90, 12, "#5f9648"), ell(700, 540, 70, 11, "#5f9648"), ell(210, 540, 70, 11, "#5f9648")]
    o += [person(214, 436, 1.02, 2, "k", "curly", "#3f7fb5", "#f2efe6", legs=[[(-10, 0), (-26, 44), (-52, 74)], [(10, 0), (28, 38), (22, 86)]], sleeve=False,
                 la=[(-26, 18), (-38, -10)], ra=[(20, 26), (44, 14)], look=1),
          person(424, 440, 1.24, 3, "b", "pony", "#d5473a", "#2f3f5c", legs=[[(-8, 0), (-30, 40), (-62, 56)], [(10, 0), (34, 36), (54, 78)]], sleeve=False,
                 la=[(-28, 20), (-14, 44)], ra=[(26, 18), (44, -6)], look=1, face="open", shoes="#f5f1e8"),
          person(704, 440, 1.08, 0, "y", "short", "#3f7fb5", "#f2efe6", legs=[[(-10, 0), (-20, 46), (-24, 90)], [(10, 0), (22, 46), (30, 90)]], sleeve=False,
                 la=[(-26, -20), (-32, -58)], ra=[(26, -20), (34, -58)], look=-1, face="open"),
          person(832, 404, .8, 1, "k", "long", "#e0a63c", "#4d6a50", look=-1, sleeve=False)]
    o += [circ(548, 534, 23, "#ffffff"), poly([(548, 522), (559, 530), (555, 543), (541, 543), (537, 530)], "#2f2f36"),
          line([(548, 522), (548, 512)], "#2f2f36", 3), line([(559, 530), (569, 526)], "#2f2f36", 3), line([(537, 530), (527, 526)], "#2f2f36", 3), line([(555, 543), (561, 552)], "#2f2f36", 3), line([(541, 543), (535, 552)], "#2f2f36", 3)]
    return o


def firework(x, y, r, c, n=16):
    import math
    o = [circ(x, y, r * .95, c, 'opacity=".12"')]
    for i in range(n):
        a = 2 * math.pi * i / n
        for k, w in ((.35, 2), (.68, 2.6)):
            o.append(line([(round(x + r * k * math.cos(a), 1), round(y + r * k * math.sin(a), 1)), (round(x + r * (k + .24) * math.cos(a), 1), round(y + r * (k + .24) * math.sin(a), 1))], c, w))
        o.append(circ(round(x + r * math.cos(a), 1), round(y + r * math.sin(a), 1), 3.6, "#fff6d8"))
    return "".join(o)


def fete():
    o = [grad("s", "#141a3c", "#4a3f78"), rect(0, 0, W, H, "url(#s)")]
    rnd = random.Random(3)
    for _ in range(60):
        o.append(circ(rnd.randint(0, W), rnd.randint(0, 260), rnd.choice([1, 1.4, 2]), "#fff", 'opacity=".6"'))
    o += [firework(210, 130, 100, "#ff6b57", 18), firework(700, 110, 92, "#ffc94d", 18), firework(560, 220, 54, "#7fc7ff", 14), firework(330, 260, 46, "#ffc94d", 12), firework(820, 250, 52, "#ff6b57", 14)]
    t = "#c98d4a"
    o += [path("M456,60 L446,250 Q436,340 372,432 H408 Q440,380 456,380 Q472,380 504,432 H540 Q476,340 466,250 Z", t), rect(453, 34, 6, 30, t), rect(428, 236, 56, 10, "#e9b56b"), rect(404, 330, 104, 12, "#e9b56b"), rect(444, 128, 24, 7, "#e9b56b")]
    for i in range(9):
        y = 146 + i * 20
        w = 7 + i * 1.6
        o += [line([(456 - w, y), (456 + w, y + 16)], "#8a5a2c", 1.6), line([(456 + w, y), (456 - w, y + 16)], "#8a5a2c", 1.6)]
    for x, h in ((0, 90), (70, 120), (150, 84), (230, 104), (560, 100), (640, 126), (724, 92), (800, 118), (872, 90)):
        o.append(rect(x, 432 - h, 78, h, "#2a2650"))
        for i in range(4):
            o.append(rect(x + 10 + i % 2 * 34, 432 - h + 14 + i // 2 * 30, 11, 15, "#f6cf74", 1, f'opacity="{.9 if (x + i) % 3 else .25}"'))
    o += [rect(0, 430, W, 178, "#2b2a4c")]
    for i in range(19):
        x = 10 + i * 50
        o.append(f'<g opacity=".95">{person(x, 520, .62, i % 5, "kbyk"[i % 4], ["short", "long", "bun", "curly"][i % 4], ["#4a4878", "#5a4a70", "#3f4f78"][i % 3], back=True, legs=[])}</g>')
    o += [line([(0, 352), (228, 392), (456, 360), (684, 392), (912, 352)], "#f3ead6", 2)]
    for i in range(23):
        x = 14 + i * 40
        k = (x % 456) / 456
        y = 352 + 34 * 4 * k * (1 - k) if True else 0
        o.append(poly([(x - 11, y), (x + 11, y), (x, y + 22)], ["#3b5bb5", "#f5f3ee", "#d5473a"][i % 3]))
    flag = line([(38, 6), (38, -196)], "#d9b77a", 5) + rect(40, -196, 26, 52, "#3b5bb5") + rect(66, -196, 26, 52, "#f5f3ee") + rect(92, -196, 26, 52, "#d5473a")
    o += [person(140, 600, 1.35, 0, "b", "long", "#e07a5f", ra=[(22, -18), (18, -54)], face="open", look=1, legs=[]),
          person(300, 604, 1.3, 2, "k", "short", "#4f86b5", face="smile", look=1, legs=[], la=[(-16, 30), (-6, 56)]),
          person(470, 600, 1.38, 3, "k", "bun", "#f0c25a", face="open", look=1, ra=[(20, -6), (16, -26)], acc=flag, legs=[]),
          person(660, 606, 1.0, 1, "k", "curly", "#7fb069", face="open", look=-1, legs=[], la=[(-22, -18), (-28, -52)], ra=[(22, -18), (28, -52)]),
          person(800, 600, 1.36, 1, "k", "beard", "#8a6bb0", face="smile", look=-1, legs=[], la=[(-22, 10), (-36, -20)])]
    return o


def plage():
    o = [grad("s", "#6fc0ea", "#d2eef5"), grad("m", "#2f93c0", "#6fc7d3"), rect(0, 0, W, H, "url(#s)"), circ(130, 84, 44, "#fff0ad"), circ(130, 84, 62, "#fff0ad", 'opacity=".35"'),
         path("M640,250 q60,-60 130,-34 q70,-40 142,10 v30 h-272 z", "#8fb58a"), rect(0, 250, W, 140, "url(#m)")]
    for i in range(16):
        o.append(line([(30 + (i * 137) % 860, 268 + (i * 29) % 90), (62 + (i * 137) % 860, 268 + (i * 29) % 90)], "#d6f1f3", 3))
    o += [path("M416,270 h132 l-20,30 h-92 z", "#f7f3ea"), rect(432, 282, 100, 6, "#d5473a"), rect(478, 140, 5, 130, "#6b4a33"), poly([(486, 146), (486, 258), (556, 258)], "#fdfaf2"), poly([(474, 160), (474, 258), (424, 258)], "#f0c25a")]
    o += [path("M0,372 q220,26 460,4 t452,4 v228 h-912 z", "#f1f7f2"), path("M0,382 q220,26 460,4 t452,4 v218 h-912 z", "#f2d9a0"), path("M0,470 q400,-30 912,10 v128 h-912 z", "#ecce90")]
    for i in range(40):
        o.append(circ((i * 97) % 912, 420 + (i * 53) % 180, 2, "#d9b872"))
    o += [line([(250, 540), (206, 200)], "#f7f3ea", 9), path("M40,262 Q90,120 200,176 Q310,120 372,222 Q290,196 205,220 Q120,222 40,262 z", "#d5473a")]
    o += [path("M94,186 Q138,146 200,176 Q150,196 128,232 Q112,236 100,240 Q96,210 94,186 z", "#f7f3ea"), path("M200,176 Q256,144 312,168 Q306,192 300,202 Q276,202 262,206 Q240,184 200,176 z", "#f7f3ea")]
    o += [f'<g transform="translate(150,520)">' + path("M-110,18 h250 l24,34 h-292 z", "#4f9fb5") + "".join(poly([(-104 + i * 56, 18), (-84 + i * 56, 18), (-86 + i * 62, 52), (-112 + i * 62, 52)], "#f7f3ea") for i in range(5)) + "</g>"]
    book = path("M34,-34 l24,-8 l24,8 v26 l-24,-8 l-24,8 z", "#f7f3ea") + line([(58, -42), (58, -16)], "#b9a98c", 2)
    hat = ell(0, -132, 46, 9, "#e6bf72") + path("M-24,-134 q2,-26 24,-26 q22,0 24,26 z", "#e6bf72") + rect(-24, -140, 48, 6, "#c4473a")
    o += [person(150, 530, 1.12, 0, "b", "long", "#3a8f8a", legs=[[(4, 0), (56, -26), (92, 14)], [(8, 4), (66, -14), (108, 16)]], dress=False, low=SK[0], sleeve=False,
                 la=[(12, 26), (54, 40)], ra=[(8, 28), (24, 42)], face="down", look=1, acc=hat + book, shoes=SK[0])]
    o += [path("M612,560 l10,-54 h22 v-22 h20 v22 h24 l12,-34 h14 l12,34 h26 v-22 h20 v22 h20 l12,54 z", "#d9b169"), poly([(706, 472), (706, 442), (734, 452)], "#d5473a"), rect(704, 442, 3, 34, "#6b4a33"),
          path("M676,560 v-20 q14,-18 28,0 v20 z", "#b98f4c")]
    o += [person(584, 528, .84, 1, "k", "curly", "#f0a03c", legs=[[(-8, 0), (-30, 14), (-8, 30)], [(8, 0), (32, 12), (14, 32)]], low="#3f6fa0", sleeve=False, face="open", look=1, ra=[(20, 26), (46, 34)], shoes=SK[1]),
          person(836, 532, .84, 1, "k", "pony", "#c4577a", legs=[[(-8, 0), (-32, 12), (-14, 32)], [(8, 0), (30, 14), (8, 30)]], low="#c4577a", sleeve=False, look=-1, la=[(-20, 24), (-46, 30)], shoes=SK[1])]
    o += [path("M500,560 h44 l-6,40 h-32 z", "#3f7fb5"), path("M504,560 q18,-34 36,0", "none", 'stroke="#f7f3ea" stroke-width="4"'), circ(420, 480, 24, "#f7f3ea"), path("M420,456 q18,24 0,48 q26,-4 24,-26 q-4,-20 -24,-22 z", "#d5473a"), path("M420,456 q-18,24 0,48 q-26,-4 -24,-26 q4,-20 24,-22 z", "#3f7fb5")]
    for x, y in ((300, 90), (340, 70), (690, 100)):
        o.append(path(f"M{x-16},{y} q8,-10 16,0 q8,-10 16,0", "none", 'stroke="#fff" stroke-width="3.4" stroke-linecap="round"'))
    return o


def cafe():
    o = [grad("s", "#f6d9b0", "#fbeccd"), rect(0, 0, W, H, "url(#s)")]
    o += [house(-30, 420, 190, 330, "#e4c9a4", rows=4, cols=2), house(752, 420, 190, 310, "#d9b897", rows=4, cols=2),
          rect(160, 0, 592, 420, "#ead2ad"), rect(160, 118, 592, 302, "#2f4a44")]
    for x in (184, 330, 588):
        o += [rect(x, 150, 134, 200, "#f4d58d"), rect(x + 64, 150, 5, 200, "#2f4a44"), rect(x, 240, 134, 5, "#2f4a44")]
    o += [rect(478, 150, 96, 270, "#1f3531"), rect(488, 160, 76, 170, "#f0cb7c")]
    for i in range(4):
        o += [rect(204 + i * 150, 12, 40, 62, "#a9c6d6"), rect(190 + i * 150, 12, 13, 62, "#6d8fa3"), rect(245 + i * 150, 12, 13, 62, "#6d8fa3"), rect(188 + i * 150, 74, 72, 5, "#c9ab80")]
    for i in range(16):
        o.append(path(f"M{156+i*38},118 h38 v42 q-19,20 -38,0 z", "#b83a33" if i % 2 == 0 else "#f7efe2"))
    o.append(rect(150, 84, 612, 38, "#8e2c28", 4))
    o.append('<text x="456" y="112" font-family="Liberation Serif" font-weight="bold" font-size="27" letter-spacing="5" fill="#f6dfa9" text-anchor="middle">CAFÉ DE LA PLACE</text>')
    o += [rect(0, 418, W, 190, "#cdb9a0")]
    for i in range(12):
        for k in range(4):
            o.append(rect(-30 + i * 84 + (k % 2) * 42, 424 + k * 48, 80, 44, "#c3ae93", 4))
    o += [f'<g transform="translate(86,420)">' + rect(-32, -44, 64, 46, "#a5623f", 4) + circ(0, -78, 40, "#5f9a58") + circ(-20, -58, 24, "#6fa862") + "</g>",
          f'<g transform="translate(828,420)">' + rect(-32, -44, 64, 46, "#a5623f", 4) + circ(0, -78, 40, "#5f9a58") + circ(20, -58, 24, "#6fa862") + "</g>"]
    for x in (258, 456, 654):
        o += [rect(x - 34, 352, 68, 96, "#a5623f", 12), rect(x - 26, 360, 52, 80, "#c98d5a", 8)]
    ph = lambda x, y: rect(x - 9, y - 16, 18, 31, "#22252e", 4) + rect(x - 7, y - 13, 14, 25, "#a7dcf2", 2)
    o += [person(258, 474, 1.28, 0, "r", "long", "#4f8f7f", legs=[], face="down", look=1, la=[(6, 34), (30, 30)], ra=[(8, 34), (-2, 30)], acc=ph(12, -44)),
          person(456, 474, 1.28, 2, "k", "short", "#e0a63c", legs=[], face="down", look=0, la=[(4, 34), (18, 32)], ra=[(-4, 34), (-16, 32)], acc=ph(0, -44)),
          person(654, 474, 1.28, 3, "b", "curly", "#4f6fa5", legs=[], face="flat", look=-1, la=[(-10, 34), (0, 56)], ra=[(6, 36), (-10, 58)])]
    o += [ell(456, 486, 330, 34, "#f3ead6"), ell(456, 480, 330, 32, "#8a5a3a"), ell(456, 476, 322, 28, "#a87446"), rect(446, 510, 20, 98, "#4a3a34"), ell(456, 602, 90, 10, "#4a3a34")]
    o += [poly([(596, 470), (700, 470), (690, 408), (606, 408)], "#c9ced6"), poly([(602, 464), (694, 464), (685, 413), (611, 413)], "#aab2bd"), circ(648, 440, 7, "#dfe4ea"), poly([(590, 470), (706, 470), (712, 478), (584, 478)], "#8d95a1")]
    for x, c in ((338, "#6b3f2a"), (420, "#e8a23c")):
        o += [ell(x, 486, 26, 7, "#fff"), path(f"M{x-15},462 h30 q0,22 -15,22 q-15,0 -15,-22 z", "#fff"), ell(x, 462, 15, 4, c), path(f"M{x+14},466 q12,2 0,12", "none", 'stroke="#fff" stroke-width="3.5"')]
    o += [glass(536, 488, "#c9553f"), f'<g transform="translate(486,492)">' + path("M-22,0 q-4,-18 22,-18 q26,0 22,18 q-8,-9 -22,-9 q-14,0 -22,9 z", "#dba050") + "</g>"]
    return o


def velo():
    o = [grad("s", "#a9d7ec", "#e9f3ea"), rect(0, 0, W, H, "url(#s)"), cloud(330, 60, .9), cloud(640, 46, .7)]
    o += [house(-20, 390, 170, 270, "#e9d3b0", rows=3, cols=2, shop="BOULANGERIE", awn="#c98a3c"), house(158, 390, 150, 300, "#d8a98a", rows=3, cols=2, shop="LIVRES", awn="#3f7fb5"),
          house(316, 390, 160, 262, "#eadcc0", rows=3, cols=2, shop="FLEURS", awn="#5f9a58"), house(484, 390, 150, 294, "#cfc3b2", rows=3, cols=2, shop="CAFÉ"), house(642, 390, 150, 270, "#e6bfa0", rows=3, cols=2, shop="TABAC"), house(800, 390, 150, 300, "#e9d3b0", rows=3, cols=2, shop="PHARMACIE", awn="#5f9a58")]
    o += [rect(0, 388, W, 26, "#d8cdbb"), rect(0, 414, W, 194, "#6d727b"), rect(0, 474, W, 4, "#a9adb3"), rect(0, 486, W, 4, "#a9adb3"), rect(0, 500, W, 108, "#7b5a52"), rect(0, 500, W, 5, "#f3efe6")]
    for i in range(8):
        o.append(rect(20 + i * 120, 590, 60, 6, "#f3efe6"))
    o += [line([(300, 0), (300, 0)], "#000", 0), line([(0, 214), (912, 214)], "#50565e", 2), line([(560, 214), (580, 262), (612, 262), (632, 214)], "#50565e", 4)]
    o += [path("M352,474 v-150 q0,-56 58,-60 h470 q40,0 40,30 v180 z", "#3c8f70"), rect(352, 420, 568, 54, "#2f7359"), path("M364,404 v-76 q4,-46 46,-50 v126 z", "#cfe8ef")]
    for x in (428, 520, 690, 782):
        o.append(rect(x, 290, 82, 100, "#cfe8ef", 6))
    o += [rect(612, 284, 68, 186, "#e7efe8", 5), rect(620, 292, 24, 168, "#b9dbe4"), rect(650, 292, 24, 168, "#b9dbe4")]
    for i, x in enumerate((468, 556, 728, 824)):
        o.append(f'<g>{person(x, 398, .62, [2, 0, 1, 3][i], "kybk"[i], ["short", "long", "bun", "beard"][i], ["#c4574a", "#e0a63c", "#8a6bb0", "#4f6fa5"][i], legs=[], look=-1)}</g>')
    for x in (428, 520, 690, 782):
        o.append(rect(x, 388, 82, 34, "#3c8f70"))
    o += [rect(396, 268, 70, 17, "#22252e", 3), '<text x="431" y="281" font-family="Liberation Sans" font-weight="bold" font-size="12" fill="#ffc94d" text-anchor="middle">B GARE</text>', circ(372, 440, 8, "#fff2b8"), rect(400, 470, 80, 10, "#22252e", 4), rect(760, 470, 90, 10, "#22252e", 4)]
    o += [rect(30, 380, 8, 100, "#3f444c"), rect(20, 300, 28, 82, "#2c3037", 8), circ(34, 318, 9, "#ff5a48"), circ(34, 341, 9, "#4a4a3c"), circ(34, 364, 9, "#3a4a3e")]
    o += [path("M66,470 q-2,-34 30,-36 l30,-36 q6,-8 20,-8 h70 q14,0 22,10 l22,32 q30,4 30,38 z", "#d8604a"), path("M136,432 l22,-28 h26 v28 z M194,404 h20 q8,0 12,6 l14,22 h-46 z", "#cfe8ef"), circ(116, 472, 21, "#22252e"), circ(116, 472, 10, "#b9bec6"), circ(238, 472, 21, "#22252e"), circ(238, 472, 10, "#b9bec6"), rect(276, 446, 14, 9, "#fff2b8", 3)]
    wheel = lambda x: circ(x, 540, 46, "none", 'stroke="#22252e" stroke-width="7"') + "".join(line([(x, 540), (x + dx, 540 + dy)], "#aeb4bc", 1.5) for dx, dy in ((44, 0), (-44, 0), (0, 44), (0, -44), (31, 31), (-31, -31), (31, -31), (-31, 31)))
    o += [ell(330, 588, 150, 9, "#614740"), wheel(250), wheel(412), line([(250, 540), (308, 540), (380, 468), (296, 474), (250, 540)], "#d9a03c", 7), line([(308, 540), (290, 456)], "#d9a03c", 7), line([(412, 540), (376, 452)], "#d9a03c", 7), rect(270, 448, 42, 9, "#3a3030", 5),
          line([(376, 452), (362, 444)], "#3a3030", 7), poly([(388, 456), (440, 456), (432, 492), (396, 492)], "#c9955a")]
    helmet = path("M-29,-122 q0,-34 29,-34 q31,0 31,30 q-30,-8 -60,4 z", "#f0c33c") + line([(-18, -120), (-10, -94), (8, -90)], "#5a4a3a", 2.4)
    o += [person(294, 440, 1.16, 3, "b", "long", "#3f6fa5", "#3a4560", legs=[[(0, 4), (44, 40), (14, 92)], [(4, 4), (52, 26), (26, 72)]], la=[(26, 22), (78, 28)], ra=[(16, 26), (44, 32)], look=1, acc=helmet)]
    return o


def classe():
    o = [rect(0, 0, W, H, "#f2e6cd"), rect(0, 400, W, 208, "#c99c6c")]
    for i in range(8):
        o.append(line([(456 + (i - 3.5) * 90, 400), (456 + (i - 3.5) * 230, 608)], "#b98a5a", 2))
    o += [rect(214, 60, 470, 230, "#8a5a3a", 6), rect(226, 72, 446, 206, "#2f5d50")]
    t = lambda x, y, s, z=20, c="#f3f6ee": f'<text x="{x}" y="{y}" font-family="Liberation Serif" font-size="{z}" fill="{c}">{s}</text>'
    o += [t(250, 110, "Le passé composé", 27), line([(250, 120), (450, 120)], "#f0c33c", 3), t(250, 158, "j'ai parlé"), t(250, 190, "tu as fini"), t(250, 222, "elle est allée", 20, "#ffd9a0"), t(250, 254, "nous avons vu")]
    o += [rect(300, 284, 300, 9, "#a87446"), rect(540, 279, 24, 5, "#fff"), circ(800, 100, 34, "#fdfaf2"), circ(800, 100, 34, "none", 'stroke="#8a5a3a" stroke-width="6"'), line([(800, 100), (800, 80)], "#3a3030", 4), line([(800, 100), (815, 106)], "#3a3030", 4)]
    o += [rect(28, 70, 150, 200, "#fbf4e4", 4), rect(38, 80, 130, 180, "#a9d5e6"), circ(70, 116, 18, "#fbe9a8"), path("M38,214 q50,-34 130,-8 v54 h-130 z", "#7fb069"), rect(99, 80, 8, 180, "#fbf4e4")]
    fr = "M790,176 l22,8 l20,18 l18,8 l-6,22 l-12,12 l8,24 l-14,12 l-26,0 l-24,4 l-14,-10 l4,-30 l-18,-22 l-14,-6 l20,-10 l8,2 l2,-16 l12,2 z"
    o += [rect(716, 154, 162, 146, "#d9ecf0", 4), path(fr, "#e0a63c"), circ(794, 200, 4, "#c4473a"), t(724, 174, "France", 16, "#4a3528")]
    tie = poly([(-6, -76), (6, -76), (0, -66)], "#8e2c28") + poly([(0, -68), (8, -28), (0, -14), (-8, -28)], "#c4473a")
    o += [person(600, 340, 1.34, 0, "g", "beard", "#6f8fae", "#4a4550", la=[(-26, -6), (-58, -30)], ra=[(16, 30), (4, 50)], look=-1, face="open", acc=tie)]
    desk = lambda x, y: rect(x - 104, y, 208, 18, "#d9b07a", 4) + rect(x - 104, y + 14, 208, 8, "#a87446") + rect(x - 92, y + 20, 12, 120, "#6d727b") + rect(x + 80, y + 20, 12, 120, "#6d727b")
    o += [person(160, 520, 1.24, 2, "k", "curly", "#e0a63c", legs=[], look=1, face="smile", la=[(-14, 32), (6, 46)], ra=[(8, 32), (18, 44)]),
          person(424, 520, 1.24, 1, "k", "pony", "#c4577a", legs=[], look=1, face="open", ra=[(14, -34), (10, -84)], la=[(-10, 34), (12, 46)]),
          person(760, 520, 1.24, 3, "y", "short", "#5f9a58", legs=[], look=-1, face="down", la=[(-8, 32), (-26, 44)], ra=[(8, 32), (-22, 46)])]
    for x in (160, 424, 760):
        o += [desk(x, 484), poly([(x - 52, 486), (x + 2, 486), (x + 10, 474), (x - 42, 474)], "#fdfaf2"), rect(x + 40, 460, 34, 24, ["#4f86b5", "#8a6bb0", "#c4574a"][(x // 200) % 3], 3)]
    o += [line([(728, 478), (742, 456)], "#e0a63c", 4)]
    return o


def marche():
    o = [grad("s", "#9fd3ec", "#eef5e6"), rect(0, 0, W, H, "url(#s)"), cloud(120, 60, .8), cloud(800, 50, .8)]
    o += [house(-20, 380, 180, 250, "#e9d3b0", rows=3, cols=2), house(168, 380, 160, 290, "#d8a98a", rows=3, cols=2), house(590, 380, 160, 280, "#eadcc0", rows=3, cols=2), house(758, 380, 180, 250, "#d9b897", rows=3, cols=2)]
    o += [rect(400, 150, 120, 230, "#d9c7a8"), poly([(392, 150), (528, 150), (460, 34)], "#5d6875"), circ(460, 196, 22, "#fdfaf2"), line([(460, 196), (460, 182)], "#3a3030", 3), line([(460, 196), (470, 200)], "#3a3030", 3), path("M436,380 v-70 q24,-34 48,0 v70 z", "#6b4a33"), rect(0, 376, W, 232, "#cbb99f")]
    for i in range(12):
        for k in range(5):
            o.append(rect(-30 + i * 84 + (k % 2) * 42, 384 + k * 46, 80, 42, "#c0ad92", 5))
    o += [rect(206, 196, 9, 300, "#8a5a3a"), rect(706, 196, 9, 300, "#8a5a3a")]
    o += [person(456, 420, 1.26, 1, "k", "beard", "#f3ead6", legs=[], look=-1, face="open", la=[(-28, 20), (-62, 22)], ra=[(18, 28), (34, 48)],
                 acc=path("M-17,-70 h34 l4,76 h-42 z", "#4f8f5a") + line([(-15, -70), (-9, -88)], "#4f8f5a", 4) + line([(15, -70), (9, -88)], "#4f8f5a", 4))]
    for i in range(14):
        o.append(path(f"M{186+i*39},176 l-6,54 q19,20 39,0 l6,-54 z" if i < 7 else f"M{186+i*39},176 l6,54 q19,20 39,0 l-6,-54 z", "#4f8f5a" if i % 2 == 0 else "#f7efe2"))
    o.append(rect(180, 166, 556, 14, "#8a5a3a", 6))
    o += [poly([(190, 420), (724, 420), (752, 486), (162, 486)], "#b98457"), rect(162, 484, 590, 74, "#96633f")]
    for i in range(7):
        o.append(rect(162 + i * 86, 484, 3, 74, "#7a4f31"))
    rnd = random.Random(5)
    for i, (c, r) in enumerate([("#d5473a", 11), ("#e8893c", 0), ("#7fb04a", 11), ("#f0c33c", 11), ("#8a4a7a", 9), ("#5f9a4a", 0)]):
        x0 = 196 + i * 88
        o.append(poly([(x0 - 4, 428), (x0 + 78, 428), (x0 + 82, 482), (x0 - 10, 482)], "#8a5a3a"))
        for row in range(3):
            for k in range(4):
                x, y = x0 + 8 + k * 19 + (row % 2) * 6, 436 + row * 17
                if c == "#e8893c":
                    o += [poly([(x - 6, y - 7), (x + 6, y - 7), (x, y + 17)], c), line([(x, y - 7), (x - 3, y - 15)], "#5f9a4a", 3), line([(x, y - 7), (x + 4, y - 14)], "#5f9a4a", 3)]
                elif c == "#5f9a4a":
                    o += [circ(x, y, 12, "#8cbf63"), path(f"M{x-8},{y} q8,-10 16,0 q-8,8 -16,0", "#6fa84d")]
                else:
                    o += [circ(x, y, r, c if rnd.random() > .2 else dark(c, .92)), circ(x - 3, y - 4, 2.6, "#fff", 'opacity=".5"')]
        o += [rect(x0 + 18, 494, 44, 24, "#fdfaf2", 3), f'<text x="{x0+40}" y="511" font-family="Liberation Sans" font-weight="bold" font-size="14" fill="#8e2c28" text-anchor="middle">{["2,50 €", "1,20 €", "1,90 €", "2 €", "3,40 €", "1 €"][i]}</text>']
    basket = path("M-64,0 q26,-52 52,0", "none", 'stroke="#8a5a3a" stroke-width="5"') + path("M-70,0 h64 l-8,38 h-48 z", "#c9955a") + line([(-66, 14), (-12, 14)], "#a87446", 3) + circ(-50, -4, 9, "#d5473a") + circ(-34, -6, 9, "#7fb04a") + f'<g transform="translate(-20,-6) rotate(20)">{rect(-4, -36, 9, 40, "#d9a052", 4)}</g>'
    hat = path("M-30,-130 h60 q2,6 -4,7 h-52 q-6,-1 -4,-7 z M-22,-130 q0,-24 22,-24 q22,0 22,24 z", "#5a5048")
    o += [ell(110, 592, 70, 9, "#ae9a7e"), ell(806, 592, 70, 9, "#ae9a7e"),
          person(116, 478, 1.24, 3, "r", "long", "#4f7fa8", dress=True, look=1, ra=[(28, 12), (62, 14)], la=[(-12, 32), (-14, 62)], acc=basket, shoes="#8e2c28"),
          person(806, 474, 1.24, 0, "g", "beard", "#8c7a5c", "#4a4550", look=-1, face="smile", la=[(-26, 14), (-54, 20)], ra=[(12, 32), (18, 62)], acc=hat + line([(40, -4), (40, 96)], "#6b4a33", 5))]
    return o


def nature():
    o = [grad("s", "#cfe9d6", "#eef6dc"), rect(0, 0, W, H, "url(#s)"), circ(456, 120, 90, "#fff8cf", 'opacity=".7"')]
    for i, x in enumerate(range(-10, 940, 74)):
        o.append(tree(x, 380 - (i % 3) * 14, 1.7 + (i % 3) * .2, ["#9cc79a", "#a9cf9d", "#90be92"][i % 3], "#a08a6c"))
    o += [path("M0,350 q240,-40 470,-6 t442,-10 v274 h-912 z", "#8fbf6a"), path("M330,608 q60,-140 140,-250 h50 q-10,120 130,250 z", "#d9bf8c")]
    for x, y, s, c in ((60, 440, 2.1, "#4f8a50"), (856, 420, 2.2, "#558f55"), (700, 372, 1.5, "#5f9a58"), (238, 372, 1.5, "#639c5b")):
        o.append(tree(x, y, s, c))
    for i in range(30):
        x, y = (i * 131) % 912, 410 + (i * 67) % 190
        o.append(path(f"M{x},{y} q-4,-12 -8,-14 M{x},{y} q0,-14 1,-18 M{x},{y} q4,-12 9,-13", "none", 'stroke="#6aa04c" stroke-width="3" stroke-linecap="round"'))
    vest = lambda c="#f0c33c": path("M-25,-73 q12,-7 15,-7 l4,86 q-12,0 -20,-3 q-4,-38 1,-76 z M25,-73 q-12,-7 -15,-7 l-4,86 q12,0 20,-3 q4,-38 -1,-76 z", c) + rect(-26, -34, 18, 6, "#fdfaf2") + rect(8, -34, 18, 6, "#fdfaf2")
    glove = lambda *p: "".join(circ(x, y, 9.5, "#e8893c") for x, y in p)
    o += [ell(250, 580, 110, 11, "#77a856"), ell(470, 572, 80, 10, "#bfa574"), ell(660, 560, 60, 8, "#77a856")]
    o += [bottle(330, 580, "#7fc3dd", .95), f'<g transform="translate(150,584) rotate(80)">{bottle(0, 0, "#a5d6c4", .8)}</g>', path("M392,590 l26,-6 l4,16 l-28,6 z", "#d5473a"), rect(586, 574, 20, 28, "#c9ced6", 4), rect(586, 582, 20, 10, "#d5473a")]
    o += [f'<g transform="translate(236,470) rotate(24)">{person(0, 0, 1.24, 0, "r", "pony", "#4f86b5", "#4a4f63", legs=[], look=1, la=[(8, 34), (28, 68)], ra=[(16, 30), (40, 56)], acc=vest() + glove((6, 2), (62, -10)))}</g>']
    o.insert(-1, line([(232, 470), (262, 520), (236, 574)], "#4a4f63", 26) + line([(238, 470), (206, 524), (196, 576)], "#41465a", 26) + path("M224,586 q0,-16 14,-15 q18,2 22,15 z M184,588 q0,-16 14,-15 q18,2 22,15 z", "#5a3f30"))
    bag = path("M-66,-12 q-22,60 4,84 q34,12 62,-2 q22,-34 -6,-82 q-8,-10 -30,-10 q-22,0 -30,10 z", "#3f7fb5") + path("M-60,-8 q24,10 52,0", "none", 'stroke="#2f6594" stroke-width="4"') + path("M-50,10 q-10,30 0,52", "none", 'stroke="#7fb0d8" stroke-width="5" stroke-linecap="round"')
    o += [person(480, 464, 1.26, 2, "k", "short", "#c4574a", "#4d5a48", look=-1, la=[(-16, 26), (-28, 54)], ra=[(-4, 32), (-34, 54)], acc=vest() + bag + glove((-50, -12), (-12, -12))),
          person(662, 468, 1.06, 1, "k", "long", "#8a6bb0", "#3f4a63", look=1, face="open", ra=[(26, 8), (56, -10)], la=[(-10, 34), (-6, 62)], acc=vest() + glove((78, -76), (-28, -4)) + bottle(80, -72, "#a5d6c4", .7))]
    for x, c in ((742, "#f0c33c"), (826, "#4f8f5a")):
        o += [path(f"M{x},470 h76 l-7,112 h-62 z", c), rect(x - 5, 456, 86, 17, dark(c, .86), 6), rect(x + 26, 449, 24, 9, dark(c, .7), 4), circ(x + 12, 586, 8, "#2c3037"), circ(x + 64, 586, 8, "#2c3037")]
        o.append(path(f"M{x+38},500 l13,22 h-26 z", "none", 'stroke="#fdfaf2" stroke-width="5" stroke-linejoin="round"'))
    return o


def neige():
    o = [grad("s", "#5fb0e2", "#d6eef7"), rect(0, 0, W, H, "url(#s)"), circ(752, 78, 34, "#fff4c0"), circ(752, 78, 52, "#fff4c0", 'opacity=".35"'), cloud(180, 70, .9), cloud(560, 50, .6)]
    o += [poly([(-60, 400), (150, 110), (360, 400)], "#8ea9c4"), poly([(560, 400), (780, 130), (1000, 400)], "#8ea9c4"), poly([(150, 420), (440, 60), (740, 420)], "#7d9bba"),
          poly([(440, 60), (740, 420), (520, 420), (470, 250)], "#6c8aab"), poly([(440, 60), (526, 163), (490, 190), (462, 160), (436, 200), (404, 162), (360, 160)], "#f7fbfd"),
          poly([(150, 110), (212, 196), (182, 214), (152, 186), (122, 220), (86, 200)], "#f7fbfd"), poly([(780, 130), (842, 206), (812, 224), (782, 196), (750, 228), (716, 210)], "#f7fbfd")]
    o += [path("M0,372 q240,-60 480,-10 t432,-20 v266 h-912 z", "#e3eef5"), path("M0,430 q260,-50 520,14 t392,10 v154 h-912 z", "#f7fbfd")]
    for x, y, s in ((300, 372, .8), (352, 366, 1), (610, 380, 1.05), (668, 372, .8), (868, 384, 1.35), (814, 378, .95), (28, 420, 1.3)):
        o.append(fir(x, y, s))
    o += [rect(92, 336, 168, 96, "#a8703f"), "".join(rect(92, 348 + i * 14, 168, 2, "#8a5a3a") for i in range(6)), poly([(68, 342), (284, 342), (176, 254)], "#7a4f31"), path("M56,344 l120,-100 l120,100 l-14,10 l-106,-84 l-106,84 z", "#f7fbfd"),
          rect(108, 364, 34, 32, "#fbe08d", 2), rect(210, 364, 34, 32, "#fbe08d", 2), rect(124, 364, 3, 32, "#6b4a33"), rect(226, 364, 3, 32, "#6b4a33"), rect(160, 372, 32, 60, "#6b4a33", 3), rect(160, 290, 32, 24, "#fbe08d", 2), rect(218, 262, 18, 40, "#8d7466"), rect(214, 256, 26, 9, "#f7fbfd", 3),
          path("M228,250 q-12,-16 2,-28 q14,-12 2,-28", "none", 'stroke="#fff" stroke-width="7" opacity=".7" stroke-linecap="round"')]
    o += [line([(330, 470), (400, 520), (420, 606)], "#dbe7ef", 5), line([(690, 470), (640, 520), (560, 604)], "#dbe7ef", 5)]
    beanie = lambda c: path("M-27,-120 q-2,-34 27,-34 q31,0 28,34 z", c) + rect(-29, -126, 59, 12, "#fdfaf2", 6) + circ(0, -158, 9, "#fdfaf2")
    gog = lambda d: rect(d - 17, -122, 36, 15, "#2c3037", 7) + rect(d - 13, -119, 28, 8, "#f0a03c", 4)
    pole = lambda x, y, dx: line([(x, y), (x + dx, y + 92)], "#4a4f58", 4) + ell(x + dx * .9, y + 82, 9, 3, "#4a4f58")
    ski = lambda x, y, c, s=1: f'<g transform="translate({x},{y}) rotate({8*s})">' + path("M-78,0 h142 q16,0 22,-14 q6,16 -10,20 h-154 z" if s > 0 else "M78,0 h-142 q-16,0 -22,-14 q-6,16 10,20 h154 z", c) + "</g>"
    bend = [[(-10, 0), (14, 38), (-2, 82)], [(8, 0), (34, 36), (18, 86)]]
    bend2 = [[(-8, 0), (-34, 36), (-18, 86)], [(10, 0), (-14, 38), (2, 82)]]
    o += [ell(378, 580, 120, 9, "#d7e4ed"), ell(654, 572, 110, 9, "#d7e4ed"),
          ski(384, 574, "#e0a63c"), ski(400, 584, "#c98a2c"),
          person(368, 468, 1.18, 0, "k", "beard", "#d5473a", "#2f3f5c", legs=bend, look=1, la=[(10, 30), (44, 34)], ra=[(20, 24), (50, 22)], face="open", acc=beanie("#2f3f5c") + gog(5) + pole(24, -32, -46) + pole(74, -44, -30)),
          ski(650, 566, "#4f86b5", -1), ski(634, 576, "#3b6d98", -1),
          person(664, 466, 1.12, 3, "b", "long", "#f0c33c", "#5a4a70", legs=bend2, look=-1, la=[(-20, 24), (-50, 22)], ra=[(-10, 30), (-44, 34)], acc=beanie("#3f7fb5") + gog(-7) + pole(-72, -44, 30) + pole(-22, -32, 46))]
    rnd = random.Random(8)
    for _ in range(34):
        o.append(circ(rnd.randint(0, W), rnd.randint(440, 600), 2, "#cfe0eb"))
    return o


SCENES = dict(repas=repas, foot=foot, fete=fete, plage=plage, cafe=cafe, velo=velo, classe=classe, marche=marche, nature=nature, neige=neige)


def main(work):
    from PIL import Image
    os.makedirs(work, exist_ok=True)
    for k, f in SCENES.items():
        with open(os.path.join(work, k + ".html"), "w", encoding="utf-8") as h:
            h.write(f'<body style="margin:0"><svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">{"".join(f())}</svg>')
    js = ("const {chromium}=require('playwright');(async()=>{const b=await chromium.launch();const p=await b.newPage({viewport:{width:%d,height:%d}});"
          "for(const k of %s){await p.goto('file://%s/'+k+'.html');await p.screenshot({path:'%s/'+k+'.png'});}await b.close()})()"
          % (W, H, list(SCENES), os.path.abspath(work), os.path.abspath(work)))
    subprocess.run(["node", "-e", js], check=True)
    for k in SCENES:
        im = Image.open(os.path.join(work, k + ".png")).convert("RGB").quantize(200, dither=Image.Dither.FLOYDSTEINBERG)
        im.save(os.path.join(DATA, k + ".png"))
        print(k, os.path.getsize(os.path.join(DATA, k + ".png")) // 1024, "KB")


if __name__ == "__main__":
    main(sys.argv[1])
