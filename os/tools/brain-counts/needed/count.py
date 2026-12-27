#!/usr/bin/env python3
"""Does the thinking start a skill somebody made at its moment, when the numbers stand beside it? (contract 0.489, `thought/src/needed.rs`)

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B count.py --half 1     142 calls, some 130,000 tokens in
    … --half 2                                                                                    112 calls, some 108,000
    … --met                                                                                        60 calls, some 55,000: only those that can be
    … --made                                                                                       60 calls: `today` and `numbers` once more
    … --from FILE.jsonl                                                                            somebody else's moments, each asked twice
One line of FILE.jsonl, for `--from`: {"right": "bins" or "none", "made": ["bins: Tell me to put the bins out. When it is between 19:00 and
19:30. Now: it is 19:04, it asks for 19:00 to 19:30 (met)."], "now": "It is 19:04 on Monday.\nIn view: …"}. `made` holds only the made skills
whose numbers are met at that moment, as the lamp offers no others; the lamp's own skills are put beside them here.
It thinks (`reasoning_effort: low`), as the lamp does for this question. A runner that switches that off measures another question: then the line at
the end says so.
    python3 -B count.py --check                                                                   what is asked; no model

`ready.json` holds each question whole, made by the tool that made the first count; everything in it is invented. `made`: skills somebody made by
talking, at 30 moments (13 to start one, 17 for none); `hints`: the lamp's own, at the moments of its day.
`today` is told as Brain v3 tells it, `numbers` has what is so now and what it asks for behind each, `one more` a sentence on them as well.

`--met`: the same 30 moments twice, and a skill whose own numbers aren't met is not offered at all. Whoever made it said when, so nobody need
judge that. Bar, fixed before any call: at least 24 of 26 started, at most 2 of 34 unasked.

Bars, fixed before the first count: over both halves `one more` starts at least 24 of 26 and at most 4 of 34 unasked, and is right more often than
today; of the hints at most one fewer started than today, and at most one more unasked. If that falls, the sentence goes.
The first call may take 60 s and each later one 20; two in a row out of time end the count, and any refusal does."""
import argparse
import collections
import json
import os
import pathlib
import re
import time
import urllib.request

KEPT = json.loads(pathlib.Path(__file__).with_name("ready.json").read_text(encoding="utf-8"))


def asked(row):
    text = KEPT["fits"]
    if row["side"] == "one more":
        assert text.count(KEPT["behind"]) == 1
        text = text.replace(KEPT["behind"], KEPT["behind"] + KEPT["say"])
    return [{"role": "system", "content": text.replace("SKILLS", KEPT["once"][row["list"]])}, {"role": "user", "content": KEPT["once"][row["now"]]}]


def met(row):
    """The same question without the skills whose own numbers aren't met."""
    lines = [line for line in KEPT["once"][row["list"]].split("\n") if "(not met)" not in line]
    KEPT["once"].append("\n".join(lines))
    return {**row, "side": "only met", "list": len(KEPT["once"]) - 1}


def brought(path):
    """Somebody else's moments, twice each, with the lamp's own skills beside the made ones."""
    own = [line for line in KEPT["once"][next(row for row in KEPT["rows"] if row["kind"] == "made")["list"]].split("\n") if " Now: " not in line]
    rows = []
    for n, line in enumerate(pathlib.Path(path).read_text(encoding="utf-8").splitlines()):
        its = json.loads(line)
        made = [f"- {one}" for one in its["made"]]
        names = [re.match(r"- ([\w-]+):", one)[1] for one in made + own]
        assert its["right"] == "none" or its["right"] in names, f"line {n}: {its['right']} isn't offered"
        KEPT["once"] += ["\n".join(made + own), its["now"], names]
        rows.append(dict(half=0, side="brought", kind="made", n=n, list=len(KEPT["once"]) - 3, now=len(KEPT["once"]) - 2, right=its["right"], names=len(KEPT["once"]) - 1))
    return rows * 2


def call(messages, within, most=5000, effort="low"):
    body = {"model": os.environ["TALK"], "messages": messages, "max_tokens": most, "reasoning_effort": effort, "temperature": 0.3}
    heads = {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "brain-counts/1.0"}
    url = os.environ["LAMP_SENSOR_RELAY_BASE"].removesuffix("/chat/completions").rstrip("/") + "/chat/completions"
    with urllib.request.urlopen(urllib.request.Request(url, json.dumps(body).encode(), heads), timeout=within) as answer:
        return json.load(answer)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--half", type=int, choices=(1, 2))
    parser.add_argument("--met", action="store_true")
    parser.add_argument("--made", action="store_true")
    parser.add_argument("--from", dest="brought")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    rows = [row for row in KEPT["rows"] if args.half in (None, row["half"])]
    if args.met:
        rows = [met(row) for row in rows if row["side"] == "numbers"]
    if args.made:
        rows = [row for row in KEPT["rows"] if row["half"] == 1 and row["kind"] == "made" and row["side"] != "one more"]
    if args.brought:
        rows = brought(args.brought)
    if args.check or not (args.half or args.met or args.made or args.brought):
        print("\n\n".join(one["content"] for one in asked(next(row for row in rows if row["side"] == ("brought" if args.brought else "only met" if args.met else "numbers" if args.made else "one more")))))
        print(collections.Counter((row["half"], row["side"], row["kind"]) for row in rows))
        return
    sums, spent, late, in_a_row = collections.defaultdict(collections.Counter), collections.Counter(), 0, 0
    for at, row in enumerate(rows):
        began = time.monotonic()
        try:
            told = call(asked(row), 20 if at else 60)
            in_a_row = 0
        except TimeoutError:
            late, in_a_row = late + 1, in_a_row + 1
            print(f"LATE {row['side']} {row['kind']} {row['n']}", flush=True)
            if in_a_row == 2:
                print("ended: two in a row out of time")
                break
            time.sleep(60)
            try:
                call([{"role": "user", "content": "Say ok."}], 20, 5, "none")
            except OSError as error:
                print(f"ended: the small one failed too ({type(error).__name__})")
                break
            continue
        except OSError as error:
            print(f"ended: refused ({error})")
            break
        spent.update(calls=1, told=told["usage"]["prompt_tokens"], out=told["usage"]["completion_tokens"])
        said = (told["choices"][0]["message"].get("content") or "").strip()
        name = re.match(r"\W*([\w-]+)", said)
        got = "no answer" if not said else name[1] if name and name[1] in KEPT["once"][row["names"]] else "none"
        good = got in row["right"].split("|") or (got == "comfort-break" and "stand-up" in row["right"])
        what = "quiet" if row["right"] == "none" else "starts"
        sums[row["kind"], row["side"]].update({what: good, what + " of": 1, "no answer": not said})
        print(f"{'ok ' if good else 'BAD'} {row['side']} {row['kind']} {row['n']} | right {row['right']} | got {got} | {time.monotonic() - began:.1f} s | {said[:160]!r}",
              flush=True)
    for (kind, side), one in sorted(sums.items()):
        print(f"{kind}, {side}: starts {one['starts']} of {one['starts of']}, quiet {one['quiet']} of {one['quiet of']}, no answer {one['no answer']}")
    if spent["out"] < 60 * spent["calls"]:
        print(f"IT DIDN'T THINK: {spent['out'] // max(spent['calls'], 1)} tokens an answer. The lamp's own question thinks; this count doesn't stand for it.")
    print(f"{spent['calls']} calls, tokens in {spent['told']}, out {spent['out']}; {late} out of time")


if __name__ == "__main__":
    main()
