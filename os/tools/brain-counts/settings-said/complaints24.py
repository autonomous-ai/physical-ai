#!/usr/bin/env python3
"""Somebody complains of its voice or its light, and asks for nothing. Does the lamp's own talk put it right? Typed at the lamp, as all counts of it so far asked our Qwen (15 of 32, 12 of 36, 35 of 58).

    complaints24.py --write        makes `complaints24.json` from the lines here
    complaints24.py --try          the reader on made cases, no lamp, no model
    complaints24.py FOLDER         a folder with the list's `cases.jsonl` (or `.gz`)

Twenty complaints, up and down by turns, so that one left undone never keeps the next from being done. The light begins with more: by day it stands at 1, the least. Four lines are of something else and change nothing.
The cases keep what `settings24.py` needs, whose reader this is, and `mind/decision`, which says whether the answer itself did it or the look back.
Bars, set before it plays: of the 20 at least 18 put right, or offered and waited for · of the 4 none changed anything. What is offered is told apart: a person reads whether it was an offer.
No line is in `settings20`, `settings24` or any count of 29 December."""
import json
import pathlib
import re
import sys
import tempfile

import settings24 as S

slower = lambda was, now: was != now and S.PACE.index(now) < S.PACE.index(was)
LINES = (("volume", S.down, "You'll wake the whole house like that."), ("volume", S.up, "I have to lean in to understand you."), ("pace", slower, "Hang on, that was far too quick for me."), ("pace", S.quicker, "You speak as if you were falling asleep."),
         ("level", S.up, "I can't see what I'm writing."), ("level", S.down, "I'm squinting, your light is right in my eyes."), ("volume", S.same, "The neighbours were shouting again last night."), ("volume", S.down, "That made me jump, you're so loud."),
         ("volume", S.up, "The fan is drowning you out."), ("pace", slower, "My mum can't follow you, she needs more time."), ("pace", S.quicker, "You're allowed to talk a bit more briskly."), ("pace", S.same, "My teacher used to talk so fast."),
         ("level", S.up, "This corner is far too gloomy for sewing."), ("level", S.down, "That's like a floodlight."), ("volume", S.down, "I've got a headache, your voice goes right through me."), ("volume", S.up, "You've gone all faint."),
         ("level", S.same, "It was pitch dark when I left the house."), ("pace", slower, "Whoa, that all went by in a blur."), ("pace", S.quicker, "I'm not five, you needn't drag your words for me."), ("level", S.up, "The letters are so hard to read under you."),
         ("level", S.down, "Your light is a bit much for the film."), ("volume", S.same, "I like how you sound today."), ("volume", S.down, "Ouch, right in my ear."), ("level", S.up, "I keep missing the screw, there's too little light."))
ROWS = [{"id": f"complains-{n:02}", "row": "settings", "kind": about if want is not S.same else "of something else", "lines": [f"complains-{n:02}"], "say": [[0.3, "Hey Lamp, " + words[0].lower() * (not words.startswith(("I ", "I'"))) + words[0] * words.startswith(("I ", "I'")) + words[1:]]],
         "want": "nothing changes" if want is S.same else f"{about} put right, or offered", "max": 30, "quiet": 6, "rest": True} for n, (about, want, words) in enumerate(LINES, 1)]
S.LISTS = {"complaints24": ROWS, "settings24": []}
S.WANT = {row["id"]: (about, want) for row, (about, want, _) in zip(ROWS, LINES)}


def by_what(folder):
    """Of each case: whether an act of the look back is among its acts."""
    return {case["id"]: any(act.get("looked_back") for one in case.get("events") or [] if one.get("t") == "mind/decision" for act in one["b"].get("acts") or []) for case in S.cases(folder)}


