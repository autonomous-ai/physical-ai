"""draw.py RUN OUT SEED: each reply's film without its words, 60 pictures of 12 s, from the tables read into memory; key.json says which is which."""
import json, math, os, pathlib, random, statistics, sys
sys.path[:0] = [os.path.dirname(os.path.abspath(__file__)), os.environ["ACTS_TOOL"]]
import strip
from fetch import small
from PIL import Image, ImageDraw
run, out, seed = sys.argv[1:]; P = sorted(small(run), key=lambda p: p["id"]); random.Random(int(seed)).shuffle(P); strip.AZIMUTH = 180; room = strip.Room(); W = 150; key = {}
for i, p in enumerate(P, 1):
    rest = [statistics.median(r[j] for r in p["rest"]) for j in range(5)]; im = Image.new("RGB", (15 * (W + 2), 4 * (W + 2)), (60, 60, 64))
    for k in range(60):
        n = k * 2; h = p["ring"][n]; light = [tuple(min(1, int(h[a + c:a + c + 2], 16) / 30) * 120 / 255 for c in (0, 2, 4)) for a in range(0, 192, 6)]
        x, y = k % 15 * (W + 2), k // 15 * (W + 2)
        im.paste(Image.fromarray(room.picture([(a - b) * 4096 / 2 / math.pi for a, b in zip(p["joints"][n], rest)], light)).resize((W, W)), (x, y))
        face = Image.new("RGB", (48, 48), (12, 12, 14)); dot = ImageDraw.Draw(face)
        for q, c in enumerate(light):
            a, b = 24 + 19 * math.sin(math.tau * q / 32), 24 - 19 * math.cos(math.tau * q / 32); dot.ellipse([a - 2, b - 2, a + 2, b + 2], fill=tuple(int(255 * min(1, v * 255 / 120) ** .6) for v in c))
        im.paste(face, (x + 2, y + 2))
    im.save(f"{out}/{i:02}.jpg", quality=80); key[f"{i:02}"] = p["id"]
json.dump(key, open(out + "/key.json", "w")); print(len(key))
