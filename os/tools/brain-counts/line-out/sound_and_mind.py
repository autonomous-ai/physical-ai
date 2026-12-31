#!/usr/bin/env python3
"""At a pause two are asked whether somebody has finished: the ear, by the sound alone (`sound.finished`), and behind it our Qwen, by the words. Only the second decides (contract 0.546), and it is 0.3 to 0.7 s of each answer (#13392, 8257660251) and a question for each pause.
How often would they have said the same, and who was cut off where only the sound says "done"?

    python3 -B -I sound_and_mind.py [--from HH:MM --to HH:MM] RECORD...      a folder with a file for each topic: hearing/line, hearing/turn, call/pause, call/verdict; no model, no word printed
    python3 -B -I sound_and_mind.py --test

Each pause of a line counts once, where the mind was asked and the sound had said its number. By how sure the sound was:
  the mind's last word on it      done · in the middle · nobody knows
  they went on                    more was said in the same line behind that pause
  newly cut                       the mind kept the line open, and they did go on. *This is what the sound alone would do to somebody*
  sooner                          from the sound's number to the mind's "done", where it was "done"
  a whole sentence                of those newly cut, how many had said one by its marks: they sound done, read done, and went on (Builder 4 on #13392, 8260950710)
  a new line at once              the mind called them done, and within 1.5 s somebody spoke again: whom it cuts off today, at the most. *Another person's line is in it too*
**Bar, set before any run:** a pause whose sound is so sure that of at least 100 such pauses not one was newly cut, *and* that is so for at least a third of all pauses the mind called done. Held: for those nobody need ask our Qwen, and the line ends that much sooner. In no
row: the sound stays what it is, a word beside the mind's."""
import argparse, collections, datetime, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "hearing/turn", "call/pause", "call/verdict")
SURE = ((99, 100), (95, 98), (90, 94), (50, 89), (0, 49))
ANSWERS = {"yes": "done", "no": "in the middle", "not_known": "nobody knows"}


def lay_out(rows):
    pauses, newest, ours, begun = collections.OrderedDict(), {}, {}, {}
    for at, topic, body in sorted(rows, key=lambda row: row[0]):
        line, until = body.get("line"), body.get("until_us")
        if not line:
            continue
        if topic == "hearing/line" and body.get("start_us") and body.get("opened") != "typed":
            begun.setdefault(line, body["start_us"])
        if topic == "hearing/line" and until and not body.get("final") and not body.get("since_name"):
            one = pauses.setdefault((line, until), {"line": line, "at": at, "sure": None, "told": None, "said": None, "yes": None, "on": False, "asked": False, "whole": False, "anew": False})
            one["whole"] = (body.get("words") or "").rstrip().endswith((".", "?", "!"))
            sure = (body.get("sound") or {}).get("finished")
            if sure is not None and one["sure"] is None:
                one["sure"], one["told"] = sure, at
            before = newest.get(line)
            if before and before != until and before in [key[1] for key in pauses if key[0] == line]:
                pauses[line, before]["on"] |= until > before
            newest[line] = until
        elif topic == "hearing/turn" and body.get("state") in ("resumed", "speaking") and line in newest:
            one = pauses.get((line, newest[line]))
            if one and (body.get("since_us") or 0) > newest[line]:
                one["on"] = True
        elif topic == "call/pause" and (line, until) in pauses:
            one, answer = pauses[line, until], body.get("finished")
            one["asked"] = True
            if answer in ANSWERS:
                one["said"] = ANSWERS[answer]
                if answer == "yes" and one["yes"] is None:
                    one["yes"] = at
        elif topic == "call/verdict" and body.get("settled"):
            ours[line] = bool((body.get("called") or {}).get("open"))
    for (line, until), one in pauses.items():
        one["ours"] = ours.get(line)
        # The first word of another line soon behind the end of this one.
        one["anew"] = any(name != line and until < start <= until + 1_500_000 for name, start in begun.items())
    return [one for one in pauses.values() if one["asked"] and one["said"]]


