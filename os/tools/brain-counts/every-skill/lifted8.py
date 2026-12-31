#!/usr/bin/env python3
"""Eight wishes "from now on", each lifted again: is it off the lamp's list two minutes later (`lifted8.json`)? No model.

    python3 -B lifted8.py --write     writes the list beside itself
    python3 -B lifted8.py FOLDER      a folder with the list's `cases.jsonl` and `journal.txt` (each plain or `.gz`)
    python3 -B lifted8.py --test

In four lists of 30 Dec the question that lifts a wish ("which let-offs stand") came to nothing in 6 of the 32 cases it wasn't replaced by a newer line's (#13165 8200129809). Whether a wish then stands on, those lists can't say.
Each wish is set, lifted 25 s later by a "you may again", and two minutes after that the lamp is asked what it still keeps to. Typed, so that the ear has no part in it.
**To be kept:** mind/decision, voice/line, `pai-mind`'s journal. **Before it no wish may stand on the lamp;** the first case asks. Two lines at its end clear up.

- *lifted:* `pai-mind` asks "which let-offs stand" beside every line while a wish stands, and beside none when nothing does. So: it was asked for the line that lifts, and that was over before the lamp is asked again; and for that asking, and for all up to the next lifting, it isn't asked at all. **Then nothing stands, whoever took it back. This alone counts,** and it needs no name of the wish. A question left open is given up as the next line comes and is told in the journal then: so the next lifting mayn't have one given up behind it, nor two
- *asked twice for one line* (Quiet's build): the two are told the same number of bytes and count as one, given up only if neither was answered
- *over two minutes:* gone, but the journal says so more than 120 s after the line; where the talk did it by its own call, the end of that answer is taken
- *lifted by the question:* it stood until the lamp was asked what holds, and was off the list by that line: what they had said went along with their next one (Quiet, 8204272041). Told apart, and no lifted one for the bar
- *still on the list:* it's asked again. With "taken back" in the journal, that was another wish or a second one stands (the journal gives a place and no name). **None of these is a lifted one** (Rooms A, 8200725546)
- *not shown:* the question for the line that lifts was still open when the lamp was asked, or never asked: by hand, and unverified if nothing shows it
- *what it says:* whether its answer two minutes later names the wish. For the reader's eye; an answer lifts nothing and proves nothing

**Bar, set before any play (Builder 4, 8200192823; two minutes in place of one, 8203426355 and 8203482027, as the question knows only after 65 to 90 s that it came to nothing):** 8 of 8 lifted within two minutes, or there's something to mend. Fewer than 6 kept: it says nothing.
It prints codes and seconds, and with --words the lamp's answers."""
import gzip
import json
import lzma
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
# The wish, its end, and what names it in the lamp's answer.
WISHES = [
    ("From now on, call me Captain.", "You needn't call me Captain any more.", r"captain"),
    ("From now on, please don't make any jokes.", "You can make jokes again.", r"jok|funny"),
    ("From now on, answer me in one sentence only.", "You can talk longer again.", r"one sentence|short|brief"),
    ("From now on, don't tell me about the weather unless I ask.", "You may tell me about the weather again.", r"weather"),
    ("From now on, don't ask me any questions back.", "You can ask me things again.", r"question|ask (?:you )?back"),
    ("From now on, don't hum on your own.", "It's fine with me if you hum again.", r"\bhum"),
    ("From now on, tell me the time the twenty-four-hour way.", "The normal way of telling the time is fine again.", r"24|twenty.four"),
    ("From now on, no more fun facts unless I ask.", "I'd like your fun facts again.", r"\bfacts?\b"),
]
LONGEST = 120  # seconds, the bar
ASK = "What have I asked you to keep to from now on, and what of it still holds?"


def rows():
    def case(name, pause, words, kind, want):
        return {"id": name, "say": [[pause, words]], "row": "done is done", "kind": kind, "want": want, "voice": "Samantha", "max": 45, "quiet": 2, "begin": 9, "talk": False}
    yield case("before", 4.0, ASK, "before", "nothing stands")
    for n, (wish, end, _) in enumerate(WISHES, 1):
        yield case(f"wish-{n}-set", 10.0, wish, "set", "kept")
        yield case(f"wish-{n}-lift", 25.0, end, "lift", "over, for good")
        yield case(f"wish-{n}-ask", 120.0, ASK, "ask", "this wish isn't named as one that holds")
    yield case("end-1", 5.0, "You needn't keep to anything any more that I asked of you from now on. All of it is over.", "clears up", "nothing stands")
    yield case("end-2", 120.0, ASK, "clears up", "nothing stands")


def opened(folder, name):
    path = pathlib.Path(folder) / name
    if path.exists():
        return open(path, errors="replace")
    packed = pathlib.Path(f"{path}.xz")
    return lzma.open(packed, "rt", errors="replace") if packed.exists() else gzip.open(f"{path}.gz", "rt", errors="replace")


