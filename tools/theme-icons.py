"""Draws the themed app icons (Pixel, Neon City, C64) into assets/theme-icons.

python3 tools/theme-icons.py

Every icon is a simple shape of its own, not a brand's lettering or artwork: a play button,
an N, a smile arrow, D+, tv, four diamonds, a house, a speech ring, a glass house, a mug, a
grid of four and a plug. Run again after a change; the PNGs are kept in the repo.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageChops

OUT = Path(__file__).resolve().parent.parent / "assets" / "theme-icons"

# Every icon is drawn on a 32 unit grid as layers of filled shapes: (colour, [shapes]).
# Shapes: ("rect", x0,y0,x1,y1) ("ellipse", ...) ("poly", [(x,y)...]) ("ring", x0,y0,x1,y1,w)
# ("arc", x0,y0,x1,y1,start,end,w) ("line", [(x,y)...], w)
RED, WHITE, BLACK = (235, 40, 40), (250, 250, 250), (10, 10, 14)

def youtube():
    return [(RED, [("rect", 3, 8, 29, 24)]), (WHITE, [("poly", [(13, 11), (13, 21), (21, 16)])])]

def netflix():
    return [((229, 9, 20), [("rect", 9, 5, 13, 27), ("rect", 19, 5, 23, 27), ("poly", [(9, 5), (13, 5), (23, 27), (19, 27)])])]

def prime():
    return [((0, 168, 225), [("arc", 3, 0, 29, 24, 30, 150, 3), ("poly", [(23, 19), (29, 15), (28, 23)])]),
            (WHITE, [("poly", [(12, 5), (12, 17), (21, 11)])])]

def disney():
    return [((120, 190, 255), [("arc", 3, 4, 29, 26, 195, 345, 2)]),
            (WHITE, [("rect", 6, 13, 9, 26), ("arc", 2, 13, 17, 26, 270, 90, 3),
                     ("rect", 22, 15, 25, 25), ("rect", 19, 18, 28, 21)])]

def appletv():
    return [(WHITE, [("rect", 6, 8, 9, 24), ("rect", 3, 12, 13, 15), ("rect", 9, 21, 13, 24),
                     ("poly", [(15, 12), (19, 12), (22, 21), (25, 12), (29, 12), (24, 24), (20, 24)])])]

def kodi():
    blue = (23, 178, 231)
    d = lambda x, y, r=5: ("poly", [(x, y - r), (x + r, y), (x, y + r), (x - r, y)])
    return [(blue, [d(16, 8), d(24, 16), d(16, 24), d(8, 16)])]

def homeassistant():
    return [((65, 189, 245), [("poly", [(16, 3), (29, 15), (26, 15), (26, 28), (6, 28), (6, 15), (3, 15)])]),
            (WHITE, [("ellipse", 13, 11, 19, 17), ("rect", 15, 16, 17, 25), ("line", [(16, 21), (11, 17)], 2),
                     ("line", [(16, 22), (21, 18)], 2), ("ellipse", 9, 15, 13, 19), ("ellipse", 19, 16, 23, 20)])]

def alexa():
    return [((0, 202, 255), [("ring", 5, 4, 27, 26, 4), ("poly", [(8, 21), (12, 24), (6, 29)])])]

def glasshouse():
    return [((120, 230, 160), [("poly", [(16, 4), (29, 14), (3, 14)]), ("rect", 5, 14, 27, 28)]),
            ((20, 60, 40), [("rect", 8, 17, 15, 25), ("rect", 17, 17, 24, 25)]),
            ((120, 230, 160), [("rect", 11, 17, 12, 25), ("rect", 20, 17, 21, 25), ("rect", 8, 20, 15, 21), ("rect", 17, 20, 24, 21)])]

def homebrew():
    return [((250, 180, 40), [("rect", 7, 10, 21, 28)]), (WHITE, [("ellipse", 6, 5, 13, 12), ("ellipse", 11, 3, 18, 10), ("ellipse", 16, 5, 23, 12)]),
            ((250, 180, 40), [("ring", 18, 13, 28, 24, 3)]), ((200, 120, 20), [("rect", 10, 14, 12, 25), ("rect", 15, 14, 17, 25)])]

def lgapps():
    return [((240, 60, 100), [("rect", 5, 5, 14, 14)]), ((60, 200, 120), [("rect", 18, 5, 27, 14)]),
            ((60, 140, 250), [("rect", 5, 18, 14, 27)]), ((250, 200, 50), [("rect", 18, 18, 27, 27)])]

def hdmi():
    return [(WHITE, [("poly", [(3, 10), (29, 10), (29, 17), (25, 22), (7, 22), (3, 17)])]),
            (BLACK, [("poly", [(6, 13), (26, 13), (26, 16), (23, 19), (9, 19), (6, 16)])]),
            (WHITE, [("rect", 9, 15, 23, 16)])]

ICONS = [("YouTube", youtube), ("Netflix", netflix), ("Prime Video", prime), ("Disney+", disney), ("Apple TV", appletv),
         ("Kodi", kodi), ("Home Assistant", homeassistant), ("Alexa", alexa), ("Glasshouse", glasshouse),
         ("Homebrew", homebrew), ("LG Apps", lgapps), ("HDMI", hdmi)]


def paint(layers, size, only=None):
    """Draws the layers at `size` px, aliased; `only` draws one layer as a white mask."""
    k = size / 32
    im = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    for index, (colour, shapes) in enumerate(layers):
        if only is not None and index != only:
            continue
        col = (255, 255, 255, 255) if only is not None else colour + (255,)
        for shape in shapes:
            kind = shape[0]
            if kind == "rect":
                x0, y0, x1, y1 = (v * k for v in shape[1:])
                d.rectangle((x0, y0, max(x0, x1 - 1), max(y0, y1 - 1)), fill=col)
            elif kind == "ellipse":
                x0, y0, x1, y1 = (v * k for v in shape[1:])
                d.ellipse((x0, y0, x1 - 1, y1 - 1), fill=col)
            elif kind == "poly":
                d.polygon([(x * k, y * k) for x, y in shape[1]], fill=col)
            elif kind == "ring":
                x0, y0, x1, y1, w = (v * k for v in shape[1:])
                d.ellipse((x0, y0, x1 - 1, y1 - 1), outline=col, width=max(1, round(w)))
            elif kind == "arc":
                x0, y0, x1, y1 = (v * k for v in shape[1:5])
                d.arc((x0, y0, x1 - 1, y1 - 1), shape[5], shape[6], fill=col, width=max(1, round(shape[7] * k)))
            elif kind == "line":
                d.line([(x * k, y * k) for x, y in shape[1]], fill=col, width=max(1, round(shape[2] * k)))
    return im


def outline(im, colour):
    """A one pixel outline round the sprite, as sprites have."""
    alpha = im.split()[3]
    grown = alpha.filter(ImageFilter.MaxFilter(3))
    edge = ImageChops.subtract(grown, alpha)
    base = Image.new("RGBA", im.size, colour + (0,))
    base.putalpha(edge)
    base.alpha_composite(im)
    return base

PIXEL_SHADE = 0.72

def pixel(layers):
    im = paint(layers, 32)
    # A darker lower right edge on each shape: the 8-bit bevel.
    px = im.load()
    shaded = im.copy()
    sp = shaded.load()
    for y in range(32):
        for x in range(32):
            r, g, b, a = px[x, y]
            if a and (x + 1 >= 32 or y + 1 >= 32 or px[x + 1, y][:3] != (r, g, b) or px[x, y + 1][:3] != (r, g, b)):
                sp[x, y] = (int(r * PIXEL_SHADE), int(g * PIXEL_SHADE), int(b * PIXEL_SHADE), a)
    return outline(shaded, (18, 8, 42)).resize((224, 224), Image.NEAREST)

C64 = [(0,0,0),(255,255,255),(0x88,0x39,0x32),(0x67,0xb6,0xbd),(0x8b,0x3f,0x96),(0x55,0xa0,0x49),
       (0x40,0x31,0x8d),(0xbf,0xce,0x72),(0x8b,0x54,0x29),(0x57,0x42,0),(0xb8,0x69,0x62),(0x50,0x50,0x50),
       (0x78,0x78,0x78),(0x94,0xe0,0x89),(0x78,0x69,0xc4),(0x9f,0x9f,0x9f)]

def c64(layers):
    # A hires sprite: 24 x 24 pixels, every colour one of the sixteen.
    im = paint(layers, 24)
    px = im.load()
    for y in range(24):
        for x in range(24):
            r, g, b, a = px[x, y]
            if a and (r, g, b) == BLACK:
                px[x, y] = (0, 0, 0, 255)
            elif a:
                best = min(C64[1:], key=lambda c: sum((c[i] - (r, g, b)[i]) ** 2 for i in range(3)))
                if best == C64[6]:  # the screen's own blue would vanish
                    best = C64[14]
                px[x, y] = best + (255,)
    return outline(im, (0, 0, 0)).resize((216, 216), Image.NEAREST)

def neonize(colour):
    h = max(colour)
    if h < 40:
        return (0, 240, 255)
    r, g, b = (v / h for v in colour)
    if min(colour) > 200:  # white tubes glow pale cyan
        return (225, 250, 255)
    return tuple(int(255 * min(1, v * 1.1)) for v in (r, g, b))

def neon(layers):
    """Neon tubes round every shape, with filled surfaces: the base shapes deep and glassy,
    lighter at the top, the details on them bright, so each icon is easy to recognise."""
    size = 224
    res = Image.new("RGBA", (size + 40, size + 40), (0, 0, 0, 0))
    fade = Image.linear_gradient("L").resize(res.size).point(lambda v: 255 - v)
    for index, (colour, _) in enumerate(layers):
        mask = paint(layers, size, only=index).split()[3]
        m = Image.new("L", res.size, 0)
        m.paste(mask, (20, 20))
        if colour == BLACK:
            res.paste(Image.new("RGBA", res.size, (12, 6, 24, 255)), (0, 0), m)
            continue
        glow_colour = neonize(colour)
        on_top = index > 0
        dark = tuple(int(v * (0.85 if on_top else 0.42)) for v in glow_colour)
        light = tuple(min(255, int(v * (1.0 if on_top else 0.7))) for v in glow_colour)
        fill = Image.composite(Image.new("RGBA", res.size, light + (255,)),
                               Image.new("RGBA", res.size, dark + (255,)), fade)
        res.paste(fill, (0, 0), m)
        edge = ImageChops.subtract(m, m.filter(ImageFilter.MinFilter(7)))
        glow = edge.filter(ImageFilter.GaussianBlur(8)).point(lambda v: min(255, v * 2))
        halo = Image.new("RGBA", res.size, (0, 0, 0, 0))
        halo.paste(Image.new("RGBA", res.size, glow_colour + (255,)), (0, 0), glow)
        res = Image.alpha_composite(halo, res)
        core = edge.filter(ImageFilter.GaussianBlur(1))
        res.paste(Image.new("RGBA", res.size, tuple(min(255, v + 120) for v in glow_colour) + (255,)), (0, 0), core)
    return res

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for _, draw in ICONS:
        layers = draw()
        pixel(layers).save(OUT / f"pixel-{draw.__name__}.png", optimize=True)
        neon(layers).save(OUT / f"neon-{draw.__name__}.png", optimize=True)
        c64(layers).save(OUT / f"c64-{draw.__name__}.png", optimize=True)


if __name__ == "__main__":
    main()
