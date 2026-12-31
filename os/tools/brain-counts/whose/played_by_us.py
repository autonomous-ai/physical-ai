#!/usr/bin/env python3
"""Which lines of a day's record were clips that a list of ours played? Whoever counts what people said takes those out first (#13196, 30 Dec: 17 of 64 marked lines were ours).

  played_by_us.py LINE OUT.json LIST…    LINE: the day's hearing/line, plain, gzip or xz, known by what is in it and not by its name; LIST: the folders of that day's lists, each with its cases, and of its loudness runs, each with its plan.json
  played_by_us.py --test

OUT: {line's id: "played" | "beside" | "nobody"}, without a word of it. "played": it lies on a clip, and at least half of the shorter one's words are the other's.
"beside": it lies on a clip in time and has other words: somebody talking as we played, or our clip misheard. That's for a reader to say, not for this.
"nobody": no clip of ours sounded then. A list whose folder isn't given can't be found, so give all of the day's."""
import base64
import collections
import gzip
import json
import lzma
import os
import re
import sys
import tempfile

ROOM_MS = 300


def rows(path):
    with open(path, "rb") as file:
        first = file.read(6)
    way = gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\0" else open
    if way is open and first[:1] not in (b"", b"{"):
        raise SystemExit(f"{os.path.basename(path)}: packed in a way this doesn't know")
    with way(path, "rt", errors="replace") as lines:
        for line in lines:
            try:
                yield json.loads(line)
            except ValueError:
                pass


def clips(folders):
    out = []
    for folder in folders:
        plan = f"{folder}/plan.json"  # A run that tries the loudness has no cases, but says when it played what.
        if os.path.exists(plan):
            with open(plan) as file:
                out += [(1000 * row["begin"], 1000 * row["end"], row.get("q") or "") for row in json.load(file)["rows"] if row.get("begin") and row.get("end")]
            continue
        path = next((p for p in (f"{folder}/cases.jsonl", f"{folder}/cases.jsonl.gz") if os.path.exists(p)), None)
        if path is None:
            print("no cases in", os.path.basename(folder.rstrip("/")), file=sys.stderr)
            continue
        out += [(s["from"], s["to"], s.get("words") or "") for case in rows(path) for s in case.get("said") or [] if s.get("from") and s.get("to") and s.get("voice") != "in writing"]
    return out


def whose(began, ended, words, played):
    mine = set(re.findall(r"[a-z0-9]+", words.lower()))
    on_it = [said for first, last, said in played if first - ROOM_MS < ended and last + ROOM_MS > began]
    for said in on_it:
        its = set(re.findall(r"[a-z0-9]+", said.lower()))
        if mine and its and 2 * len(mine & its) >= min(len(mine), len(its)):
            return "played"
    return "beside" if on_it else "nobody"


def main(argv):
    if argv == ["--test"]:
        played = [(10_000, 12_000, "Hey Lamp, what time is it?")]
        for began, ended, words, end in ((10_100, 12_500, "Hey, ma'am. What time is it?", "played"), (10_100, 12_500, "Did you see the bike?", "beside"), (13_000, 14_000, "What time is it?", "nobody"),
                                         (9_000, 9_600, "Hey Lamp", "nobody"), (11_900, 15_000, "", "beside")):
            assert whose(began, ended, words, played) == end, (words, end)
        with tempfile.TemporaryDirectory() as folder:  # A typed line makes no sound: whoever talks meanwhile is a person.
            with open(f"{folder}/cases.jsonl", "w") as file:
                file.write(json.dumps({"said": [{"from": 1, "to": 2, "words": "typed", "voice": "in writing"}, {"from": 3, "to": 4, "words": "aloud", "voice": "Samantha"}, {"from": 5, "to": 6, "words": "no voice named"}]}))
            assert [clip[2] for clip in clips([folder])] == ["aloud", "no voice named"]
        with tempfile.TemporaryDirectory() as folder:
            with open(f"{folder}/plan.json", "w") as file:
                json.dump({"rows": [{"q": "aloud", "begin": 2.5, "end": 4.0}, {"q": "never played"}]}, file)
            assert clips([folder]) == [(2500.0, 4000.0, "aloud")]
        with tempfile.TemporaryDirectory() as folder:  # The lamp's closed records are xz since 31 December, under any name; read as plain they were a day without a line.
            head = {"at_unix_ms": 12_000, "at_us": 2_000_000}
            line = {"line": "a", "final": True, "words": "What time is it?", "start_us": 0}
            row = json.dumps({"header": head, "payload_b64": base64.b64encode(json.dumps(line).encode()).decode()}).encode()
            with open(f"{folder}/cases.jsonl", "w") as file:
                file.write(json.dumps({"said": [{"from": 10_000, "to": 12_000, "words": "Hey Lamp, what time is it?"}]}))
            for name, packed in (("line.jsonl", row), ("line.jsonl", gzip.compress(row)), ("line.jsonl.gz", gzip.compress(row)), ("line.jsonl.gz", row), ("line.jsonl", lzma.compress(row)), ("line.jsonl.xz", lzma.compress(row))):
                with open(f"{folder}/{name}", "wb") as file:
                    file.write(packed)
                main([f"{folder}/{name}", f"{folder}/out.json", folder])
                with open(f"{folder}/out.json") as file:
                    assert json.load(file) == {"a": "played"}, name
                os.remove(f"{folder}/out.json")
            for bad in (b"BZh91AY&SY", b"\x28\xb5\x2f\xfd", b""):
                with open(f"{folder}/line.jsonl", "wb") as file:
                    file.write(bad)
                try:
                    main([f"{folder}/line.jsonl", f"{folder}/out.json", folder])
                except SystemExit:
                    assert not os.path.exists(f"{folder}/out.json"), bad
                else:
                    raise AssertionError(bad)
        print("ok")
        return
    source, out, *folders = argv
    played, found = clips(folders), {}
    if not played:
        raise SystemExit("no clip in any of the folders")
    for row in rows(source):
        if "payload_b64" not in row:
            continue
        line, head = json.loads(base64.b64decode(row["payload_b64"])), row["header"]
        if line.get("final") and line.get("words"):
            began = head["at_unix_ms"] - (head["at_us"] - line["start_us"]) / 1000
            found[line["line"]] = whose(began, head["at_unix_ms"], line["words"], played)
    if not found:  # Else whoever takes our clips out by this file takes none out, and never knows.
        raise SystemExit(f"no line with words in {os.path.basename(source)}: nothing written")
    with os.fdopen(os.open(out, os.O_CREAT | os.O_WRONLY | os.O_TRUNC, 0o600), "w") as file:
        json.dump(found, file)
    print("clips", len(played), "· lines", len(found), "·", dict(collections.Counter(found.values())))


if __name__ == "__main__":
    main(sys.argv[1:])
