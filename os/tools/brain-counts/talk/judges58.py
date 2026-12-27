"""Count the two gaps in judges.md, rows 5 and 8. No model, audio or words out.

python3 -B judges58.py RUN...        # bus.jsonl[.gz] directories
python3 -B judges58.py --journal LOG...   # pai-mind journal in time order
Use a separate LOG for each process lifetime. Plain text and journalctl -o json work.
A bus is not a trace of model inputs. Report evidence available on the wire, not
which words reached a model. The second label is only in the journal.
"""

import argparse
import gzip
import json
import re
from collections import Counter, defaultdict
from pathlib import Path


def rows(path):
    reader = gzip.open if path.suffix == ".gz" else open
    with reader(path, "rt", errors="replace", encoding="utf8") as source:
        yield from source


def events(folder):
    path = folder / "bus.jsonl"
    if not path.exists():
        path = folder / "bus.jsonl.gz"
    topics = ("hearing/line", "call/verdict", "call/pause", "voice/saying", "speaker/played")
    tags = tuple(f'"{t}"' for t in topics)
    for raw in rows(path):
        if not any(t in raw for t in tags):
            continue
        try:
            row = json.loads(raw)
        except ValueError:
            yield None, None
            continue
        if row.get("t") in topics:
            yield row["t"], row.get("b")


def bus(stream):
    count = Counter()
    first = {}
    answers = set()
    verdicts = {}
    played = defaultdict(list)
    pieces = defaultdict(dict)
    for topic, b in stream:
        if not isinstance(b, dict):
            count["malformed"] += 1
            continue
        line = b.get("line")
        key = line, b.get("until_us")
        if (
            topic == "hearing/line"
            and line
            and key[1]
            and b.get("words")
            and not (b.get("final") or b.get("since_name"))
        ):
            first.setdefault(key, (b.get("start_us"), b.get("person_sure")))
        elif (
            topic == "call/pause"
            and line
            and b.get("to_others") is None
            and b.get("theirs") is None
        ):
            if b.get("finished") in ("yes", "no"):
                answers.add(key)
        elif topic == "call/verdict" and line and b.get("settled"):
            verdicts[line] = b
        elif topic == "speaker/played" and b.get("of") and b.get("to", 0) > b.get("from", 0):
            count["played blocks"] += 1
            played[b["of"]].append((b["start_us"], b["end_us"], b["from"], b["to"]))
        elif topic == "voice/saying" and b.get("of") and b.get("words"):
            count["saying messages"] += 1
            pieces[b["of"]][b.get("at")] = b["from"], b.get("to")

    count["answered pauses"] = len(answers)
    for line, end in answers:
        if (line, end) not in first:
            count["no matching pause words"] += 1
            continue
        start, sure = first[line, end]
        count["matched"] += 1
        if sure is not None:
            count["score at pause"] += 1
            if sure < 50:
                count["noise sentence on 7-u7"] += 1
        # Join by ask id, sample and clock intervals as in call/saying.rs.
        # Final extents can understate the piece while its end was unknown.
        speaking = False
        if start is not None:
            for ask, blocks in played.items():
                for t0, t1, a, z in blocks:
                    if t1 <= t0 or start >= t1 or end <= t0:
                        continue
                    left = a + (z - a) * max(0, start - t0) // (t1 - t0)
                    right = a + (z - a) * min(t1 - t0, end - t0) // (t1 - t0)
                    if any(
                        right > lo and (hi is None or left < hi) for lo, hi in pieces[ask].values()
                    ):
                        speaking = True
                        break
                if speaking:
                    break
        if speaking:
            count["overlapping quoted speech"] += 1
        # The verdict is at the end of the line. Name and stop may have arrived later.
        if line not in verdicts:
            count["no settled verdict"] += 1
            continue
        v = verdicts[line]
        named = v.get("score") is not None
        stopped = bool(v.get("stop_sound"))
        count["name score by settlement"] += int(named)
        count["stop by settlement"] += int(stopped)
        count["speech or later name or stop"] += int(named or stopped or speaking)
    return count


LABEL = re.compile(
    r"pai-call: line (\S+) was said to: (\w+) \((nobody had answered it: asked again|asked),"
)
END = re.compile(r"pai-call: line (\S+) settled: ")
PAUSE = re.compile(r"pai-call: line (\S+), quiet for \d+ ms, finished:")
OTHERS = {"Person", "Phone", "Radio", "Pet", "Themselves"}


def journal(lines):
    count = Counter()
    first = defaultdict(list)
    settled = set()
    paused = set()
    for text in lines:
        if text.lstrip().startswith("{"):
            try:
                text = json.loads(text).get("MESSAGE", "")
            except ValueError:
                count["malformed"] += 1
                continue
        if not isinstance(text, str):
            continue
        if match := END.search(text):
            settled.add(match[1])
        elif match := PAUSE.search(text):
            paused.add(match[1])
        elif match := LABEL.search(text):
            line, label, how = match.groups()
            if how == "asked":
                first[line].append(label)
                continue
            count["second verdicts"] += 1
            if line in settled:
                count["after settlement"] += 1
            elif len(first.get(line, [])) != 1 or first[line][0] not in OTHERS:
                count["missing or ambiguous prior"] += 1
            else:
                old = first[line][0]
                count["single prior before settlement"] += 1
                if label == "Lamp":
                    count["now lamp"] += 1
                elif label == old:
                    count["same"] += 1
                elif label in {"Phone", "Person"}:
                    count["changed to phone or person"] += 1
                    count[old + " -> " + label] += 1
                else:
                    count["changed to other non-lamp"] += 1
    count["lines with first verdict"] = len(first)
    count["lines with pause verdict"] = len(paused)
    count["both on line"] = len(paused.intersection(first))
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--journal", action="store_true")
    parser.add_argument("paths", type=Path, nargs="+")
    args = parser.parse_args()
    total = Counter()
    for i, path in enumerate(args.paths, 1):
        c = journal(rows(path)) if args.journal else bus(events(path))
        total.update(c)
        print(i, dict(sorted(c.items())))
    print("ALL", dict(sorted(total.items())))


if __name__ == "__main__":
    main()
