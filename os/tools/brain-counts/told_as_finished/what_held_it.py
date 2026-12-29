#!/usr/bin/env python3
"""Among people a finished line for the lamp stands open for 15 s and more behind a first "not yet". What held it, look after look? No model, no word printed.

    python3 -B what_held_it.py BUS...      BUS as changed.py
    python3 -B what_held_it.py --test

Of the lines of `ours_or_theirs.py dry`: for the lamp, over by their words at some pause, and the judge's first answer there "no". Each line once: the tables of `dry` count pauses, and a line with twenty has twenty there. From that pause to the line's end:
  a sound behind it    the ear told a later pause of the same line, with no word more: something sounded, their chair or somebody else, and it was quiet again. At such a pause the judge is told
                       "then no word more", and is asked the longer question alone; the one asked afresh (651ccc1903) isn't asked there
  what ended it        the judge's yes at the last pause, or the ear by itself
  between two looks    the longest time in which nobody was asked: a sound that goes on without a gap is no pause, and then asking again can't help (the laptop team, #13122, 29 Dec). In lines open
                       for more than 5 s alone
and for how long: from the pause to the end of the line, by `at`."""
import collections, sys
import changed, ours_or_theirs


def lines(told):
    """Each line for the lamp once, by the first pause at which all its words were there; `yes`: over at that look."""
    told = sorted(told, key=lambda row: row[0])
    first = {}
    for one in ours_or_theirs.pauses(told):
        if one["called"] and not one["went_on"]:
            first.setdefault(one["line"], one)
    by = collections.defaultdict(list)
    for at, topic, body in told:
        if topic in ("hearing/line", "call/pause") and body.get("line") in first:
            by[body["line"]].append((at, topic, body))
    out = []
    for name, one in first.items():
        its = [row for row in by[name] if row[0] >= one["at"]]
        later = {body["until_us"] for _, topic, body in its if topic == "hearing/line" and not body.get("final") and (body.get("until_us") or 0) > one["until_us"]}
        answers = [body["finished"] for _, topic, body in its if topic == "call/pause" and body.get("finished") in ("yes", "no", "not_known")]
        end = next(at for at, topic, body in its if topic == "hearing/line" and body.get("final"))
        looks = [one["at"]] + [at for at, topic, body in its if topic == "call/pause" and body.get("finished") in ("yes", "no", "not_known")] + [end]
        alone = [body["finished"] for _, topic, body in its if topic == "call/pause" and body.get("until_us") == one["until_us"] and body.get("finished") in ("yes", "no")]
        out.append({"first": one["lamp"], "sounds": len(later), "noes": answers.count("no"), "noes_alone": alone.count("no"), "ended": "yes" if answers and answers[-1] == "yes" else "the ear", "s": (end - one["at"]) / 1000, "gap": max(later_at - at for at, later_at in zip(looks, looks[1:])) / 1000, "sound": one["sound"]})
    return out


def tell(every):
    middle = lambda values: "-" if not values else f"{sorted(values)[len(values) // 2]:.1f}"
    some, at_once = [one for one in every if one["first"] == "no"], [one for one in every if one["first"] == "yes"]
    out = [f"{len(every)} lines for the lamp that were over by their words, each counted once: a yes at the first look {len(at_once)}, over after {middle([one['s'] for one in at_once])} s in the middle; \"not yet\" first {len(some)}", "", "| behind the first \"not yet\" | lines | open for, s: middle | most | \"not yet\" in all: middle | most | ended by the judge's yes |", "|---|---:|---:|---:|---:|---:|---:|"]
    for name, which in (("no sound more, one silence", lambda one: not one["sounds"]), ("a sound without a word, once to three times", lambda one: 1 <= one["sounds"] <= 3), ("four times and more", lambda one: one["sounds"] > 3)):
        its = [one for one in some if which(one)]
        out.append(f"| {name} | {len(its)} | {middle([one['s'] for one in its])} | {max((one['s'] for one in its), default=0):.1f} | {middle([one['noes'] for one in its])} | {max((one['noes'] for one in its), default=0)} | {sum(one['ended'] == 'yes' for one in its)} |")
    long = sorted((one for one in some if one["s"] > 5), key=lambda one: one["s"])
    out += ["", f"open for more than 5 s: {len(long)}" + (", each with how long, the longest time between two looks, and the sounds told behind it: " + " · ".join(f"{one['s']:.1f} s, {one['gap']:.1f} s, {one['sounds']}" for one in long) if long else "")]
    short = [one for one in some if one["sounds"]]
    out += ["", f"of the {len(short)} with a sound behind it, \"not yet\" already said in the first silence, before the sound: {middle([one['noes_alone'] for one in short])} times in the middle"]
    return "\n".join(out)


def test():
    base = 1_798_000_000_000
    line = lambda ms, words, until=None, **more: (base + ms, "hearing/line", {"line": "a", "start_us": 1, "words": words, **({"until_us": until} if until else {}), **more})
    pause = lambda ms, until, word: (base + ms, "call/pause", {"line": "a", "until_us": until, "finished": word})
    told = [line(1000, "Is it far?", 900), pause(1300, 900, "no"), pause(1700, 900, "no"), line(4000, "Is it far?", 3_900), pause(4300, 3_900, "no"), line(9000, "Is it far?", 8_900), pause(9400, 8_900, "yes"),
            line(9500, "Is it far?", final=True), (base + 9600, "call/verdict", {"line": "a", "called": {"open": True}})]
    got = lines(told)
    assert got == [{"first": "no", "sounds": 2, "noes": 3, "noes_alone": 2, "ended": "yes", "s": 8.5, "gap": 5.1, "sound": None}], got
    assert "| a sound without a word, once to three times | 1 | 8.5 | 8.5 | 3.0 | 3 | 1 |" in tell(got), tell(got)
    assert "1 lines for the lamp that were over by their words, each counted once: a yes at the first look 0, over after - s in the middle; \"not yet\" first 1" in tell(got), tell(got)
    assert "open for more than 5 s: 1, each with how long, the longest time between two looks, and the sounds told behind it: 8.5 s, 5.1 s, 2" in tell(got), tell(got)
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        changed.WANTED = ("hearing/line", "voice/line", "call/pause", "call/verdict")
        print(tell([one for name in sys.argv[1:] for one in lines(list(changed.rows(name)))]))
    else:
        sys.exit(__doc__)
