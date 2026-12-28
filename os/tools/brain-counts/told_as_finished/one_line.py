#!/usr/bin/env python3
"""What stood before the judge each time it said "not yet"? Of lines a list played, and of no others: it prints their words.

    python3 -B -I one_line.py --at HH:MM:SS [--at …] BUS...      BUS as changed.py; the moment lies in or shortly before the line's end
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
                row = f"settled: {body['settled']}, called: {body['called']['open']}"
            if row != said:
                out.append(f"  {(at - zero) / 1000:6.2f} s  {row}")
            said = row
    return "\n".join(out)


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--at", action="append", required=True)
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    print(lay_out([row for run in args.runs for row in changed.rows(run)], args.at))


def test():
    noon = int(datetime.datetime(2026, 12, 29, 1, 11, 0, tzinfo=ZONE).timestamp() * 1000)
    line = lambda ms, **body: (noon + ms, "hearing/line", {"line": "l-1", **body})
    told = [line(0, words="And"), line(900, words="And in.", until_us=5, sound={"heard_by": "nova"}), (noon + 1300, "call/pause", {"line": "l-1", "until_us": 5, "finished": "no"}),
            (noon + 1700, "call/pause", {"line": "l-1", "until_us": 5, "finished": "no"}), line(5400, words="And in Japanese?", final=True, sound={"heard_by": "nova"}),
            (noon + 5500, "call/verdict", {"line": "l-1", "settled": True, "called": {"open": True}})]
    text = lay_out(told, ["01:11:04"])
    assert "a line over at 01:11:05" in text and "a pause, nova: And in." in text and text.count("the judge: no") == 1 and "over, nova: And in Japanese?" in text, text
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
