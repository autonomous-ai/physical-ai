"""How long pai-tasks takes from handing a turn over to its agent's first step, from a bus recording (`pai-bus record`).

python3.12 task_start.py FILE.jsonl …     Read only; ids, tool names and times, never a word: these topics hold none.

  handed   `brain/turn`: when pai-tasks began to hand the turn over (its time less the ms it took)
  taken    the same: the agent had it
  first    `brain/run`: the first tool begun or the first words written
  end      `brain/reply`
For all four agents that pai-tasks speaks to itself, Hermes among them, with nothing switched on. All of it is pai-tasks' own clock.
It looks at a run every 0.25 s, so `first` can be told that much late."""
import base64, json, statistics, sys

TOPICS = ("brain/turn", "brain/run", "brain/reply")


def read(files):
    for file in files:
        for line in open(file):
            row = json.loads(line)
            if "header" in row and row.get("payload_b64") and row["header"].get("topic") in TOPICS:
                try:
                    yield row["header"]["topic"], json.loads(base64.b64decode(row["payload_b64"]))
                except ValueError:
                    continue


def starts(messages):
    """One row a turn that an agent took; a step or an end that isn't in the recording is None."""
    turns = {}
    for topic, value in messages:
        at, turn = value["at_unix_ms"], turns.get(value.get("agent"))
        if topic == "brain/turn":
            if value["outcome"] == "accepted" and value.get("agent"):
                turns[value["agent"]] = {"engine": value["engine"], "hop": value["hop"], "handed": at - value["ms"], "taken_ms": value["ms"], "first_ms": None, "by": None, "end_ms": None, "outcome": None}
        elif turn and topic == "brain/run":
            if turn["first_ms"] is None and (value["phase"] in ("tool", "writing") or value["tools_done"]):
                turn.update(first_ms=at - turn["handed"], by=value.get("tool") or "words")
        elif turn and turn["end_ms"] is None:
            turn.update(end_ms=at - turn["handed"], outcome=value["outcome"])
    return list(turns.values())


def main():
    rows = starts(read(sys.argv[1:]))
    show = lambda v: "-" if v is None else f"{v / 1000:.2f}"
    print("| Agent | Kind | Taken, s | First step, s | which was | End, s | how |\n|---|---|---:|---:|---|---:|---|")
    for r in rows:
        print(f"| {r['engine']} | {r['hop']} | {show(r['taken_ms'])} | {show(r['first_ms'])} | {r['by'] or '-'} | {show(r['end_ms'])} | {r['outcome'] or '-'} |")
    q = [r["first_ms"] for r in rows if r["first_ms"] is not None]
    print(f"first step: {len(q)} of {len(rows)} turns" + (f", median {statistics.median(q) / 1000:.2f} s, slowest {max(q) / 1000:.2f} s" if q else ""))


if __name__ == "__main__":
    main()
