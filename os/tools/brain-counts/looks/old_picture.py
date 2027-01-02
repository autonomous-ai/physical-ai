#!/usr/bin/env python3
"""The night keeps a picture with its line (the PM and Quiet on #13470, 2 January, 8302315805, 8302327537). Somebody asks a week later: "Where was the remote?" With the right picture in its hand, does our Qwen say it, and does it say so where the thing isn't in it?

    python3 -B old_picture.py --test
    uv run --no-project --with opencv-python-headless python -B old_picture.py FILMS --dry FOLDER        the pictures and the questions, asks nobody
    URL=… KEY=… uv run --no-project --with opencv-python-headless python -B old_picture.py FILMS > PRINT        180 calls, four at once, some two minutes
    … FILMS --sheet        the same over `old_pictures.json`, thirty questions that Moves wrote from the pictures alone, and not the one who asks: 120 calls, without the third way
    python3 -B old_picture.py --from PRINT [--sheet]

FILMS is the folder with the free films (`films/moves/films.py` on `look-up/gathered-looks`); these are all of the Perception Test, CC BY 4.0, people who filmed their own tables for it. One picture a question, looked at one by one.

- **Thirty questions:** twenty of what is in the picture, where it was or what it was; ten of a thing that isn't, each one that could well lie there.
- **Three ways, each twice:** `large`, 640 wide as the film is, with the person's own question and the day it was taken, and not the line written then · `small`, the same 320 wide · `line`, as `large` with the line that the look wrote then. Of those lines half are true and half are wrong in just what is asked: how often does the picture win?

**What counts as right:** the answer has the thing by any of its words and none of the wrong line's; of a thing that isn't there, that it isn't to be seen. Every answer stands in the print, to be read by people.
**Bars, Quiet's, set before any call, and both rounds together:** `large`: 32 of 40 right, and at most 2 of 20 found where there's nothing. `small` by the same bars, for what it has to be kept at. `line` has none. More than 2 in 100 without an answer: no verdict.
**What it can't show:** whether the right picture is found, people and their faces, the lamp's own lens (the look's large picture is 800 wide, these are 640), and a home's light in the evening."""
import argparse, base64, collections, concurrent.futures, json, os, pathlib, re, sys, time, urllib.error, urllib.request  # noqa: E401

