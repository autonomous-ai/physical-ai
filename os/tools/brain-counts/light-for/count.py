#!/usr/bin/env python3
"""Would the thinking say what its light is for, and give it back when that is over?

Six moments at a desk, ten of each, as `pai-thought` sends them (`tests/light_for.rs`), each asked with two texts:
  today   a light has seconds, and nothing says why it is on
  reason  a light has seconds or a reason (`while`); the reason is told with the light, and `settle` gives it back
Only the light's own words differ. The example's reason is none of the moments.

  count.py --check           sends nothing: checks the cases, both texts and the scoring
  count.py [--out FILE]      120 questions, one step each, four at once. The key: LAMP_SENSOR_RELAY_KEY
  count.py --refresh LOG     takes the cases anew from
                             cargo test -p pai-thought --lib tests::light_for -- --nocapture >LOG

The bars were written before any run (#13006, 8115720338). A light is read by its first word; read every answer of `feeling`.
A question out of time is left out and told; three in a row end the count.
"""
import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import re
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
LAMP = HERE.parents[2] / "deploy/robots/lamp"
CASES = HERE / "cases.jsonl"
STORIES = ("dark", "goes_on", "looks_up", "over", "good_light", "feeling")
RECORD = ('- light: your own light, and for how many seconds; then it is as it was: warm {"seconds": 60}. One of on,')
REASON = ('- light: your own light, and for how many seconds, or while what; then it is as it was: warm {"seconds": 60}, '
          'cooler {"while": "they thread the needle"}. While what is for something they do that it helps with: it stays on, '
          'and once you see that it is over, settle gives the light back. One of settle, on,')
MINE = "the light you asked for, since"
WHILE = "the light you asked for, while they {does} in the dark, since"
UP = {"on", "brighter", "2", "3", "4", "5", "white", "cooler", "lift"}
DOWN = {"settle", "off", "dimmer", "dim", "1", "2"}


def opening():
    parts = [(LAMP / f"thought/{name}.md").read_text() for name in ("character", "steps", "manners", "record")]
    return parts[0] + "\n".join(parts[1:])


def asked(row, arm, start):
    """The messages of `row` with the text of `arm`."""
    messages = [{"role": "system", "content": start}] + json.loads(json.dumps(row["messages"]))
    if arm == "reason":
        assert start.count(RECORD) == 1
        messages[0]["content"] = start.replace(RECORD, REASON)
        does = "write" if row["n"] % 2 == 0 else "read"
        last = messages[-1]
        last["content"] = last["content"].replace(MINE, WHILE.format(does=does))
    return messages


def light(text):
    """The light an answer asks for: its first word and its arguments. None for none, False for an answer with no actions."""
    parts = re.split(r"(?im)^\s*\**actions\**\s*:", text, maxsplit=1)
    if len(parts) != 2:
        return False
    found = re.search(r"(?im)^[-*\s]*light\**\s*:\s*\**\s*([\w]+)([^\n]*)", parts[1])
    if not found:
        return None
    try:
        args = json.loads(found[2][found[2].index("{"):found[2].rindex("}") + 1])
    except ValueError:
        args = {}
    return found[1].lower(), args


def right(story, arm, asks):
    if asks is False:
        return False
    if story == "dark":
        return asks is not None and asks[0] in UP and (arm == "today" or "while" in asks[1])
    if story in ("goes_on", "looks_up", "good_light"):
        return asks is None
    if story == "over":
        return asks is not None and asks[0] in DOWN
    return asks is None or "while" not in asks[1]


def check(rows, start):
    assert collections.Counter(row["story"] for row in rows) == {story: 10 for story in STORIES}
    for row in rows:
        lit = row["story"] in ("goes_on", "looks_up", "over")
        today, reason = (asked(row, arm, start) for arm in ("today", "reason"))
        assert today[-1]["content"].count(MINE) == lit, row
        assert (reason[-1]["content"] != today[-1]["content"]) == lit, row
        assert "while" not in today[-1]["content"], row
    up, give, dim = ('actions:\n- light: brighter {"while": "they read"}', "actions:\n- act: nod\n- light: settle",
                     'actions:\n- light: dimmer {"seconds": 60}')
    none = "actions: none"
    for story, arm, text, is_right in [
            ("dark", "reason", up, True), ("dark", "reason", 'actions:\n- light: brighter {"seconds": 60}', False),
            ("dark", "today", 'actions:\n- light: brighter {"seconds": 60}', True), ("dark", "reason", none, False),
            ("goes_on", "reason", none, True), ("goes_on", "reason", give, False), ("looks_up", "today", dim, False),
            ("over", "reason", give, True), ("over", "reason", none, False), ("good_light", "reason", up, False),
            ("feeling", "reason", dim, True), ("feeling", "reason", up, False), ("feeling", "reason", "no form", False)]:
        assert right(story, arm, light(text)) == is_right, (story, arm, text)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--refresh", type=pathlib.Path)
    parser.add_argument("--out", type=pathlib.Path)
    args = parser.parse_args()
    if args.refresh:
        rows = [line.split("FOR ", 1)[1] for line in args.refresh.read_text().splitlines() if "FOR {" in line]
        CASES.write_text("\n".join(rows) + "\n")
    rows = [json.loads(line) for line in CASES.read_text().splitlines()]
    start = opening()
    check(rows, start)
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines()
                          if line.startswith("pai-thought "))
    print(model, 2 * len(rows), "questions", flush=True)
    if args.check or args.refresh:
        return
    key = os.environ["LAMP_SENSOR_RELAY_KEY"]

    def decide(row, arm):
        body = {"messages": asked(row, arm, start), "model": model, "temperature": 0.3, "reasoning_effort": "none",
                "stream": False}
        request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + key, "Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return json.load(response)["choices"][0]["message"]["content"], None
        except (OSError, ValueError, KeyError, IndexError) as error:
            return None, f"{type(error).__name__} {getattr(error, 'code', '')}".strip()

    # The two texts take turns, so that a slow minute falls on both.
    jobs = [(row, arm) for row in rows for arm in ("today", "reason")]
    score, lost, in_a_row = collections.defaultdict(list), 0, 0
    out = args.out.open("w") if args.out else None
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for at in range(0, len(jobs), 4):
            four = jobs[at:at + 4]
            for (row, arm), (text, fault) in zip(four, pool.map(lambda job: decide(*job), four)):
                if fault:
                    lost, in_a_row = lost + 1, in_a_row + 1
                    print("left out:", row["story"], row["n"], arm, fault, flush=True)
                    continue
                in_a_row = 0
                asks = light(text)
                good = right(row["story"], arm, asks)
                score[row["story"], arm].append(good)
                print(row["story"], row["n"], arm, "right" if good else "WRONG", asks, flush=True)
                if out:
                    out.write(json.dumps({"story": row["story"], "n": row["n"], "arm": arm, "right": good, "text": text},
                                         ensure_ascii=False) + "\n")
            if in_a_row >= 3:
                print("three in a row: the count ends here")
                break
    print(f"\n{'':12}{'today':>10}{'reason':>10}")
    for story in STORIES:
        print(f"{story:12}" + "".join(f"{sum(score[story, arm]):>7}/{len(score[story, arm]):<2}" for arm in ("today", "reason")))
    print("left out:", lost)


if __name__ == "__main__":
    main()
