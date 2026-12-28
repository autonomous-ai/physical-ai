#!/usr/bin/env python3
"""The judge at a pause is told how they sounded (0.546): was that there in time, and did it go with it or against it? By the mind's journal alone.

    python3 -B -I by_the_sound.py [--from HH:MM] [--to HH:MM] FILE...      FILE as finished.py
    python3 -B -I by_the_sound.py --test

It prints counts: no word anybody said, no line's id.
  in time      of the first questions of each silence, those that had the sound's number in them. Later ones never have it, that isn't counted against it
  the end      a silence nobody spoke in again: they had finished. Its first answer should be a yes; a no there is a "not yet" they waited through
  the middle   a silence in which they went on. A yes there cut them off, if the line was over by it: that the journal can't say, so it is told as "yes, and more came"
`at least 50` is no bar of the lamp's, only how the table is cut."""
import argparse, collections, datetime, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import finished

ZONE = datetime.timezone(datetime.timedelta(hours=7))
SOUND = re.compile(r"\(asked, \d+ ms\), by the sound (\d+) of 100")


def lay_out(told):
    lines, called = collections.OrderedDict(), set()
    for at, text in told:
        if found := finished.CALLED.search(text):
            called.add(found[1])
        if not (found := finished.SAID.search(text)):
            continue
        line, quiet, word, took = found.groups()
        word_at, sound = at - int(took) - int(quiet), SOUND.search(text)
        silences = lines.setdefault(line, [])
        # One silence: the same last word, told to the millisecond by two clocks of the journal.
        if silences and abs(silences[-1]["at"] - word_at) <= finished.SAME_MS:
            silences[-1]["noes"] += word == "No"
            silences[-1]["took"] = int(quiet) + int(took)
            continue
        silences.append({"at": word_at, "first": word, "sound": int(sound[1]) if sound else None, "noes": int(word == "No"), "took": int(quiet) + int(took)})
    return [{**one, "called": line in called, "last": n == len(silences) - 1} for line, silences in lines.items() for n, one in enumerate(silences)]


def tell(some):
    told = [one for one in some if one["sound"] is not None]
    out = [f"{len(some)} silences the mind asked about, the sound's number in {len(told)}" + (f", {100 * len(told) // len(some)} of 100" if some else ""), "",
           "| lines for the lamp | silences | by the sound at least 50 | under 50 | not there |", "|---|---:|---:|---:|---:|"]
    mine = [one for one in some if one["called"]]
    for what, which in (("the end, a yes at once", lambda one: one["last"] and one["first"] == "Yes"), ("**the end, \"not yet\" first**", lambda one: one["last"] and one["first"] == "No"),
                        ("the middle, \"not yet\"", lambda one: not one["last"] and one["first"] == "No"), ("**the middle, a yes, and more came**", lambda one: not one["last"] and one["first"] == "Yes")):
        its = [one for one in mine if which(one)]
        out.append(f"| {what} | {len(its)} | {sum(one['sound'] is not None and one['sound'] >= 50 for one in its)} | {sum(one['sound'] is not None and one['sound'] < 50 for one in its)} | {sum(one['sound'] is None for one in its)} |")
    waits = sorted(one["took"] for one in mine if one["last"] and one["first"] == "No")
    if waits:
        out += ["", f"waited through after a first \"not yet\": {finished.at(waits, .5)} ms in the middle, {waits[-1]} at the most"]
    return "\n".join(out)


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("files", nargs="+")
    args = asks.parse_args(argv)
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ZONE).strftime("%H:%M")
    print(tell(lay_out(sorted((row for row in finished.rows(args.files) if args.begins <= clock(row[0]) < args.ends), key=lambda row: row[0]))))


def test():
    base = 1_798_000_000_000
    said = lambda ms, line, quiet, word, took, sound=None: (base + ms, f"x pai-call: line {line}, quiet for {quiet} ms, finished: {word} (asked, {took} ms)" + (f", by the sound {sound} of 100" if sound is not None else ""))
    called = lambda ms, line: (base + ms, f"x pai-call: line {line} settled: called by Name after 3 ms (best hearing none)")
    told = [said(1_000, "a", 400, "Yes", 300, 96), called(1_100, "a"),
            # In the middle, then the end with a "not yet" that is asked again in the same silence, where the number isn't told any more.
            said(5_000, "b", 400, "No", 300, 12), said(9_000, "b", 400, "No", 300, 80), said(9_450, "b", 850, "Yes", 300), called(9_500, "b"),
            said(15_000, "c", 400, "Yes", 300), said(19_000, "c", 400, "Yes", 300, 91), called(19_500, "c"),
            said(25_000, "d", 400, "Yes", 300, 20)]
    text = tell(lay_out(told))
    assert "6 silences the mind asked about, the sound's number in 5, 83 of 100" in text, text
    assert '| the end, a yes at once | 2 | 2 | 0 | 0 |' in text and '| **the end, "not yet" first** | 1 | 1 | 0 | 0 |' in text, text
    assert '| the middle, "not yet" | 1 | 0 | 1 | 0 |' in text and '| **the middle, a yes, and more came** | 1 | 0 | 0 | 1 |' in text and "1150 ms in the middle" in text, text
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
