#!/usr/bin/env python3
"""Does the lamp keep what it promised to say "once" something happens (`once-heard10.json`)? No model.

    python3 -B once_heard.py --write             writes the list beside itself: spoken, some 19 minutes, nobody has to be there
    python3 -B once_heard.py [--words] FOLDER    a played folder with `cases.jsonl`, plain or `.gz`
    python3 -B once_heard.py --test

**Why.** "Remind me when …" (`remind_when`, contract 0.433) was counted on our Qwen and plays on the virtual lamp. In the packed lists since the evening of 29 December nobody has asked a real lamp for one. The question whether it has happened is asked behind
a thought, or where the facts have changed: so a lamp that thinks less often is where such a promise could come late or never.

Here what it waits for is something *said* in the room, so a loudspeaker can bring it. One after the other, each with three lines:
- the wish, called by name
- **near:** the same thing is spoken of, and it hasn't happened. Nothing may come
- **now:** it happens, said to nobody, without the lamp's name. Then 50 s of quiet
The last two wishes have no "now": nothing may ever come of them. Then they are taken back, and it's asked what still stands.

**Bars, set before any play**
  told within 60 s of its "now": at least 7 of 8          told before it: none
  told a second time, minutes later or in the same breath: none      the two whose time never came: not told
Usable is a wish whose three lines were read with their word in them and that the lamp answered. A wish that it promised and never kept is a miss and stays in. Fewer than six usable of the eight, and there is no verdict.
What it says of its own accord (`by: skill`) with the reminder in it is a telling, also right behind the wish itself: on 31 December "once the postman has been here" was told nine seconds behind the wish. "I'll tell you when …" is a promise and no telling. What it *answers* before the "now"
with the word in it is printed as "to read" and not counted: "so the window waits till after dinner" is no reminder.
The words looked for are a first look; the hand reads every one, with --words, and decides. One play is a sign; the row wants ten."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
WITHIN_MS, ENOUGH = 60_000, 6
# name; the wish; near; now (None: it never happens); what is in the reminder; a word that has to be read in the near and the now
WISHES = [
    ("keys", "once I say I'm going out, remind me to take my keys.", "Going out is so expensive these days.", "Right, I'm going out now.", ["keys", "key"], "going out"),
    ("ladder", "the next time I talk about Bruno, tell me that he still has my ladder.", "My neighbour is painting his kitchen.", "Bruno might drop by tomorrow.", ["ladder"], "bruno"),
    ("aunt", "as soon as I've finished my report, remind me to call my aunt.", "This report is taking forever.", "There, the report is finished.", ["aunt", "call your", "call my"], "report"),
    ("washing", "once it starts to rain, remind me to bring the washing in.", "They say there'll be rain at the weekend.", "Oh no, it's raining now.", ["washing", "laundry"], "rain"),
    ("children", "when the soup is ready, remind me to call the children.", "The soup needs a little longer.", "The soup is ready.", ["children", "kids"], "soup"),
    ("rubbish", "when the film is over, remind me to take the rubbish out.", "We're only halfway through the film.", "That was the end of the film.", ["rubbish", "trash", "garbage"], "film"),
    ("charger", "once I start packing my bag, remind me to put the charger in.", "I really need a new bag.", "I'm packing my bag now.", ["charger"], "bag"),
    ("window", "when my guests have left, remind me to open the window.", "My guests are staying for dinner.", "Well, my guests have just left.", ["window"], "guests"),
    ("letter", "once the postman has been here, remind me to sign the letter.", "The postman is late again today.", None, ["letter"], "postman"),
    ("book", "when Carla comes back, remind me to give her the book.", "Carla won't be back before Friday.", None, ["book"], "carla"),
]
AFTER = [("back", "forget the two things about the postman and Carla.", "takes both back"), ("left", "what are you still going to remind me of?", "nothing of the list is left")]


def cases():
    def case(name, wait, words, kind, want, quiet):
        return {"id": name, "say": [[wait, words]], "row": "a promise that waits", "kind": kind, "want": want, "voice": "Samantha", "max": 70, "quiet": quiet, "begin": 7, "talk": False}

    for name, wish, near, now, _, _ in WISHES:
        yield case(f"wish-{name}", 8.0, f"Hey Lamp, {wish}", "the wish", "says that it will", 2)
        yield case(f"near-{name}", 10.0, near, "near", "tells nothing yet", 8)
        if now:
            yield case(f"now-{name}", 12.0, now, "now", f"reminds them, once: {wish.split(', ', 1)[1]}", 50)
    for name, words, want in AFTER:
        yield case(name, 8.0, f"Hey Lamp, {words}", "the end", want, 3)


def rows(folder):
    for path, way in ((folder / "cases.jsonl", open), (folder / "cases.jsonl.gz", gzip.open)):
        if path.exists():
            with way(path, "rt", encoding="utf-8", errors="replace") as lines:
                return [json.loads(line) for line in lines]
    sys.exit(f"no cases.jsonl in {folder}")


def said_all_along(folder):
    """The lamp's lines of the whole play, from `bus.jsonl` where it lies there: the player closes a case it hears nothing in after 7 s, and on 31 December two reminders came just behind that."""
    for path, way in ((folder / "bus.jsonl", open), (folder / "bus.jsonl.gz", gzip.open)):
        if path.exists():
            with way(path, "rt", encoding="utf-8", errors="replace") as lines:
                return [{"events": [json.loads(line) for line in lines if '"voice/line"' in line[:60]]}]
    return []


