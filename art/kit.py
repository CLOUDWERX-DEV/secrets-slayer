"""Brushes for the pixel art: a small canvas of palette colours, blood that drips, fire, lightning, and the VGA font."""
import gzip, math, os, subprocess, tempfile, urllib.request
import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.environ.get("ART_OUT", os.path.join(HERE, "out"))
SPRITES = os.path.join(HERE, "..", "src", "art", "sprites")
# The colours of the program itself (src/art/theme.rs), and a few to go with them.
PAL = np.array([
    (6, 3, 4), (10, 6, 7), (19, 10, 12), (33, 16, 20), (62, 14, 20), (92, 15, 24), (139, 15, 27), (196, 22, 33), (239, 43, 45),
    (255, 104, 84), (240, 138, 62), (255, 205, 110), (232, 220, 200), (168, 148, 142), (118, 96, 92), (58, 44, 46),
    (111, 95, 82), (217, 204, 180), (255, 246, 226), (160, 141, 120), (122, 90, 30), (217, 164, 65), (169, 180, 189), (228, 235, 239),
    (102, 114, 124), (222, 110, 60), (160, 72, 38), (44, 20, 60), (92, 40, 110),
], np.uint8)
VOID, PIT, CRYPT, SLAB, SCAB, CLOT, GORE, BLOOD, FRESH, HOT, EMBER, GOLD, BONE, ASH, DUST, SOOT, *_ = range(len(PAL))
STEEL, SHINE, IRON, RUST, OXIDE, DUSK, VIOLET = 22, 23, 24, 25, 26, 27, 28
HEAT = [VOID, PIT, CRYPT, SCAB, CLOT, GORE, BLOOD, FRESH, HOT, EMBER, GOLD]
SKULL = {"o": 16, "b": 17, "w": 18, "s": 19, "k": PIT, "e": FRESH, "g": 20, "y": 21, "h": SCAB, "H": CLOT, "t": STEEL, "T": SHINE, "d": IRON, "r": GORE, "R": FRESH}
FONTS = {
    "metal": "metalmania/MetalMania-Regular.ttf",
    "drip": "nosifer/Nosifer-Regular.ttf",
    "rocker": "newrocker/NewRocker-Regular.ttf",
    "black": "unifrakturcook/UnifrakturCook-Bold.ttf",
}


def font(name, size):
    path = os.path.join(tempfile.gettempdir(), "slayer-art-" + os.path.basename(FONTS[name]))
    if not os.path.exists(path):
        urllib.request.urlretrieve("https://raw.githubusercontent.com/google/fonts/main/ofl/" + FONTS[name], path)
    return ImageFont.truetype(path, size)


def letters(text, name, size):
    """A mask of a word in one of the fonts, without any smoothing."""
    f = font(name, size)
    x0, y0, x1, y1 = f.getbbox(text)
    im = Image.new("1", (x1 - x0 + 2, y1 - y0 + 2))
    d = ImageDraw.Draw(im)
    d.fontmode = "1"
    d.text((1 - x0, 1 - y0), text, 1, f)
    return np.array(im)


def _vga():
    raw = gzip.open("/usr/share/kbd/consolefonts/default8x16.psfu.gz").read()
    if raw[:2] == b"\x36\x04":
        n, size, at, table = 512 if raw[2] & 1 else 256, raw[3], 4, None
        glyphs = [np.unpackbits(np.frombuffer(raw[at + i * size: at + (i + 1) * size], np.uint8)[:, None], axis=1) for i in range(n)]
        t, codes, i = raw[at + n * size:], {}, 0
        for k in range(0, len(t) - 1, 2):
            c = t[k] | t[k + 1] << 8
            if c == 0xFFFF: i += 1
            elif c != 0xFFFE and i < n: codes.setdefault(chr(c), glyphs[i])
        return codes
    head = np.frombuffer(raw[:32], "<u4")
    at, n, size = int(head[2]), int(head[4]), int(head[5])
    glyphs = [np.unpackbits(np.frombuffer(raw[at + i * size: at + (i + 1) * size], np.uint8)[:, None], axis=1) for i in range(n)]
    codes = {}
    for i, e in enumerate(raw[at + n * size:].split(b"\xff")[:n]):
        for c in e.split(b"\xfe")[0].decode("utf8", "ignore"): codes.setdefault(c, glyphs[i])
    return codes


VGA = _vga()