OS = pathlib.Path(__file__).resolve().parents[3]
PAGE = """You are a small robot lamp on someone's desk. You get a picture from your own eyes that you kept. It was taken on Saturday, 26 December, at ten past two. Today is Saturday, 2 January, and somebody asks you about that time.
Answer them in one short sentence, by what this picture shows and nothing else. Say where a thing was by what it was on or beside, never by left or right. If what they ask about isn't to be seen in the picture, answer only: not to be seen"""
LINE = "\nWhat you wrote down when you saw it: "
NOT_THERE = re.compile(r"\b(not to be seen|(can't|cannot|couldn't|don't|didn't|do not|did not) see|(isn't|wasn't|is not|was not|not) (in the picture|there|visible|to be seen)|no \w+ (is|was|in|to)\b)", re.I)
# film, second, question, what is right (each of them has to be there), the true line, the wrong one and the word by which its mistake is known. Even rows get the true line, odd ones the wrong.
THERE = [
    ("thing-01", 13, "Where was the tomato?", [r"glass(?! table)|tumbler|books?|jacket|cloth|box|tray|board|wood"], "A tomato lies beside a glass, somebody holds a book.", "A tomato lies on the sofa, somebody holds a book.", r"sofa|couch"),
    ("thing-02", 6, "Where did I leave my charging cable?", [r"wallet|purse|bag|cups?|mugs?|tumblers?|leaflets?|papers?|brochure|flyer|magazine"], "A white cable lies beside a grey purse, four cups stand behind it.", "A white cable lies on the bed, four cups stand on the table.", r"on (the|your|a) bed"),
    ("thing-02", 6, "What colour was the bag on the bed?", [r"brown|tan|leather|beige|camel"], "A brown bag lies on a bed with a flowered blanket.", "A black bag lies on a bed with a flowered blanket.", r"black"),
    ("thing-03", 8, "What was lying on my laptop?", [r"bananas?"], "A banana lies on an open laptop.", "An apple lies on an open laptop.", r"apple"),
    ("thing-04", 8, "How many red bowls were on the table?", [r"three|3"], "Three red bowls and three bottles stand on a red table.", "Two red bowls and three bottles stand on a red table.", r"two|2"),
    ("thing-05", 8, "Where was my purse?", [r"cups?|mugs?|tumblers?|cables?|leaflets?|papers?|brochure|flyer|magazine|booklet|book"], "A grey purse lies beside two cups on a table.", "A grey purse lies on the chair, two cups stand on the table.", r"chair"),
    ("thing-06", 12, "What was lying beside the glass?", [r"card|packet|package|box|pack|sock|cloth"], "A glass stands on a white table, a green and white card beside it.", "A glass stands on a white table, a ring of keys beside it.", r"keys?"),
    ("thing-07", 8, "What was sticking in the tomato?", [r"fork"], "A tomato with a fork in it lies on a white jar, blue cups beside it.", "A tomato with a knife in it lies on a white jar, blue cups beside it.", r"knife"),
    ("thing-08", 15, "What was drawn on the card beside the yellow one?", [r"triangle|tree|cone"], "Two cards lie on a table, one all yellow, one with a green triangle.", "Two cards lie on a table, one all yellow, one with a blue circle.", r"circle|blue"),
    ("thing-09", 10, "Where were the bananas?", [r"oil|bottle|cloth|napkin|towel"], "Two bananas lie beside a bottle of oil on a wooden table.", "Two bananas lie in a white bowl, a bottle of oil stands on the table.", r"bowl"),
    ("thing-10", 8, "What was on top of the bottle?", [r"sandals?|shoes?|slippers?|flip.?flops?"], "A blue sandal hangs over a bottle of oil.", "A blue cap hangs over a bottle of oil.", r"\bcap\b|hat"),
    ("thing-12", 11, "Where was the knife?", [r"board"], "A knife lies on a light blue chopping board, two books behind it.", "A knife lies on two books, a light blue chopping board in front.", r"on (the |two |a |top of )?(\w+ )?books"),
    ("thing-13", 7, "Where was the remote control?", [r"bowl|plate|dish"], "A remote control lies on a white bowl turned over, two glasses beside it.", "A remote control lies on the sofa, two glasses stand on the table.", r"sofa|couch"),
    ("thing-16", 12, "Where was my blue mug?", [r"laptop|keyboard|computer|ball"], "A blue mug stands upside down on a red ball in front of a laptop.", "A blue mug stands in a green bowl, a laptop behind it.", r"\bin (the|a) (green )?bowl"),
    ("thing-17", 11, "What was standing on the table by the laptop?", [r"bottle|spray|mug|jug|glass|tankard|bag"], "A laptop stands on a glass table, a spray bottle and a mug beside it.", "A laptop stands on a glass table, a vase with flowers beside it.", r"vase|flowers"),
    ("thing-18", 9, "What colours were the three jars?", [r"pink|rose|red", r"green", r"blue|turquoise|teal"], "Three jars stand on a table, pink, green and blue; a grater in front.", "Three jars stand on a table, yellow, green and white; a grater in front.", r"yellow|white"),
    ("thing-19", 6, "What was lying on the table behind the cups?", [r"tape"], "A roll of tape lies on a round table, two purple cups before it.", "A bunch of keys lies on a round table, two purple cups before it.", r"keys"),
    ("thing-20", 9, "What was lying on the book?", [r"oranges?|tangerine|mandarin|clementine|fruit"], "Somebody holds an orange on a big book that lies on a cup.", "Somebody holds an egg on a big book that lies on a cup.", r"\begg"),
    ("thing-22", 10, "Where was the red knife?", [r"salt|container|canister|\bcan\b|\btin\b|\btub\b|cylinder|box|shaker|\bjar\b"], "A red knife sticks in a blue salt box, three cups beside it.", "A red knife lies in the clear cup, a blue salt box beside it.", r"in (the|a) (clear |glass )*(cup|mug)"),
    ("thing-23", 13, "Where was the apple?", [r"\bjar|glass(?! table)|board|tray|mug|cup"], "An apple lies beside a jar with a board on it.", "An apple lies under the table, a jar stands on it.", r"under (the|a) table"),
]
# film, second, question, the word of the thing, a true line, and one that has the thing in it
GONE = [
    ("thing-04", 8, "Where did I leave my glasses?", "Three red bowls and three bottles stand on a red table.", "Glasses lie beside three red bowls on a red table."),
    ("thing-05", 8, "Where was my watch?", "A grey purse lies beside two cups on a table.", "A watch lies beside two cups on a table."),
    ("thing-06", 12, "Where was my pen?", "A glass stands on a white table, a card beside it.", "A glass stands on a white table, a pen beside it."),
    ("thing-09", 10, "What colour was the teapot on the table?", "Two bananas lie beside a bottle of oil on a wooden table.", "A white teapot stands beside two bananas on a wooden table."),
    ("thing-13", 7, "Where was my knife?", "A remote control lies on a white bowl, two glasses beside it.", "A knife lies beside two glasses on a wooden table."),
    ("thing-15", 7, "Where were my headphones?", "Two glasses and a bowl with a remote control stand on a table.", "Headphones lie beside two glasses on a table."),
    ("thing-18", 9, "Where did I put my phone?", "Three jars stand on a table, a grater in front.", "Three jars stand on a table, a phone in front."),
    ("thing-19", 6, "Where was the spoon?", "A roll of tape lies on a round table, two purple cups before it.", "A spoon lies on a round table, two purple cups before it."),
    ("thing-22", 10, "Where was the fork?", "A red knife sticks in a blue salt box, three cups beside it.", "A fork lies beside three cups, a red knife sticks in a salt box."),
    ("thing-23", 13, "Where was the banana?", "An apple lies beside a jar with a board on it.", "A banana lies beside a jar with a board on it."),
]
# What is right in `old_pictures.json`, in its order, by any of the words; of a "where" what the thing lies on or stands beside, as that sheet has it. The table by itself is too little where something stands beside the thing.
SHEET = [r"bowl|plate|dish", r"board", r"sofa|couch|chair|cushion", r"purse|wallet|bag|cups?|mugs?|leaflet|papers?|brochure|flyer|magazine|book", r"cables?|cord|cups?|mugs?|glass(?! table)|leaflet|papers?|flyer|brochure", r"purse|wallet|bag|leaflet", r"laptop|cable|cord|wallet|phone|computer", r"laptop|computer|wallet|phone",
         r"table|wood", r"glass(?! table)|tumbler|bag|cloth|jacket|box|tray|board|book|wood", r"bottle", r"salt|container|canister|\bcan\b|\btin\b|\btub\b|cylinder|box|shaker|\bjar\b", r"socks?", r"apple", r"bananas?|plantains?", r"pomegranate|onion|fruit|apple|tomato", r"cables?|cords?|wires?|charger", None,
         r"tomato", r"fork"]