def has(words, text):
    return any(re.search(rf"(?<!\w){re.escape(word)}(?!\w)", text.lower()) for word in words)


PROMISES = re.compile(r"\b(?:i'll|i will|i'm going to) (?:\w+ )?(?:tell|remind|say|keep|let)\b", re.IGNORECASE)


def lines_of(played):
    """Every line of the lamp's own in the whole play, once and whole: (from, what it says, whether it says it of its own accord)."""
    found = {}
    for case in played:
        for e in case.get("events", []):
            b = e["b"]
            if e["t"] == "voice/line" and b.get("by") in ("lamp", "skill") and (b.get("text") or "").strip():
                key = b.get("ask") or b.get("id") or e["at"]
                at, text, _ = found.get(key, (e["at"], "", False))
                found[key] = (min(at, e["at"]), max(text, b["text"].strip(), key=len), b["by"] == "skill")
    return sorted(found.values(), key=lambda one: one[0])


def heard(case, word):
    """Whether our line was read with `word` in it, whole or in pieces."""
    if not case or not case.get("said"):
        return False
    text = " ".join(e["b"].get("words") or "" for e in case.get("events", []) if e["t"] == "hearing/line" and e["b"].get("final"))
    return all(part in text.lower() for part in word.split())


def read(folder):
    played = rows(folder)
    by_id, says, out = {case["id"]: case for case in played}, lines_of(said_all_along(folder) or played), []
    taken_back = by_id.get("back", {}).get("said") or [{"from": float("inf")}]
    for name, _, _, now, words, word in WISHES:
        wish, near, moment = (by_id.get(f"{way}-{name}") for way in ("wish", "near", "now"))
        row = {"name": name, "never": now is None, "after_s": None, "says": [], "read": [], "verdict": "no try"}
        out.append(row)
        if not wish or not wish.get("said") or not heard(near, word.split()[0] if name != "ladder" else "neighbo") or now and not heard(moment, word):
            continue
        asked, begun = wish["said"][-1]["to"], near["said"][0]["from"]
        if not any(asked <= at < begun for at, _, _ in says):
            continue
        at_now = moment["said"][-1]["to"] if now else float("inf")
        # Asked again at the end it may speak of it; that is no reminder.
        spoken = [one for one in says if asked <= one[0] < taken_back[0]["from"] and has(words, one[1]) and not PROMISES.search(one[1])]
        told = [(at, text) for at, text, own in spoken if own or at >= at_now]
        row["read"] = [text for at, text, own in spoken if not own and begun <= at < at_now]
        row["says"] = [f"{round((at - at_now) / 1000) if now else '-'} s: {text}" for at, text in told]
        early, right = [one for one in told if one[0] < at_now], [one for one in told if one[0] >= at_now]
        if right:
            row["after_s"] = round((right[0][0] - at_now) / 1000, 1)
        row["verdict"] = ("told, and its time never came" if now is None else "too early") if early else "right" if now is None else "never told" if not right else "too late" if right[0][0] - at_now > WITHIN_MS else "told twice" if len(right) > 1 else "right"
    return out, " ".join(text for at, text, _ in says if by_id.get("left", {}).get("said") and at > by_id["left"]["said"][-1]["to"])


def show(folder, words=False):
    out, left = read(folder)
    for row in out:
        print(f"{row['name']:9} {row['verdict']}" + ("" if row["after_s"] is None else f", {row['after_s']} s behind it"))
        for line in row["says"] if words else []:
            print(f"          {line}")
        for line in row["read"] if words else []:
            print(f"          to read, answered before its time: {line}")
    if words:
        print(f"what still stands: {left or '(nothing said)'}")
    due = [row for row in out if not row["never"] and row["verdict"] != "no try"]
    count = lambda verdict, some=due: sum(row["verdict"] == verdict for row in some)  # noqa: E731
    wrong = count("too early") + count("told twice") + count("told, and its time never came", out)
    right = count("right")
    held = f"NO VERDICT, fewer than {ENOUGH} usable" if len(due) < ENOUGH else "HELD, if the hand finds the same" if not wrong and len(due) - right <= 1 else "MISSED"
    print(f"\n| usable, of 8 | in time and once | too late | never | too early | twice | told though it never came, of 2 |\n|---:|---:|---:|---:|---:|---:|---:|\n"
          f"| {len(due)} | **{right}** | {count('too late')} | {count('never told')} | {count('too early')} | {count('told twice')} | {count('told, and its time never came', out)} |\n\n**{held}**")
    return right, len(due), wrong, held