class Pic:
    def __init__(s, w, h, bg=PIT):
        s.w, s.h, s.a = w, h, np.full((h, w), bg, np.uint8)

    def copy(s):
        p = Pic(s.w, s.h); p.a = s.a.copy(); return p

    def dot(s, x, y, c):
        if 0 <= x < s.w and 0 <= y < s.h: s.a[int(y), int(x)] = c

    def box(s, x, y, w, h, c):
        s.a[max(0, int(y)):max(0, int(y + h)), max(0, int(x)):max(0, int(x + w))] = c

    def stamp(s, mask, x, y, c):
        """Paints a mask. `c` is a colour, or a function of the rows and columns that gives colours."""
        h, w = mask.shape
        x, y = int(x), int(y)
        x0, y0, x1, y1 = max(0, x), max(0, y), min(s.w, x + w), min(s.h, y + h)
        if x0 >= x1 or y0 >= y1: return
        m = mask[y0 - y:y1 - y, x0 - x:x1 - x].astype(bool)
        if callable(c):
            yy, xx = np.mgrid[y0 - y:y1 - y, x0 - x:x1 - x]
            s.a[y0:y1, x0:x1][m] = c(yy, xx)[m]
        else: s.a[y0:y1, x0:x1][m] = c

    def edge(s, mask, x, y, c, r=1):
        big = np.zeros((mask.shape[0] + 2 * r, mask.shape[1] + 2 * r), bool)
        for dy in range(-r, r + 1):
            for dx in range(-r, r + 1):
                if abs(dx) + abs(dy) <= r + (r > 1): big[r + dy:r + dy + mask.shape[0], r + dx:r + dx + mask.shape[1]] |= mask.astype(bool)
        s.stamp(big, x - r, y - r, c)

    def text(s, x, y, t, c, bg=None, scale=1):
        for ch in t:
            g = VGA.get(ch, VGA.get("?"))
            if scale > 1: g = np.kron(g, np.ones((scale, scale), np.uint8))
            if bg is not None: s.box(x, y, 8 * scale, 16 * scale, bg)
            s.stamp(g, x, y, c)
            x += 8 * scale
        return x

    def mid(s, y, t, c, bg=None, scale=1):
        s.text((s.w - len(t) * 8 * scale) // 2, y, t, c, bg, scale)

    def sprite(s, name, x, y, scale=1, swap=None, eyes=1.0):
        for j, line in enumerate(open(os.path.join(SPRITES, name + ".txt")).read().splitlines()):
            for i, ch in enumerate(line):
                if ch not in SKULL: continue
                c = SKULL[ch]
                if ch == "e": c = [CLOT, GORE, BLOOD, FRESH, HOT, GOLD][min(5, int(eyes * 5.99))]
                if swap: c = swap.get(ch, c)
                s.box(x + i * scale, y + j * scale, scale, scale, c)

    def fade(s, x, y, w, h, c, down=True):
        """The ░▒▓ way of going from one colour to nothing."""
        for j in range(int(h)):
            t = j / max(1, h - 1)
            if not down: t = 1 - t
            for i in range(int(w)):
                if BAYER[(y + j) % 4, (x + i) % 4] > t: s.dot(x + i, y + j, c)


BAYER = (np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) + 0.5) / 16