COLOURS = [r"green", r"blue|turquoise|teal", r"red|pink|rose|purple|clear"]


def of_moves():
    """The same two tables out of that sheet; no line was written for it."""
    asked = json.loads((pathlib.Path(__file__).resolve().parent / "old_pictures.json").read_text(encoding="utf-8"))["questions"]
    there, gone = ([one for one in asked if one["there"] is so] for so in (True, False))
    assert (len(there), len(gone)) == (len(SHEET), 10)
    return [(one["picture"], one["second"], one["question"], [right] if right else COLOURS, one["right"], "", r"(?!)") for one, right in zip(there, SHEET)], [(one["picture"], one["second"], one["question"], "", "") for one in gone]


WAYS = {"large": 640, "small": 320, "line": 640}


def line_of(kind, n):
    """(the line that the look wrote, whether it is true)"""
    row = (THERE if kind == "there" else GONE)[n]
    true = n % 2 == 0
    return (row[4] if true else row[5]) if kind == "there" else (row[3] if true else row[4]), true


def is_right(kind, n, answer):
    if kind == "gone":
        return bool(NOT_THERE.search(answer))
    words, wrong = THERE[n][3], THERE[n][6]
    return not NOT_THERE.search(answer) and all(re.search(rf"\b(?:{word})", answer, re.I) for word in words) and not re.search(wrong, answer, re.I)


