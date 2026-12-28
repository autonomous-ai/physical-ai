#!/usr/bin/env python3
"""It said that it does something, and nothing came: what happened to its look back? No model.

    python3 -B -I why_nothing_came.py [--missing light,start_skill,turn_skills] MISSED.jsonl RECORD...

MISSED: what `promised.py --out` or `--again` wrote. RECORD as there; it wants call/verdict, hearing/line, mind/decision, act/progress. It prints
clocks, ids and codes, no word of anybody's.

Once an answer is out, the mind asks whether they count on it, and then the talk what is left to do (`undone.rs`). Both end at once when a newer
line for the lamp comes, or when the voice lets the answer go. So for each:
  a newer line    one was taken for the lamp after this answer began and before 10 s past its last word: the look was ended, or may have been
  broken off      its words weren't said to their end: the look was let go with them
  neither         nobody disturbed it: the question or the look itself brought nothing, called something that was refused, or took over 3 s
                  (`PROMISED_WITHIN`), which the look tells nobody, not even the journal

What it means, written before the run. If most were ended by a newer line, the next answer has to be told what was promised and isn't done, and
whether it is (`held::Held::looks_back`) is the place to look. If most are `neither`, it is the look itself: its own text over tonight's shorter
functions, and that is a count on the lamp's own model."""
import argparse, collections, datetime, importlib.util, json, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("promised", os.path.join(HERE, "promised.py"))
P = importlib.util.module_from_spec(spec)
spec.loader.exec_module(P)
AFTER_MS = 10_000


def why(one, told):
    """What happened from the answer's beginning until 10 s after its last word."""
    decisions = {body["id"] for _, topic, body in told if topic == "mind/decision" and body["cause_id"] == one["line"]}
    begins = min((at for at, topic, body in told if topic == "mind/decision" and body["id"] in decisions), default=one["at"])
    over = next((body["over"] for _, topic, body in reversed(told) if topic == "mind/decision" and body["id"] in decisions and body.get("over")), None)
    newer = [(at, body["line"]) for at, topic, body in told if topic == "call/verdict" and body.get("line") not in (None, one["line"]) and body["called"]["open"]
             and begins < at <= one["at"] + AFTER_MS]
    ends = [body for _, topic, body in told if topic == "act/progress" and body.get("kind") == "speech" and body.get("cause") in decisions and body["status"] in ("stopped", "failed")]
    if newer:
        return "a newer line", f"{(newer[0][0] - one['at']) / 1000:+.1f} s from its last word"
    if ends or over not in (None, "whole", "said"):
        return "broken off", ", ".join(sorted({str(body.get("why")) for body in ends})) or str(over)
    return "neither", f"told as over: {over}"


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--missing", default="")
    asks.add_argument("missed")
    asks.add_argument("records", nargs="+")
    args = asks.parse_args()
    P.TOPICS = ("call/verdict", "mind/decision", "act/progress")
    told = sorted((row for name in args.records for row in P.rows(name)), key=lambda one: one[0])
    only = set(filter(None, args.missing.split(",")))
    some = [one for one in map(json.loads, open(args.missed, encoding="utf-8")) if one["missing"] not in ("none", "nothing", P.NO_WORD, *P.UNSEEN) and (not only or one["missing"] in only)]
    count = collections.Counter()
    print("| time | missing | counts on it? | its look back | |\n|---|---|---|---|---|")
    for one in some:
        near = [row for row in told if one["at"] - 60_000 <= row[0] <= one["at"] + 60_000]
        kind, more = why(one, near)
        count[kind] += 1
        print(f"| {datetime.datetime.fromtimestamp(one['at'] / 1000, P.ZONE).strftime('%d %H:%M:%S')} | {one['missing']} | {one.get('asked')} | {kind} | {more} |")
    print("\n" + ", ".join(f"{kind} {n}" for kind, n in count.most_common()))


if __name__ == "__main__":
    main()
