"""Twenty invented desks, drawn: a program's own shapes, no photograph and no recording. `desk(n)` is (the PNG's bytes, what lies on it)."""
import math
import random
import struct
import zlib

W, H, S = 640, 480, 2   # drawn twice as large, for smooth edges


class Page:
    def __init__(self):
        self.rows = [bytearray((205, 200, 190) * (W * S)) for _ in range(H * S)]

    def poly(self, points, colour):
        points = [(x * S, y * S) for x, y in points]
        for y in range(max(0, int(min(p[1] for p in points))), min(H * S, int(max(p[1] for p in points)) + 1)):
            cuts = sorted(a[0] + (y + .5 - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
                          for a, b in zip(points, points[1:] + points[:1]) if (a[1] <= y + .5) != (b[1] <= y + .5))
            for left, right in zip(cuts[::2], cuts[1::2]):
                left, right = max(0, round(left)), min(W * S, round(right))
                if right > left:
                    self.rows[y][3 * left:3 * right] = bytes(colour) * (right - left)

    def box(self, x, y, w, h, colour, turn=0.0):
        c, s = math.cos(turn), math.sin(turn)
        self.poly([(x + c * a - s * b, y + s * a + c * b) for a, b in ((-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2))], colour)

    def oval(self, x, y, w, h, colour, turn=0.0):
        c, s = math.cos(turn), math.sin(turn)
        at = [(w / 2 * math.cos(k * math.pi / 24), h / 2 * math.sin(k * math.pi / 24)) for k in range(48)]
        self.poly([(x + c * a - s * b, y + s * a + c * b) for a, b in at], colour)

    def png(self):
        out = bytearray()
        for y in range(H):
            pair, line = self.rows[S * y:S * y + S], bytearray(3 * W)
            for x in range(W):
                for k in range(3):
                    line[3 * x + k] = sum(row[3 * (S * x + i) + k] for row in pair for i in range(S)) // (S * S)
            out += b"\0" + line
        part = lambda kind, body: struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
        return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(bytes(out), 6)) + part(b"IEND", b"")


def keyboard(p, x, y, r):
    p.box(x, y, 200, 74, (45, 45, 50))
    for row in range(4):
        for key in range(12):
            p.box(x - 88 + 16 * key, y - 26 + 17 * row, 13, 13, (95, 95, 102))


def mouse(p, x, y, r):
    p.oval(x, y, 38, 60, (40, 40, 44))
    p.box(x, y - 16, 3, 18, (150, 150, 155))


def mug(p, x, y, r):
    colour = r.choice(((190, 50, 45), (50, 95, 175), (60, 140, 85)))
    p.oval(x + 34, y, 34, 34, colour)
    p.oval(x + 34, y, 18, 18, (170, 130, 90))
    p.oval(x, y, 66, 66, colour)
    p.oval(x, y, 52, 52, (70, 42, 25))


def book(p, x, y, r):
    turn = r.uniform(-.3, .3)
    p.box(x, y, 104, 140, (245, 243, 235), turn)
    p.box(x - 3, y - 3, 102, 138, r.choice(((150, 40, 50), (35, 85, 120), (200, 140, 40))), turn)
    p.box(x - 3, y - 34, 62, 12, (240, 235, 220), turn)


def pencil(p, x, y, r):
    turn = r.uniform(-.8, .8)
    c, s = math.cos(turn), math.sin(turn)
    p.box(x, y, 120, 10, (235, 185, 45), turn)
    p.box(x - 64 * c, y - 64 * s, 12, 10, (220, 120, 130), turn)
    p.poly([(x + 60 * c + 5 * s, y + 60 * s - 5 * c), (x + 80 * c, y + 80 * s), (x + 60 * c - 5 * s, y + 60 * s + 5 * c)], (225, 195, 150))


def apple(p, x, y, r):
    p.oval(x - 9, y, 46, 54, (200, 35, 40))
    p.oval(x + 9, y, 46, 54, (200, 35, 40))
    p.box(x, y - 32, 5, 18, (95, 60, 30), .2)
    p.oval(x + 12, y - 34, 22, 10, (70, 150, 60), -.4)


def scissors(p, x, y, r):
    for way in (1, -1):
        p.box(x + 34, y, 100, 9, (165, 170, 178), .22 * way)
        p.oval(x - 34, y - 18 * way, 42, 30, (215, 70, 40), .3 * way)
        p.oval(x - 34, y - 18 * way, 24, 15, (150, 108, 70), .3 * way)


def phone(p, x, y, r):
    turn = r.uniform(-.3, .3)
    p.box(x, y, 62, 122, (25, 25, 28), turn)
    p.box(x, y, 54, 104, (70, 120, 190), turn)


def note(p, x, y, r):
    turn = r.uniform(-.2, .2)
    p.box(x, y, 72, 72, (250, 225, 90), turn)
    for k in range(3):
        p.box(x - 4, y - 16 + 15 * k, 46, 3, (90, 90, 110), turn)


DRAWN = {"keyboard": keyboard, "mouse": mouse, "mug": mug, "book": book, "pencil": pencil, "apple": apple, "scissors": scissors, "phone": phone, "note": note}
SPOTS = ((125, 210), (320, 200), (520, 215), (130, 385), (325, 390), (515, 385))


def desk(n):
    r = random.Random(1000 + n)
    page = Page()
    page.poly([(0, 110), (W, 110), (W, H), (0, H)], r.choice(((150, 108, 70), (176, 140, 98), (120, 88, 62))))
    names = r.sample(sorted(DRAWN), 4)
    for name, (x, y) in zip(names, r.sample(SPOTS, 4)):
        DRAWN[name](page, x + r.randint(-14, 14), y + r.randint(-10, 10), r)
    return page.png(), names
