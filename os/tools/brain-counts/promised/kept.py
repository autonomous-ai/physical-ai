#!/usr/bin/env python3
"""Of what `promised.py` calls missed: what else was on the bus in that half minute? No model.

    python3 -B -I kept.py MISSED.jsonl RECORD...

MISSED: what `promised.py --out` or `--again` wrote. RECORD as there; it wants act/progress. For each answer that says something is done, and
nothing in `mind/decision` did it: every act that was done from 20 s before the lamp's words ended until 30 s after, by its kind and name, and
whether it was asked for in that line. It prints clocks, ids and names of acts, no word of anybody's.

`mind/decision` tells what the talk called and not all that was done: four of nine that looked missed were kept (the PM, 28 Dec). So one with a
fitting act here was kept. One without is what is left of the number."""
import datetime, importlib.util, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("promised", os.path.join(HERE, "promised.py"))
P = importlib.util.module_from_spec(spec)
spec.loader.exec_module(P)
BEFORE_MS, AFTER_MS = 20_000, 30_000


def main(missed, records):
    P.TOPICS = ("act/progress",)
    acts = sorted((row for name in records for row in P.rows(name)), key=lambda one: one[0])
    some = [one for one in map(json.loads, open(missed, encoding="utf-8")) if one["missing"] not in ("none", "nothing", P.NO_WORD, *P.UNSEEN)]
    print(f"{len(some)} that nothing in the decision did\n\n| time | missing | done in that half minute (* asked for in this line) |\n|---|---|---|")
    for one in some:
        done = {}
        for at, _, body in acts:
            if one["at"] - BEFORE_MS <= at <= one["at"] + AFTER_MS and body.get("status") == "done" and body.get("kind") != "speech":
                name = f"{body['kind']} {body['what']}" + ("*" if one["line"] in (body.get("asked_by"), body.get("cause")) else "")
                done[name] = done.get(name, 0) + 1
        clock = datetime.datetime.fromtimestamp(one["at"] / 1000, P.ZONE).strftime("%d %H:%M:%S")
        print(f"| {clock} | {one['missing']} | " + (", ".join(name + (f" {count}" if count > 1 else "") for name, count in done.items()) or "nothing") + " |")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
