#!/usr/bin/env python3
"""Of the lines of one to three words nine in ten have no voice's number. Is there too little speech in them, or does the lamp lose something it could know?

    python3 -B -I why_no_voice.py [--from HH:MM] [--to HH:MM] RUN...      hearing/line; no model, no word printed
    python3 -B -I why_no_voice.py --test

30 December: 248 of 2,111 such lines had one (Reviewer 4, #13270, 8225788912). By the program a line of 0.5 to 1.2 s of speech is held against the voices heard lately and gets a number if it's likelier that one's than all others' and somebody new's
together (`WhoseVoice::LIKE_SAMPLES`); under 0.5 s nobody is asked. That is in the builds since the night to the 30th; before it the bar was 1.2 s.
Each line by its last final words, for how long it was from the first speech in it to the last (`sound.for_ms`, so pauses inside count as well: the speech itself is at most that), and how loud over the room.
`numbered`: a number on the line itself or told later (`voices`), and not taken back.
Set before any run, of the short lines without a number: half and more of them 0.5 s and longer, and it's the program or the voices, worth a look at which. Three in four and more under 0.5 s, and no voice model helps row 6. Between: said as it is."""
import argparse, collections, datetime, importlib.util, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "../voice_among_people/voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
LONG = ((0, 500, "under 0.5 s"), (500, 1_200, "0.5 to 1.2 s"), (1_200, float("inf"), "1.2 s and more"))
LOUD = ((float("-inf"), 6, "under 6 dB"), (6, 14, "6 to 14"), (14, float("inf"), "14 and more"))


def lines_of(rows):
    lines, voices = {}, {}
    for _, topic, body in sorted((row for row in rows if row[1] == "hearing/line"), key=lambda row: row[0]):
        for known in body.get("voices") or []:
            voices[known["of"]] = known.get("voice")
        if not body.get("final") or not body.get("line") or body.get("opened", "person") != "person":
            continue
        sound = body.get("sound") or {}
        if sound.get("voice") is not None:
            voices[body["line"]] = sound["voice"]
        words = re.findall(r"[\w']+", body.get("words") or "")
        if words and sound.get("for_ms") is not None:
            lines[body["line"]] = {"many": len(words), "ms": sound["for_ms"], "db": sound.get("over_room_db")}
    return [{**line, "numbered": voices.get(name) is not None} for name, line in lines.items()]


def tell(lines):
    print("| words | lines | numbered | " + " | ".join(f"{name}: numbered of all" for *_, name in LONG) + " |\n|---|---:|---:|" + "---:|" * len(LONG))
    for low, high, name in ((1, 3, "1 to 3"), (4, 7, "4 to 7"), (8, 10_000, "8 and more")):
        some = [line for line in lines if low <= line["many"] <= high]
        part = lambda a, b: [line for line in some if a <= line["ms"] < b]
        print(f"| {name} | {len(some)} | {sum(line['numbered'] for line in some)} | " + " | ".join(f"{sum(line['numbered'] for line in part(a, b))} of {len(part(a, b))}" for a, b, _ in LONG) + " |")
    short = [line for line in lines if line["many"] <= 3]
    print("\nlines of 1 to 3 words, 0.5 s and more, by how loud they were over the room\n\n| | numbered | of |\n|---|---:|---:|")
    enough = [line for line in short if line["ms"] >= 500]
    for low, high, name in LOUD:
        some = [line for line in enough if line["db"] is not None and low <= line["db"] < high]
        print(f"| {name} | {sum(line['numbered'] for line in some)} | {len(some)} |")
    print(f"| not told | {sum(line['numbered'] for line in enough if line['db'] is None)} | {sum(line['db'] is None for line in enough)} |")
    without = [line for line in short if not line["numbered"]]
    long_ = sum(line["ms"] >= 500 for line in without)
    says = "TOO FEW" if len(without) < 40 else "THE PROGRAM OR THE VOICES" if long_ * 2 >= len(without) else "TOO LITTLE SPEECH, no voice model helps" if long_ * 4 <= len(without) else "BETWEEN"
    print(f"\nwithout a number: {len(without)}, of these 0.5 s and more {long_}. {says}")
    return says


def test():
    line = lambda name, words, ms, voice=None, db=10, **more: (1, "hearing/line", {"line": name, "words": words, "final": True, "sound": {"for_ms": ms, "over_room_db": db, **({"voice": voice} if voice else {})}, **more})
    got = lines_of([line("a", "yes", 300), line("b", "oh no", 700, voice=5), line("c", "what time is it", 900), (2, "hearing/line", {"line": "d", "words": "x", "final": False, "voices": [{"of": "c", "voice": 5}, {"of": "b", "voice": None}]}), line("e", "", 400), line("t", "typed words", 400, opened="typed")])
    assert got == [{"many": 1, "ms": 300, "db": 10, "numbered": False}, {"many": 2, "ms": 700, "db": 10, "numbered": False}, {"many": 4, "ms": 900, "db": 10, "numbered": True}], got
    some = lambda short, long_: lines_of([line(f"s{n}", "yes", 300) for n in range(short)] + [line(f"l{n}", "yes", 800, db=None) for n in range(long_)])
    assert [tell(some(*many)) for many in ((20, 20), (30, 10), (25, 15), (10, 10))] == ["THE PROGRAM OR THE VOICES", "TOO LITTLE SPEECH, no voice model helps", "BETWEEN", "TOO FEW"]
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00"), asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--test", action="store_true"), asks.add_argument("runs", nargs="*")
    args = asks.parse_args()
    if args.test:
        return test()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    tell([line for run in args.runs for line in lines_of([row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends])])


if __name__ == "__main__":
    main()