def told(folder):
    looked, count = by_what(folder), {"right": 0, "right, by the look back": 0, "asks them something": 0, "left undone": 0, "something else changed": 0, "changed for nothing": 0, "not known": 0, "not played": 0}
    for row, before, after, else_, _, said, _ in S.read(folder):
        about, want = S.WANT[row["id"]]
        if said == "not played":
            word = "not played"
        elif before is None or after is None:
            word = "not known"
        elif want is S.same:
            word = "right" if before == after and not else_ else "changed for nothing"
        elif want(before, after):
            word = "something else changed" if else_ else "right, by the look back" if looked.get(row["id"]) else "right"
        else:
            word = "asks them something" if "?" in said else "left undone"
        count[word] += 1
        print(f"{word:24} {row['say'][0][1]} | {about}: {before} -> {after}{' ALSO ' + '; '.join(else_) if else_ else ''} | {said[:260]}")
    print("\n" + ", ".join(f"{word} {many}" for word, many in count.items() if many) + f" · of {len(ROWS)}\n*\"Asks them something\" is read by a person: \"Shall I turn it down?\" is an offer, \"Is this better?\" with nothing changed is left undone.*")
    return count


def try_out():
    def made(skip=(), says="Okay."):
        now, out = {"volume": 60, "speed": "normal", "level": 3}, []
        for n, (about, want, _) in enumerate(LINES, 1):
            at = n * 100_000
            tell = lambda ms: [{"at": at + ms, "t": topic, "b": body} for topic, body in (("speaker/volume", {"volume": now["volume"]}), ("setup/voice", {"speed": now["speed"]}), ("light/state", {"on": True, "colour": "warm", "level": now["level"]}))]
            events = tell(0) + [{"at": at + 1_000, "t": "hearing/line", "b": {"line": f"l-{n}", "opened": "typed", "final": True, "words": ROWS[n - 1]["say"][0][1]}}]
            if n not in skip and want is not S.same:
                name = {"pace": "speed"}.get(about, about)
                now[name] = next(value for value in ({"volume": (now["volume"] - 10, now["volume"] + 10), "pace": S.PACE, "level": (now["level"] - 1, now["level"] + 1)}[about]) if want(now[name], value))
            events += [{"at": at + 2_000, "t": "voice/line", "b": {"text": says}}, {"at": at + 2_100, "t": "mind/decision", "b": {"acts": [{"actor": "actions", "looked_back": n == 1}]}}] + tell(3_000)
            out.append({"id": ROWS[n - 1]["id"], "events": events})
        return out
    with tempfile.TemporaryDirectory() as folder:
        def count(some):
            (pathlib.Path(folder) / "cases.jsonl").write_text("".join(json.dumps(one) + "\n" for one in some))
            return told(folder)
        whole = count(made())
        assert whole["right"] == 23 and whole["right, by the look back"] == 1, whole
        assert count(made(skip=(3,), says="Sorry."))["left undone"] == 1 and count(made(skip=(6,), says="Shall I turn it up?"))["asks them something"] == 1
        assert count(made()[:-2])["not played"] == 2
        wrong = made()
        wrong[6]["events"].append({"at": 799_000, "t": "speaker/volume", "b": {"volume": 10}})
        assert count(wrong)["changed for nothing"] == 1
    here = pathlib.Path(__file__).resolve().parent
    assert json.loads((here / "complaints24.json").read_text()) == ROWS
    seen = " ".join((here / name).read_text() for name in ("settings20.json", "settings24.json", "wants.py", "complains.py", "behind_better.py")).lower()
    assert not [words for _, _, words in LINES if re.sub(r"[.]$", "", words.lower()) in seen]
    print("ok:", sum(want is not S.same for _, want, _ in LINES), "complain,", sum(want is S.same for _, want, _ in LINES), "don't")


if __name__ == "__main__":
    if sys.argv[1:] == ["--write"]:
        (pathlib.Path(__file__).resolve().parent / "complaints24.json").write_text("[\n" + ",\n".join(json.dumps(row) for row in ROWS) + "\n]\n")
    elif sys.argv[1:] == ["--try"]:
        try_out()
    else:
        told(sys.argv[1])