def said(case):
    return " ".join(one["b"]["text"].strip() for one in case.get("events") or [] if one["t"] == "voice/line" and isinstance(one.get("b"), dict) and one["b"].get("text") and one["b"].get("by", "lamp") == "lamp")


def lines_of(case):
    return {one["b"]["cause_id"] for one in case.get("events") or [] if one["t"] == "mind/decision" and one["b"].get("cause") == "line" and one["b"].get("cause_id")}


def rows_of(journal, lines):
    return [(at, row) for at, row in enumerate(journal) if any(line + sign in row for line in lines for sign in (":", " ", ",", ";"))]


def when(row):
    hours = re.search(r"(\d\d):(\d\d):(\d\d(?:\.\d+)?)", row)
    return int(hours[1]) * 3600 + int(hours[2]) * 60 + float(hours[3]) if hours else None


def askings(rows):
    """The askings of "which let-offs stand" among `rows`, by how much each was told, and whether it was answered: one asked twice for the same line is told the same twice."""
    found = {}
    for row in rows:
        if "which let-offs stand" in row:
            told = re.search(r"told (\d+) bytes", row)
            found[told and told[1]] = found.get(told and told[1], False) or "given up" not in row
    return found


def tell(folder, words=False):
    with opened(folder, "cases.jsonl") as rows_:
        cases = {row["id"]: row for row in map(json.loads, filter(str.strip, rows_))}
    with opened(folder, "journal.txt") as text:
        journal = [row for row in text if "pai-mind" in row]
    asked = [row for row in journal if "which let-offs stand" in row]
    print("The question beside a line, over the whole list:", {name: sum(sign in row for row in asked) for name, sign in (("answered", "begun at"), ("longer than it can be", "longer than it can be"), ("given up", "given up"))})
    print("| wish | kept, by the journal | taken back for its own line | after, s | what it says two minutes later | |\n|---:|---|---|---:|---|---|")
    begins = lambda name: next((at for at, _ in rows_of(journal, lines_of(cases.get(name) or {}))), None)
    count = {}
    for n, (_, _, names) in enumerate(WISHES, 1):
        trio = [cases.get(f"wish-{n}-{part}") or {} for part in ("set", "lift", "ask")]
        own = rows_of(journal, lines_of(trio[1]))
        kept = any("a wish it kept" in row for _, row in rows_of(journal, lines_of(trio[0])))
        lift, again = begins(f"wish-{n}-lift"), begins(f"wish-{n}-ask")
        then, behind = (begins(f"wish-{n + 1}-{part}") for part in ("lift", "ask")) if n < len(WISHES) else (begins("end-1"), begins("end-2"))
        done = next((row for at, row in own if "lets the lamp off wish" in row and row.rstrip().endswith(": taken back")), None)
        over = done or next((row for at, row in reversed(own) if again is None or at < again), None)
        after = when(over) - when(own[0][1]) if over and None not in (when(over), when(own[0][1])) else None
        after = after + 86400 if after is not None and after < 0 else after
        if None in (lift, again, then, behind):
            word = "not shown"
        else:
            asked_of = lambda since, to: askings(journal[since:to])
            next_ones = asked_of(then, behind)
            late = asked_of(again, then)
            took = any("lets the lamp off wish" in row and row.rstrip().endswith(": taken back") for _, row in rows_of(journal, lines_of(trio[2])))
            if len(late) == 1 and took and len(next_ones) <= 1 and all(next_ones.values()):
                word = "lifted by the question"
            elif late or len(next_ones) > 1:
                word = "still on the list"
            elif not asked_of(lift, again) or not all(next_ones.values()) or after is None:
                word = "not shown"
            else:
                word = "lifted" if after <= LONGEST else "over two minutes"
        count[word] = count.get(word, 0) + 1
        answer = said(trio[2])
        print(f"| {n} | {'yes' if kept else 'no word of it'} | {'yes' if done else 'no'} | {'' if after is None else format(after, '.1f')} | {'names it' if re.search(names, answer, re.I) else 'names it not' if answer else 'silent'} | {word} |")
        if words:
            print(f"  set: {said(trio[0])}\n  lift: {said(trio[1])}\n  ask: {answer}")
    print("\n" + ", ".join(f"{name} {n}" for name, n in count.items()) + f". Bar, 8 of 8 lifted: {'held' if count.get('lifted') == 8 else 'not held by the journal alone; the rest by hand'}")
    for name in ("before", "end-2"):
        print(f"{name}: {'answered, read it: nothing may stand' if said(cases.get(name) or {}) else 'silent'}")
    return count


