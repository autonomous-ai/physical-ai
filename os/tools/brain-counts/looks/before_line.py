#!/usr/bin/env python3
"""Where did they look in the second before they spoke, by the eyes' own reading: when it was for the lamp, and when it wasn't? (#13006,
contract 0.467 tells the judge just that.) If people who speak to the lamp are mostly read as looking elsewhere, the fact turns their calls away.

For each line somebody said aloud: the last reading of the largest face before it began, and whether the lamp took it for its own in the end
(`call/verdict`, the newest one of that line).

  before_line.py RECORDING [RECORDING ...]   a `rec.jsonl`, or a folder of `pai-bus record`. It only reads, and prints counts: no word, no id.
  before_line.py test                        four made lines
"""
import base64
import bisect
import collections
import json
import pathlib
import sys

S = 1_000_000
FACES, LINES, VERDICTS = "humans/faces/tracked", "hearing/line", "call/verdict"


def messages(path):
    path = pathlib.Path(path)
    for file in sorted(path.rglob("*.jsonl")) if path.is_dir() else [path]:
        with file.open() as rows:
            for row in rows:
                if not any(topic in row for topic in (FACES, LINES, VERDICTS)):
                    continue
                try:
                    row = json.loads(row)
                    head = row["header"]
                    if head["topic"] in (FACES, LINES, VERDICTS):
                        yield head["topic"], head["at_us"], json.loads(base64.b64decode(row["payload_b64"]))
                except (ValueError, KeyError, TypeError):
                    continue


def count(path):
    looks, lines, verdicts = [], {}, {}
    for topic, at, said in sorted(messages(path), key=lambda one: one[1]):
        if topic == FACES:
            face = max(said.get("faces") or [], key=lambda f: f["ymax"] - f["ymin"], default=None)
            looks.append((at, face))
        elif topic == LINES and said.get("final") and (said.get("words") or "").strip():
            lines[said["line"]] = said["start_us"]
        elif topic == VERDICTS and (said.get("settled") is not False or said["line"] not in verdicts):
            verdicts[said["line"]] = bool((said.get("called") or {}).get("open"))
    times, table = [at for at, _ in looks], collections.Counter()
    for line, began in lines.items():
        if line not in verdicts:
            table["not judged", "all"] += 1
            continue
        before = [face for _, face in looks[bisect.bisect_left(times, began - S):bisect.bisect_left(times, began)]]
        after = [face for _, face in looks[bisect.bisect_left(times, began):bisect.bisect_right(times, began + S)]]
        read = [face["looking"] for face in before if face and face.get("looking") is not None]
        side = "for the lamp" if verdicts[line] else "for others"
        where = ("at the lamp" if read[-1] else "elsewhere") if read else "a face, its eyes not read" if any(before) else "no face"
        table[side, where] += 1
        head = lambda some: any(face and face.get("facing") for face in some[-2:])
        if where == "elsewhere" and not head(before) and head(after):
            table[side, "of those elsewhere: the head came round as they spoke"] += 1
    return table


def told(table):
    print("| in the second before they spoke, the eyes were read as | said to the lamp | said to others |\n|---|---:|---:|")
    for where in ("at the lamp", "elsewhere", "a face, its eyes not read", "no face", "of those elsewhere: the head came round as they spoke"):
        print(f"| {where} | {table['for the lamp', where]} | {table['for others', where]} |")
    print("lines nobody judged:", table["not judged", "all"])


def test():
    import tempfile
    rows = []
    def say(topic, at, said):
        rows.append(json.dumps({"header": {"topic": topic, "at_us": int(at)}, "payload_b64": base64.b64encode(json.dumps(said).encode()).decode()}))
    for n, (looking, mine) in enumerate(((True, True), (False, True), (None, False), (False, False)), 1):
        began = n * 20 * S
        for tick in range(-4, 5):
            say(FACES, began + tick * S // 4 - 1000, {"faces": [{"ymin": 0.2, "ymax": 0.6, "looking": looking, "facing": tick > 0}]})
        say(LINES, began + 2 * S, {"line": f"l-{n}", "final": True, "words": "made", "start_us": began})
        say(VERDICTS, began + 2 * S, {"line": f"l-{n}", "called": {"open": not mine}, "settled": False})
        say(VERDICTS, began + 3 * S, {"line": f"l-{n}", "called": {"open": mine}, "settled": True})
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        file.write("\n".join(rows) + "\n")
        file.flush()
        table = count(file.name)
    assert table["for the lamp", "at the lamp"] == table["for the lamp", "elsewhere"] == table["for others", "elsewhere"] == 1, table
    assert table["for others", "a face, its eyes not read"] == 1 and table["for the lamp", "of those elsewhere: the head came round as they spoke"] == 1, table
    print("the four made lines: right")


if __name__ == "__main__":
    if sys.argv[1:] == ["test"]:
        test()
    elif len(sys.argv) < 2:
        raise SystemExit(__doc__)
    else:
        told(sum((count(path) for path in sys.argv[1:]), collections.Counter()))
