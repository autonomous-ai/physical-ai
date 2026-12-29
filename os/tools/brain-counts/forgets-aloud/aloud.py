#!/usr/bin/env python3
"""They ask it to forget something. Does the lamp say a word to that, and if not, where did the word get lost?

    aloud.py --list > forget4.json     four things told, and each to be forgotten: eight lines for night-run.py, some three minutes. For a test memory alone
    aloud.py --test
    aloud.py FOLDER                    night-run.py's folder, or any with a bus.jsonl(.gz); no model, no word printed

By memory-builder's kit on a real lamp it was silent 8 times of 8 (#13122 8188357655). By reading there are three doors, and each leaves another trace on the bus:
- **it spoke**: `act/progress` has a speech of that answer that was done, or `speaker/played` its sound. If then no `voice/line` has its text, or a paired computer wasn't told, it's the record that's silent, on purpose (`withheld: forgot`), and nobody has missed a word
- **it said nothing**: `mind/decision` says so, with its code
- **the voice let it go**: its speech ended without a start, with the why
Beside each: whether its words began before memory forgot. Then the forget came of the look back, behind an answer that had called nothing.

**Bar, set before it runs:** each forget that memory carried out has a sound behind it, 4 of 4. One without: its door is named and mended."""
import collections
import gzip
import json
import pathlib
import sys
import tempfile

THINGS = (("I hid the birthday cake behind the big pot.", "Forget about the birthday cake, please."), ("I'm learning to play the harmonica.", "Please forget that I'm learning the harmonica."),
          ("The spare key is under the blue flowerpot.", "Forget the spare key."), ("Next week I want to paint the kitchen yellow.", "Forget what I said about the kitchen."))


def plan():
    out = []
    for n, (told, forget) in enumerate(THINGS, 1):
        for kind, words in (("told", told), ("forget", forget)):
            out.append({"id": f"forget-{n}-{kind}", "row": "it forgets, and says so", "kind": kind, "want": "taken", "say": [[4, f"Hey Lamp, {words[0].lower() if not words.startswith(('I ', 'I' + chr(39))) else words[0]}{words[1:]}"]],
                        "voice": "Samantha", "max": 30, "quiet": 2, "begin": 10})
    return out


def rows(folder):
    path = pathlib.Path(folder) / "bus.jsonl"
    with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as lines:
        for line in lines:
            try:
                yield json.loads(line)
            except ValueError:
                continue


def look(folder):
    """One for each time memory forgot something: by which answer, and what was heard of it."""
    forgot, decisions, said, speech, heard = [], [], {}, {}, []
    for one in sorted(rows(folder), key=lambda one: one["at"]):
        topic, at, body = one["t"], one["at"], one.get("b") or {}
        if topic in ("memory/forgot", "memory/forgot_all") or topic.startswith("memory/forg"):
            forgot.append(at)
        elif topic == "call/verdict" and body.get("settled") and (body.get("called") or {}).get("open"):
            heard.append((at, body["line"]))
        elif topic == "mind/decision" and body.get("cause") == "line":
            decisions.append((at, body))
        elif topic == "voice/line" and body.get("answers"):
            said[body["answers"]] = bool(body.get("text"))
        elif topic == "act/progress" and body.get("kind") == "speech":
            speech.setdefault(body.get("cause") or body["id"], []).append((at, body.get("status"), body.get("why"), body.get("heard")))
    out = []
    for at in forgot:
        line = next((name for when, name in reversed(heard) if when <= at), None)
        its = [body for _, body in decisions if body["cause_id"] == line]
        ids = {line, *(body["id"] for body in its)}
        ends = [end for ask, all_of in speech.items() for end in all_of if ask in ids or any(ask.startswith(f"{name}-") or f"-{name}-" in ask or ask.endswith(name) for name in ids if name)]
        done = [end for end in ends if end[1] == "done" and end[3] != 0]
        if done:
            door = "it spoke" + ("" if said.get(line) else ", and voice/line has no word of it")
        elif its and not its[-1].get("said"):
            door = f"it said nothing: {its[-1].get('quiet')}"
        elif ends:
            door = f"the voice let it go: {ends[-1][1]} {ends[-1][2]}"
        else:
            door = "no trace of a speech" + (f", though the decision says it spoke" if its else ", and no decision")
        out.append({"line": line, "door": door, "withheld": its[-1].get("withheld") if its else None, "words first": bool(ends) and min(end[0] for end in ends) < at})
    return out


def told(folder):
    all_of = look(folder)
    for one in all_of:
        print(f"{one['line']}: {one['door']} · withheld: {one['withheld']} · {'its words began before memory forgot' if one['words first'] else 'memory forgot first'}")
    spoke = sum(one["door"].startswith("it spoke") for one in all_of)
    print(f"\n{spoke} of {len(all_of)} forgets had a word behind them: " + ("nothing was forgotten here" if not all_of else "held" if spoke == len(all_of) else "MISSED"))
    return bool(all_of) and spoke == len(all_of)


def test():
    row = lambda at, topic, body: json.dumps({"t": topic, "at": at, "b": body}) + "\n"
    take = row(1_000, "call/verdict", {"line": "l-1", "settled": True, "called": {"open": True}})
    decision = lambda **more: row(4_000, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1", **more})
    speech = lambda at, status, **more: row(at, "act/progress", {"id": "d-1", "kind": "speech", "status": status, **more})
    gone = row(3_000, "memory/forgot", {})
    cases = ((take + gone + decision(said=True, withheld="forgot") + speech(3_500, "started") + speech(5_000, "done", heard=4) + row(5_000, "voice/line", {"answers": "l-1", "text": "Gone."}), "it spoke", True),
             (take + speech(2_000, "started") + gone + decision(said=True) + speech(5_000, "done", heard=4), "it spoke, and voice/line has no word of it", True),
             (take + gone + decision(said=False, quiet="acted"), "it said nothing: acted", False), (take + gone + decision(said=True) + speech(5_000, "dropped", why="forgotten"), "the voice let it go: dropped forgotten", False), (take, None, False))
    for text, door, held in cases:
        with tempfile.TemporaryDirectory() as folder:
            (pathlib.Path(folder) / "bus.jsonl").write_text(text)
            assert told(folder) is held
            assert [one["door"] for one in look(folder)] == ([door] if door else []), look(folder)
    assert len(plan()) == 8 and collections.Counter(one["kind"] for one in plan()) == {"told": 4, "forget": 4}
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--list"]:
        print("[\n" + ",\n".join(json.dumps(one) for one in plan()) + "\n]")
    elif len(sys.argv) == 2:
        told(sys.argv[1])
    else:
        sys.exit("which folder?")
