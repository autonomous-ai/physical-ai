#!/usr/bin/env python3
"""In a talk every second line that people say comes out without a word (hear-m2, #13270, 8228191202). Does that go with who speaks, or does it hit everybody alike?

    python3 -B -I by_the_voice.py [--from HH:MM --to HH:MM] [--played PLAY ...] BUS ...      no model, no word printed
    python3 -B -I by_the_voice.py --test

Another language is spoken by people, and mostly by the same ones; a reader that fails, a line that breaks or a room that's too loud asks nobody who they are. So: lines of LONG ms and more that the better reader had from their beginning, none of our clips,
none that nobody could read, and with a number for their voice (`sound.voice`, or told later in `voices`). A second lamp stood in the room and is always read. Dealt in with the others it would lower the common share, and every person would look as if they had less than their share of words. So a voice that said its trouble sentence is left out whole.
Lines without a number stand in one row and count for nothing else. A voice with fewer than LEAST of them isn't looked at.
Counted are the lines of voices of which three in four and more have no word. The same lines are then dealt to the same voices by chance, SHUFFLES times.
Set before any run, over all records together, from 60 such lines and 6 voices on:
  more of them than in 95 of 100 deals, and twice the middle one     it goes with who speaks: the other language is worth its hour, and so is anything else that belongs to a person
  no more than in 95 of 100 deals                                    it doesn't: look at the reader and the line, before anybody is asked for a language
  between                                                            no verdict
Then, with no bar, what follows within NEAR seconds: is a line without a word more often behind another without one, of the same voice and of another? People who talk with each other share a language.
**What it can't show:** that it is the language. Somebody who mumbles is one voice, too. And whoever can't be read may also get a number of their own more often, which would look like this.
It prints sums alone, no voice by itself: which of the people here speaks what is nobody's business."""
import argparse, collections, datetime, os, random, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import where_do_they_go as W

LEAST, NEAR, SHUFFLES = 4, 30_000, 2_000
# The second lamp's trouble sentences by their words, as voice_among_people.py has them (hear-m2: 8 of 2,988 lines of a day without that lamp).
ITS = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
KEY = {"sorry", "again", "slow", "answer", "thoughts", "ask"}


def is_the_lamps(words):
    all_ = re.findall(r"[a-z']+", (words or "").lower())
    return bool(all_) and sum(one in ITS for one in all_) >= 0.75 * len(all_) and bool(KEY & set(all_))


def lines_of(bus, clips):
    voices, by, lamps = {}, {}, set()
    for _, topic, body in bus:
        if topic != "hearing/line" or not body.get("line"):
            continue
        for known in body.get("voices") or []:
            voices[known["of"]] = known.get("voice")
        sound = body.get("sound") or {}
        if is_the_lamps(body.get("words")):
            lamps.add(body["line"])
        if body.get("final") and sound.get("voice") is not None:
            voices.setdefault(body["line"], sound["voice"])
        # Whose reading it was from its beginning: a second one says "nova" of a line that the room's reader had first.
        if sound.get("heard_by"):
            by.setdefault(body["line"], sound["heard_by"])
    key = lambda name: None if voices.get(name) is None else (name.rsplit("-line-", 1)[0], voices[name])
    lamp = {key(name) for name in lamps} - {None}
    out = []
    for name, one in W.lines_of(bus).items():
        if name in lamps or key(name) in lamp:
            continue
        if not one["over"] or (one["sound"].get("for_ms") or 0) < W.LONG or by.get(name) != "nova" or W.why(one) in (W.UNREAD, W.ASLEEP):
            continue
        if any(one["from"] < to and one["to"] > since for since, to in clips):
            continue
        # A number is one run's: after a restart they begin anew.
        out.append({"from": one["from"], "to": one["to"], "none": not one["words"], "voice": key(name)})
    return sorted(out, key=lambda one: one["from"])


def mostly(pairs):
    """Lines of voices of which three in four and more have no word."""
    many, none = collections.Counter(voice for voice, _ in pairs), collections.Counter(voice for voice, without in pairs if without)
    return sum(many[voice] for voice in many if none[voice] * 4 >= many[voice] * 3)


