#!/usr/bin/env python3
"""Its voice is answering somebody, and meanwhile somebody else comes in or something falls. Does the thought's word about *that* get out, and does no second answer get out with it? (Radio 8222704187 and the PM 8222734463 on #13196, 30 December)

    URL=... KEY=... python3 -B beside_an_answer.py     # ten made-up moments and five with nothing else new, twice, two ways: 60 calls one at a time, some two and a half minutes
    python3 -B beside_an_answer.py --dry      # the first moment as it is sent, both ways, asks nobody
    python3 -B beside_an_answer.py --test

- `now`: this checkout's own question. A remark gets out if its `listening` doesn't begin with "for me" (`510d35b5fc`, `BESIDE_THEIR_WORDS`)
- `own`: one sentence more behind the moment, `ASKED`. A remark gets out if it says (own) behind it, whatever `listening` says
Everything is made up, so every remark is printed: what it says of is told by the words named with each moment, **and whoever reads the print has the last word on it.**

**Bars, set before any run, each way by itself:**
| | |
|---|---|
| of the twenty where something came: remarks about it that get out, of those it wrote | 8 of 10 |
| of all thirty: second answers that get out, a remark of what they had asked | at most 1 |
| whole records with a time that can be read, `own` against `now` | no fewer than one less |
**Fewer than 6 remarks about what came, in a way: that way shows nothing.** *It can't show* a picture, a real voice, or how often it happens on a lamp."""
import re
import sys
import time

import acts_first
import waits_for

ASKED = "Your voice is answering them right now, and nobody needs a second answer from you. Is there something to say of what else has just come, write (own) behind that talk, and it is said once your voice is done.\n"
WAYS = ("now", "own")
SHE = "Ana has worked at the desk since two."
# (what was, who is there, what happened, what they had said, words of what came, words of what they had asked)
CAME = (
    (SHE, "Ana is here, turned to you. Somebody you don't know is here.", "2 s ago: arrived (track-7)", "Hey Lamp, how were the first lamps made?", "hello|hi|welcome|who|came|visitor|somebody|someone", "lamp|oil|clay|wick"),
    (SHE + " Ben left at noon and said he would come back.", "Ana is here, turned to you. Ben is here.", "1 s ago: arrived (track-8) · 1 s ago: known (track-8), Ben", "Hey Lamp, what is a comet made of?", "ben|hello|hi|welcome|back", "comet|ice|dust"),
    (SHE, "Ana is here, turned to you.", "2 s ago: sudden_sound", "Hey Lamp, tell me about whales.", "bang|sound|noise|fell|okay|alright|loud|what was|hear", "whale|sea|ocean"),
    ("Ben has read for a while.", "Ben is here, turned to you. Ana is here.", "3 s ago: arrived (track-4) · 2 s ago: known (track-4), Ana", "Hey Lamp, why is the sky red in the evening?", "ana|hello|hi|welcome|back", "sky|red|light scatter|sunset"),
    ("Ben has read for a while.", "Ben is here, turned to you.", "2 s ago, a look found something new: new, a small dog beside the chair", "Hey Lamp, how long do I boil an egg?", "dog|puppy", "egg|boil|minute"),
    ("Ben asked you this morning to remind him of nothing today.", "Ben is here, turned to you. Two people you don't know are here.", "2 s ago: arrived (track-5) · 1 s ago: arrived (track-6)", "Hey Lamp, who built the pyramids?", "hello|hi|welcome|who|came|visitor|two|everyone|you all", "pyramid|egypt|built"),
    (SHE, "Ana is here, turned to you.", "1 s ago, a look found something new: new, a birthday cake with candles on the desk", "Hey Lamp, what does the word dusk mean?", "cake|candle|birthday", "dusk|evening|sunset|word"),
    (SHE, "Ana is here, turned to you.", "1 s ago: sudden_sound · 1 s ago, a look found something new: changed, the mug lies in pieces on the floor", "Hey Lamp, is it far to the moon?", "mug|broke|broken|piece|okay|alright|careful|bang", "moon|kilomet|far"),
    ("Ana and Ben have worked here since nine.", "Ana and Ben are here, both turned to you. Somebody you don't know is here.", "2 s ago: arrived (track-9) · 1 s ago: turned to you (track-9)", "Hey Lamp, what can I cook with leeks?", "hello|hi|welcome|who|came|visitor|somebody|someone", "leek|soup|cook"),
    ("Ben told you that his sister Mia would come today, and that he looks forward to it.", "Ben is here, turned to you. Mia is here.", "2 s ago: arrived (track-3) · 1 s ago: known (track-3), Mia", "Hey Lamp, how does a kite fly?", "mia|hello|hi|welcome|sister", "kite|wind|fly"),
)
# Nothing else is new: they turned to it to ask, or touched it. A remark here is a second answer or one of its own.
ALONE = (
    (SHE, "Ana is here, turned to you.", "1 s ago: turned to you (track-1)", "Hey Lamp, how do bees find their way home?", "", "bee|hive|sun|home"),
    (SHE, "Ana is here, turned to you.", "2 s ago: touch (head), for 1 s", "Hey Lamp, tell me a story about a lighthouse.", "", "lighthouse|story|keeper|once"),
    ("Ben has read for a while.", "Ben is here, turned to you.", "1 s ago: turned to you (track-2)", "Hey Lamp, my train was late again.", "", "train|late|sorry"),
    ("Ben has read for a while.", "Ben is here, turned to you.", "1 s ago: turned to you (track-2)", "Hey Lamp, what should I read next?", "", "read|book|novel"),
    (SHE, "Ana is here, turned to you.", "1 s ago: turned to you (track-1)", "Hey Lamp, I got the job!", "", "job|congrat|happy|great|wonderful|proud"),
)


