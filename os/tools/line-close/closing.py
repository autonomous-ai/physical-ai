"""closing.py RUN... : how often a line's words are asked for again as it closes (pai-hear's reading.rs), and what that costs.

RUN: a folder with a list's bus.jsonl (.gz too). Counts and times only, no word that was said.
By the code a line is not asked for again where all words of the pause it ended in were there already, and in a talk only if nobody
had paused in it before: there the words come from the reader that is asked once, at the end. The bus tells all of that:
`hearing/turn` each pause and each going on, `hearing/line` with `until_us` the words of a pause, and the final line."""
import gzip, json, os, statistics, sys


def opened(path):
    return gzip.open(path + ".gz", "rt", errors="replace") if os.path.exists(path + ".gz") else open(path, errors="replace")


def lines_of(run):
    lines = {}
    for text in opened(run + "/bus.jsonl"):
        head = text[:90]
        if '"hearing/turn"' not in head and '"hearing/line"' not in head:
            continue
        event = json.loads(text)
        body, at = event.get("b") or {}, event["at"]
        line = lines.setdefault(body.get("line"), {"pauses": set(), "went_on": 0, "words_of": {}, "ended": None, "final": None, "by": None, "state": None})
        if '"hearing/turn"' in head:
            state = body.get("state")
            if state == "pausing":
                line["pauses"].add(body.get("since_us"))
            elif line["state"] == "pausing" and state in ("resumed", "speaking"):
                line["went_on"] += 1
            elif state == "ended" and line["ended"] is None:
                line["ended"] = at
            line["state"] = state
        elif body.get("final"):
            if line["final"] is None and body.get("again") in (None, "coming"):
                line["final"], line["by"] = at, (body.get("sound") or {}).get("heard_by")
        elif body.get("until_us") and not body.get("again"):
            line["words_of"].setdefault(body["until_us"], at)
    return [line for line in lines.values() if line["ended"] and line["final"]]


def told(name, some, all_of):
    waits = sorted(line["final"] - line["ended"] for line in some)
    if waits:
        tenth = waits[min(len(waits) - 1, int(len(waits) * 0.9))]
        print(f"| {name} | {len(some)} of {all_of} | {statistics.median(waits):.0f} | {tenth:.0f} |")


def main(runs):
    lines = [line for run in runs for line in lines_of(run)]
    print("| | lines | from its end to its words, ms: middle | nine in ten |\n|---|---:|---:|---:|")
    for by, name in (("nova", "in a talk"), ("parakeet", "the room's reader")):
        of = [line for line in lines if line["by"] == by]
        there = [line for line in of if line["pauses"] and any(at <= line["ended"] for since, at in line["words_of"].items() if since == max(line["pauses"]))]
        kept = [line for line in there if by == "parakeet" or not line["went_on"]]
        told(f"{name}: its last pause's words were there, not asked again", kept, len(of))
        told(f"{name}: there, but they had paused and gone on before", [line for line in there if line not in kept], len(of))
        told(f"{name}: not there yet as it ended", [line for line in of if line not in there], len(of))
    other = [line for line in lines if line["by"] not in ("nova", "parakeet")]
    told("read by nobody named", other, len(lines))


if __name__ == "__main__":
    sys.exit(__doc__) if len(sys.argv) < 2 else main(sys.argv[1:])
