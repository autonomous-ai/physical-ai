#!/usr/bin/env python3
"""Taken for in the middle of it, and a moment later for finished, in one silence: had the words changed, or had the model?

    python3 -B -I changed.py [--from HH:MM] [--to HH:MM] BUS...      BUS: a folder with bus.jsonl(.gz), a line {"t": topic, "at": unix ms, "b": body}, or a file of `pai-bus record`
    python3 -B -I changed.py --test

Of each line that was settled as called: its last pause (`call/pause`, by `until_us`). Where a no came before the yes, the words the line had at the first no
(`hearing/line` told last before it) are held against those at the yes and those of the line once it was over, by letters and figures alone.
It prints counts and times: no word anybody said, no line's id."""
import argparse, base64, bz2, collections, datetime, gzip, json, lzma, os, sys, tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WANTED = ("hearing/line", "call/pause", "call/verdict")


def opened(name):
    """A record, plain or packed, told by its first bytes and not by its name. Packed in a way nobody here knows, it ends the count: passed over, it would look like an hour in which nothing happened."""
    with open(name, "rb") as file:
        first = file.read(6)
    if first[:2] == b"\x1f\x8b":
        return gzip.open(name, "rt", errors="replace")
    if first == b"\xfd7zXZ\x00":
        return lzma.open(name, "rt", errors="replace")
    # Rows of JSON, or the middle of one where a record was cut: text either way.
    if first[:3] == b"BZh" or first[:4] in (b"\x28\xb5\x2f\xfd", b"\x04\x22\x4d\x18", b"PK\x03\x04") or b"\0" in first:
        sys.exit(f"{os.path.basename(name)}: packed in a way this doesn't know: NOT COUNTED")
    return open(name, errors="replace")


def rows(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz", "bus.jsonl.xz", "rec.jsonl")) if os.path.exists(path))
    with opened(name) as file:
        for text in file:
            if not any(topic in text[:600] for topic in WANTED):
                continue
            try:
                one = json.loads(text)
                if "header" in one:
                    topic, at = one["header"]["topic"], one["header"]["at_unix_ms"]
                    body = json.loads(base64.b64decode(one["payload_b64"])) if topic in WANTED else None
                else:
                    topic, at, body = one["t"], one["at"], one["b"]
                if topic in WANTED and isinstance(body, dict):
                    yield at, topic, body
            except (ValueError, KeyError, TypeError):
                continue


def plain(words):
    return "".join(one for one in (words or "").lower() if one.isalnum())


def lay_out(told):
    heard, said, called, final = collections.defaultdict(list), collections.defaultdict(list), set(), {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        line = body.get("line")
        if topic == "hearing/line":
            if body.get("final"):
                # A better reading of the whole comes after the first: the last word on what they said.
                final[line] = body.get("words") or final.get(line)
            elif body.get("until_us") and not body.get("since_name"):
                heard[line].append((at, body["until_us"], body.get("words"), body.get("again") == "better"))
        elif topic == "call/pause" and body.get("finished") in ("yes", "no", "not_known") and not body.get("theirs"):
            said[line].append((at, body["until_us"], body["finished"]))
        elif topic == "call/verdict" and body.get("settled") and body.get("called", {}).get("open"):
            called.add(line)
    out = []
    for line in called:
        yes = next((one for one in said[line][::-1] if one[2] == "yes"), None)
        if yes is None:
            continue
        noes = [at for at, until, word in said[line] if until == yes[1] and word == "no" and at < yes[0]]
        if not noes:
            out.append({"noes": 0})
            continue
        then = lambda at: next((one for one in heard[line][::-1] if one[0] <= at and one[1] == yes[1]), None)
        first, last = then(noes[0]), then(yes[0])
        if first is None or last is None:
            out.append({"noes": len(noes), "words": "not in the record"})
            continue
        same = plain(first[2]) == plain(last[2])
        out.append({"noes": len(noes), "words": "the same" if same else "others", "right": plain(first[2]) == plain(final.get(line)), "better": last[3],
                    "long": len((first[2] or "").split()), "wait": yes[0] - noes[0]})
    return out


def at(values, of):
    values = sorted(values)
    return values[min(int(len(values) * of), len(values) - 1)] if values else "none"


def tell(some):
    late = [one for one in some if one["noes"]]
    out = [f"{len(some)} lines for the lamp with a yes; a no first in the same silence: {len(late)}", "",
           "| the words at the yes, beside those at the first no | lines | those at the no were the line's in the end | from the no to the yes, ms: middle, nine in ten | words at the no: 1 or 2, 3 to 5, more |", "|---|---:|---:|---:|---:|"]
    for words in ("the same", "others"):
        its = [one for one in late if one["words"] == words]
        long = [sum(low <= one["long"] <= high for one in its) for low, high in ((0, 2), (3, 5), (6, 10**6))]
        out.append(f"| {words} | {len(its)} | {sum(one['right'] for one in its)} | {at([one['wait'] for one in its], .5)}, {at([one['wait'] for one in its], .9)} | {', '.join(map(str, long))} |")
    out += ["", f"others, by the better reading: {sum(one['words'] == 'others' and one['better'] for one in late)}; not in the record: {sum(one['words'] == 'not in the record' for one in late)}"]
    return "\n".join(out)


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ZONE).strftime("%H:%M")
    print(tell(lay_out([row for run in args.runs for row in rows(run) if args.begins <= clock(row[0]) < args.ends])))


def test_packed():
    row = json.dumps({"t": "hearing/line", "at": 1, "b": {"line": "a"}}).encode() + b"\n"
    with tempfile.TemporaryDirectory() as folder:
        for name, packed in (("a.jsonl", row), ("b.jsonl.gz", gzip.compress(row)), ("c.jsonl.xz", lzma.compress(row)), ("d.jsonl.gz", lzma.compress(row)), ("e.jsonl", b'half a row"}\n' + row)):
            path = os.path.join(folder, name)
            with open(path, "wb") as file:
                file.write(packed)
            assert list(rows(path)) == [(1, "hearing/line", {"line": "a"})], name
        for packed in (bz2.compress(row), b"\x28\xb5\x2f\xfd\x00\x01"):
            with open(path, "wb") as file:
                file.write(packed)
            try:
                list(rows(path))
            except SystemExit as why:
                assert "NOT COUNTED" in str(why)
            else:
                raise AssertionError("passed over a file it can't read")


def test():
    test_packed()
    told = []
    def line(name, at, first, second, final, noes, better=False):
        told.append((at, "hearing/line", {"line": name, "until_us": 5, "words": first}))
        told.extend((at + 400 * n, "call/pause", {"line": name, "until_us": 5, "finished": "no"}) for n in range(1, noes + 1))
        if second:
            told.append((at + 500, "hearing/line", {"line": name, "until_us": 5, "words": second, "again": "better" if better else None}))
        told.append((at + 2000, "call/pause", {"line": name, "until_us": 5, "finished": "yes"}))
        told.append((at + 2100, "hearing/line", {"line": name, "final": True, "words": final}))
        told.append((at + 2200, "call/verdict", {"line": name, "settled": True, "called": {"open": True}}))
    line("a", 0, "Set it. For ten.", None, "set it for ten", 2)
    line("b", 10_000, "And it for", "Add it, four", "Add it four", 1, True)
    line("c", 20_000, "Why?", None, "Why?", 0)
    text = tell(lay_out(told))
    assert "3 lines" in text and "same silence: 2" in text and "| the same | 1 | 1 | 1600, 1600 | 0, 1, 0 |" in text and "| others | 1 | 0 |" in text and "better reading: 1" in text and "ten" not in text.replace("nine in ten", ""), text
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
