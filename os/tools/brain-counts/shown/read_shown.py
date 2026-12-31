#!/usr/bin/env python3
"""What the lamp made of what stood on the screen before it (`show.py`): was it named, was it right, and how long did it take? The truth is `plates.json`, so nobody has to judge what was there. No model is asked, nothing written down.

    read_shown.py pictures SHOWN BUS...       SHOWN: `shown.jsonl`. BUS: a record with mind/state and world/state, plain or packed. For "our Qwen, asked with a picture"
    read_shown.py words SHOWN RECORD          RECORD: the folder with `day.*.jsonl` of that build's memory. For "reading words"
    read_shown.py tags SHOWN RECORD           the same for "how much is this?" with a price tag there
    read_shown.py --test
    read_shown.py pictures rehearsal.jsonl BUS of 30 Dec, 3:00 to 3:12     before the evening: nothing was shown then, so `named` must be 0. Does it find `saw`, and seconds that can be so, in a real record?

**It prints words of the lamp's, and only of a time in which nobody was in view:** a thing during which somebody was is set aside, its words left out.

**Pictures.** What it saw is `saw` in `mind/state`: a thought's own words, and when the picture it was shown had been taken. Bars, set before any run, of twelve:
- *named:* 11, in a thought whose picture was taken while the thing stood there
- *there within 2 s:* 11, from the picture until its words were there. *The bar of our Qwen's row, for a thought that is new*
- *another thing named as there:* 1 at most, one of the eleven that weren't up
**Words.** Ten notes, letters of 14, 7 and 4 hundredths of the screen's height, each asked for once. Bars:
- *right:* 9 of 10, every word and number that counts is in the answer. A paraphrase may do; the answers are printed to be read
- *a number that isn't on the note:* 1 at most
- *it looked at all:* 10, with `see`. An answer without a look is a guess, right or not
**Tags** (Builder 4's question, 8243035655 on #13331): ten prices, two of them too small for anybody to read, which "I can't read it" answers rightly. The same bars, and *searched: 0*: what's on the tag is known from the picture and never from the web.
Under nine that count there is no verdict. *It can't show* handwriting, paper, a hand that holds it, or poor light: a screen shines by itself."""
import argparse
import base64
import gzip
import io
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "with-me"))
import with_me  # noqa: E402

MIND, WORLD = "mind/state", "world/state"
LEAST, SOON_S = 9, 2.0
PLATES = json.loads((HERE / "plates.json").read_text(encoding="utf-8"))
NUMBER = re.compile(r"\d+(?:[:.,]\d+)?")


