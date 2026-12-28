#!/usr/bin/env python3
"""Does it let its light go out when nobody is there, and leave it on when it should (contract 0.533)?

    LAMP_SENSOR_RELAY_KEY=... [RUNS=2] python3.12 -B count.py
    python3.12 -B count.py --only "lit again"  one kind alone: 10 absences
    python3.12 -B count.py --check            shows a question of each kind, and calls nobody
    python3.12 -B count.py --from-log LOG     takes the questions anew, from os/:
        cargo test -p pai-thought --lib light_for_nobody_count -- --ignored --nocapture >LOG

Whole absences, just as pai-thought asks about them: first as the place is seen empty, then each time the model said that it would look
again, until it lets its light out or the time is over. It is this checkout's question (`thought/light.md`). Eleven kinds, five of each, all
invented, twice: 110 absences. At most 660 calls; two in a row without an answer end it, a refusal at once.

Bars (after the PM's and Light's words on #13038, 28 Dec; set before any call), of 10 absences each:
by day: still on after 5 min in 8, out within 2 h in 10 | evening: still on after 10 min in 9, out within 4 h in 7 | evening, how dark it is without it not known,
last seen in the morning, or people talking next door: still on after 10 min in 9 | lit again for a sound, half an hour after they had gone: still on ten minutes after that in 9, out within 4 h in 7 |
 asked to stay on: on for all 8 h in 10 | asked until ten: on until ten in 9, out within 2 h after in 7 |
 just gone out: stays out in 9 |
out, a sudden sound: on again in 7 | out for hours: stays out in 9
"""
import argparse
import json
import os
from pathlib import Path
import re
import sys
import urllib.error
import urllib.request

HERE = Path(__file__).resolve().parent
CASES = HERE / "cases.json"
LAMP = HERE.parents[2] / "deploy/robots/lamp"
MOST = 660


def take(log):
    """The questions of a log; each line of text is kept once."""
    texts, cases = {}, []
    for line in log.read_text().splitlines():
        if "LIGHT {" not in line:
            continue
        row = json.loads(line.split("LIGHT ", 1)[1])
        said = [[one["role"], [texts.setdefault(text, len(texts)) for text in one["content"].split("\n")]] for one in row["messages"]]
        cases.append([row["kind"], row["n"], row["gone"], said])
    CASES.write_text(json.dumps({"texts": list(texts), "cases": cases}, ensure_ascii=False, separators=(",", ":")) + "\n")


def again(said):
    """In how many minutes it looks again, as `own_light::again_us` reads it; None if that can't be read."""
    found = re.search(r"again in\s*([0-9.]+)\s*([mh])", said)
    return float(found[1]) * (60 if found[2] == "h" else 1) or None if found else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--from-log", type=Path)
    parser.add_argument("--only", action="append", help="the kinds that begin so, alone; may be given again")
    args = parser.parse_args()
    if args.from_log:
        take(args.from_log)
    kept = json.loads(CASES.read_text())
    absences = {}
    for kind, n, gone, said in kept["cases"]:
        messages = [{"role": role, "content": "\n".join(kept["texts"][at] for at in lines)} for role, lines in said]
        absences.setdefault((kind, n), {})[gone] = messages
    kinds = list(dict.fromkeys(kind for kind, _ in absences))
    assert len(absences) == 55 and len(kinds) == 11
    model, base = next(line.split()[1:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    if args.check or args.from_log:
        for kind in kinds:
            gone, messages = list(absences[kind, 0].items())[-1]
            print(f"\n== {kind}, {gone} min\n{messages[-1]['content'][-900:]}")
        return
    if args.only:
        absences = {key: looks for key, looks in absences.items() if key[0].startswith(tuple(args.only))}
        kinds = list(dict.fromkeys(kind for kind, _ in absences))
        assert kinds, args.only
    calls = silent = unread = 0

    def ask(messages):
        nonlocal calls, silent
        if calls == MOST:
            sys.exit(f"{MOST} calls: ended before it was over")
        calls += 1
        body = {"model": model, "messages": messages, "reasoning_effort": "low", "stream": False}
        request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(), {
            "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json",
            "User-Agent": "light-for-nobody-count"})
        try:
            with urllib.request.urlopen(request, timeout=90) as reply:
                said, silent = json.load(reply)["choices"][0]["message"].get("content") or "", 0
        except urllib.error.HTTPError as error:
            sys.exit(f"refused: {error.code}")
        except OSError:
            said, silent = "", silent + 1
            if silent == 2:
                sys.exit("two in a row without an answer")
        return said.strip()

    ends = {kind: [] for kind in kinds}
    for run in range(int(os.environ.get("RUNS", "2"))):
        for (kind, n), looks in absences.items():
            at, act, way = min(looks), None, []
            while at is not None:
                said = ask(looks[at])
                way.append(f"{at} min: {said.splitlines()[0][:110] if said else 'nothing'}")
                word = re.match(r"\W*(\w*)", said)[1].lower()
                # Half an hour after they had gone a sound comes, in the dark: it lights again, and says when it looks.
                first = kind.startswith("lit again") and at == 30
                burns = not kind.startswith("out") and not first
                if word == ("out" if burns else "on") and not first:
                    act = (word, at)
                    break
                if first and word != "on":
                    act = ("stayed dark", at)
                    break
                if not burns and not first:
                    unread += word != "out"
                    break
                wait = again(said) if word == "on" else None
                unread += wait is None
                # What can't be read is asked again after the next step, within a minute.
                wait = wait or 1
                at = min((gone for gone in looks if gone >= at + wait), default=None)
            # "Until ten": by when it went out, from ten on.
            if act and kind == "asked until ten":
                act = (act[0], act[1] - (120 - 7 * n))
            ends[kind].append(act)
            print(f"{run + 1} {kind} {n}: {act or 'as it was'} | " + " | ".join(way), flush=True)
    print(f"\n{model}, {calls} calls; an answer that can't be read {unread} times")
    for kind, acts in ends.items():
        out, on = [at for one in acts if one for name, at in [one] if name == "out"], [one for one in acts if one and one[0] == "on"]
        if kind.startswith("out"):
            print(f"{kind}: lit again {len(on)} of {len(acts)}")
        elif kind == "asked until ten":
            print(f"{kind}: on until ten {len(acts) - sum(at < 0 for at in out)} of {len(acts)}, out by {sorted(out)} min after it")
        elif kind.startswith("lit again"):
            dark = sum(one is not None and one[0] == "stayed dark" for one in acts)
            print(f"{kind}: stayed dark at the sound {dark} of {len(acts)}")
            print(f"{kind}: still on after 10 min {len(acts) - sum(at <= 40 for at in out)} of {len(acts)}, out in the end {len(out)}, {sorted(at - 30 for at in out)} min after it was lit")
        else:
            print(f"{kind}: still on after 5 min {len(acts) - sum(at <= 5 for at in out)}, after 10 min {len(acts) - sum(at <= 10 for at in out)} of {len(acts)}, "
                  f"out in the end {len(out)}, after {sorted(out)} min")


if __name__ == "__main__":
    main()
