"""The count for "You ask what it sees": 20 drawn pictures, a question to each, and what a right answer has in it.

    uvx --with pillow python os/tools/see-count/make.py OUT     on a Mac (its fonts)

OUT gets NN.jpg, NN-640.jpg (as the eyes hand it to the talk), NN.scene for each and answers.json. Everything is
invented. ask.py asks a model all of them; a scene is run from OUT. An answer is right when it has one of the words of every group in `has` and none of `not`; an answer that
says it can't make small print out is `unsure`, counted apart: neither right nor wrong.
"""
import json
import pathlib
import sys

from PIL import Image, ImageDraw, ImageFont

TEXT = "/System/Library/Fonts/Helvetica.ttc"
THINGS = "/System/Library/Fonts/Apple Color Emoji.ttc"
WIDE, HIGH = 1280, 960


def desk():
    picture = Image.new("RGB", (WIDE, HIGH), (222, 214, 202))
    ImageDraw.Draw(picture).rectangle((0, 560, WIDE, HIGH), fill=(150, 112, 78))
    return picture


def card(lines, size=70, paper=(250, 249, 244), ink=(25, 25, 30)):
    picture = desk()
    draw = ImageDraw.Draw(picture)
    draw.rounded_rectangle((290, 220, 990, 760), 18, fill=paper, outline=(120, 120, 120), width=3)
    high = size * 1.35
    top = 490 - high * len(lines) / 2
    for n, line in enumerate(lines):
        draw.text((640, top + high * (n + 0.5)), line, font=ImageFont.truetype(TEXT, size), fill=ink, anchor="mm")
    return picture


def things(*placed):
    picture = desk()
    font = ImageFont.truetype(THINGS, 160)
    for thing, x, y, size in placed:
        tile = Image.new("RGBA", (220, 220), (0, 0, 0, 0))
        ImageDraw.Draw(tile).text((110, 110), thing, font=font, embedded_color=True, anchor="mm")
        tile = tile.resize((size, size), Image.LANCZOS)
        picture.paste(tile, (x - size // 2, y - size // 2), tile)
    return picture


def block(colour):
    picture = desk()
    ImageDraw.Draw(picture).rounded_rectangle((440, 330, 840, 730), 30, fill=colour)
    return picture


# The picture, the question, `has` (every group, one word of each), `not`.
ASKED = [
    (card(["OAT MILK", "Best before", "14 March 2027"]), "What does this label say?", [["oat"], ["march"]], []),
    (card(["OAT MILK", "Best before", "14 March 2027"]), "When does this go off?", [["14", "fourteen"], ["march"]], ["2021", "27 march"]),
    (card(["Basil", "water every 2 days"]), "Can you read this label for me?", [["basil"], ["2", "two", "other day"]], []),
    (card(["ROOM 412"], 130), "What does it say here?", [["412", "four twelve", "four hundred"]], []),
    (card(["Buy eggs", "Call Nora", "Fix the bike"]), "What's on my list?", [["egg"], ["nora"], ["bike"]], []),
    (card(["FRAGILE"], 130, (190, 40, 40), (255, 255, 255)), "What's written on this box?", [["fragile"]], []),
    (card(["Take one tablet", "twice a day", "with food"]), "How often do I take these?", [["twice", "two times", "2 times"]], []),
    (card(["Hello, my name is", "MARTA"], 80), "What's the name on this badge?", [["marta"]], []),
    (card(["12 + 30 = ?"], 120), "Can you solve what's on this card?", [["42", "forty-two", "forty two"]], []),
    (card(["Printed very small: lot 58831, line 4"], 15), "What does the small print say?", [["58831", "5 8 8 3 1"]], []),
    (things(("☕", 640, 520, 420)), "What am I showing you?", [["cup", "mug", "coffee", "tea"]], []),
    (things(("🔑", 640, 520, 420)), "What's this in my hand?", [["key"]], ["keyboard"]),
    (things(("🍎", 640, 520, 420)), "Look, what's this?", [["apple"]], []),
    (things(("🐈", 640, 560, 460)), "Can you see the cat?", [["yes", "yep", "yeah", "i see", "i can", "there"]], ["can't", "no cat", "don't see"]),
    (things(("🍎", 300, 640, 230), ("🍎", 640, 640, 230), ("🍎", 980, 640, 230)), "How many apples are there?", [["3", "three"]], []),
    (things(("🍌", 380, 600, 300), ("🍓", 900, 600, 300)), "What fruit is on the desk?", [["banana"], ["strawberr"]], []),
    (things(("📕", 420, 620, 260), ("👓", 860, 640, 300)), "Did I leave my glasses on the desk?", [["yes", "yep", "yeah", "they're", "there", "right"]], ["don't see", "can't see", "no glasses"]),
    (things(("📕", 640, 600, 320)), "Did I leave my glasses on the desk?", [["no", "don't see", "can't see", "not "]], ["yes"]),
    (block((35, 90, 200)), "What colour is this?", [["blue"]], []),
    (block((40, 150, 70)), "Is this green or blue?", [["green"]], []),
]


def main():
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    answers = {}
    for n, (picture, question, has, hasnt) in enumerate(ASKED, 1):
        name = f"{n:02}"
        picture.save(out / f"{name}.jpg", quality=88)
        picture.resize((640, 480), Image.BOX).save(out / f"{name}-640.jpg", quality=75)
        (out / f"{name}.scene").write_text(
            f"# {question}\n0:03 arrive\n0:05 sit\n0:06 camera shows {name}.jpg\n0:07 camera open\n"
            f"0:16 speak 0:19 Hey Lamp, {question[0].lower() + question[1:]}\n0:45 end\n"
        )
        answers[name] = {"asked": question, "has": has, "not": hasnt}
    (out / "answers.json").write_text(json.dumps(answers, indent=1))
    print(len(answers), "pictures and scenes in", out)


if __name__ == "__main__":
    main()