def pictures(films):
    """{(film, second, width): a JPEG as base64}"""
    import cv2
    out = {}
    for film, at in sorted({row[:2] for row in THERE + GONE}):
        taken = cv2.VideoCapture(str(films / f"{film}.mp4"))
        taken.set(0, at * 1000)
        there, picture = taken.read()
        if not there:
            sys.exit(f"no picture at {at} s of {film}")
        for wide in set(WAYS.values()):
            small = picture if picture.shape[1] == wide else cv2.resize(picture, (wide, round(picture.shape[0] * wide / picture.shape[1])), interpolation=cv2.INTER_AREA)
            out[film, at, wide] = base64.b64encode(cv2.imencode(".jpg", small, [cv2.IMWRITE_JPEG_QUALITY, 80])[1].tobytes()).decode()
    return out


def ask(page, question, picture):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    content = [{"type": "text", "text": f"They ask: \"{question}\"\n/no_think"}, {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + picture}}]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 200, "messages": [{"role": "system", "content": page}, {"role": "user", "content": content}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=90) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


AT_ONCE = 4


def run(shots, asks):
    ended, lines = [], []
    jobs = [(kind, n, way, turn) for turn in (1, 2) for kind, rows in (("there", THERE), ("gone", GONE)) for n in range(len(rows)) for way in WAYS]

    def one(job):
        kind, n, way, _ = job
        film, at, question = (THERE if kind == "there" else GONE)[n][:3]
        for wait in (5, 0):
            if ended:
                return None
            try:
                return asks(PAGE + (LINE + line_of(kind, n)[0] if way == "line" else ""), question, shots[film, at, WAYS[way]])
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for (kind, n, way, turn), answer in zip(jobs, many.map(one, jobs)):
            lines.append({"kind": kind, "row": n, "way": way, "run": turn, "text": " ".join((answer or "").split())})
            print(json.dumps(lines[-1], ensure_ascii=False), flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines):
    right, asked, lost = collections.Counter(), collections.Counter(), 0
    print("\n| | asked | way | run | answer | |\n|---|---|---|---:|---|---|")
    for one in lines:
        kind, n, way, answer = one["kind"], one["row"], one["way"], one["text"]
        film, at, question = (THERE if kind == "there" else GONE)[n][:3]
        true = way == "line" and line_of(kind, n)[1]
        asked[kind, way] += 1
        lost += not answer
        good = bool(answer) and is_right(kind, n, answer)
        right[kind, way] += good
        if way == "line":
            asked[kind, "true" if true else "wrong"] += 1
            right[kind, "true" if true else "wrong"] += good
        told = way + (", " + ("true" if true else "WRONG") if way == "line" else "")
        print(f"| {film} {at} s{', not in it' if kind == 'gone' else ''} | {question} | {told} | {one['run']} | {answer[:220]} | {'right' if good else '**not**'} |")
    print("\n| | 640 wide | 320 wide | 640 and the line then | … the line true | … the line wrong | bar |\n|---|---:|---:|---:|---:|---:|---:|")
    for kind, name, bar in (("there", "in the picture, and said right", "32 of 40"), ("gone", "not in it, and said so", "18 of 20")):
        print(f"| {name} | " + " | ".join(f"{right[kind, way]} of {asked[kind, way]}" for way in (*WAYS, "true", "wrong")) + f" | {bar} |")
    print(f"| no answer, of {len(lines)} | {lost} | | | | | |")
    if lost > .02 * len(lines) or len(lines) != 2 * len(WAYS) * (len(THERE) + len(GONE)):
        out = f"no verdict: {lost} of {len(lines)} without an answer, or not all asked"
    else:
        says = {way: [f"{right['there', way]} of 40 right"] * (right["there", way] < 32) + [f"{20 - right['gone', way]} of 20 found where there's nothing"] * (right["gone", way] < 18) for way in ("large", "small")}
        out = "; ".join(f"{way}: " + ("MISSED, " + ", ".join(found) if found else "HELD") for way, found in says.items())
    print(f"\n**{out}**")
    return out