def dither(value, steps):
    """Turns numbers from 0 to 1 into a list of colours, dithered. Takes arrays with rows and columns."""
    h, w = value.shape
    t = np.tile(BAYER, (h // 4 + 1, w // 4 + 1))[:h, :w]
    k = np.clip((np.clip(value, 0, 1) * (len(steps) - 1) + t).astype(int), 0, len(steps) - 1)
    return np.array(steps, np.uint8)[k]


def blood(top=HOT, mid=BLOOD, low=GORE, h=60):
    """Shading for letters: bright on top, dark below, dithered."""
    def f(yy, xx):
        v = np.clip(yy / h, 0, 1)
        k = v * 4 + BAYER[yy % 4, xx % 4]
        return np.array([top, FRESH, mid, low, CLOT], np.uint8)[np.clip(k.astype(int), 0, 4)]
    return f


def shine(base, t, slope=2, wide=5):
    """The same with a light that goes over it."""
    def f(yy, xx):
        c = base(yy, xx).copy()
        d = np.abs(xx + yy * slope - t)
        c[d < wide] = BONE
        c[(d >= wide) & (d < wide + 2)] = HOT
        return c
    return f


class Drips:
    """Blood that hangs from the lower edge of a mask and gets longer, lets go, and starts again."""
    def __init__(s, mask, rng, n, longest=22, speed=(4, 14)):
        ys = np.where(mask.any(0), mask.shape[0] - 1 - mask[::-1].argmax(0), -1)
        good = [x for x in range(1, mask.shape[1] - 1) if ys[x] >= 0 and ys[x] >= max(ys[x - 1], ys[x + 1]) and ys[x] > mask.shape[0] * 0.35]
        rng.shuffle(good)
        s.d = [(int(x), int(ys[x]), rng.uniform(5, longest), rng.uniform(0, 1), rng.random() < .35) for x in good[:n]]

    def draw(s, p, x, y, t):
        """`t` goes from 0 to 1 and fits together at the ends."""
        for dx, dy, long, phase, wide in s.d:
            u = (t + phase) % 1
            grow = min(1, u / .6)
            n = long * grow ** .7
            for k in range(int(n)):
                c = [FRESH, BLOOD, BLOOD, GORE][min(3, int(k / long * 4))]
                p.dot(x + dx, y + dy + k, c)
                if wide and k < n * .6: p.dot(x + dx + 1, y + dy + k, GORE)
            p.dot(x + dx, y + dy + int(n), HOT)
            if wide: p.box(x + dx, y + dy + int(n) - 1, 2, 2, FRESH)
            if u > .6:
                f = (u - .6) / .4
                yy = y + dy + long + 160 * f * f
                p.box(x + dx, yy, 1 + wide, 3, FRESH)
                p.dot(x + dx, yy - 1, BLOOD)


class Fire:
    """The fire from DOOM's title screen, in red."""
    def __init__(s, w, h, rng, hot=1.0):
        s.w, s.h, s.rng, s.f = w, h, rng, np.zeros((h, w))
        s.f[-1] = hot

    def step(s):
        r = s.rng.integers(0, 4, (s.h, s.w))
        up = np.roll(s.f, -1, 0)
        yy, xx = np.mgrid[0:s.h, 0:s.w]
        n = up[yy, (xx + r - 1) % s.w] - (r & 1) * (1.9 / s.h) - .3 / s.h
        n[-1] = s.f[-1]
        s.f = np.clip(n, 0, 1)

    def draw(s, p, x, y, steps=(CRYPT, SCAB, CLOT, GORE, BLOOD, FRESH, EMBER, GOLD)):
        c = dither(s.f, list(steps))
        s_m = s.f > .06
        p.stamp(s_m, x, y, lambda yy, xx: c[yy, xx])


def bolt(p, rng, x, y, end, c=SHINE, c2=FRESH):
    while y < end:
        nx, ny = x + rng.integers(-9, 10), y + rng.integers(5, 13)
        n = int(max(abs(nx - x), ny - y))
        for k in range(n):
            xx, yy = x + (nx - x) * k / n, y + (ny - y) * k / n
            p.dot(xx - 1, yy, c2); p.dot(xx + 1, yy, c2); p.dot(xx, yy, c)
        if rng.random() < .3: bolt(p, rng, nx, ny, min(end, ny + rng.integers(12, 34)), c2, CLOT)
        x, y = nx, ny


def frame(p, c=GORE, c2=CLOT):
    """A border that breaks up in the corners."""
    p.box(0, 0, p.w, 2, c); p.box(0, p.h - 2, p.w, 2, c); p.box(0, 0, 2, p.h, c); p.box(p.w - 2, 0, 2, p.h, c)
    for x, y in ((0, 0), (p.w - 24, 0), (0, p.h - 24), (p.w - 24, p.h - 24)):
        for j in range(24):
            for i in range(24):
                d = min(i if x == 0 else 23 - i, 23) + (j if y == 0 else 23 - j)
                if d < 22 and BAYER[j % 4, i % 4] > d / 22: p.dot(x + i, y + j, c2 if d > 9 else c)


def save(frames, name, fps=15, scale=3, colors=None):
    os.makedirs(OUT, exist_ok=True)
    path = os.path.join(OUT, name)
    flat = [c for rgb in PAL for c in rgb]
    ims = []
    for p in frames:
        im = Image.fromarray(np.kron(p.a, np.ones((scale, scale), np.uint8)), "P")
        im.putpalette(flat)
        ims.append(im)
    if name.endswith(".png"): ims[0].convert("RGB").save(path, optimize=True)
    else:
        ims[0].save(path, save_all=True, append_images=ims[1:], duration=[int(1000 / fps)] * len(ims) if not isinstance(fps, list) else fps, loop=0, optimize=False, disposal=1)
    print(f"{name}: {len(ims)} frames, {ims[0].size[0]}x{ims[0].size[1]}, {os.path.getsize(path) / 1e6:.2f} MB")
    return path