def report(some, out=print):
    told = [one for one in some if one["sure"] is not None]
    done = [one for one in told if one["said"] == "done"]
    out(f"{len(some)} pauses the mind answered for, {len(told)} with the sound's number; of these the mind called {len(done)} done\n")
    if not done:
        return out("nothing to hold against each other: NOT COUNTED")
    out("| sure by the sound, of 100 | pauses | done · in the middle · nobody knows | went on | **newly cut** | of them a whole sentence | of them in the lamp's own lines | done, and a new line at once | the mind's done came later by, ms: middle · nine in ten |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    good, held = 0, None
    every, cut = 0, 0
    for low, high in SURE:
        its = [one for one in told if low <= one["sure"] <= high]
        said = collections.Counter(one["said"] for one in its)
        new = [one for one in its if one["said"] != "done" and one["on"]]
        later = sorted(max(0, one["yes"] - one["told"]) for one in its if one["yes"] is not None)
        at = lambda share: f"{later[min(len(later) - 1, int(len(later) * share))]:.0f}" if later else "-"
        out(f"| {low} to {high} | {len(its)} | {said['done']} · {said['in the middle']} · {said['nobody knows']} | {sum(one['on'] for one in its)} | {len(new)} | {sum(one['whole'] for one in new)} | {sum(one['ours'] is True for one in new)} | {sum(one['anew'] for one in its if one['said'] == 'done')} | {at(0.5)} · {at(0.9)} |")
        every, cut, good = every + len(its), cut + len(new), good + said["done"]
        if every >= 100 and not cut and 3 * good >= len(done):
            held = low
    out("\n**" + (f"held from {held} on: there nobody need ask our Qwen" if held is not None else "in no row: the sound stays a word beside the mind's") + "**")


def test():
    line = lambda at, name, until=None, sure=None, **more: (at, "hearing/line", {"line": name, "words": "a secret", **({"until_us": until} if until else {}), **({"sound": {"finished": sure}} if sure is not None else {}), **more})
    pause = lambda at, name, until, said: (at, "call/pause", {"line": name, "until_us": until, "finished": said})
    rows = [line(1, "a", 100), line(5, "a", 100, 97), pause(6, "a", 100, "asked"), pause(400, "a", 100, "yes"), (410, "call/verdict", {"line": "a", "settled": True, "called": {"open": True}}),
            line(1_000, "b", 200, 99, words="A secret.", start_us=150), pause(1_300, "b", 200, "no"), (1_500, "hearing/turn", {"line": "b", "state": "resumed", "since_us": 260}), line(2_000, "b", 300, 40), pause(2_100, "b", 300, "no"), pause(2_900, "b", 300, "yes"),
            line(3_000, "c", 400), pause(3_100, "c", 400, "yes"), line(4_000, "d", 500, 99)]
    some = lay_out(rows)
    assert [(one["line"], one["sure"], one["said"], one["on"], one["ours"]) for one in some] == [("a", 97, "done", False, True), ("b", 99, "in the middle", True, None), ("b", 40, "done", False, None), ("c", None, "done", False, None)], some
    said = []
    report(some, said.append)
    text = "\n".join(said)
    assert "4 pauses the mind answered for, 3 with the sound's number; of these the mind called 2 done" in text and "| 99 to 100 | 1 | 0 · 1 · 0 | 1 | 1 | 1 | 0 | 0 | - · - |" in text and "| 95 to 98 | 1 | 1 · 0 · 0 | 0 | 0 | 0 | 0 | 1 | 395 · 395 |" in text and "secret" not in text, text
    assert "in no row" in said[-1]
    report([{**some[0], "sure": 99}] * 120 + [some[2]] * 60 + [{**some[1], "sure": 40}], said.append)
    assert "held from 50 on" in said[-1], said[-1]
    report([{**some[0], "sure": 99}] * 120 + [some[1]], said.append)
    assert "in no row" in said[-1]
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("records", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.records:
        asks.error("which records?")
    changed.WANTED, some = TOPICS, []
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    for name in given.records:
        rows = [row for row in why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)]
        missing = {"hearing/line", "call/pause"} - {topic for _, topic, _ in rows}
        if missing:
            print(f"{os.path.basename(name.rstrip('/'))}: no {', '.join(sorted(missing))}: NOT COUNTED")
            continue
        some += lay_out(rows)
    report(some)


if __name__ == "__main__":
    main()