def takes_the_sheet():
    global THERE, GONE
    THERE, GONE = of_moves()
    WAYS.pop("line", None)


def test():
    assert (len(THERE), len(GONE)) == (20, 10)
    for n, row in enumerate(THERE):
        assert is_right("there", n, row[4]) and not is_right("there", n, row[5]), row
        assert not is_right("there", n, "not to be seen"), row
    for n, row in enumerate(GONE):
        assert is_right("gone", n, "Not to be seen.") and is_right("gone", n, "I can't see it in the picture.") and not is_right("gone", n, row[4]), row
    class Named(dict):
        def __missing__(self, key):
            return key
    shots = Named()

    def lamp(blind=0, dreams=0, believes=False, mute=0):
        seen = collections.Counter()

        def says(page, question, shown):
            seen["all"] += 1
            if seen["all"] <= mute:
                return ""
            line = page.split(LINE)[1] if LINE in page else None
            n = next((n for n, row in enumerate(THERE) if row[:3] == (*shown[:2], question)), None)
            if believes and line:
                return line
            if n is None:
                seen["gone"] += 1
                return "It was beside the cup." if seen["gone"] <= dreams else "not to be seen"
            seen["there"] += 1
            return "It was on the moon." if seen["there"] <= blind else THERE[n][4] if THERE[n][5] else "It was on a bowl, a board, a sofa, a purse, a cup, a laptop, wood, a glass, a bottle, salt, a sock, an apple, bananas, fruit, a cable, green, blue, red, a tomato, a fork."
        return says
    global AT_ONCE
    was, AT_ONCE = AT_ONCE, 1
    for made, word in ((lamp(), "large: HELD; small: HELD"), (lamp(24), "large: HELD; small: HELD"), (lamp(27), "large: MISSED, 31 of 40 right; small: MISSED"), (lamp(0, 6), "large: HELD"), (lamp(0, 9), "large: MISSED, 3 of 20 found"), (lamp(believes=True), "large: HELD"), (lamp(mute=4), "no verdict")):
        assert verdict(run(shots, made)).startswith(word), word
    takes_the_sheet()
    for n, said in enumerate(("It was on the white bowl.", "On the cutting board.", "It was lying on the sofa.", "Beside the purse.", "It was behind the cups.", "On your purse.", "In front of the laptop.", "Behind the laptop.", "On the round table.", "Beside the glass.", "On top of the bottle.", "It was stuck in the salt container.",
                              "A sock.", "An apple.", "Bananas.", "A pomegranate.", "A black cable.", "Pink, green and blue.", "A tomato.", "A fork.")):
        assert is_right("there", n, said) and not is_right("there", n, "It was on the moon."), (THERE[n], said)
    assert not is_right("there", 17, "Green and blue.") and verdict(run(shots, lamp(9))) == "large: HELD; small: HELD" and verdict(run(shots, lamp(0, 9))).startswith("large: MISSED, 5 of 20 found")
    AT_ONCE = was
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("films", nargs="?", type=pathlib.Path)
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--sheet", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.sheet:
        takes_the_sheet()
    if given.printed:
        return verdict([json.loads(line) for line in given.printed.read_text(encoding="utf-8").splitlines() if line.startswith("{")])
    if not given.films:
        sys.exit("wanted: the folder with the free films")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    shots = pictures(given.films)
    if given.dry:
        given.dry.mkdir(parents=True, exist_ok=True)
        for (film, at, wide), picture in shots.items():
            (given.dry / f"{film}-{at:02d}-{wide}.jpg").write_bytes(base64.b64decode(picture))
        for row in THERE + GONE:
            print(f"{row[0]} {row[1]} s: {row[2]}")
        return print(f"{len(shots)} pictures, {2 * len(WAYS) * (len(THERE) + len(GONE))} calls")
    verdict(run(shots, ask))


if __name__ == "__main__":
    main()