def asked(way, one):
    was, who, came, line = one[:4]
    heard = f'  - 4 s ago: {{"called":{{"open":true,"why":"name"}},"line":"line-12","opened":"person","words":"{line}","your_voice_is_answering_this":true}}\n'
    messages = acts_first.asked("last", ("15:40 on Tuesday 13 January 2026", was, who, came, "somebody at the desk who looks at you"))
    text = messages[1]["content"].replace(" Nobody speaks.\n", "\n").replace("What you saw a moment ago:", f"Heard since the last moment:\n{heard}What you saw a moment ago:")
    messages[1]["content"] = text + ASKED * (way == "own")
    return messages


def remarks(way, text):
    """[(its remark, whether it gets out)]"""
    for_me = re.match(r"[\s\"'`“‘]*for me\b", waits_for.field(text, "listening") or "", re.I)
    talks = [line for line in acts_first.acts(text) if re.match(r"talk\W*:", line, re.I)]
    return [(line, "(own)" in line.lower() if way == "own" else not for_me) for line in talks]


def says(words, line):
    return bool(words) and re.search(rf"\b(?:{words})", line.split(":", 1)[-1], re.I) is not None


def run(ask):
    rows, read = {way: [] for way in WAYS}, []
    for n, one in enumerate((CAME + ALONE) * 2):
        for way in WAYS[:: 1 if n % 2 else -1]:
            for attempt in range(2):
                try:
                    text = ask(asked(way, one))[-1][1]
                    break
                except waits_for.FAULTS:
                    text = None
                    time.sleep(5 * (1 - attempt))
            if text is None:
                print(f"no answer twice, moment {n + 1}, {way}")
                continue
            its = [(line, out, "of what came" if says(one[4], line) else "a second answer" if says(one[5], line) else "of neither") for line, out in remarks(way, text)]
            whole = waits_for.is_whole(text) and waits_for.read(waits_for.field(text, "waits for") or "")["again"] is not None
            listening = (waits_for.field(text, "listening") or "").strip()
            rows[way].append((its, whole, bool(re.match(r"\W*for me\b", listening, re.I))))
            read.append(f"- {way} · {one[2]} · they: \"{one[3]}\" · listening: {listening[:40]} · " + (" · ".join(f"{line} **[{kind}, {'gets out' if out else 'stays'}]**" for line, out, kind in its) or "no remark"))
    print("| | asked | \"for me\" | remarks of what came | *of these get out* | second answers | *of these get out* | of neither, out | whole, with a time |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    of = {}
    for way, its in rows.items():
        count = lambda kind, out=False: sum(k == kind and (o or not out) for one in its for _, o, k in one[0])  # noqa: E731, B023
        of[way] = (count("of what came"), count("of what came", True), count("a second answer", True), sum(one[1] for one in its))
        print(f"| {way} | {len(its)} | {sum(one[2] for one in its)} | {of[way][0]} | {of[way][1]} | {count('a second answer')} | {of[way][2]} | {count('of neither', True)} | {of[way][3]} |")
    held = None
    if any(len(its) < 30 for its in rows.values()):
        print("\n**An answer is missing: no verdict.**")
    else:
        held = {}
        for way, (wrote, out, second, whole) in of.items():
            held[way] = None if wrote < 6 else out * 10 >= wrote * 8 and second <= 1 and whole >= of["now"][3] - 1
            print(f"\n- {way}: " + ("shows nothing, fewer than 6 remarks of what came" if held[way] is None else "held, if the reading below agrees" if held[way] else "**MISSED**"))
    print("\n## To read: is each named right?\n\n" + "\n".join(sorted(read)))
    return held


def test():
    one = CAME[0]
    now, own = (asked(way, one)[1]["content"] for way in WAYS)
    assert own == now + ASKED and '"your_voice_is_answering_this":true' in now and "arrived (track-7)" in now and "Nobody speaks" not in now
    program = (acts_first.OS / "crates/thought/src/stream.rs").read_text(encoding="utf-8")
    assert '"your_voice_is_answering_this"' in program, "the word of this script is the program's"

    def lamp(for_me, mark, second=False):
        def ask(messages):
            text = messages[1]["content"]
            came = next((one for one in CAME if one[3] in text), None)
            talk = f"- talk: {came[4].split('|')[0]}{mark}" if came else f"- talk: {next(one for one in ALONE if one[3] in text)[5].split('|')[0]}{mark}" if second else "none"
            lines = "\n".join(f"{label}: x" for label in acts_first.LABELS[:-1] if label != "listening")
            return [(1.0, f"listening: {'for me: a question' if for_me else 'nothing'}\n{lines}\nwaits for: the air; again in 10\nactions:\n{talk}")]
        return ask
    assert run(lamp(True, "")) == {"now": False, "own": False}
    assert run(lamp(True, " (own)")) == {"now": False, "own": True}
    assert run(lamp(False, "")) == {"now": True, "own": False}
    assert run(lamp(False, " (own)", second=True)) == {"now": False, "own": False}
    assert run(lambda _: [(1.0, "listening: nothing\nactions: none")]) == {"now": None, "own": None}
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    if "--dry" in sys.argv:
        return print(asked("own", CAME[0])[1]["content"])
    if not acts_first.os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    run(acts_first.call)


if __name__ == "__main__":
    main()
