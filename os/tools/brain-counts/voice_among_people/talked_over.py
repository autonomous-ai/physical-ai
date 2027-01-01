#!/usr/bin/env python3
"""Somebody speaks into the lamp's voice. Since #13448 it talks on until a word of theirs is heard: how long is that? Times and counts alone, no word.

    python3 -B -I talked_over.py RECORD...        records with `hearing/turn` and `speaker/played`, plain, gz or xz; rows `{"t","at","b"}`, as `pai-bus record` has them, or `cases.jsonl`
    python3 -B -I talked_over.py --test

Of each line that begins while the lamp sounds (a loud piece of it at most 0.3 s before or behind): from the first `hearing/turn` of it to the first that says `words: true`. It counts also where that build still
stood still at the line's beginning, as the ear is the same. Beside it, whether the word was told before their first pause: the reader sends running words, and only where those come in does somebody who talks
on without a pause get heard in time. Lines that never had a word are counted apart: for those the lamp is to talk on. By how long the line was, since a short one is often over before it has a word."""
import base64, bisect, gzip, json, lzma, os, statistics, sys, tempfile

NEAR_MS, LOUD = 300, 0.03
PARTS = ((0, 1_500, "up to 1.5 s"), (1_500, 3_000, "1.5 to 3 s"), (3_000, float("inf"), "over 3 s"))


def opened(path):
    with open(path, "rb") as file:
        first = file.read(6)
    return (gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\x00" else open)(path, "rb")


def told(path):
    """(topic, ms, body) of the two topics; a case's own events one case behind the other."""
    with opened(path) as rows:
        for row in rows:
            if b"hearing/turn" not in row and b"speaker/played" not in row:
                continue
            try:
                one = json.loads(row)
            except ValueError:
                continue
            if "events" in one:
                for event in one["events"]:
                    if event.get("t") in ("hearing/turn", "speaker/played"):
                        yield event["t"], event["at"], event["b"] or {}
            elif "header" in one:
                if one["header"].get("topic") in ("hearing/turn", "speaker/played"):
                    yield one["header"]["topic"], one["header"]["at_us"] / 1000, json.loads(base64.b64decode(one["payload_b64"]))
            elif one.get("t") in ("hearing/turn", "speaker/played") and "b" in one:
                yield one["t"], one["at"], one["b"] or {}


def lines(path):
    """[(how long it was, ms till its first word or None, whether that came before the first pause)] of those begun into its voice."""
    sounds, its = [], {}
    for topic, at, body in told(path):
        if topic == "speaker/played":
            if (body.get("level") or 0) > LOUD:
                sounds.append(at)
            continue
        line = its.setdefault(body["line"], {"from": at, "word": None, "pause": None, "to": at})
        if body["state"] != "ended" or line["to"] == line["from"]:
            line["to"] = at
        if body.get("words") is True and line["word"] is None:
            line["word"] = at
        if body["state"] in ("pausing", "ended") and line["pause"] is None:
            line["pause"] = at
    sounds.sort()
    out = []
    for line in its.values():
        nth = bisect.bisect_left(sounds, line["from"] - NEAR_MS)
        if nth < len(sounds) and sounds[nth] <= line["from"] + NEAR_MS:
            word = line["word"]
            out.append((line["to"] - line["from"], None if word is None else word - line["from"], word is not None and (line["pause"] is None or word < line["pause"])))
    return out


def report(rows, out=print):
    out("| lines begun into its voice | how many | with a word | first word told after, middle | nine in ten | the latest | before their first pause |\n|---|---:|---:|---:|---:|---:|---:|")
    sums = []
    for low, high, name in (*PARTS, (0, float("inf"), "**all**")):
        part = [row for row in rows if low <= row[0] < high]
        late = sorted(row[1] for row in part if row[1] is not None)
        sums.append((len(part), len(late), sum(row[2] for row in part)))
        shown = [f"{statistics.median(late) / 1000:.2f} s", f"{late[len(late) * 9 // 10] / 1000:.2f} s", f"{late[-1] / 1000:.2f} s"] if late else ["–"] * 3
        out(f"| {name} | {len(part)} | {len(late)} | " + " | ".join(shown) + f" | {sums[-1][2]} |")
    return sums


def test():
    turn = lambda at, line, state, words=None: {"t": "hearing/turn", "at": at, "b": {"line": line, "state": state, "words": words}}
    sound = lambda at, level=0.2: {"t": "speaker/played", "at": at, "b": {"level": level}}
    rows = [*(sound(at) for at in range(0, 10_000, 100)),
            turn(1_000, "a", "speaking"), turn(1_700, "a", "speaking", True), turn(5_000, "a", "pausing", True), turn(5_500, "a", "ended", True),       # a running word
            turn(6_000, "b", "speaking"), turn(6_800, "b", "pausing"), turn(7_200, "b", "pausing", True), turn(7_400, "b", "ended", True),               # at the pause alone
            turn(8_000, "c", "speaking"), turn(8_300, "c", "pausing"), turn(8_600, "c", "ended", False),                                                  # never one
            turn(20_000, "d", "speaking"), turn(20_500, "d", "ended", True)]                                                                              # into the quiet
    with tempfile.TemporaryDirectory() as folder:
        first, second = os.path.join(folder, "a.jsonl"), os.path.join(folder, "cases.jsonl.gz")
        with open(first, "w") as file:
            file.writelines(json.dumps(row) + "\n" for row in rows)
        with gzip.open(second, "wt") as file:
            file.write(json.dumps({"id": "x", "events": rows}) + "\n")
        got = lines(first)
        assert got == [(4_000, 700, True), (1_200, 1_200, False), (300, None, False)], got
        assert lines(second) == got
        assert report(got, lambda _: None) == [(2, 1, 0), (0, 0, 0), (1, 1, 1), (3, 2, 1)]
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] and not sys.argv[1].startswith("-"):
        report([row for path in sys.argv[1:] for row in lines(path)])
    else:
        sys.exit(__doc__)
