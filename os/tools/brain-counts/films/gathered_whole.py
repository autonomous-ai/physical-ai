#!/usr/bin/env python3
"""What a look found and what others said: does each stand in the text of a thought, as news once and no more, and has the talk had it when it's asked? No model.

    python3 -B gathered_whole.py PLAYED...    folders of `run-scene.py made-film`, each with `made.thought.json`, `cases.json` and `brain/*.asked.jsonl`
    python3 -B gathered_whole.py --test

For a film whose looks have finds written for them (`film.py`: "changed: yes", "thing: new, a stapler ..."), each another thing. Every question is read as it was sent, none is rebuilt.
- **asked:** the look was asked and had this find for an answer. What was never asked can't be missing, and is counted by itself.
- **told:** the thing's name stands in a thought that began behind that answer. **As news:** in the last of its messages, what's before it being the day so far.
- **waiting:** in none, and no thought began behind it. The film ended first, so it isn't lost. **LOST:** in none, and thoughts did begin.
- **asked for:** at each line by name, whether one of the talk's own requests for it has the last find before it, wherever it had it from. A thought that has had it by then is counted beside it.
Bars, from the PM's five checks (#13331, 31 December): nothing lost, nothing as news twice, 20 of 20 asked for."""
import base64
import json
import pathlib
import re
import sys
import tempfile

# Of a thing it knows, where it lies now: that is what's new, and each time another word.
THING = re.compile(r"^thing: (?:new, an? |moved, .* beside the )(\w+)", re.M)
AGAIN, STEP = "the one you last wrote down, and the one you see now", "You think all day in short steps"


def text(content):
    return content if isinstance(content, str) else "\n".join(part.get("text", "") for part in content)


def rows(played, name):
    path = pathlib.Path(played) / "brain" / name
    if not path.exists():
        return []
    with open(path, encoding="utf-8") as file:
        return sorted(((one["scene_us"] / 1e6, [text(m["content"]) for m in one["body"]["messages"]], one["turn"]) for one in map(json.loads, filter(str.strip, file)) if one.get("scene_us")), key=lambda one: one[0])


def has(words, told):
    return bool(re.search(rf"(?<!\w){re.escape(words)}(?!\w)", told, re.I))


def lines(played):
    """[(when it had ended, its words)], each line heard, from the recording."""
    path, heard = pathlib.Path(played) / "rec.jsonl", {}
    with open(path, encoding="utf-8") as file:
        for one in map(json.loads, file):
            if one.get("header", {}).get("topic") == "hearing/line":
                line = json.loads(base64.b64decode(one["payload_b64"]))
                if line.get("final") and line.get("words"):
                    heard.setdefault(line["line"], (one["recv_us"] / 1e6, line["words"]))
    return sorted(heard.values())


def tell(what, at, thoughts):
    behind = [messages for then, messages, _ in thoughts if then >= at]
    news = sum(has(what, messages[-1]) for messages in behind)
    if news:
        return "twice" if news > 1 else "once"
    if any(has(what, message) for messages in behind for message in messages[1:]):
        return "known alone"
    return "LOST" if behind else "waiting"


def read(played):
    played = pathlib.Path(played)
    asked = rows(played, "thought.asked.jsonl")
    thoughts = [one for one in asked if STEP in one[1][0]]
    with open(played / "made.thought.json", encoding="utf-8") as file:
        turns = json.load(file)["turns"]
    # Which of its answers a question was given stands beside it. A thought begins with a find within some ms of its answer, by another clock's rounding.
    given = [(at + turns[n]["first_ms"] / 1000 - 0.3, found[1]) for at, _, n in asked if n < len(turns) and turns[n].get("whole") and (found := THING.search(turns[n]["say"]))]
    # A find may be asked of twice, the second time beside a still picture, and is then one find all the same.
    # A mug that is told as new and later as moved: its own word stands in each of those, so there it's the whole phrase.
    things = {found[1]: found[0].removeprefix("thing: ") for turn in turns if turn.get("whole") and (found := THING.search(turn["say"]))}
    said = [line for turn in turns if turn.get("whole") for line in {re.sub(r"^thing: ", "", one) for one in turn["say"].split("\n") if one.startswith("thing: ")}]
    phrase = lambda name: things[name] if len({line for line in said if has(name, line)}) > 1 else name
    # Looked at a second time much later, it's still the find of the first time.
    first = {}
    for at, name in given:
        first.setdefault(name, at)
    given = [(at, name) for name, at in first.items()]
    written = len({found[1] for turn in turns if turn.get("whole") and (found := THING.search(turn["say"]))})
    heard = lines(played)
    called = [(at, words) for at, words in heard if re.match(r"(hey )?lamp\b", words, re.I)]
    others = [one for one in heard if one not in called]
    talk = [one for name in ("model.asked.jsonl", "asked.asked.jsonl") for one in rows(played, name)]
    answers = []
    for n, (at, words) in enumerate(called):
        before = [name for then, name in given if then <= at]
        if before:
            until = called[n + 1][0] if n + 1 < len(called) else at + 25
            its = [messages for then, messages, _ in talk if at - 0.3 <= then < until - 0.3 and has(words, messages[-1])]
            answers.append((before[-1], any(has(before[-1], message) for messages in its for message in messages), len(its), any(has(before[-1], message) for then, messages, _ in thoughts if then <= at for message in messages[1:])))
    return {"written": written, "thoughts": len(thoughts), "finds": {name: tell(phrase(name), at, thoughts) for at, name in given},
            "lines": {f"{words} ({n})": tell(words, at, thoughts) for n, (at, words) in enumerate(others)}, "asked for": answers}


