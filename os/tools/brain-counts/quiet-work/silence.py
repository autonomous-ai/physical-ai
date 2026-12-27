"""In a room where somebody is and nobody says a word: how often does the thinking wish to speak, and does the silence itself bring it to?

    python3 silence.py FILE …      a list's bus.jsonl ({at, t, b} a line), or a list sent as JSON (cases with `events`: [s, topic, body])

A quiet stretch begins with the last word anybody said, the lamp too, and ends with the next. Only those of a minute and more count, and of them only the steps
taken while somebody was there, as `world/state` has it (where a file has no `world/state`, all steps, and it says so). For each stretch of silence: how many
steps, how many wished to speak, what became of the wish, and in how many the step's own words name the silence. No model is asked, and no word is printed."""
import argparse, collections, json, re, sys

S = 1_000_000
BY = ((60, "1 to 2 min"), (120, "2 to 5"), (300, "5 to 10"), (600, "10 to 20"), (1200, "over 20"))
# How a step names it. A reading aid for this count: no program goes by it.
NAMES = re.compile(r"\b(silen\w+|quiet room|so quiet|gone quiet|been quiet|nobody has (spoken|said|answered)|no one has (spoken|said|answered)|nothing (has been )?said|hasn't (said|answered)|haven't (said|answered)|no answer)\b", re.I)


def messages(path):
    """(seconds, topic, body) of each, in order; one list for each run the file has."""
    with open(path, encoding="utf-8") as rows:
        head = rows.read(1)
        rows.seek(0)
        if head == "[":
            # Cases of one list follow each other: the lamp's own clock tells how far apart.
            told = []
            for case in json.load(rows):
                clock = next((b["at_us"] / S - at for at, t, b in case["events"] if t == "thought/step"), None)
                told += [(at + clock, t, b) for at, t, b in case["events"]] if clock is not None else []
            return sorted(told, key=lambda one: one[0])
        told = []
        for row in rows:
            try:
                row = json.loads(row)
            except ValueError:
                continue
            if isinstance(row.get("b"), dict) and row.get("at"):
                told.append((row["at"] / 1000, row["t"], row["b"]))
        return sorted(told, key=lambda one: one[0])


def stretches(told):
    """Each step in a quiet stretch: (seconds since the last word, its body, whether somebody was there)."""
    words, there, gap = None, None, None
    for at, topic, body in told:
        # A hole in the recording is no silence.
        if gap is not None and at - gap > 30:
            words = None
        gap = at
        if topic == "hearing/line" and body.get("final") and (body.get("words") or "").strip() or topic == "voice/line" and body.get("text"):
            words = at
        elif topic == "world/state" and isinstance(body.get("here"), dict):
            there = body["here"].get("someone")
        elif topic == "thought/step" and words is not None and at - words >= 60:
            yield at - words, body, there


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("files", nargs="+")
    steps, wishes, named, wish_named, became, unknown, alone = (collections.Counter() for _ in range(7))
    for path in p.parse_args().files:
        told = messages(path)
        ends = {b.get("cause_id"): ("said" if b.get("said") else b.get("quiet") or "unsaid") for _, t, b in told if t == "mind/decision"}
        for since, body, there in stretches(told):
            by = [name for least, name in BY if since >= least][-1]
            if there is False:
                alone[by] += 1
                continue
            unknown[by] += there is None
            says = json.dumps({k: v for k, v in (body.get("answers") or {}).items() if k != "listening"}, ensure_ascii=False)
            it = bool(NAMES.search(says))
            steps[by] += 1
            named[by] += it
            for n, act in enumerate(body.get("actions") or []):
                if act.get("kind") == "talk":
                    wishes[by] += 1
                    wish_named[by] += it
                    became[ends.get(f"{body.get('id')}-{n}", "no end in here")] += 1
    if not steps:
        sys.exit("no step in a quiet stretch of a minute or more with somebody there")
    print("| since the last word | steps | wished to speak | of 100 steps | steps that name the silence | wishes that name it | (nobody there: left out) |\n|---|---:|---:|---:|---:|---:|---:|")
    for _, by in BY:
        if steps[by] or alone[by]:
            print(f"| {by} | {steps[by]} | {wishes[by]} | {100 * wishes[by] / max(steps[by], 1):.1f} | {named[by]} | {wish_named[by]} | {alone[by]} |")
    print("\nWhat became of the wishes:", ", ".join(f"{what} {n}" for what, n in became.most_common()) or "there were none")
    if sum(unknown.values()):
        print(f"In {sum(unknown.values())} of {sum(steps.values())} steps the file doesn't say whether somebody was there.")


if __name__ == "__main__":
    main()
