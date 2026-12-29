#!/usr/bin/env python3
"""What stood before the judge each time it said "not yet"? Of lines a list played, and of no others: it prints their words.

    python3 -B -I one_line.py --at HH:MM:SS [--at …] BUS...      BUS as changed.py; the moment lies in or shortly before the line's end
    python3 -B -I one_line.py --went-on BUS...      every line for the lamp in which more words came behind a "yes"
    python3 -B -I one_line.py --test

For each moment the line that was over next: every reading of it with the time since the first, and every word of the judge's on its pauses."""
import argparse, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed

ZONE = datetime.timezone(datetime.timedelta(hours=7))
changed.WANTED = ("hearing/line", "call/pause", "call/verdict")


def lay_out(told, moments):
    told = sorted(told, key=lambda one: one[0])
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")
    out = []
    for moment in moments:
        end = next(((at, body["line"]) for at, topic, body in told if topic == "hearing/line" and body.get("final") and clock(at) >= moment), None)
        if end is None:
            out.append(f"## {moment}: no line after it")
            continue
        its = [(at, topic, body) for at, topic, body in told if body.get("line") == end[1]]
        zero, said = its[0][0], None
        out.append(f"## {moment}: a line over at {clock(end[0])}")
        for at, topic, body in its:
            if topic == "hearing/line":
                sound = body.get("sound") or {}
                row = f"{'over' if body.get('final') else 'a pause' if body.get('until_us') else 'so far'}{', read again' if body.get('again') else ''}, {sound.get('heard_by') or '?'}" \
                      + (f", sounded finished {sound['finished']}" if "finished" in sound else "") + f": {body.get('words') or '(no words)'}"
            elif topic == "call/pause":
                row = f"the judge: {body['finished']}" + (", others follow" if body.get("others_follow") else "")
            else:
                row = f"settled: {body.get('settled')}, called: {(body.get('called') or {}).get('open')}"
            if row != said:
                out.append(f"  {(at - zero) / 1000:6.2f} s  {row}")
            said = row
    return "\n".join(out)


def went_on(told):
    """Of each line that is over and was for the lamp: each "yes" of the judge's behind which the line got other words, and how long after it. A reader that writes the same sound better has
    the same last word in time, so that is told apart: `until_us` moves on only where somebody, or something, sounded again."""
    lines, called = {}, set()
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "call/verdict" and (body.get("called") or {}).get("open"):
            called.add(body.get("line"))
        lines.setdefault(body.get("line"), []).append((at, topic, body))
    out, kinds = [], {"the same words, read again": 0, "more words": 0}
    for line, its in lines.items():
        end = next((body for _, topic, body in reversed(its) if topic == "hearing/line" and body.get("final")), None)
        if line not in called or end is None:
            continue
        for n, (at, topic, body) in enumerate(its):
            if topic != "call/pause" or body.get("finished") != "yes":
                continue
            before = next((one for _, what, one in reversed(its[:n]) if what == "hearing/line" and one.get("words")), {})
            later = next(((when, one) for when, what, one in its[n + 1:] if what == "hearing/line" and (one.get("until_us") or 0) > body["until_us"]), None)
            if later is None:
                continue
            letters = lambda text: [word.strip(".,;:!?…").lower() for word in (text or "").split()]
            more = len(letters(end.get("words"))) > len(letters(before.get("words")))
            kinds["more words" if more else "the same words, read again"] += 1
            if more:
                out.append(f"  {(later[0] - at) / 1000:5.2f} s after the yes: {before.get('words') or '(no words)'}  ->  {end.get('words')}")
    # With none of these there is nothing to find anything in, and a nought is no result (29 Dec, 21:04: three of them).
    asked = sum(topic == "call/pause" and body.get("finished") == "yes" for its in lines.values() for _, topic, body in its)
    over = sum(any(topic == "hearing/line" and body.get("final") for _, topic, body in its) for its in lines.values())
    seen = f"{over} lines over, {len(called)} for the lamp, {asked} times \"yes\" at a pause" + ("" if over and called and asked else ": **NO RESULT, one of the three topics isn't in these files**")
    return "\n".join([" · ".join(f"{what} {n}" for what, n in kinds.items()) + f"   ({seen})", *out])


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--at", action="append", default=[])
    asks.add_argument("--went-on", action="store_true")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    if args.went_on:
        return print(went_on([row for run in args.runs for row in changed.rows(run)]))
    print(lay_out([row for run in args.runs for row in changed.rows(run)], args.at))


def test():
    noon = int(datetime.datetime(2026, 12, 29, 1, 11, 0, tzinfo=ZONE).timestamp() * 1000)
    line = lambda ms, **body: (noon + ms, "hearing/line", {"line": "l-1", **body})
    told = [line(0, words="And"), line(900, words="And in.", until_us=5, sound={"heard_by": "nova"}), (noon + 1300, "call/pause", {"line": "l-1", "until_us": 5, "finished": "no"}),
            (noon + 1700, "call/pause", {"line": "l-1", "until_us": 5, "finished": "no"}), line(5400, words="And in Japanese?", final=True, sound={"heard_by": "nova"}),
            (noon + 5500, "call/verdict", {"line": "l-1", "settled": True, "called": {"open": True}})]
    text = lay_out(told, ["01:11:04"])
    assert "a line over at 01:11:05" in text and "a pause, nova: And in." in text and text.count("the judge: no") == 1 and "over, nova: And in Japanese?" in text, text
    call = lambda ms, until: (noon + ms, "call/pause", {"line": "l-2", "until_us": until, "finished": "yes"})
    two = lambda ms, **body: (noon + ms, "hearing/line", {"line": "l-2", **body})
    told = [two(900, words="Hey Lamp.", until_us=5), call(1200, 5), two(2500, words="Hey Lamp. What time is it?", until_us=9), call(2900, 9), two(3000, words="Hey Lamp. What time is it?", final=True),
            (noon + 3010, "call/verdict", {"line": "l-2", "called": {"open": True}})]
    text = went_on(told)
    assert text.splitlines() == ["the same words, read again 0 · more words 1   (1 lines over, 1 for the lamp, 2 times \"yes\" at a pause)", "   1.30 s after the yes: Hey Lamp.  ->  Hey Lamp. What time is it?"], text
    assert "NO RESULT" in went_on([row for row in told if row[1] != "call/pause"])
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
