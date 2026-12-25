"""Draws what a lamp would see from a made-up desk, one picture for each way it can look, and where its joints are then: for
`way_skill.py`'s EYES. KEYS says where the keys lie: desk, left, right, or nowhere. `python desk_pictures.py FOLDER [KEYS]` (needs Pillow)."""
import json, os, sys
from PIL import Image, ImageDraw, ImageFilter

FOLDER, KEYS = sys.argv[1], (sys.argv[2:] or ["right"])[0]
# The body's own joints at each look, read on the virtual lamp.
PLACES = {"desk": [-.03, 1.21, .635, .055, -.17], "left": [-.77, 1.02, .76, .055, -.33], "right": [.71, 1.02, .76, .055, -.33], "down": [-.02, 1.20, .60, .055, -.19],
          "wall": [-.05, .88, .91, .055, -.48], "ahead": [0, .5, 1.0, .055, -.9]}
WOOD, WALL = (156, 118, 82), (206, 203, 194)


def scene(wall_to):
    picture = Image.new("RGB", (800, 600), WOOD); d = ImageDraw.Draw(picture)
    for y in range(wall_to, 600, 23): d.line([(0, y), (800, y + 9)], fill=(147, 110, 75), width=3)
    if wall_to: d.rectangle([0, 0, 800, wall_to], fill=WALL)
    return picture, d


def mug(d, x, y):
    d.ellipse([x + 80, y + 30, x + 135, y + 95], outline=(60, 95, 140), width=13); d.rounded_rectangle([x, y, x + 100, y + 125], 14, fill=(70, 108, 158))
    d.ellipse([x, y - 16, x + 100, y + 18], fill=(92, 130, 180)); d.ellipse([x + 9, y - 10, x + 91, y + 12], fill=(66, 42, 26))


def papers(d, x, y):
    for n, (dx, dy) in enumerate([(0, 0), (22, 14), (9, 30)]):
        d.polygon([(x + dx, y + dy), (x + 230 + dx, y + 18 + dy), (x + 205 + dx, y + 190 + dy), (x - 25 + dx, y + 168 + dy)], fill=(238 - 4 * n, 236 - 4 * n, 228), outline=(190, 188, 180))
    for k in range(6): d.line([(x + 30, y + 62 + 19 * k), (x + 190, y + 74 + 19 * k)], fill=(130, 130, 135), width=3)


def plant(d, x, y):
    d.polygon([(x, y), (x + 120, y), (x + 100, y + 110), (x + 20, y + 110)], fill=(178, 96, 62))
    for a, c in [(-95, 60), (-60, 20), (-20, -10), (25, -5), (70, 25), (100, 65)]: d.polygon([(x + 48, y), (x + 60 + a - 18, y - 120 + c), (x + 60 + a, y - 165 + c), (x + 60 + a + 18, y - 115 + c), (x + 72, y)], fill=(58, 122 + c // 3, 66))


def books(d, x, y):
    for n, c in enumerate([(150, 52, 48), (44, 74, 110), (208, 172, 84)]): d.rectangle([x + 8 * n, y - 34 * n, x + 210 - 12 * n, y + 32 - 34 * n], fill=c, outline=(40, 40, 40))


def keys(d, x, y):
    metal, dark = (196, 198, 203), (112, 114, 120); d.ellipse([x, y, x + 64, y + 64], outline=metal, width=7)
    for (hx, hy), (tx, ty), c in [((x + 70, y + 62), (x + 165, y + 118), metal), ((x + 34, y + 84), (x + 52, y + 190), (204, 170, 92)), ((x - 14, y + 66), (x - 92, y + 132), metal)]:
        d.line([(hx, hy), (tx, ty)], fill=dark, width=17); d.line([(hx, hy), (tx, ty)], fill=c, width=12); d.ellipse([hx - 25, hy - 25, hx + 25, hy + 25], fill=c, outline=dark, width=3); d.ellipse([hx - 7, hy - 7, hx + 7, hy + 7], fill=WOOD)
        for k in (.72, .84, .95): px, py = hx + (tx - hx) * k, hy + (ty - hy) * k; d.rectangle([px - 4, py, px + 6, py + 15], fill=c, outline=dark)
    d.rounded_rectangle([x + 60, y - 34, x + 102, y + 26], 9, fill=(178, 40, 46))


os.makedirs(FOLDER, exist_ok=True)
for place in PLACES:
    picture, d = scene({"desk": 0, "down": 0, "left": 210, "right": 210, "wall": 470, "ahead": 600}[place])
    if place in ("desk", "down"): papers(d, 110, 210); mug(d, 560, 120); d.line([(420, 480), (640, 440)], fill=(222, 176, 58), width=13)
    if place == "left": plant(d, 120, 330); books(d, 470, 450)
    if place == "right": d.rounded_rectangle([110, 190, 185, 470], 24, fill=(74, 132, 118)); d.rectangle([128, 150, 167, 195], fill=(40, 44, 48))
    if place == "wall": d.rectangle([250, 90, 560, 330], fill=(250, 248, 240), outline=(84, 62, 44), width=15); d.polygon([(280, 310), (400, 170), (530, 310)], fill=(110, 140, 128))
    if place == KEYS or (place == "down" and KEYS == "desk"): keys(d, 430, 330)
    picture.filter(ImageFilter.GaussianBlur(1.1)).save(f"{FOLDER}/{place}.jpg", quality=88)
json.dump(PLACES, open(f"{FOLDER}/places.json", "w"))
