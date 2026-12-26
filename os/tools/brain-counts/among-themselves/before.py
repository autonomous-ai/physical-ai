"""What had the lamp said before a line that nobody called it with, and what for? Of real runs: RUNDIR/bus.jsonl, one message a line ({"at": ms, "t": topic, "b": body}).

    python3 before.py RUNDIR …

For a list in which people talk to each other. No model, and no word anybody said is printed. The last thing the lamp said before the line was
  called   an answer to somebody who had called it by its name or by hand,
  guessed  an answer to a line that it took for its own, as nobody had called it,
  own      said of its own accord, or it isn't told for whom."""
import collections, json, os, sys

WANT = {"call/verdict", "hearing/line", "voice/line"}


def rows_of(folder):
    with open(os.path.join(folder, "bus.jsonl"), encoding="utf-8") as rows:
        for row in rows:
            try:
                row = json.loads(row)
            except ValueError:
                continue
            if row.get("t") in WANT and isinstance(row.get("b"), dict) and row.get("at"):
                yield row


def count(rows):
    """(what stood before, taken or not) for each line settled with no name and no hand, and the same by whether its voice has a number."""
    why, number, said, seen, found, voices, ago = {}, {}, [], set(), collections.Counter(), collections.Counter(), collections.defaultdict(list)
    for row in sorted(rows, key=lambda row: row["at"]):
        topic, body = row["t"], row["b"]
        if topic == "hearing/line" and body.get("final"):
            number[body.get("line")] = (body.get("sound") or {}).get("voice")
        elif topic == "voice/line":
            if body.get("by") == "lamp":
                said.append((row["at"], body.get("answers")))
        elif topic == "call/verdict" and body.get("settled") and body.get("line") not in seen:
            line, called = body["line"], body.get("called") or {}
            seen.add(line)
            why[line] = called.get("why") if called.get("open") else None
            if called.get("open") and called.get("why") != "for_me":
                continue
            before, taken = "nothing", "taken" if called.get("open") else "left"
            # Its own answer to this very line isn't before it.
            earlier = [one for one in said if one[1] != line]
            if earlier:
                at, answers = earlier[-1]
                before = "own" if answers is None or answers not in why else "guessed" if why[answers] == "for_me" else "called"
                ago[before, taken].append((row["at"] - at) / 1000)
            found[before, taken] += 1
            voices["a number" if number.get(line) is not None else "no number", taken] += 1
    return found, voices, ago


def main():
    if len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    found, voices, ago = collections.Counter(), collections.Counter(), collections.defaultdict(list)
    for folder in sys.argv[1:]:
        one, its, times = count(rows_of(folder))
        found += one
        voices += its
        for key, value in times.items():
            ago[key] += value
    print("| the lamp's last words before the line | taken for the lamp | left alone | seconds before those taken, middle |\n|---|---:|---:|---:|")
    for before in ("called", "guessed", "own", "nothing"):
        times = sorted(ago[before, "taken"])
        print(f"| {before} | {found[before, 'taken']} | {found[before, 'left']} | {f'{times[len(times) // 2]:.0f}' if times else '–'} |")
    for voice in ("a number", "no number"):
        print(f"| its voice: {voice} | {voices[voice, 'taken']} | {voices[voice, 'left']} | |")


if __name__ == "__main__":
    main()