def verdict(lines, out=print):
    many = collections.Counter(one["voice"] for one in lines if one["voice"])
    pairs = [(one["voice"], one["none"]) for one in lines if one["voice"] and many[one["voice"]] >= LEAST]
    out("| | lines | without a word |\n|---|---:|---:|")
    for name, some in (("no number for the voice", [one for one in lines if not one["voice"]]), (f"a voice with fewer than {LEAST} lines", [one for one in lines if one["voice"] and many[one["voice"]] < LEAST]), ("the others", [one for one in lines if many[one["voice"]] >= LEAST and one["voice"]])):
        out(f"| {name} | {len(some)} | {sum(one['none'] for one in some)} |")
    voices = len({voice for voice, _ in pairs})
    found, luck, deck = mostly(pairs), random.Random(1), [without for _, without in pairs]
    deals = []
    for _ in range(SHUFFLES):
        luck.shuffle(deck)
        deals.append(mostly(list(zip((voice for voice, _ in pairs), deck))))
    deals.sort()
    middle, high = (deals[len(deals) // 2], deals[int(len(deals) * 0.95)]) if deals else (0, 0)
    out(f"\n{voices} voices, {len(pairs)} lines. Lines of voices that mostly have no word: **{found}**; dealt by chance {middle} in the middle, {high} at 95 of 100")
    says = "NO VERDICT, too few" if len(pairs) < 60 or voices < 6 else "IT GOES WITH WHO SPEAKS" if found > high and found >= 2 * middle else "IT HITS EVERYBODY ALIKE" if found <= high else "NO VERDICT, between"
    out(f"**{says}**")
    return says


def neighbours(lines, out=print):
    seen = collections.defaultdict(lambda: [0, 0])
    for one, after in zip(lines, lines[1:]):
        if one["voice"] and after["voice"] and one["voice"][0] == after["voice"][0] and after["from"] - one["to"] <= NEAR:
            row = seen[one["voice"] == after["voice"], one["none"]]
            row[0] += 1
            row[1] += after["none"]
    out(f"\n| the next line within {NEAR // 1000} s | behind one without a word: without, of | behind one with words: without, of |\n|---|---:|---:|")
    for same, name in ((True, "the same voice"), (False, "another voice")):
        a, b = seen[same, True], seen[same, False]
        out(f"| {name} | {a[1]} of {a[0]} | {b[1]} of {b[0]} |")
    return {key: tuple(value) for key, value in seen.items() if value[0]}


def test():
    base = 1_798_600_000_000

    def line(n, voice, words, *, by="nova", ms=2_500, unknown=False, run="r1", first=None):
        at, name = base + n * 10_000, f"{run}-line-{n}"
        rows = [(at, "hearing/line", {"line": name, "final": False, "words": None, "sound": {"for_ms": 100, "heard_by": first or by}})]
        return rows + [(at + 3_000, "hearing/line", {"line": name, "final": True, "words": words, "words_unknown": unknown, "sound": {"for_ms": ms, "heard_by": by, **({"voice": voice} if voice else {})}})]
    # Left out: the room's reader first, too short, unread, one of our clips; a number told later counts, and a restart begins anew.
    bus = line(0, 1, None) + line(1, 1, "secret") + line(2, 1, None, by="parakeet") + line(3, 1, None, first="parakeet") + line(4, 1, None, ms=500) + line(5, 1, None, unknown=True) + line(6, 1, None) + line(7, None, None) + line(8, 1, None, run="r2")
    bus.append((base + 90_000, "hearing/line", {"line": "r1-line-9", "final": False, "voices": [{"of": "r1-line-7", "voice": 5}]}))
    # The second lamp: all of that voice, whatever else it says.
    bus += line(10, 9, "Sorry, my thoughts are slow just now. Ask me again in a moment.") + line(11, 9, "Once upon a time")
    got = lines_of(sorted(bus, key=lambda row: row[0]), [(base + 60_500, base + 61_000)])
    assert [(one["voice"], one["none"]) for one in got] == [(("r1", 1), True), (("r1", 1), False), (("r1", 5), True), (("r2", 1), True)], got
    make = lambda rows: [{"from": n * 5_000, "to": n * 5_000 + 3_000, "none": none, "voice": voice} for n, (voice, none) in enumerate(rows)]
    said = []
    # Half of eight voices never have a word, half always do.
    assert verdict(make([((1, voice), voice < 4) for _ in range(10) for voice in range(8)]), said.append) == "IT GOES WITH WHO SPEAKS"
    # The same share, in every voice.
    assert verdict(make([((1, voice), (turn + voice) % 2 == 0) for turn in range(10) for voice in range(8)]), said.append) == "IT HITS EVERYBODY ALIKE"
    assert verdict(make([((1, voice), voice < 2) for _ in range(10) for voice in range(4)]), said.append).startswith("NO VERDICT") and verdict([], said.append).startswith("NO VERDICT")
    next_ = neighbours(make([((1, 1), True), ((1, 1), True), ((1, 2), True), ((1, 2), False), ((1, 1), False)]), said.append)
    assert next_ == {(True, True): (2, 1), (False, True): (1, 1), (False, False): (1, 0)}, next_
    assert "secret" not in "\n".join(said)
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--played", nargs="*", default=[]), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records? (behind --played put -- before them)")
    W.changed.WANTED, clips = W.TOPICS, []
    for play in given.played:
        path = next((os.path.join(play, one) for one in ("cases.jsonl", "cases.jsonl.gz") if os.path.isfile(os.path.join(play, one))), None)
        clips += [(part["from"], part["to"]) for case in (W.second_lines.cases_of(path) if path else []) for part in case]
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, W.ZONE).strftime("%H:%M")
    every = []
    for name in given.bus:
        bus = sorted((row for row in W.why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)), key=lambda row: row[0])
        its = lines_of(bus, clips)
        print(f"{os.path.basename(name.rstrip('/'))}: {len(its)} lines in a talk, {sum(one['none'] for one in its)} without a word")
        every += its
    print(f"\n## all together, {len(clips)} clips of ours\n")
    verdict(every)
    neighbours(every)


if __name__ == "__main__":
    main()
