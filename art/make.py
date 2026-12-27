#!/usr/bin/env python3
"""Draws the pixel art for the README and the post.

    art/make.py             everything
    art/make.py cover duel  only those

Needs numpy, Pillow and the kernel's console fonts. The letters come from Google Fonts (all under the Open Font License) and
are downloaded once. The numbers come from numbers.json, which is the last line of scripts/bench.py. Files land in art/out,
or in $ART_OUT.
"""
import json, sys
from kit import *

N = json.load(open(os.path.join(HERE, "numbers.json")))
SCAN = {k: v["wall"] for k, v in N["scan"].items()}
HUNT = {k: v["wall"] for k, v in N["hunt"].items()}
# The first Blood version that worked, measured the same way.
FIRST = 10.81


def pool(p, y, t, rng_seed=3):
    """A lake of blood with rings on it."""
    yy, xx = np.mgrid[0:p.h - y, 0:p.w]
    d = (yy + 1) / (p.h - y)
    wave = np.sin(xx * .11 / (d + .25) + 2 * math.pi * t) * np.sin(yy * .9 / (d * 1.5 + .4) - 2 * math.pi * t * 2)
    v = .28 + d * .3 + wave * .22
    c = dither(v, [VOID, CRYPT, SCAB, CLOT, GORE, BLOOD, FRESH])
    p.a[y:, :] = c