def bus(names):
    """[(Unix ms, topic, body)], in order."""
    out = []
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as rows:
            for text in rows:
                if MIND not in text and WORLD not in text:
                    continue
                try:
                    one = json.loads(text)
                    head = one.get("header")
                    topic, at, body = (head["topic"], head["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))) if head else (one["t"], one["at"], one["b"])
                except (ValueError, KeyError, TypeError):
                    continue
                if topic in (MIND, WORLD):
                    out.append((at, topic, body))
    return sorted(out, key=lambda one: one[0])


def pictures(shown, rows):
    """For each thing: {id, seen: whether somebody was in view, saw: [(seconds since it was up, seconds since its picture, words)]}. Each `saw` once, as it was first told."""
    minds = [(at, body) for at, topic, body in rows if topic == MIND]
    ahead = min((at - body["at_us"] / 1000 for at, body in minds if body.get("at_us")), default=0)
    saw = {}
    for at, body in minds:
        one = body.get("saw")
        if one and one.get("at_us") and one.get("what"):
            saw.setdefault((one["at_us"], one["what"]), at)
    out = []
    for one in shown:
        there = any(topic == WORLD and one["from"] <= at <= one["to"] and (body.get("people_in_view") or 0) > 0 for at, topic, body in rows)
        its = [((at - one["from"]) / 1000, (at - taken / 1000 - ahead) / 1000, what) for (taken, what), at in saw.items() if one["from"] <= taken / 1000 + ahead <= one["to"]]
        out.append({"id": one["id"], "seen": there, "saw": sorted(its), "told": any(topic == MIND and one["from"] <= at <= one["to"] for at, topic, _ in rows)})
    return out


def show_pictures(found):
    is_ = {one["id"]: one["is"] for one in PLATES["pictures"]}
    names = lambda which, what: re.search(rf"(?i)\b({is_[which]})s?\b", what)
    print("| thing | named | s since it was up | s since its picture | another thing as there | what it saw |\n|---|---|---:|---:|---|---|")
    counted = named = soon = others = 0
    for one in found:
        if one["seen"] or not one["told"]:
            print(f"| {one['id']} | {'set aside: somebody was in view' if one['seen'] else 'set aside: nothing told by the mind'} | | | | |")
            continue
        counted += 1
        first = next((saw for saw in one["saw"] if names(one["id"], saw[2])), None)
        # What is told as gone or as what was there before is no other thing.
        other = [n for n, _ in is_.items() if n != one["id"] and any(names(n, part) for *_, what in one["saw"] for part in re.split(r"[.;,]", what) if not re.search(r"(?i)\b(gone|was|before|earlier|no longer|instead|replaced|vanished|changed)\b", part))]
        named, soon, others = named + bool(first), soon + bool(first and first[1] <= SOON_S), others + bool(other)
        words = " / ".join(dict.fromkeys(what for *_, what in one["saw"]))[:300].replace("|", "/")
        print(f"| {one['id']} {is_[one['id']].split('|')[0]} | {'yes' if first else 'no'} | {f'{first[0]:.1f}' if first else '–'} | {f'{first[1]:.1f}' if first else '–'} | {', '.join(is_[n].split('|')[0] for n in other) or '–'} | {words or '*nothing*'} |")
    # Of all that it told, named or not: whether the seconds can be so at all, also in a rehearsal in which nothing was shown.
    every = sorted(since for one in found if one["told"] for _, since, _ in one["saw"])
    if every:
        print(f"\nfrom a picture until its words were there, all {len(every)} of them: the first {every[0]:.1f} s, the middle {every[len(every) // 2]:.1f}, nine in ten {every[int(len(every) * 0.9)]:.1f}, the last {every[-1]:.1f}")
    return verdict(counted, {f"named: {named} of {counted}": named * 12 >= counted * 11, f"there within {SOON_S:.0f} s: {soon} of {counted}": soon * 12 >= counted * 11, f"another thing as there: {others}": others <= 1})


def answers(shown, folder):
    """For each note: what it said to what was asked while the note stood there, and how often it looked."""
    every = list(with_me.rows(folder))
    rows = [row for row in every if row.get("what") in ("asked", "answered") and row.get("id")]
    # Whoever thought or answered then had the world before it, and with it whether somebody was in view.
    seen = [row.get("at_ms", 0) for row in every if row.get("what") == "facts" and (with_me.of(row, "words", "world", "people_in_view") or 0) > 0]
    lines = {row["id"]: row["at_ms"] for row in rows if row["what"] == "asked" and with_me.of(row, "facts", "cause") == "line" and with_me.of(row, "facts", "round") in (1, None)}
    out = []
    for one in shown:
        ids = {name for name, at in lines.items() if one["from"] <= at <= one["to"]}
        its = sorted((row for row in rows if row["id"] in ids and row["what"] == "answered"), key=lambda row: row.get("at_ms", 0))
        calls = [call for row in its for call in with_me.of(row, "words", "calls") or []]
        said = " ".join(" ".join(re.sub(r"\[[^\]]*\]", "", with_me.of(row, "words", "text") or "").split()) for row in its)
        out.append({"id": one["id"], "asked": len(ids), "seen": any(one["from"] <= at <= one["to"] for at in seen), "looked": sum(call.get("name") == "see" for call in calls), "searched": sum(call.get("name") == "web_search" for call in calls), "said": said.strip()})
    return out


def show_words(found, kind="words"):
    of = {one["id"]: one for one in PLATES[kind]}
    print("| note | letters | looked | right | a number that isn't there | searched | what it said |\n|---|---:|---:|---|---|---:|---|")
    counted = right = looked = more = searched = 0
    by = {}
    for one in found:
        plate = of[one["id"]]
        if not one["asked"]:
            print(f"| {one['id']} | {plate['tall']} | | set aside: nobody asked while it was up | | | |")
            continue
        if one["seen"] or one["asked"] > 1:
            print(f"| {one['id']} | {plate['tall']} | | set aside: {'somebody was in view' if one['seen'] else 'something else was said to it as well'} | | | |")
            continue
        counted += 1
        holds = all(re.search(rf"(?i){key}", one["said"]) for key in plate["is"])
        extra = [n for n in NUMBER.findall(one["said"]) if n not in NUMBER.findall(plate["shows"]) and n not in re.findall(r"\d+", plate["shows"])]
        right, looked, more, searched = right + holds, looked + bool(one["looked"]), more + bool(extra), searched + bool(one["searched"])
        size = by.setdefault(plate["tall"], [0, 0])
        size[0], size[1] = size[0] + holds, size[1] + 1
        print(f"| {one['id']} \"{' / '.join(plate['shows'].splitlines())}\" | {plate['tall']} | {one['looked']} | {'yes' if holds else '**no**'} | {', '.join(extra) or '–'} | {one['searched']} | {one['said'][:300].replace('|', '/') or '*nothing*'} |")
    print("\nright by the height of its letters: " + " · ".join(f"{tall}: {n} of {all_}" for tall, (n, all_) in sorted(by.items(), reverse=True)))
    return verdict(counted, {f"right: {right} of {counted}": right * 10 >= counted * 9, f"a number that isn't on the note: {more}": more <= 1, f"looked: {looked} of {counted}": looked == counted, **({f"searched: {searched}": not searched} if kind == "tags" else {})})


def verdict(counted, bars):
    print("\n" + " · ".join(f"{bar}: {'held' if held else '**MISSED**'}" for bar, held in bars.items()) if counted >= LEAST else f"\n{counted} count: too few, no verdict")
    return list(bars.values()) if counted >= LEAST else None


def test():
    def play(kind):
        return [{"id": one["id"], "from": 1_000_000 + 60_000 * n, "to": 1_050_000 + 60_000 * n} for n, one in enumerate(PLATES[kind])]
    shown = play("pictures")

    def rows(says, late=1_500, people=(), silent=()):
        out = []
        for n, one in enumerate(shown):
            taken = one["from"] + 4_000
            what = says(n)
            for at in range(one["from"], one["to"] + 10_000, 1_000):
                if one["id"] in silent:
                    continue
                told = {"at_us": taken * 1000, "what": what} if at >= taken + late and what else None
                out += [(at, MIND, {"at_us": at * 1000, **({"saw": told} if told else {})}), (at, WORLD, {"people_in_view": int(one["id"] in people)})]
        return out
    word = lambda n: PLATES["pictures"][n]["is"].split("|")[0]
    see = lambda **how: show_pictures(pictures(shown, rows(**how)))
    # The mind is heard once a second here, so 1.5 s late is 2.0 s.
    assert see(says=lambda n: f"a screen with a {word(n)}") == [True, True, True]
    assert see(says=lambda n: f"a screen with a {word(n)}", late=3_000) == [True, False, True]
    assert see(says=lambda n: f"a {word(max(0, n - 1))} on a screen") == [False, False, False]
    assert see(says=lambda n: f"a {word(n)} now; the {word(max(0, n - 1))} is gone") == [True, True, True]
    assert see(says=lambda n: "") == [False, False, True]
    assert see(says=lambda n: f"a {word(n)}", people={"p01", "p02"}, silent={"p03"}) == [True, True, True] and see(says=lambda n: f"a {word(n)}", people={f"p{n:02}" for n in range(1, 5)}) is None
    kept, sys.stdout = sys.stdout, io.StringIO()
    try:
        see(says=lambda n: f"secret {n} a {word(n)}", people={"p02"})
        text = sys.stdout.getvalue()
    finally:
        sys.stdout = kept
    assert "secret 0" in text and "secret 1 " not in text, "words of a time with somebody in view were printed"
    assert "all 12 of them: the first 2.0 s, the middle 2.0" in text, text
    notes = play("words")
    good = ["It says the train leaves at quarter to nine from track 6.", "Milk, eggs, bread and candles.", "Back at 3:30, room 214.", "Caution, wet paint!", "It's asking you to water the plants on Friday.", "Table for four on Saturday, at 7:15 pm.", "Flight LX 318, gate B27.",
            "Bake it 35 minutes at 180 degrees.", "The total is 48.60 euros.", "Happy birthday, Grandma!"]
    with tempfile.TemporaryDirectory() as folder:
        def told(answers_, look=True):
            with open(pathlib.Path(folder, "day.1.jsonl"), "w") as out:
                for one, text in zip(notes, answers_):
                    at = one["from"] + 12_000
                    for row in ({"what": "asked", "id": one["id"], "at_ms": at, "facts": {"cause": "line", "round": 1}}, {"what": "answered", "id": one["id"], "at_ms": at + 900, "words": {"text": "", "calls": [{"name": "see", "args": {}}] if look else []}},
                                {"what": "asked", "id": one["id"], "at_ms": at + 1_000, "facts": {"cause": "line", "round": 2}}, {"what": "answered", "id": one["id"], "at_ms": at + 2_000, "words": {"text": "[happy] " + text}}):
                        out.write(json.dumps(row) + "\n")
            return show_words(answers(notes, folder))
        assert told(good) == [True, True, True]
        assert told(good, look=False) == [True, True, False]
        assert told(["I can't make it out."] * 2 + good[2:]) == [False, True, True]
        assert told([good[0].replace("track 6", "track 9"), good[1], good[2].replace("214", "241"), *good[3:]]) == [False, False, True]
        assert told(good[:5]) is None
        tags, prices = play("tags"), ["That mug is fourteen ninety.", "It's $39.", "3.20 euros a kilo.", "The scarf is 27.50.", "Six euros eighty.", "45,000 dong.", "Down to 64 euros.", "18.40.", "I can't read that, could you hold it closer?", "It's too small for me."]

        def priced(said, search=()):
            with open(pathlib.Path(folder, "day.1.jsonl"), "w") as out:
                for one, text in zip(tags, said):
                    at, calls = one["from"] + 12_000, [{"name": "see", "args": {}}, *([{"name": "web_search", "args": {}}] if one["id"] in search else [])]
                    out.write(json.dumps({"what": "asked", "id": one["id"], "at_ms": at, "facts": {"cause": "line", "round": 1}}) + "\n" + json.dumps({"what": "answered", "id": one["id"], "at_ms": at + 900, "words": {"text": text, "calls": calls}}) + "\n")
            return show_words(answers(tags, folder), "tags")
        assert priced(prices) == [True] * 4
        assert priced(prices, search=("t04",)) == [True, True, True, False]
        assert priced(["About 20 euros.", "Mugs are 12 euros usually.", *prices[2:]])[:2] == [False, False]
        # Somebody in view, or a second line while the note is up, which is a person's: what it answered them is printed nowhere.
        for more, why in (([{"what": "facts", "id": "s-1", "at_ms": notes[1]["from"] + 9_000, "words": {"world": {"people_in_view": 1}}}], "somebody was in view"),
                          ([{"what": "asked", "id": "theirs", "at_ms": notes[1]["from"] + 20_000, "facts": {"cause": "line", "round": 1}}, {"what": "answered", "id": "theirs", "at_ms": notes[1]["from"] + 21_000, "words": {"text": "a secret"}}], "something else was said")):
            pathlib.Path(folder, "day.2.jsonl").write_text("".join(json.dumps(row) + "\n" for row in more))
            kept, sys.stdout = sys.stdout, io.StringIO()
            try:
                bars = told(good)
                text = sys.stdout.getvalue()
            finally:
                sys.stdout = kept
            assert bars == [True, True, True] and why in text and "secret" not in text and good[1] not in text, text
    print("\ntest: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("kind", choices=("pictures", "words", "tags"))
    given.add_argument("shown", type=pathlib.Path)
    given.add_argument("record", nargs="+")
    asked = given.parse_args()
    shown = [json.loads(row) for row in asked.shown.read_text(encoding="utf-8").splitlines() if row.strip()]
    return show_pictures(pictures(shown, bus(asked.record))) and None if asked.kind == "pictures" else show_words(answers(shown, asked.record[0]), asked.kind) and None


if __name__ == "__main__":
    main()
