"""Pictures for one question to the talk's model: is a label's print readable in the picture `see` hands it, and at which size?
Each scene is drawn as the camera gives it (1280 by 960: a jar's label held up, a little turned, soft and noisy), then made smaller as `camera/glimpse` does (each pixel the mean of what it covers, JPEG at quality 75).
All words are invented. The three lines of a label have letters of three heights, told in the camera's own pixels.
  uvx --with pillow --with numpy python label_pictures.py OUT     writes OUT/<scene>-<longest side>.jpg and OUT/labels.json
  score(labels.json's entry, the answer) says of each line: read, wrong or not given."""
import json, os, random, re, sys

SIDES = [640, 800, 1280]
# The height of a capital letter in the camera's 1280 by 960 picture: the name, the kind, the date.
HEIGHTS = [(64, 40, 26), (44, 28, 18), (32, 20, 13), (22, 14, 9)]
NAMES = ["Tove & Bram", "Oskar Lind", "Merrow Farm", "Juniper Hall", "Pell & Sons", "Halden Mill", "Corvi", "Nettle Lane"]
KINDS = ["Quince jam", "Lime pickle", "Smoked salt", "Fig mustard", "Plum chutney", "Rose honey", "Chilli oil", "Pear butter"]
MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
FONTS = ["/System/Library/Fonts/Supplemental/Arial.ttf", "/System/Library/Fonts/Supplemental/Georgia.ttf"]


def scenes(seed=25):
    r, out = random.Random(seed), []
    for n, (name, kind) in enumerate(zip(NAMES, KINDS)):
        date = f"Best before {r.randint(1, 28)} {r.choice(MONTHS)} {r.randint(2027, 2031)}"
        for level, heights in enumerate(HEIGHTS):
            out.append({"scene": f"label{n}-{level}", "lines": [name, kind, date], "letters_px": heights, "font": n % 2, "seed": seed * 1000 + n * 10 + level})
    return out


def font_of(path, capital):
    from PIL import ImageFont
    size = capital
    while True:
        font = ImageFont.truetype(path, size)
        box = font.getbbox("H")
        if box[3] - box[1] >= capital: return font
        size += 1


def draw(scene):
    import numpy as np
    from PIL import Image, ImageDraw, ImageFilter
    r = random.Random(scene["seed"]); W, H = 1280, 960
    y, x = np.mgrid[0:H, 0:W]
    room = np.stack([120 + 50 * x / W, 112 + 40 * x / W, 100 + 34 * y / H], -1)
    picture = Image.fromarray(room.astype("uint8")); d = ImageDraw.Draw(picture)
    for _ in range(9):  # what stands behind it
        a, b = r.randint(0, W), r.randint(0, H); c = tuple(r.randint(50, 190) for _ in range(3))
        d.rectangle([a, b, a + r.randint(60, 260), b + r.randint(60, 260)], fill=c)
    picture = picture.filter(ImageFilter.GaussianBlur(9))
    fonts = [font_of(FONTS[scene["font"]], h) for h in scene["letters_px"]]
    widths = [f.getlength(t) for f, t in zip(fonts, scene["lines"])]
    top = scene["letters_px"][0]; w = int(max(widths) + 2.4 * top); h = int(sum(scene["letters_px"]) * 2.3 + 1.6 * top)
    jar = Image.new("RGBA", (w + top, h + 3 * top), (0, 0, 0, 0)); j = ImageDraw.Draw(jar)
    j.rounded_rectangle([0, 0, jar.width - 1, jar.height - 1], top, fill=(118, 58, 34, 255))
    j.rectangle([top // 2, int(1.5 * top), top // 2 + w, int(1.5 * top) + h], fill=(236, 228, 208, 255))
    at = 1.5 * top + 0.8 * top
    for f, t, tall, wide in zip(fonts, scene["lines"], scene["letters_px"], widths):
        j.text(((jar.width - wide) / 2, at + tall), t, font=f, fill=(48, 40, 36, 255), anchor="ls"); at += 2.3 * tall
    jar = jar.rotate(r.uniform(-9, 9), expand=True, resample=Image.BICUBIC)
    a, b = (W - jar.width) // 2 + r.randint(-120, 120), (H - jar.height) // 2 + r.randint(-70, 70)
    assert a > 0 and b > 0 and a + jar.width < W and b + jar.height < H, scene["scene"]
    picture.paste(jar, (a, b), jar)
    soft = np.asarray(picture.filter(ImageFilter.GaussianBlur(1.0))).astype(float)
    light = (0.72 + 0.4 * x / W)[..., None]
    noise = np.random.default_rng(scene["seed"]).normal(0, 5, soft.shape)
    return Image.fromarray(np.clip(soft * light + noise, 0, 255).astype("uint8"))


def score(entry, answer):
    """Of each line: `read` when all its words stand in the answer, `none` when none does, else `wrong`."""
    plain = lambda s: re.sub(r"[^a-z0-9 ]", " ", re.sub(r"(\d)(st|nd|rd|th)\b", r"\1", s.lower().replace("&", " and "))).split()
    said, out = set(plain(answer)), []
    if "and" not in said: said.add("and")
    for line in entry["lines"]:
        words = [w for w in plain(line) if w not in ("and", "best", "before")]; got = sum(w in said for w in words)
        out.append("read" if got == len(words) else "none" if got == 0 else "wrong")
    return out


if __name__ == "__main__":
    from PIL import Image
    out = sys.argv[1]; os.makedirs(out, exist_ok=True); told = []
    for scene in scenes():
        whole = draw(scene); files = {}
        for side in SIDES:
            small = whole if side == 1280 else whole.resize((side, side * 3 // 4), Image.BOX)
            name = f"{scene['scene']}-{side}.jpg"; small.save(os.path.join(out, name), quality=75); files[str(side)] = name
        told.append({**scene, "files": files})
    json.dump(told, open(os.path.join(out, "labels.json"), "w"), indent=1)
    size = {s: sum(os.path.getsize(os.path.join(out, t["files"][str(s)])) for t in told) // len(told) // 1000 for s in SIDES}
    print(len(told), "scenes,", len(told) * len(SIDES), "pictures; kB each:", size)
    e = told[0]; assert score(e, "It says Tove and Bram, quince jam. " + e["lines"][2]) == ["read"] * 3
    assert score(e, "I can't read it.") == ["none"] * 3 and score(e, "Tove & Brown, a jam")[:2] == ["wrong", "wrong"]
