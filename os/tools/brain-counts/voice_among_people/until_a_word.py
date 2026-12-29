#!/usr/bin/env python3
"""Somebody makes a sound while the lamp speaks, and it stands still at once. How often was it no word at all, and how much later would it know?

    python3 -B -I until_a_word.py [--each] [--from HH:MM] [--to HH:MM] RUN...

With --each also every one of them: the list, its clock, how long it sounded until its first pause, and whether it was words, for the lamp or not. A set to hold what opens a line against.

RUN as voice_among_people.py reads it. It prints clocks, counts and seconds: no word, no name.

Of 33 lines that broke into its answers in the lists of 29 December most had no word and lasted under a second (`27dec/echo/2103-3222`). `pai-speak` stands still from the moment a line
begins (`hearing/turn`), before anybody can know whether it is one. Were it to go on until the first word is known (`words` of the same topic), it would stand still for none of those, and
talk on over whoever does speak for as long as that takes. Both are counted here, for each line that began while the lamp itself sounded:
  a scrap       over with no word. How long it held the voice: until it was first told that it has none so far, which is at its first pause (`pai-speak` goes on from there). And of
                that how long there was any sound, as what is left is the ear's silence and its reader. The two apart: from the end of the sound until the pause was told is the
                ear's, from there until "no word" is the reader's
  somebody      with words. How long from its beginning until the first word was known

The bars, written before any run. Worth a piece of its own if scraps are at least a third of what makes it stand still, and the first word of those who speak is known within 0.5 s in 9 of
10: talking on for longer than that over somebody is worse than a stop for nobody. Missed by the second: then the voice needs another fact, and no wait takes its place."""
import argparse, collections, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)


def over_its_voice(told):
    """Each line that began while a stretch of its sound was heard: (clock, line, whether it had words, ms until that was known, whose it was)."""
    says, _, words_of, verdicts, of = V.read(told)
    clocks = sorted((body["at_us"], at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us"))
    to_lamp = lambda at: at * 1000 - (min(clocks, key=lambda one: abs(one[0] + one[1] - at * 1000))[1] if clocks else 0)
    spans = [(part["start_us"], part["end_us"]) for one in says for parts in one["asks"] for part in parts]
    began, first, none, quiet, paused = {}, {}, {}, {}, {}
    for at, body in of["hearing/turn"]:
        line = body["line"]
        # A voice that only goes on is nobody's who speaks now; it can become one, as somebody calls in it (contract 0.531).
        if body["state"] == "goes_on":
            for kept in (began, first):
                kept.pop(line, None)
            continue
        if body["state"] in ("speaking", "resumed", "pausing"):
            began.setdefault(line, body["since_us"])
        if body["state"] in ("pausing", "ended"):
            quiet.setdefault(line, body["since_us"])
            paused.setdefault(line, to_lamp(at))
        if body.get("words") is True:
            first.setdefault(line, to_lamp(at))
        elif body.get("words") is False:
            none.setdefault(line, to_lamp(at))
    out = []
    for line, since in sorted(began.items(), key=lambda one: one[1]):
        # It was heard up to then, or a moment before: from there on it stands still.
        if not any(start <= since <= end + 150_000 for start, end in spans):
            continue
        known = first.get(line) or none.get(line)
        if known is None:
            continue
        near = min(clocks, key=lambda one: abs(one[0] - since))[1] if clocks else 0
        clock = datetime.datetime.fromtimestamp((since + near) / V.S, V.ZONE).strftime("%H:%M:%S")
        out.append((clock, line, line in first, (known - since) / 1000, verdicts.get(line), max(0, quiet.get(line, known) - since) / 1000,
                    (paused[line] - quiet[line]) / 1000 if line in paused else None, (known - paused[line]) / 1000 if line in paused else None, since, (since + near) / 1000))
    return says, out


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--each", action="store_true")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    # Each run by itself: two lists may use the same line id.
    runs = [over_its_voice([row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends]) for run in args.runs]
    says, found = [one for some, _ in runs for one in some], [one for _, some in runs for one in some]
    scraps, spoke = [one for one in found if not one[2]], [one for one in found if one[2]]
    print(f"it spoke {len(says)} times; lines that began over its voice: {len(found)}, a scrap with no word {len(scraps)}, somebody with words {len(spoke)}")
    if not found:
        return
    for name, some in (("a scrap: until it was known that it had no word", scraps), ("somebody: until their first word was known", spoke)):
        if some:
            took = [one[3] for one in some]
            print(f"  {name}: the middle {V.middle(took):.0f} ms, nine in ten {V.middle(took, 0.9):.0f}, the most {max(took):.0f}")
    if scraps:
        print(f"  of a scrap's time there was sound for: the middle {V.middle([one[5] for one in scraps]):.0f} ms, nine in ten {V.middle([one[5] for one in scraps], 0.9):.0f}; "
              f"held for over 0.5 s: {sum(one[3] > 500 for one in scraps)} of {len(scraps)}, over a second: {sum(one[3] > 1000 for one in scraps)}")
        for name, at in (("the ear, from the end of the sound until it tells the pause", 6), ("the reader, from there until it says that there's no word", 7)):
            took = [one[at] for one in scraps if one[at] is not None]
            if took:
                print(f"    {name}: the middle {V.middle(took):.0f} ms, nine in ten {V.middle(took, 0.9):.0f}, the most {max(took):.0f}; not told {len(scraps) - len(took)}")
    whose = collections.Counter({True: "for the lamp", False: "for somebody else", None: "never judged"}[one[4]] for one in spoke)
    print("  whose the words were: " + (", ".join(f"{who} {count}" for who, count in whose.most_common()) or "–"))
    soon = sum(one[3] <= 500 for one in spoke)
    print(f"scraps are {len(scraps)} of {len(found)}, bar a third: {'held' if 3 * len(scraps) >= len(found) else 'MISSED'}")
    if len(spoke) < 10:
        print(f"the first word within 0.5 s: {soon} of {len(spoke)}, too few to say")
    else:
        print(f"the first word within 0.5 s: {soon} of {len(spoke)}, bar 9 of 10: {'held' if 10 * soon >= 9 * len(spoke) else 'MISSED'}")

    if args.each:
        print("\n| list | begins | sounded, ms | what it was |\n|---|---|---:|---|")
        for run, (_, some) in zip(args.runs, runs):
            for one in some:
                whose = {True: "words, for the lamp", False: "words, for somebody else", None: "words, never judged"}[one[4]] if one[2] else "no word"
                clock = datetime.datetime.fromtimestamp(one[9] / 1000, V.ZONE).strftime("%H:%M:%S.%f")[:-4]
                print(f"| {os.path.basename(run.rstrip('/'))[:28]} | {clock} | {one[5]:.0f} | {whose} |")


if __name__ == "__main__":
    main()
