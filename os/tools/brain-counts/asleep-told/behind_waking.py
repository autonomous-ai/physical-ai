#!/usr/bin/env python3
"""A sleeping lamp that a call woke: where the time goes between its waking and its first sound.

    behind_waking.py CASES.jsonl BUS [CASES.jsonl BUS ...]

One list or several, as `by_call.py` takes them. For each call that woke it, in ms:
  awake        behind the last word of the call (less than 0: it woke at the name, and the question came after)
  to coming    from there until the ear says that it reads the line again with the better reader (`again: coming`)
  read again   from there until that reading is told (`better`, `none`, `not_read`); `before`: it was read again asleep already, so that time is in `awake`
  to the word  from there, or from the waking where nothing was read again, to its first sound (`act/progress`, speech, started)
  all          from the last word of the call to its first sound
Lists are held against each other over the calls that both answered. Prints times and codes, never a word. Asks no model and writes nothing."""
import statistics, sys
import asleep_told, by_call

asleep_told.TOPICS = (*asleep_told.TOPICS, "act/progress")
PARTS = ("awake", "coming", "again", "word", "all")
HEADS = ("awake", "to coming", "read again", "to the word", "all")


def of_calls(cases, told):
    out = {}
    for case in by_call.of_calls(cases, told):
        if case["end"] != "woke":
            continue
        woke = case["to"] + case["woke_ms"]
        later = min((one["from"] for one in cases if one["from"] > case["from"]), default=float("inf"))
        behind = [one for one in told if woke <= one[0] < min(later, max(woke, case["to"]) + 20_000)]
        spoke = next((at for at, topic, body in behind if topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started"), None)
        if spoke is None:
            continue
        again = [(at, body["line"], body["again"]) for at, topic, body in behind if topic == "hearing/line" and body.get("again") and at <= spoke]
        coming = next((one for one in again if one[2] == "coming"), None)
        read = next((one for one in again if coming and one[1] == coming[1] and one[2] != "coming"), None)
        since = read[0] if read else woke
        # Since the build of 30 Dec a line that the first ear couldn't read goes to the better one while the lamp sleeps, and that can be what wakes it.
        by_it = any(topic == "hearing/line" and body.get("again") == "coming" and case["from"] <= at < woke for at, topic, body in told)
        out[case["id"]] = {"kind": case["kind"], "awake": case["woke_ms"], "coming": coming and coming[0] - woke, "again": read and read[0] - coming[0],
                           "how": read[2] if read else "coming" if coming else "before" if by_it else "-", "word": spoke - since, "all": spoke - case["to"]}
    return out


def show(lists):
    for name, calls in lists:
        print(f"{name}: {len(calls)} calls woke it and were followed by a word\n\n| call | kind | {' | '.join(HEADS)} | read again as |\n|---|---|{'---:|' * len(HEADS)}---|")
        for id, one in calls.items():
            print(f"| {id} | {one['kind']} | {' | '.join('-' if one[part] is None else str(one[part]) for part in PARTS)} | {one['how']} |")
        print()
    both = [id for id in lists[0][1] if all(id in calls for _, calls in lists)]
    for what, ids in (("all calls of each list", None), (f"the {len(both)} calls that every list answered", both)):
        if ids is None or len(lists) > 1 and ids:
            print(f"the middle, {what}\n\n| list | calls | {' | '.join(HEADS)} |\n|---|---:|{'---:|' * len(HEADS)}")
            for name, calls in lists:
                some = [calls[id] for id in (calls if ids is None else ids)]
                middle = lambda part: (lambda values: f"{statistics.median(values):.0f} ({len(values)})" if values else "-")([one[part] for one in some if one[part] is not None])
                print(f"| {name} | {len(some)} | {' | '.join(middle(part) for part in PARTS)} |")
            print()


def main():
    names = sys.argv[1:]
    if not names or len(names) % 2 or names[0].startswith("-"):
        raise SystemExit(__doc__)
    lists = []
    for cases, bus in zip(names[::2], names[1::2]):
        told = sorted(((at, topic, body) for at, _, topic, body in asleep_told.rows(bus)), key=lambda one: one[0])
        if not any(topic == "act/progress" for _, topic, _ in told):
            raise SystemExit(f"{bus}: no act/progress in it, so nobody knows when it spoke")
        lists.append((bus.split("/")[-2] if "/" in bus else bus, of_calls(list(by_call.played(cases)), told)))
    show(lists)


if __name__ == "__main__":
    main()