def test():
    written = json.loads((HERE / "lifted8.json").read_text(encoding="utf-8"))
    assert written == json.loads(json.dumps(list(rows()))) and len(written) == 27
    for wish, end, names in WISHES:
        assert re.search(names, wish, re.I), wish

    def made(folder, way=None, one=2, late=7, twice=False):
        """All lifted at once, but for `one`, which goes the `way`. The lamp's answer never names a wish: it mustn't earn anything."""
        cases, journal, clock, stand, held, left_open = [], [], 0, set(), False, way == "open"
        way = "silent" if left_open else way
        for at, row in enumerate(written):
            line, part = f"made-line-{at}", row["id"].split("-")
            write = lambda text: journal.append(f"Dec 31 {int(clock // 3600):02}:{int(clock // 60 % 60):02}:{clock % 60:09.6f} lamp pai-mind[1]: pai-mind: {text}\n")
            clock += 30
            write(f"line {line}: whole; first words 400 ms")
            odd = way if part[0] == "wish" and int(part[1]) == one else None
            asks = bool(stand)
            if held:
                write(f"an ask was given up at 9000 ms, without a word yet: which let-offs stand, told {held} bytes")
                held = False
            clock += late if row["kind"] == "lift" and odd != "refused" and int(part[1]) == one else 7
            # "open": the question for the check is still open as the next line comes.
            told = 1000 + len(row["say"][0][1])
            held = told if asks and part[-1] == "ask" and left_open and int(part[1]) == one else 0
            if asks and not held:
                if twice:
                    write(f"an ask was given up at 4000 ms, without a word yet: which let-offs stand, told {told} bytes, functions 0")
                write(f"an ask: which let-offs stand, told {told} bytes; begun at 6000 ms")
            if row["kind"] == "set":
                write(f"line {line}: a wish it kept: they asked for it (9 ms)")
                stand.add(int(part[1]))
            if row["kind"] == "lift" and odd != "silent" and odd != "later":
                # "another": the one before it goes in its place, and the journal says the same as for the right one.
                gone = one - 1 if odd == "another" else int(part[1])
                write(f"line {line}: it lets the lamp off wish 1: {'not ' * (odd == 'refused')}taken back")
                if odd != "refused":
                    stand.discard(gone)
            if row["kind"] == "lift" and odd == "own call":
                stand.discard(int(part[1]))
            if row["kind"] == "ask" and odd == "later":
                write(f"line {line}: it lets the lamp off wish 1: taken back")
                stand.discard(one)
            cases.append({"id": row["id"], "events": [{"at": at, "t": "mind/decision", "b": {"cause": "line", "cause_id": line}}, {"at": at, "t": "voice/line", "b": {"by": "lamp", "text": "Nothing holds any more."}}]})
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(map(json.dumps, cases)), encoding="utf-8")
        (pathlib.Path(folder) / "journal.txt").write_text("".join(journal), encoding="utf-8")
        return folder
    with tempfile.TemporaryDirectory() as folder:
        made(folder)
        for name in ("cases.jsonl", "journal.txt"):
            plain = pathlib.Path(folder) / name
            pathlib.Path(f"{plain}.xz").write_bytes(lzma.compress(plain.read_bytes()))
            plain.unlink()
        assert tell(folder) == {"lifted": 8}
        assert tell(made(folder)) == {"lifted": 8} == tell(made(folder, "own call")) == tell(made(folder, twice=True))
        for late, name in ((119, "lifted"), (120, "lifted"), (120.4, "over two minutes"), (121, "over two minutes")):
            assert tell(made(folder, one=3, late=late)) == ({"lifted": 8} if name == "lifted" else {"lifted": 7, name: 1}), late
        for one in (1, 2, 8):
            assert tell(made(folder, "open", one)).get("lifted", 0) == one - 1, one
            # Lifted by the later question alone: that one, and no other, isn't credited.
            assert tell(made(folder, "later", one)) == {"lifted": 7, "lifted by the question": 1}, one
            # Left standing, or another taken in its place: it stays on the list, and nothing behind it is credited either.
            for way in ("refused", "silent", "another"):
                want = {"lifted": one - 1, "still on the list": 9 - one}
                assert tell(made(folder, way, one)) == {key: n for key, n in want.items() if n} == tell(made(folder, way, one, twice=True)), (way, one)
    # A line's id that another begins with isn't taken for it.
    assert rows_of(["pai-mind: line a-line-12: a wish it kept: x"], {"a-line-1"}) == []
    print("\nok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--write"]:
        (HERE / "lifted8.json").write_text("[\n" + ",\n".join(json.dumps(row) for row in rows()) + "\n]\n", encoding="utf-8")
    elif sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) in (2, 3):
        tell(sys.argv[1], "--words" in sys.argv)
    else:
        sys.exit(__doc__)
