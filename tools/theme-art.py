"""Draw the theme backgrounds (Pixel, Neon City, C64) as SVG into assets/wallpapers.

Every picture is drawn here from code, no outside artwork. Run: python3 tools/theme-art.py
"""
import math
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "assets" / "wallpapers"
W, H = 1920, 1080


class Rng:
    """The mockups' small deterministic generator, so pictures never change between builds."""

    def __init__(self, seed):
        self.seed = seed

    def __call__(self):
        self.seed = (self.seed * 9301 + 49297) % 233280
        return self.seed / 233280


def mix(a, b, t):
    pa = [int(a[i:i + 2], 16) for i in (1, 3, 5)]
    pb = [int(b[i:i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{round(x + (y - x) * t):02x}" for x, y in zip(pa, pb))


def svg(name, body, defs=""):
    text = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" '
            f'viewBox="0 0 {W} {H}" shape-rendering="crispEdges"><defs>{defs}</defs>'
            + "".join(body) + "</svg>")
    (OUT / f"{name}.svg").write_text(text, encoding="utf8")


def rect(x, y, w, h, c, o=None):
    opacity = f' opacity="{o}"' if o is not None else ""
    return f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}" fill="{c}"{opacity}/>'


def pixel_dusk():
    s = 2  # the mockup was drawn at half size
    r = []
    sky = ["#2b1055", "#3d1466", "#561a72", "#74207a", "#94307c",
           "#b8447a", "#d95f72", "#ee7d66", "#f99e5e", "#ffbf5c"]
    for i, c in enumerate(sky):
        r.append(rect(0, i * 32 * s, W, 32 * s, c))
    rnd = Rng(7)
    for _ in range(26):
        r.append(rect(math.floor(rnd() * 120) * 8 * s, math.floor(rnd() * 16) * 8 * s, 4 * s, 4 * s, "#fff6d8"))
    cx, cy, rad = 520, 296, 72
    for dy in range(-rad, rad, 8):
        hw = math.floor(math.sqrt(rad * rad - (dy + 4) ** 2) / 8) * 8
        r.append(rect((cx - hw) * s, (cy + dy) * s, hw * 2 * s, 8 * s, "#ff7b54" if dy > 24 else "#ffd23f"))
    for layer, (base, c) in enumerate([(208, "#4a1f6e"), (248, "#33175a"), (300, "#1f0f40")]):
        for x in range(120):
            h = base + round((math.sin(x / (7 - layer * 1.5) + layer * 2) * 34 + math.sin(x / 3.1 + layer) * 12) / 8) * 8
            r.append(rect(x * 8 * s, (540 - h) * s, 8 * s, h * s, c))
    for tx, ty in [(36, 410), (120, 430), (690, 420), (760, 404), (860, 426), (920, 414)]:
        for row in range(8):
            hw = 4 + row * 4
            r.append(rect((tx - hw) * s, (ty + row * 8) * s, hw * 2 * s, 8 * s, "#120a2a"))
    r.append(rect(0, 470 * s, W, 70 * s, "#120a2a"))
    svg("pixel-dusk", r)


def pixel_lake():
    cell = 40
    r = []
    horizon = 17
    for cy in range(27):
        for cx in range(48):
            ridge = 11 + round(math.sin(cx / 4.2) * 2.2 + math.sin(cx / 1.7) * 0.8)
            ridge2 = 14 + round(math.sin(cx / 3 + 2) * 1.5)
            moon = math.hypot(cx - 34, cy - 5) < 2.6
            glow = math.hypot(cx - 34, cy - 5) < 4.5
            if cy < horizon:
                if moon:
                    c = "#fff3c4"
                elif cy >= ridge2:
                    c = "#101a3a"
                elif cy >= ridge:
                    c = "#1c2a55"
                elif glow:
                    c = "#3b4f8f"
                else:
                    c = mix("#0c1430", "#5b4b8a", cy / horizon)
                if not moon and cy < 9 and (cx * 13 + cy * 7) % 23 == 0:
                    c = "#cfd8ff"
            else:
                ry = 2 * horizon - cy - 1
                wave = (cx + cy) % 3 == 0
                if abs(cx - 34) <= 1 + (cy - horizon) % 2 and cy < 25:
                    c = "#c9b98a" if wave else "#fff3c4"
                elif ry >= ridge2:
                    c = "#0a1330"
                elif ry >= ridge:
                    c = "#16224a"
                else:
                    c = mix("#2b2f66", "#0c1430", (cy - horizon) / 10)
                if wave and c != "#fff3c4":
                    c = mix(c, "#000000", 0.2)
            if cy >= 23 and (cx < 9 or cx > 42):
                c = "#070d22"
            if (cx, cy) in ((12, 20), (6, 15), (40, 19)):
                c = "#ffd23f"
            r.append(rect(cx * cell, cy * cell, cell, cell, c))
    svg("pixel-lake", r)


def neon_city():
    s = 2
    defs = ('<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#07040f"/>'
            '<stop offset="0.6" stop-color="#2a0b3d"/><stop offset="1" stop-color="#5a0f4a"/></linearGradient>')
    r = ['<rect x="0" y="0" width="1920" height="1080" fill="url(#sky)"/>']
    rnd = Rng(3)
    for layer, (scale, c, o) in enumerate([(0.55, "#1a0f2e", 0.9), (0.8, "#0f0a1c", 1)]):
        x = -10
        while x < 960:
            w = 30 + math.floor(rnd() * 60)
            h = math.floor((120 + rnd() * 240) * scale) + layer * 40
            r.append(rect(x * s, (540 - h) * s, w * s, h * s, c, o))
            wy = 540 - h + 10
            while wy < 520:
                wx = x + 6
                while wx < x + w - 6:
                    if rnd() < (0.18 if layer else 0.1):
                        colour = ["#fcee0a", "#00f0ff", "#ff2a6d", "#ffb86b"][math.floor(rnd() * 4)]
                        r.append(rect(wx * s, wy * s, 4 * s, 5 * s, colour, 0.85 if layer else 0.45))
                    wx += 10
                wy += 12
            if layer and rnd() < 0.3:
                r.append(rect((x + 6) * s, (540 - h + 20) * s, 6 * s, 60 * s, "#ff2a6d" if rnd() < 0.5 else "#00f0ff", 0.9))
            x += w + math.floor(rnd() * 8)
    for _ in range(90):
        r.append(rect(math.floor(rnd() * 960) * s, math.floor(rnd() * 540) * s, 1 * s, (14 + math.floor(rnd() * 22)) * s, "#9fe8ff", 0.35))
    r.append(rect(0, 380 * s, W, 2 * s, "#00f0ff", 0.25))
    svg("neon-city", r, defs)


def neon_alley():
    defs = ('<linearGradient id="street" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#14071f"/>'
            '<stop offset="1" stop-color="#3b0d3a"/></linearGradient>'
            '<radialGradient id="glow" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#ff2a6d" stop-opacity="0.55"/>'
            '<stop offset="1" stop-color="#ff2a6d" stop-opacity="0"/></radialGradient>')
    r = ['<g transform="scale(2)">',
         '<rect x="0" y="0" width="960" height="540" fill="url(#street)"/>',
         '<polygon points="0,0 330,170 330,400 0,540" fill="#120a1e"/>',
         '<polygon points="960,0 630,170 630,400 960,540" fill="#0e0818"/>',
         '<polygon points="0,540 330,400 630,400 960,540" fill="#1c0b26"/>',
         '<ellipse cx="240" cy="250" rx="180" ry="140" fill="url(#glow)"/>']
    rnd = Rng(5)
    for i in range(14):
        r.append(rect(40 + (i % 3) * 30, 190 + i * 15, 60 + (i % 4) * 20, 6, "#00f0ff" if i % 2 else "#ff2a6d", 0.35))
    r.append(rect(150, 112, 280, 52, "#ff2a6d", 0.12))
    # Neon sign boards: bars of light, no lettering.
    for i in range(6):
        r.append(rect(172 + i * 42, 124, 30, 28, "#ff2a6d", 0.85))
    r.append(rect(760, 96, 34, 170, "#00f0ff", 0.14))
    for i in range(6):
        r.append(rect(768, 106 + i * 26, 18, 16, "#00f0ff", 0.8))
    for i in range(12):
        r.append(rect(640 + i * 24, 200 + (i % 3) * 40, 14, 10, "#fcee0a", 0.5))
    for y, h in ((340, 6), (356, 3)):
        r.append(rect(330, y, 300, h, "#ff2a6d", 0.5))
    for _ in range(40):
        x = 330 + math.floor(rnd() * 300)
        r.append(rect(x, 404 + math.floor(rnd() * 120), 3 + math.floor(rnd() * 30), 2, "#ff2a6d" if rnd() < 0.5 else "#00f0ff", 0.45))
    r.append('<path d="M470 330 q 26 -30 52 0 z" fill="#fcee0a"/>')
    r.append(rect(494, 330, 4, 30, "#fcee0a"))
    r.append(rect(486, 340, 18, 58, "#06030d"))
    for _ in range(120):
        r.append(rect(math.floor(rnd() * 960), math.floor(rnd() * 540), 1, 12 + math.floor(rnd() * 26), "#c8f4ff", 0.3))
    r.append("</g>")
    svg("neon-alley", r, defs)


def c64_land():
    c = dict(blk="#000000", wht="#ffffff", red="#883932", cyn="#67b6bd", pur="#8b3f96", grn="#55a049",
             blu="#40318d", yel="#bfce72", orn="#8b5429", brn="#574200", lrd="#b86962", dgy="#505050",
             gry="#787878", lgn="#94e089", lbl="#7869c4", lgy="#9f9f9f")
    r = []
    cw, ch = 24, 12  # wide pixels: 80 × 90
    cols, rows = W // cw, H // ch
    for cy in range(rows):
        for cx in range(cols):
            u, v = cx / cols * 53, cy / rows * 46
            ridge = 22 + round(math.sin(u / 5) * 4 + math.sin(u / 2.2) * 1.5)
            sun = math.hypot((u - 38) * 0.9, v - 12)
            dith = (cx + cy) % 2 == 0
            if sun < 4:
                col = c["yel"]
            elif sun < 5.5:
                col = c["yel"] if dith else c["orn"]
            elif v < 30 and v >= ridge:
                col = c["brn"] if v > ridge + 3 else (c["brn"] if dith else c["gry"])
            elif v < 30:
                t = v / 30
                col = (c["blu"] if t < 0.3 else (c["blu"] if dith else c["lbl"]) if t < 0.45 else c["lbl"] if t < 0.6
                       else (c["lbl"] if dith else c["pur"]) if t < 0.72 else c["lrd"] if t < 0.85
                       else (c["lrd"] if dith else c["orn"]))
            elif v < 33:
                col = c["grn"] if dith else c["lgn"]
            else:
                refl = abs(u - 38) < 3 - (v - 33) / 8
                col = (c["yel"] if dith else c["lbl"]) if refl else (
                    c["cyn"] if (cx + cy * 3) % 7 == 0 else (c["blu"] if cy % 3 else c["lbl"]))
            r.append(rect(cx * cw, cy * ch, cw, ch, col))
    svg("c64-land", r)


def grid(name, cw, ch, paint):
    """Paints a picture cell by cell; runs of one colour in a row become one rectangle."""
    cols, rows = math.ceil(W / cw), math.ceil(H / ch)
    r = []
    for cy in range(rows):
        run, start = None, 0
        for cx in range(cols + 1):
            col = paint(cx, cy, cols, rows) if cx < cols else None
            if col != run:
                if run is not None:
                    r.append(rect(start * cw, cy * ch, (cx - start) * cw, ch, run))
                run, start = col, cx
    svg(name, r)


def bands(stops, t):
    """A colour from a list of bands, top to bottom, with a 2×2 dither between them."""
    t = min(max(t, 0), 0.9999) * (len(stops) - 1)
    return stops[int(t)], stops[min(int(t) + 1, len(stops) - 1)], t - int(t)


def dith(cx, cy, a, b, t):
    """Clean bands; only the seam between two is dithered, as in old games."""
    if t < 0.62:
        return a
    if t > 0.88:
        return b
    return b if (cx + cy) % 2 == 0 else a


def hill(cx, base, amp, f1, f2, phase=0):
    return base + round(math.sin(cx / f1 + phase) * amp + math.sin(cx / f2 + phase * 2) * amp * 0.4)


def tree_at(cx, cy, tx, ty, size, leaf, trunk, light=None):
    """A round pixel tree with its trunk; returns a colour or None."""
    dx, dy = cx - tx, cy - ty
    if abs(dx) <= max(1, size // 4) and 0 <= dy <= size:
        return trunk if dy > size // 3 else None
    d = math.hypot(dx, (dy + size * 0.55) * 1.1)
    if d < size * 0.75:
        if light and dx < 0 and dy + size * 0.55 < -size * 0.15:
            return light
        return leaf
    return None


def pixel_morning():
    sky = ["#7ec8f0", "#9fd8f2", "#c4e6ee", "#f2ecd0", "#ffe3a8"]
    def paint(cx, cy, cols, rows):
        sun = math.hypot(cx - 22, cy - 12)
        for x0, y0, w in ((40, 9, 14), (78, 15, 18), (96, 6, 10)):
            if y0 <= cy <= y0 + 2 and x0 - (2 - (cy - y0)) * 2 <= cx <= x0 + w + (cy - y0) * 2:
                return "#ffffff" if cy < y0 + 2 else "#e2f2fb"
        if sun < 4.5:
            return "#fff3b0"
        if sun < 6:
            return "#ffe28a"
        h3 = hill(cx, 46, 3, 9, 4, 1)
        h2 = hill(cx, 52, 2.5, 7, 3, 3)
        h1 = hill(cx, 58, 2, 11, 5, 5)
        for tx, ty in ((14, 57), (30, 55), (88, 56), (104, 58)):
            t = tree_at(cx, cy, tx, ty, 6, "#3f8f3a", "#6b4426", "#63b04a")
            if t:
                return t
        if cy >= h1:
            return "#4f9e3c" if (cx + cy) % 7 else "#7cc25a"
        if cy >= h2:
            return "#6fb554"
        if cy >= h3:
            return "#9bcf8a"
        a, b, t = bands(sky, cy / 46)
        return dith(cx, cy, a, b, t)
    grid("pixel-morning", 16, 16, paint)


def pixel_night():
    def paint(cx, cy, cols, rows):
        moon = math.hypot(cx - 92, cy - 13)
        if moon < 6 and math.hypot(cx - 95, cy - 11) >= 5:
            return "#fff6d0"
        if moon < 9:
            return "#26305e"
        h2 = hill(cx, 48, 4, 8, 3, 2)
        h1 = hill(cx, 55, 2, 13, 5, 4)
        for hx in (18, 26, 70):
            if hx <= cx < hx + 6 and h1 - 6 <= cy < h1:
                top = h1 - 6
                if cy < top + 2 and abs(cx - hx - 2.5) > (cy - top) * 1.5 + 0.5:
                    break
                if cy == top + 3 and cx in (hx + 1, hx + 4):
                    return "#ffd23f"
                return "#2a1e3e"
        if cy >= h1:
            return "#120e26"
        if cy >= h2:
            return "#1b1a3e"
        if (cx * 31 + cy * 17) % 53 == 0 and cy < 40:
            return "#ffffff" if (cx + cy) % 3 else "#9fb4ff"
        a, b, t = bands(["#070a1e", "#0f1638", "#1d2452", "#30306a"], cy / 48)
        return dith(cx, cy, a, b, t)
    grid("pixel-night", 16, 16, paint)


def neon_sky(name, stops, sun, skyline, windows, extra=None):
    """A neon skyline over a coloured sky: stops top to bottom, sun (x, y, r, colours) or None."""
    s = 2
    defs = '<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">' + "".join(
        f'<stop offset="{i / (len(stops) - 1):g}" stop-color="{c}"/>' for i, c in enumerate(stops)) + "</linearGradient>"
    r = ['<rect x="0" y="0" width="1920" height="1080" fill="url(#sky)"/>']
    if sun:
        x, y, rad, (top, bottom) = sun
        for i, dy in enumerate(range(-rad, rad, 6)):
            hw = math.sqrt(max(rad * rad - (dy + 3) ** 2, 0))
            gap = 1 + i // 3 if dy > 0 else 0
            r.append(rect((x - hw) * s, (y + dy + gap) * s, hw * 2 * s, (6 - gap) * s, mix(top, bottom, (dy + rad) / (2 * rad))))
    rnd = Rng(11)
    for layer, (scale, colour) in enumerate(skyline):
        x = -10
        while x < 960:
            w = 26 + math.floor(rnd() * 56)
            h = math.floor((110 + rnd() * 230) * scale) + layer * 36
            r.append(rect(x * s, (540 - h) * s, w * s, h * s, colour))
            wy = 540 - h + 10
            while wy < 520:
                wx = x + 6
                while wx < x + w - 6:
                    if rnd() < (0.2 if layer else 0.1):
                        r.append(rect(wx * s, wy * s, 4 * s, 5 * s, windows[math.floor(rnd() * len(windows))], 0.85 if layer else 0.45))
                    wx += 10
                wy += 12
            if layer and rnd() < 0.35:
                r.append(rect((x + 6) * s, (540 - h + 20) * s, 6 * s, 60 * s, windows[math.floor(rnd() * len(windows))], 0.9))
            x += w + math.floor(rnd() * 8)
    if extra:
        r += extra(rnd, s)
    svg(name, r, defs)


def neon_sunrise():
    neon_sky("neon-sunrise", ["#1a0b3d", "#6a1b6e", "#e8457a", "#ff9e5e", "#ffd27a"],
             (480, 300, 120, ("#fff07a", "#ff4f8b")),
             [(0.6, "#4a1450"), (0.85, "#2a0a35")], ["#fcee0a", "#00f0ff", "#ff2a6d", "#ffffff"])


def neon_frost():
    def snow(rnd, s):
        return [rect(math.floor(rnd() * 960) * s, math.floor(rnd() * 540) * s, 2 * s, 2 * s, "#e8fbff", 0.7)
                for _ in range(260)] + [rect(0, 528 * s, W, 12 * s, "#cfeefc", 0.9)]
    neon_sky("neon-frost", ["#030a1c", "#0b2347", "#14507a", "#3aa0c8"], None,
             [(0.6, "#0c2a4a"), (0.85, "#071a30")], ["#00f0ff", "#9fe8ff", "#ffffff", "#5c8cff"], snow)


def neon_market():
    def stalls(rnd, s):
        r = []
        for i in range(9):
            x = i * 110 - 20
            colour = ["#ff2a6d", "#fcee0a", "#ff8a3d", "#00f0ff"][i % 4]
            r.append(rect(x * s, 430 * s, 96 * s, 110 * s, "#140818"))
            for k in range(6):
                r.append(rect((x + k * 16) * s, 418 * s, 16 * s, 16 * s, colour if k % 2 else "#2a0f2e"))
            r.append(rect((x + 8) * s, 452 * s, 80 * s, 6 * s, colour, 0.7))
        for i in range(40):
            x = 10 + i * 24
            y = 380 + round(math.sin(i / 2) * 10)
            r.append(rect(x * s, y * s, 10 * s, 12 * s, ["#ff4f3d", "#ffb13d", "#ff2a6d"][i % 3]))
            r.append(rect((x - 2) * s, (y - 2) * s, 14 * s, 16 * s, "#ffb13d", 0.18))
        r.append(rect(0, (y - 8) * s, W, 1 * s, "#3b1a2a"))
        return r
    neon_sky("neon-market", ["#12040f", "#3d0b24", "#7a1e2a", "#c4502a"], None,
             [(0.55, "#2e0d26"), (0.8, "#1c0818")], ["#ffb13d", "#ff2a6d", "#fcee0a", "#ff8a3d"], stalls)


C64 = dict(blk="#000000", wht="#ffffff", red="#883932", cyn="#67b6bd", pur="#8b3f96", grn="#55a049",
           blu="#40318d", yel="#bfce72", orn="#8b5429", brn="#574200", lrd="#b86962", dgy="#505050",
           gry="#787878", lgn="#94e089", lbl="#7869c4", lgy="#9f9f9f")


def c64_night():
    c = C64
    def paint(cx, cy, cols, rows):
        u, v = cx / cols * 53, cy / rows * 46
        d = (cx + cy) % 2 == 0
        moon = math.hypot((u - 14) * 1.3, v - 10)
        if moon < 4:
            return c["wht"] if math.hypot((u - 15.2) * 1.3, v - 8.8) > 3.2 else c["blk"]
        ridge = 30 + round(math.sin(u / 4) * 3 + math.sin(u / 1.8) * 1.2)
        if v >= ridge + 6:
            return c["dgy"] if d else c["blk"]
        if v >= ridge:
            if 30 < u < 34 and v < ridge + 3:
                return c["yel"] if (cx % 3 == 1 and cy % 4 == 1) else c["dgy"]
            return c["brn"] if d else c["dgy"]
        if (cx * 7 + cy * 13) % 61 == 0:
            return c["wht"] if cy % 2 else c["lgy"]
        t = v / 30
        return c["blk"] if t < 0.45 else (c["blk"] if d else c["blu"]) if t < 0.7 else c["blu"] if t < 0.9 else (c["blu"] if d else c["pur"])
    grid("c64-night", 24, 12, paint)


def c64_sea():
    c = C64
    def paint(cx, cy, cols, rows):
        u, v = cx / cols * 53, cy / rows * 46
        d = (cx + cy) % 2 == 0
        sun = math.hypot((u - 40) * 1.3, v - 10)
        if sun < 4:
            return c["yel"]
        if sun < 5:
            return c["yel"] if d else c["wht"]
        bx, by = u - 16, v - 22
        if 0 <= by < 6 and 0 <= bx < 4 - by * 0.5 and bx >= 0:
            return c["wht"]
        if 6 <= by < 7.5 and -2 + (by - 6) <= bx < 6 - (by - 6):
            return c["red"]
        if v < 28:
            t = v / 28
            return c["cyn"] if t < 0.4 else (c["cyn"] if d else c["lgy"]) if t < 0.65 else c["lgy"] if t < 0.85 else (c["lgy"] if d else c["wht"])
        if v < 30 and u > 44:
            return c["grn"] if d else c["dgy"]
        wave = (cx + cy * 3) % 9 == 0 or (cy % 4 == 0 and (cx // 3) % 3 == 0)
        refl = abs(u - 40) < 2.5 - (v - 28) / 10
        if refl:
            return c["yel"] if d else c["cyn"]
        return c["wht"] if wave else (c["lbl"] if v < 36 else c["blu"])
    grid("c64-sea", 24, 12, paint)


def farm(name, sky, hills, ground, rows_col, sun, lights, trees, barn=True, flowers=None):
    def paint(cx, cy, cols, rows):
        sx, sy, sr, sc = sun
        if sr and math.hypot(cx - sx, cy - sy) < sr:
            return sc
        for tx, ty, size in trees:
            t = tree_at(cx, cy, tx, ty, size, *trees_col)
            if t:
                if getattr(farm, "fruit", None) and t == trees_col[0] and (cx * 5 + cy * 3) % 7 == 0:
                    return farm.fruit
                return t
        if barn:
            bx, by = 84, 40
            if bx <= cx < bx + 16 and by - 6 <= cy < by + 10:
                top = by - 6
                if cy < by and abs(cx - bx - 7.5) > (cy - top) * 1.4 + 0.5:
                    pass
                else:
                    if cy < by:
                        return "#7a2b23"
                    if bx + 6 <= cx < bx + 10 and cy >= by + 4:
                        return "#3a1c14" if not lights else "#ffd27a"
                    if cy == by + 1 and cx in (bx + 2, bx + 13):
                        return lights or "#f4e8c8"
                    return "#b8402f" if cx % 3 else "#9a3426"
        if cy == 49 and cx % 3 != 0 and not 84 <= cx < 100:
            return "#a07040"
        if cy == 48 and cx % 3 == 1:
            return "#a07040"
        h2 = hill(cx, 36, 2.5, 9, 4, 1)
        if cy >= 50:
            if flowers and (cx * 7 + cy * 11) % 23 == 0:
                return flowers[(cx + cy) % len(flowers)]
            if 56 <= cy and (cx + (cy - 56) // 2) % 6 < 2 and cx < 70:
                return rows_col
            return ground[(cx // 2 + cy) % len(ground)] if (cx + cy) % 5 == 0 else ground[0]
        if cy >= h2:
            return hills[1] if cy >= 44 else hills[0]
        a, b, t = bands(sky, cy / 36)
        return dith(cx, cy, a, b, t)
    trees_col = farm.trees
    grid(name, 16, 16, paint)


def farm_morning():
    farm.trees = ("#3f8f3a", "#6b4426", "#63b04a")
    farm.fruit = None
    farm("farm-morning", ["#8fd3f4", "#b9e4f2", "#e6f0d8", "#fff1c4"], ("#8cc46a", "#5f9e46"),
         ["#6aa84f", "#7fbf5c", "#5a9a44"], "#8a5a2e", (24, 10, 4, "#fff3b0"), None,
         [(8, 48, 7), (20, 46, 6), (110, 47, 7), (72, 46, 5)])


def farm_orchard():
    farm.trees = ("#3f8f3a", "#6b4426", "#63b04a")
    farm.fruit = "#e04a3a"
    farm("farm-orchard", ["#a6dcf6", "#cdeaf2", "#eef4dc"], ("#9ad07a", "#6aac4e"),
         ["#74b553", "#86c862", "#65a84a"], "#74b553", (100, 8, 0, None), None,
         [(10, 52, 7), (26, 54, 7), (42, 52, 7), (58, 54, 7), (74, 52, 7), (104, 54, 7), (116, 52, 6)],
         barn=False, flowers=["#ffd23f", "#ffffff", "#f28ab2"])


def farm_evening():
    farm.trees = ("#2c4a2a", "#3a2618", None)
    farm.fruit = None
    farm("farm-evening", ["#2b2a5c", "#8a3f6e", "#e2715a", "#ffb35c"], ("#5a6a3a", "#3f4f2c"),
         ["#4f6a30", "#6a7a38", "#3e5626"], "#c99a3c", (30, 32, 5, "#ffd27a"), "#ffd27a",
         [(8, 48, 7), (114, 47, 7)], flowers=["#fff6a0"])


if __name__ == "__main__":
    pixel_dusk()
    pixel_lake()
    neon_city()
    neon_alley()
    c64_land()
    for draw in (pixel_morning, pixel_night, neon_sunrise, neon_frost, neon_market, c64_night, c64_sea,
                 farm_morning, farm_orchard, farm_evening):
        draw()
    print("Theme backgrounds written to", OUT)