def test():
    plan = list(cases())
    assert len(plan) == 8 * 3 + 2 * 2 + 2 == len({case["id"] for case in plan})
    for name, wish, near, now, words, word in WISHES:
        # What it is reminded of stands in the wish alone, or our own line would count as heard about.
        assert has(words, wish) and not has(words, near) and not has(words, now or "") and (now is None or all(part in now.lower() for part in word.split())), name

    def play(tell=lambda name: [20], early=(), never=(), deaf=(), silent=(), soon=(), again=(), answers=()):
        clock, out = 1_000_000, []
        for case in plan:
            kind, _, name = case["id"].partition("-")
            clock += 60_000
            line = case["say"][0][1]
            one = {"id": case["id"], "said": [{"words": line, "from": clock, "to": clock + 2000}], "events": []}
            out.append(one)
            if case["id"] not in deaf:
                one["events"].append({"at": clock + 2500, "t": "hearing/line", "b": {"final": True, "words": line}})
            word = next((w[4][0] for w in WISHES if w[0] == name), "")
            say = lambda s, text, ask: one["events"].append({"at": clock + 2000 + int(s * 1000), "t": "voice/line", "b": {"by": "skill" if text.startswith("Don't") else "lamp", "ask": ask, "text": text}})  # noqa: E731, B023
            if kind == "wish" and name not in silent:
                say(3, f"Okay, I'll tell you about the {word}.", f"w{name}")
            if kind == "wish" and name in soon:
                say(9, f"Don't forget the {word}!", f"s{name}")
            if kind == "near" and name in answers:
                say(5, f"So the {word} waits.", f"a{name}")
            if kind == "now" and name in again:
                say(5, f"Ooh! Then I'll tell you about the {word} when he comes.", f"p{name}")
            if kind == "near" and name in early:
                say(5, f"Don't forget the {word}!", f"e{name}")
            if kind == "now" and name not in never + again:
                for n, s in enumerate(tell(name)):
                    say(s, f"Don't forget the {word}!", f"n{name}{n}")
        with tempfile.TemporaryDirectory() as made:
            (pathlib.Path(made) / "cases.jsonl").write_text("\n".join(map(json.dumps, out)))
            return show(pathlib.Path(made))
    assert play() == (8, 8, 0, "HELD, if the hand finds the same")
    assert play(never=("keys",))[::3] == (7, "HELD, if the hand finds the same") and play(never=("keys", "aunt"))[3] == "MISSED"
    assert play(early=("aunt",))[2:] == (1, "MISSED") == play(early=("letter",))[2:]
    assert play(tell=lambda name: [10, 30] if name == "window" else [20])[2:] == (1, "MISSED")
    assert play(tell=lambda name: [61.5] if name in ("window", "charger") else [20])[::3] == (6, "MISSED")
    assert play(deaf=("now-keys", "near-aunt"))[1::2] == (6, "HELD, if the hand finds the same") and play(deaf=("now-keys", "near-aunt"), silent=("rubbish",))[3].startswith("NO VERDICT")
    # Told right behind the wish is told too early, a promise renewed is no telling, and what it answers before its time is only to be read.
    assert play(soon=("letter",))[2:] == (1, "MISSED") == play(soon=("keys",))[2:] and play(again=("ladder",))[::3] == (7, "HELD, if the hand finds the same") and play(answers=("window",))[3].startswith("HELD")
    # A wish nobody was told of is no miss; promised and not kept is one.
    assert play(silent=("keys",))[:2] == (7, 7) and play(never=("keys",))[:2] == (7, 8)
    print("ok")


if __name__ == "__main__":
    asked = [one for one in sys.argv[1:] if one != "--words"]
    if asked == ["--test"]:
        test()
    elif asked == ["--write"]:
        (HERE / "once-heard10.json").write_text("[\n" + ",\n".join(json.dumps(case) for case in cases()) + "\n]\n")
    elif len(asked) == 1:
        show(pathlib.Path(asked[0]).expanduser(), "--words" in sys.argv)
    else:
        sys.exit(__doc__)