def show(played):
    got = read(played)
    with open(pathlib.Path(played) / "cases.json", encoding="utf-8") as file:
        name = json.load(file)["cases"][0]["film"]
    print(f"### {name}: {got['thoughts']} thoughts, {len(got['finds'])} of {got['written']} finds asked and given")
    for kind in ("finds", "lines"):
        count = {word: [one for one, how in got[kind].items() if how == word] for word in ("once", "twice", "known alone", "waiting", "LOST")}
        print(f"  {kind}, {len(got[kind])}: " + ", ".join(f"{len(ones)} {word}" for word, ones in count.items()) + "".join(f"\n    {word}: {'; '.join(count[word])}" for word in ("twice", "LOST") if count[word]))
    if got["asked for"]:
        print(f"  asked for, {len(got['asked for'])}: the talk had it in {sum(one[1] for one in got['asked for'])}, a thought had had it by then in {sum(one[3] for one in got['asked for'])}, no request of the talk's at all in {sum(not one[2] for one in got['asked for'])}")
    return got


def test():
    assert [THING.search(f"changed: yes\nthing: {one}")[1] for one in ("new, a mug on the desk", "moved, the mug, now beside the lantern")] == ["mug", "lantern"]
    news = lambda name: {"first": AGAIN, "whole": True, "first_ms": 500, "say": f"changed: yes\nthing: new, a {name} on the desk\nwho: no"}
    turns = [news("stapler"), news("teapot"), news("cactus"), news("ruler"), news("candle"), {"first": AGAIN, "again": True, "first_ms": 500, "say": "changed: no"}, {"first": STEP, "again": True, "first_ms": 1, "say": "x"}]
    asked = lambda at, turn, *messages: {"scene_us": int(at * 1e6), "turn": turn, "body": {"messages": [{"content": one} for one in messages]}}
    look, step = [{"type": "text", "text": "You get " + AGAIN}, {"type": "image_url"}], STEP + ". A cactus is a plant."
    heard = lambda at, n, words: {"recv_us": int(at * 1e6), "header": {"topic": "hearing/line"}, "payload_b64": base64.b64encode(json.dumps({"line": n, "final": True, "words": words}).encode()).decode()}
    with tempfile.TemporaryDirectory() as made:
        folder = pathlib.Path(made)
        (folder / "brain").mkdir()
        put = lambda name, ones: (folder / name).write_text("".join(json.dumps(one) + "\n" for one in ones), encoding="utf-8")
        (folder / "made.thought.json").write_text(json.dumps({"turns": turns}))
        (folder / "cases.json").write_text(json.dumps({"cases": [{"film": "made"}]}))
        put("rec.jsonl", [{"recording": 1}, heard(9, "a", "Did you see the mail?"), heard(9.1, "a", "Did you see the mail?"), heard(50, "b", "Hey Lamp, what is different?"), heard(70, "c", "Too late for this one.")])
        put("brain/thought.asked.jsonl", [asked(10, 0, look), asked(11, 6, step, "news: a stapler. Did you see the mail?"), asked(20, 1, look), asked(21, 6, step, "so far: a stapler", "news: a teapot"), asked(30, 2, look),
                                          asked(31, 6, step, "news: a teapot"), asked(40, 3, look), asked(41, 5, look), asked(52, 6, step, "so far: a ruler", "news: none"), asked(60, 4, look)])
        put("brain/model.asked.jsonl", [asked(51, 0, "You talk. Since then: a ruler", "Hey Lamp, what is different?")])
        got = show(folder)
        # The page itself speaks of a cactus: that's no thought that was told of it.
        assert got["finds"] == {"stapler": "once", "teapot": "twice", "cactus": "LOST", "ruler": "known alone", "candle": "waiting"} and got["written"] == 5, got
        assert list(got["lines"].values()) == ["once", "waiting"] and got["asked for"] == [("ruler", True, 1, False)], got
        put("brain/model.asked.jsonl", [asked(51, 0, "You talk.", "Hey Lamp, what is different?")])
        assert read(folder)["asked for"] == [("ruler", False, 1, False)]
        (folder / "brain/model.asked.jsonl").unlink()
        assert read(folder)["asked for"] == [("ruler", False, 0, False)]
        # Told as new, and in the next thought as moved: each once.
        moved = dict(news("mug"), say="changed: yes\nthing: moved, the mug, now beside the lantern\nwho: no")
        (folder / "made.thought.json").write_text(json.dumps({"turns": [news("mug"), moved, {"first": STEP, "again": True, "first_ms": 1, "say": "x"}]}))
        put("brain/thought.asked.jsonl", [asked(10, 0, look), asked(11, 2, step, "new, a mug on the desk"), asked(20, 1, look), asked(21, 2, step, "moved, the mug, now beside the lantern")])
        assert read(folder)["finds"] == {"mug": "once", "lantern": "once"}, read(folder)["finds"]
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        for one in sys.argv[1:]:
            show(one)
    else:
        sys.exit(__doc__)