def sky(p, h, seed=1):
    rng = np.random.default_rng(seed)
    yy, xx = np.mgrid[0:h, 0:p.w]
    v = (yy / h) ** 2 * .8 + .06 * np.sin(xx * .05 + yy * .09) + .05 * np.sin(xx * .021 - yy * .2)
    p.a[:h] = dither(np.clip(v, 0, 1), [VOID, PIT, CRYPT, SCAB, CLOT, GORE])
    for _ in range(40): p.dot(rng.integers(0, p.w), rng.integers(0, h // 2), rng.choice([DUST, ASH, CLOT]))


def logo(p, y, t, rng, size=62, gap=2, top="SECRETS", low="SLAYER", drips=None):
    a, b = letters(top, "metal", size), letters(low, "metal", size)
    for i, m in enumerate((a, b)):
        x, yy = (p.w - m.shape[1]) // 2, y + i * (a.shape[0] + gap - 8)
        p.edge(m, x, yy, VOID, 3); p.edge(m, x, yy, CLOT, 1)
        p.stamp(m, x, yy, shine(blood(h=m.shape[0]), t * (m.shape[1] + 260) - 60 - i * 20))
        if drips: drips[i].draw(p, x, yy, t)
    return a, b


def cover():
    W, H, F = 400, 210, 36
    rng = np.random.default_rng(66)
    fire = Fire(W, 60, rng, .95)
    for _ in range(80): fire.step()
    a, b = letters("SECRETS", "metal", 66), letters("SLAYER", "metal", 66)
    drips = [Drips(a, rng, 5, 12), Drips(b, rng, 13, 24)]
    out = []
    for f in range(F):
        t = f / F
        p = Pic(W, H)
        sky(p, H - 28)
        flash = f in (5, 6, 8, 23)
        if flash:
            r = np.random.default_rng(f // 4 + 9)
            for x in (52, 352): bolt(p, r, x + int(r.integers(-20, 20)), 0, 120)
        fire.step(); fire.draw(p, 0, H - 80)
        pool(p, H - 24, t)
        for x, s in ((6, 3), (W - 87, 3)): p.sprite("skull", x, 22, s, eyes=.5 + .5 * math.sin(2 * math.pi * t * 2))
        logo(p, 26, t, rng, 66, drips=drips)
        p.box(0, H - 40, W, 17, VOID)
        p.mid(H - 39, "░▒▓ REWRITTEN IN BLOOD ▓▒░", BONE if f % 18 < 14 else HOT)
        frame(p)
        out.append(p)
    save(out, "cover.gif", 14)
    save([out[12]], "cover.png")


def poison():
    """Pick your poison: two bottles."""
    W, H, F = 400, 200, 30
    out = []
    rng = np.random.default_rng(4)
    bubbles = [(rng.uniform(.1, .9), rng.uniform(0, 1), rng.integers(1, 4)) for _ in range(16)]
    title = letters("PICK YOUR POISON", "metal", 40)
    for f in range(F):
        t = f / F
        p = Pic(W, H, VOID)
        yy, xx = np.mgrid[0:H, 0:W]
        for cx, steps in ((104, [VOID, PIT, 27, 26]), (296, [VOID, PIT, CRYPT, SCAB])):
            v = .75 - np.hypot(xx - cx, (yy - 120) * 1.1) / 120
            c = dither(np.clip(v, 0, 1), steps); m = v > 0
            p.a[m] = c[m]
        p.edge(title, (W - title.shape[1]) // 2, 6, CLOT); p.stamp(title, (W - title.shape[1]) // 2, 6, shine(blood(h=title.shape[0]), t * 640 - 60))
        for cx, name, liquid, big, small, tag in (
            (104, "RUST", [OXIDE, RUST, EMBER, GOLD], f"{SCAN['rust']:.2f} s", f"{N['size']['rust'] / 1e6:.1f} MB", "BATTLE TESTED"),
            (296, "BLOOD", [CLOT, GORE, BLOOD, FRESH], f"{SCAN['blood']:.2f} s", f"{N['size']['blood'] / 1e6:.1f} MB", "FRESH AND SMALL"),
        ):
            # The bottle: a neck, shoulders and a round belly.
            for y in range(52, 164):
                r = 9 if y < 74 else 9 + (y - 74) * 1.9 if y < 90 else 40 if y < 156 else 40 - (y - 156) * 1.2
                r = int(min(r, 40))
                p.box(cx - r - 2, y, 2 * r + 4, 1, BONE if y < 54 else DUST)
                p.box(cx - r, y, 2 * r, 1, CRYPT)
                level = 84 + 2 * math.sin(2 * math.pi * t)
                if y > level:
                    for x in range(cx - r, cx + r):
                        s = math.sin((x - cx) * .12 + 2 * math.pi * t) * 1.5
                        if y > level + s:
                            v = .35 + .4 * (y - 84) / 80 - abs(x - cx) / 120 + .12 * math.sin(x * .2 + y * .15 + 2 * math.pi * t)
                            p.dot(x, y, liquid[min(3, max(0, int((1 - v) * 3 + BAYER[y % 4, x % 4])))])
                p.box(cx - r + 3, y, 2, 1, ASH if y % 3 else BONE)
            for u, ph, s in bubbles:
                k = (t + ph) % 1
                p.box(cx - 34 + u * 68, 154 - k * 66, s, s, liquid[3])
            p.box(cx - 12, 44, 24, 9, 20); p.box(cx - 12, 44, 24, 2, 21)
            p.box(cx - 34, 106, 68, 38, BONE); p.box(cx - 32, 108, 64, 34, VOID)
            m = letters(name, "metal", 21)
            p.stamp(m, cx - m.shape[1] // 2, 109, liquid[2])
            p.text(cx - len(big) * 4, 128, big, BONE)
            p.text(cx - len(small) * 4, 167, small, liquid[3])
            p.text(cx - len(tag) * 4, 182, tag, ASH)
        p.mid(112, "OR", FRESH if f % 10 < 7 else GORE, scale=1)
        frame(p)
        out.append(p)
    save(out, "poison.gif", 12)


def race():
    """Two blades cut through three gigabytes of logs, in real proportion."""
    W, H = 400, 176
    rng = np.random.default_rng(2)
    slow = max(SCAN["rust"], SCAN["blood"])
    F = 56
    glyphs = "01<>{}[]$#@!%&*ABCDEF"
    noise = [["".join(rng.choice(list(glyphs), 46)) for _ in range(2)] for _ in range(2)]
    out = []
    for f in range(F + 14):
        now = min(f / F, 1) * slow
        p = Pic(W, H, VOID)
        p.text(12, 8, "3 GB OF LOGS, IN SLOW MOTION", BONE); p.text(W - 60, 8, f"{now:4.2f} s", FRESH)
        for i, (name, total, a, b) in enumerate((("RUST", SCAN["rust"], RUST, OXIDE), ("BLOOD", SCAN["blood"], FRESH, GORE))):
            y, share = 34 + i * 66, min(1, now / total)
            m = letters(name, "metal", 24); p.stamp(m, 12, y, a)
            p.text(90, y + 4, f"{min(now, total):.2f} s" + ("  DONE" if share >= 1 else ""), BONE if share >= 1 else ASH)
            x0, w = 12, W - 24
            p.box(x0, y + 24, w, 34, PIT)
            for k, row in enumerate(noise[i]): p.text(x0 + 4, y + 25 + k * 16, row, SOOT)
            cut = int(w * share)
            for yy in range(34):
                for x in range(cut):
                    v = .5 + .3 * math.sin(x * .07 + yy * .2) + (x / w - .5) * .4
                    p.dot(x0 + x, y + 24 + yy, a if v > BAYER[yy % 4, x % 4] else b)
            for k in range(2):
                n = cut // 8
                p.text(x0 + 4, y + 25 + k * 16, "X" * max(0, min(46, n)), VOID)
            if share < 1:
                p.box(x0 + cut, y + 18, 3, 46, SHINE); p.box(x0 + cut - 4, y + 60, 11, 2, 21); p.box(x0 + cut, y + 62, 3, 8, 20)
                for _ in range(7): p.box(x0 + cut + rng.integers(-3, 26), y + 24 + rng.integers(-8, 40), 2, 2, FRESH if i else EMBER)
        if f >= F:
            t = f" {abs(SCAN['rust'] - SCAN['blood']) * 1000:.0f} THOUSANDTHS OF A SECOND APART "
            p.box(0, 88, W, 0, VOID)
            p.mid(159, t, VOID if (f - F) % 6 < 4 else HOT, FRESH if (f - F) % 6 < 4 else VOID)
        frame(p)
        out.append(p)
    save(out, "race.gif", [90] * F + [160] * 13 + [1600])


def climb():
    """How the Blood version got fast: a chart made of hanging blood."""
    W, H, F = 400, 220, 28
    bars = [("FIRST BLOOD", FIRST, CLOT, BLOOD), ("RUST NOW", SCAN["rust"], OXIDE, RUST), ("BLOOD NOW", SCAN["blood"], GORE, FRESH)]
    out = []
    title = letters("SECONDS PER SCAN", "metal", 30)
    for f in range(F + 8):
        g = min(1, f / F) ** .6
        p = Pic(W, H, VOID)
        p.stamp(title, 14, 8, blood(h=title.shape[0]))
        p.box(14, 44, W - 28, 5, GORE); p.box(14, 49, W - 28, 1, CLOT)
        for i, (name, v, dark, light) in enumerate(bars):
            x, w = 34 + i * 122, 76
            n = int(v / FIRST * 106 * g)
            for yy in range(n):
                for xx in range(w):
                    hang = 3.5 * math.sin(xx * .5 + i) + 3 * math.sin(xx * .23 + i * 2)
                    if yy > n - 8 + hang: continue
                    s = .75 - abs(xx - w * .35) / w + .15 * math.sin(yy * .1)
                    p.dot(x + xx, 50 + yy, light if s > BAYER[yy % 4, xx % 4] else dark)
            k = (f % 14) / 14
            p.box(x + 20 + i * 9, 50 + n + k * k * 60, 2, 4, light)
            if g >= .99:
                t = f"{v:.1f}" if v > 9 else f"{v:.2f}"
                p.text(x + w // 2 - len(t) * 8, 50 + n + 4, t, BONE, VOID, 2)
            p.text(x + w // 2 - len(name) * 4, H - 20, name, BONE)
        frame(p)
        out.append(p)
    save(out, "climb.gif", [70] * F + [140] * 7 + [2500])
    save([out[-1]], "climb.png")


def scales():
    """Everything that was measured, as rows of blood."""
    W, H = 400, 232
    rows = [("SCAN 3 GB", SCAN, "s", 2), ("HUNT ONE SECRET", HUNT, "s", 2), ("START UP", {k: v["wall"] * 1000 for k, v in N["start"].items()}, "ms", 1),
            ("PROGRAM SIZE", {k: v / 1e6 for k, v in N["size"].items()}, "MB", 1), ("PEAK MEMORY", {k: v["mb"] for k, v in N["scan"].items()}, "MB", 0)]
    p = Pic(W, H, VOID)
    p.mid(8, "░▒▓ RUST VS BLOOD, SHORTER IS BETTER ▓▒░", FRESH)
    for i, (name, v, unit, places) in enumerate(rows):
        y, most = 30 + i * 39, max(v.values())
        p.text(12, y, name, BONE)
        for j, (k, dark, light) in enumerate((("rust", OXIDE, RUST), ("blood", GORE, FRESH))):
            n, yy = int(v[k] / most * 172), y + 1 + j * 17
            for a in range(14):
                for b in range(n): p.dot(150 + b, yy + a, light if .4 + b / n * .6 - a / 40 > BAYER[a % 4, b % 4] else dark)
            if k == "blood":
                for b in range(3, n, 23): p.box(150 + b, yy + 14, 2, 1 + b * 7 % 4, GORE)
            p.text(156 + n, yy - 1, f"{v[k]:.{places}f} {unit}", light)
    frame(p)
    save([p], "scales.png")


def tomb():
    """What's left in memory after a kill."""
    W, H, F = 400, 200, 24
    out = []
    rng = np.random.default_rng(8)
    fog = [(rng.uniform(0, W), rng.uniform(150, 186), rng.uniform(30, 80)) for _ in range(12)]
    for f in range(F):
        t = f / F
        p = Pic(W, H, VOID); sky(p, 160, 5)
        yy, xx = np.mgrid[0:H, 0:W]
        d = np.hypot(xx - 318, yy - 44); c = dither(np.clip(1.25 - d / 34, 0, 1), [CLOT, GORE, BLOOD, FRESH, HOT]); m = d < 30; p.a[m] = c[m]
        p.box(0, 160, W, 40, PIT); p.fade(0, 154, W, 12, PIT, False)
        for x, name, n, who in ((40, "BEFORE", "7+", "STILL IN MEMORY"), (214, "AFTER", "0", "GONE. ALL OF IT.")):
            for y in range(46, 172):
                r = 70 if y > 88 else int(math.sqrt(max(0, 70 ** 2 - ((88 - y) * 1.66) ** 2)))
                p.box(x + 73 - r - 2, y, 2 * r + 4, 1, SOOT); p.box(x + 73 - r, y, 2 * r, 1, IRON if (y * 7 + x) % 23 else DUST)
                for k in range(0, 2 * r, 1):
                    if BAYER[y % 4, k % 4] > .55 + .3 * (1 - k / (2 * r)): p.dot(x + 73 - r + k, y, SOOT)
            m2 = letters(name, "metal", 30); p.stamp(m2, x + 73 - m2.shape[1] // 2 + 1, 63, VOID); p.stamp(m2, x + 73 - m2.shape[1] // 2, 62, ASH if name == "BEFORE" else FRESH)
            p.text(x + 73 - len(n) * 12, 88, n, VOID, None, 3); p.text(x + 72 - len(n) * 12, 86, n, BONE, None, 3)
            p.text(x + 73 - 28, 132, "SECRETS", BONE)
        for fx, fy, w in fog:
            for k in range(int(w)):
                a = (fx + k + W * t) % W
                if BAYER[int(fy) % 4, int(a) % 4] > .45 + .5 * abs(k / w - .5): p.box(a, fy, 1, 2, SOOT)
        for x, who, c in ((40, "STILL IN MEMORY", HOT), (214, "GONE. ALL OF IT", GOLD)): p.text(x + 73 - len(who) * 4, 148, who, c, VOID)
        p.box(0, 184, W, 16, VOID); p.mid(184, "WITHOUT AND WITH WRITING OVER IT", ASH)
        frame(p)
        out.append(p)
    save(out, "tomb.gif", 10)


def year():
    """2027."""
    W, H, F = 400, 200, 32
    rng = np.random.default_rng(27)
    big, low = letters("2027", "metal", 104), letters("YEAR OF THE BLOOD REWRITE", "metal", 29)
    drips = Drips(big, rng, 14, 26)
    rain = [(rng.uniform(0, W), rng.uniform(0, 1), rng.uniform(5, 14)) for _ in range(120)]
    out = []
    for f in range(F):
        t = f / F
        p = Pic(W, H, VOID); sky(p, 168, 7)
        if f in (3, 4, 17): bolt(p, np.random.default_rng(f), 60 if f < 9 else 340, 0, 150)
        for x, ph, n in rain:
            y = ((t * 2 + ph) % 1) * (H + 20) - 20
            for k in range(int(n)): p.dot(x - k * .25, y + k, CLOT if n < 9 else GORE)
        pool(p, 168, t)
        x = (W - big.shape[1]) // 2
        p.edge(big, x, 12, VOID, 3); p.edge(big, x, 12, CLOT); p.stamp(big, x, 12, shine(blood(h=big.shape[0]), t * 560 - 80))
        drips.draw(p, x, 12, t)
        x = (W - low.shape[1]) // 2
        p.box(0, 128, W, low.shape[0] + 8, VOID); p.stamp(low, x, 132, lambda yy, xx: np.where(BAYER[yy % 4, xx % 4] > .3, BONE, HOT))
        frame(p)
        out.append(p)
    save(out, "year.gif", 13)


def slash():
    """One token, one cut."""
    W, H = 400, 120
    token = "ghp_" + "S3cr3tT0k3nTh4tY0uP4st3dH3r3"
    rng = np.random.default_rng(13)
    drops, out = [], []
    x0 = 104
    for f in range(44):
        p = Pic(W, H, VOID)
        p.text(16, 12, "~/.claude/history.jsonl", DUST)
        p.fade(0, 100, W, 18, SCAB, False)
        cut = (f - 10) * 34 if f >= 10 else -1
        for i, ch in enumerate(token):
            x = x0 + i * 8
            hit = cut > x - x0 + 6
            age = (cut - (x - x0)) / 34 if hit else 0
            p.text(x, 48 + (rng.integers(-1, 2) if 0 < age < 4 else 0), "X" if hit else ch, (HOT if age < 2 else FRESH if age < 5 else BLOOD) if hit else BONE)
        p.text(x0 - 72, 48, '"token":"', DUST); p.text(x0 + len(token) * 8, 48, '"', DUST)
        if 0 <= cut < len(token) * 8 + 90:
            for k in range(130):
                u = k / 130; xx = x0 + cut - 130 + k; yy = 78 - (xx - x0) * .16 - math.sin(u * math.pi) * 5
                for j in range(-int(4 * math.sin(u * math.pi)), int(4 * math.sin(u * math.pi)) + 1): p.dot(xx, yy + j, BONE if abs(j) < 2 else FRESH)
            for _ in range(16): drops.append([x0 + cut + rng.uniform(-14, 6), 56 + rng.uniform(-6, 6), rng.uniform(-3, 4), rng.uniform(-5, 1), rng.integers(1, 4)])
        for d in drops:
            d[0] += d[2]; d[1] += d[3]; d[3] += .55
            if d[1] < 112: p.box(d[0], d[1], d[4], d[4], FRESH if d[4] < 3 else BLOOD)
            else: d[1], d[2], d[3] = 112, 0, 0; p.box(d[0], 112, d[4] + 2, 1, GORE)
        if f > 30: p.mid(92, "SAME LENGTH. SAME CHAT. NO SECRET.", GOLD if f % 6 < 4 else BONE)
        frame(p)
        out.append(p)
    save(out, "slash.gif", [70] * 43 + [2200])


def divider():
    """Blood that runs along a line, to put between sections."""
    W, H, F = 400, 26, 24
    rng = np.random.default_rng(5)
    bar = np.ones((5, W), bool)
    drips = Drips(bar, rng, 0)
    drips.d = [(int(x), 4, rng.uniform(5, 15), rng.uniform(0, 1), rng.random() < .4) for x in rng.integers(4, W - 4, 26)]
    out = []
    for f in range(F):
        t = f / F
        p = Pic(W, H, VOID)
        for x in range(W):
            e = 2 + int(1.6 * (1 + math.sin(x * .31) + math.sin(x * .13 + 2)))
            for y in range(e): p.dot(x, y, FRESH if y == 0 else BLOOD if y < 3 else GORE)
        drips.draw(p, 0, 0, t)
        out.append(p)
    save(out, "drip.gif", 12)


def nfo():
    """A file_id.diz for the release, the way it used to be."""
    W, H, F = 400, 330, 16
    out = []
    rng = np.random.default_rng(1)
    fire = Fire(W, 44, rng, .9)
    for _ in range(60): fire.step()
    m = letters("SLAYER", "metal", 74)
    drips = Drips(m, rng, 12, 16)
    rows = [("RELEASE", "SECRETS SLAYER v" + version()), ("SUPPLIED BY", "CLOUDWERX LAB"), ("PLATFORM", "LINUX, MACOS"), ("FLAVORS", "RUST / BLOOD"),
            ("SCAN", f"{SCAN['blood']:.2f} s FOR 3 GB"), ("NETWORK CODE", "NONE"), ("PROTECTION", "YOU, FROM YOU")]
    for f in range(F):
        t = f / F
        p = Pic(W, H, VOID)
        p.fade(0, 0, W, 70, SCAB)
        p.edge(m, (W - m.shape[1]) // 2, 14, CLOT); p.stamp(m, (W - m.shape[1]) // 2, 14, shine(blood(h=m.shape[0]), t * 480 - 60)); drips.draw(p, (W - m.shape[1]) // 2, 14, t)
        p.text(24, 100, "▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄", GORE)
        p.mid(118, "D I G I T A L   F O O D   P R E S E N T S", BONE)
        for i, (a, b) in enumerate(rows):
            y = 142 + i * 17
            p.text(28, y, a + " " + "." * (17 - len(a)), DUST); p.text(180, y, b, HOT if i % 2 else GOLD)
        p.text(24, 262, "▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀", GORE)
        fire.step(); fire.draw(p, 0, H - 46)
        p.mid(280, "ROTATE YOUR KEYS", BONE if f % 8 < 6 else GOLD)
        for x in (330, 12): p.sprite("mark", x if x > 100 else 330, 160, 4, eyes=.5 + .5 * math.sin(2 * math.pi * t)) if x > 100 else None
        frame(p)
        out.append(p)
    save(out, "nfo.gif", 9)


def skip():
    """Reading every letter, and jumping."""
    W, H = 400, 168
    text = "it went fine, I pasted hunter2-moth71-owls ok"[:46]
    word = "hunter2-moth71-owls"
    at = text.index(word)
    out, x0 = [], 16
    jumps, i = [], len(word) - 1
    while i < at + len(word) - 1:
        jumps.append(i)
        i = min(i + len(word) - 2, at + len(word) - 1)
    jumps.append(at + len(word) - 1)
    for f in range(at + len(word) + 10):
        p = Pic(W, H, VOID)
        for k, (name, c, dark) in enumerate((("LOOK AT EVERY LETTER", RUST, OXIDE), ("JUMP", FRESH, GORE))):
            y = 14 + k * 74
            n = min(f + 1, at + len(word)) if k == 0 else min(f // 5 + 1, len(jumps))
            done = n >= (at + len(word) if k == 0 else len(jumps))
            p.text(x0, y, name, c); p.text(W - 100, y, f"{n:2d} LOOKS", BONE if done else ASH)
            for j, ch in enumerate(text):
                looked = j < n if k == 0 else j in jumps[:n]
                hit = done and at <= j < at + len(word)
                p.text(x0 + j * 8, y + 22, ch, VOID if hit or looked else DUST, c if hit else dark if looked else None)
            if k == 1:
                for a, b in zip(jumps[:n], jumps[1:n]):
                    for q in range(60):
                        u = q / 59
                        p.box(x0 + 4 + (a + (b - a) * u) * 8, y + 54 - 13 * math.sin(math.pi * u) * -1, 2, 2, BLOOD)
        frame(p)
        out.append(p)
    save(out, "skip.gif", [110] * (len(out) - 1) + [2600])


def twins():
    """The same screen twice, cell by cell, with a line that checks them."""
    W, H, F = 400, 176, 40
    rows = [r.rstrip("\n") for r in open(os.path.join(SPRITES, "skull.txt"))]
    out = []
    for f in range(F + 6):
        p = Pic(W, H, VOID)
        go = min(1, f / F)
        for x, name, c in ((44, "RUST", RUST), (281, "BLOOD", FRESH)):
            p.sprite("skull", x, 10, 3, eyes=.5 + .5 * math.sin(f / 3))
            p.text(x - 22 if name == "RUST" else x + 56, 12, name, c)
        y = 10 + int(go * 3 * len(rows))
        for x in range(30, W - 30):
            if y < 134: p.dot(x, min(y, 133), HOT if x % 3 else GOLD)
        for yy in range(10, min(y, 133), 6):
            for xx in range(150, 250, 6): p.box(xx, yy, 4, 4, GORE if (xx * 7 + yy * 3) % 5 else BLOOD)
        n = f"{int(go * 1767313):,}"
        p.box(150, 58, 100, 36, VOID); p.mid(60, n, BONE); p.mid(76, "CELLS", ASH)
        if go >= 1: p.mid(155, "SAME PICTURE. SAME BYTES. SAME X'S.", GOLD)
        frame(p)
        out.append(p)
    save(out, "twins.gif", [80] * F + [150] * 5 + [2400])


def cells(path):
    """Screens written down by slayer.dev.frames: a name and rows of (letter, front, back, weight)."""
    shots, grid = [], None
    for line in open(path, encoding="utf8"):
        if line.startswith("== "):
            w, h = map(int, line.split()[-1].split("x"))
            grid = []
            shots.append((line.split()[1], w, h, grid))
        else: grid.append(line.rstrip("\n").split("\t"))
    return shots


def rgb(n, other):
    n = int(n)
    return ((n >> 16 & 255, n >> 8 & 255, n & 255) if n >> 24 == 2 else other)


def screen(w, h, grid):
    a = np.zeros((h * 16, w * 8, 3), np.uint8)
    blocks = {"█": (0, 16, 0, 8), "▀": (0, 8, 0, 8), "▄": (8, 16, 0, 8), "▌": (0, 16, 0, 4), "■": (5, 12, 0, 7), "▮": (3, 13, 1, 6)}
    for i, (ch, fg, bg, _) in enumerate(grid):
        y, x = i // w * 16, i % w * 8
        f, b = rgb(fg, (232, 220, 200)), rgb(bg, (10, 6, 7))
        a[y:y + 16, x:x + 8] = b
        if ch in blocks:
            t, e, l, r = blocks[ch]; a[y + t:y + e, x + l:x + r] = f
        elif ch in "▯□":
            a[y + 3:y + 13, x + 1:x + 6] = f; a[y + 4:y + 12, x + 2:x + 5] = b
        elif ch == "†":
            a[y + 2:y + 14, x + 3:x + 5] = f; a[y + 5:y + 7, x + 1:x + 7] = f
        elif ch in "░▒▓":
            for yy in range(16):
                for xx in range(8):
                    if BAYER[yy % 4, xx % 4] < {"░": .25, "▒": .5, "▓": .75}[ch]: a[y + yy, x + xx] = f
        elif ch != " ":
            g = VGA.get(ch, VGA.get({"•": "∙", "…": "~", "⏎": "<"}.get(ch, "?"), VGA["."])).astype(bool)
            a[y:y + 16, x:x + 8][g] = f
    return a


def film(path, name, fps, scale=1, holds=None):
    """A GIF of the real thing, from what slayer.dev.frames wrote down."""
    ims = [Image.fromarray(np.kron(screen(w, h, g), np.ones((scale, scale, 1), np.uint8))) for _, w, h, g in cells(path)]
    table = Image.new("RGB", (ims[0].width, ims[0].height * min(6, len(ims))))
    for k in range(min(6, len(ims))): table.paste(ims[k * (len(ims) - 1) // 5], (0, k * ims[0].height))
    table = table.quantize(128)
    small = [im.quantize(palette=table, dither=Image.Dither.NONE) for im in ims]
    times = [int(1000 / fps)] * len(ims)
    for k, ms in (holds or {}).items(): times[k] = ms
    os.makedirs(OUT, exist_ok=True)
    small[0].save(os.path.join(OUT, name), save_all=True, append_images=small[1:], duration=times, loop=0, optimize=False, disposal=1)
    print(name, len(ims), ims[0].size, round(os.path.getsize(os.path.join(OUT, name)) / 1e6, 2), "MB")


def version():
    return next(l.split('"')[1] for l in open(os.path.join(HERE, "..", "Cargo.toml")) if l.startswith("version"))


ALL = {f.__name__: f for f in (cover, poison, race, climb, scales, tomb, year, slash, divider, nfo, skip, twins)}
if __name__ == "__main__":
    for name in sys.argv[1:] or ALL: ALL[name]()
