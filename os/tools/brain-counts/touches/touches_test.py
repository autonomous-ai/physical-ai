"""Made-up touches for `touches.py`: one lamp that does all of it right, and one for each way to be wrong."""
import base64, gzip, io, json, lzma, os, random, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import touches  # noqa: E402

WALL = 1_767_150_000.0
OWN = 5_000.0      # the lamp's own clock, as the first hand comes
SHEET = [("tap", "quiet"), ("pat", "quiet"), ("pet", "quiet"), ("rest", "quiet"), ("press", "quiet"), ("tap", "talking"), ("press", "talking"),
         ("hold", "quiet"), ("tap", "asleep"), ("rest", "asleep"), ("press_long", "quiet"), ("press", "asleep"), ("slide_shut", None), ("slide_open", None)]


def sheet_of(rounds=1):
    return [{"n": k + 1, "at_s": 10 * k, "hand": hand, **({"while": now} if now else {})} for k, (hand, now) in enumerate(SHEET * rounds)]


class Made:
    """The messages of a lamp that is touched by the sheet. `spoil` changes the n-th touch: a name of what goes wrong with it."""

    def __init__(self, sheet, spoil=None, late=lambda k: 0.0, more=()):
        self.rows, self.contact, self.mute, self.spoil = [], 0, "awake", spoil or {}
        self.said(-5, "gate/muted", self.muted("awake"))
        self.said(-5, "gate/senses", {"open": True, "why": None})
        for k, row in enumerate(sheet):
            if self.spoil.get(row["n"]) != "never made":
                self.touch(row["at_s"] + late(k), row, self.spoil.get(row["n"]))
        for at in more:
            self.hand(at, "head", [(0.3, ["tap"])])
        # The gate says each second how it is, as on a lamp.
        ends = max(row[0] for row in self.rows) - WALL + 10
        for topic in ("gate/muted", "gate/senses"):
            said = sorted((row for row in self.rows if row[1] == topic), key=lambda row: row[0])
            self.rows += [(at, topic, [row for row in said if row[0] <= at][-1][2]) for at in (WALL + k + 0.37 for k in range(-4, int(ends)))]
        self.rows.sort(key=lambda row: row[0])

    @staticmethod
    def muted(now):
        return {"muted": now != "awake", **({"reason": "sleep", "muted_by": "sleep"} if now == "asleep" else {})}

    def said(self, at, topic, body):
        self.rows.append((WALL + at, topic, body))

    def turns(self, at, now):
        self.said(at, "gate/muted", self.muted(now))
        self.said(at, "gate/senses", {"open": now == "awake", "why": None if now == "awake" else "muted"})

    def hand(self, at, source, contacts, pet=False, ends=1, twice=False):
        for lasts, words in contacts:
            self.contact += 1
            own = int((OWN + at) * 1e6)
            same = {"session_id": "s", "source": source, "contact_id": self.contact, "began_us": own}
            when = {"touch": 0.02, "stroke": 1.0, "hold": 3.0, "tap": lasts}
            for word in (["touch"] if source == "head" else []) + words + (words[-1:] if twice else []):
                told = at + (when[word] if source == "head" else lasts)
                self.said(told + 0.004, "controls/touch", {**same, "stamp": {"at_us": int((OWN + told) * 1e6)}, "enabled": True, "gesture": word})
            if pet:
                self.said(at + 0.9, "controls/pet", {"session_id": "s", "contact_id": self.contact, "began_us": own, "swaps": 3})
            for _ in range(ends):
                self.said(at + lasts + 0.15, "controls/touch_ended", {**same, "gesture": (["touch"] + words)[-1], "ended_us": own + int(lasts * 1e6)})
            at += lasts + 0.3

    def touch(self, at, row, wrong):
        kind, now = row["hand"], row.get("while")
        if now == "talking" and wrong != "it wasn't speaking":
            for since, until, of in [(at - 3, at + {"talks on": 4, "stops late": 2.5}.get(wrong, 0.4), row["n"])] + {
                    "goes on": [(at + 4.2, at + 5, row["n"])], "says something else": [(at + 4.2, at + 5, "other")]}.get(wrong, []):
                t = since
                while t < until:
                    self.said(t + 0.05, "speaker/played", {"of": of, "from": 0, "to": 480, "start_us": int((OWN + t) * 1e6), "end_us": int((OWN + t + 0.02) * 1e6)})
                    t += 0.02
        if kind.startswith("slide"):
            shut = kind == "slide_shut"
            self.said(at, "gate/senses", {"open": not shut, "why": "slide" if shut else None})
            if wrong == "sounds while shut":
                self.said(at + 3, "speaker/played", {"of": "l", "from": 0, "to": 480, "start_us": int((OWN + at + 3) * 1e6), "end_us": int((OWN + at + 3.1) * 1e6)})
            return
        if wrong == "not felt":
            return
        source = "primary" if kind.startswith("press") else "head"
        contacts = {"tap": [(0.3, ["tap"])], "pat": [(0.2, ["tap"])] * 3, "pet": [(1.6, ["stroke"])], "in_turn": [(1.4, ["stroke"])], "stroke": [(2.0, ["stroke"])], "rest": [(1.6, ["stroke"])], "hold": [(3.6, ["stroke", "hold"])],
                    "press": [(0.3, ["tap"])], "press_long": [(2.6, ["hold"])]}[kind]
        if wrong == "told as a rest":
            contacts = [(contacts[0][0], ["stroke"])]
        if wrong == "told as two":
            contacts = contacts * 2
        self.hand(at, source, contacts, pet=(kind in ("pet", "in_turn")) != (wrong == "the other pet"), ends={"no end": 0, "two ends": 2}.get(wrong, 1), twice=wrong == "twice")
        if (now == "talking" or kind == "press" and now == "quiet" or wrong == "stopped for nothing") and wrong != "never stopped":
            for _ in range(2 if wrong == "stopped twice" else 1):
                self.said(at + 2.4 if wrong == "stops late" else at + 0.05 if source == "head" else at + 0.35, "act/request", {"id": "x", "from": "gate", "action": {"kind": "stop", "what": "touch"}})
        sleeps, wakes = kind in ("hold", "press_long") and now == "quiet", now == "asleep" and kind in ("rest", "stroke", "press", "hold", "pet")
        if sleeps and wrong != "stays awake":
            self.turns(at + contacts[0][0], "asleep")
        if wakes and wrong != "sleeps on":
            self.turns(at + 1.0, "awake")
        if now == "asleep" and kind == "tap":
            if wrong == "wakes by a tap":
                self.turns(at + 0.4, "awake")
                self.turns(at + 5, "asleep")
            elif wrong != "ears stay shut":
                self.said(at + 0.4, "gate/senses", {"open": True, "why": "touched"})
                self.said(at + 6, "gate/senses", {"open": False, "why": "muted"})
        if wrong == "wakes again":
            self.turns(at + contacts[0][0] + 0.5, "awake")
            self.turns(at + 6, "asleep")


def read(sheet, **how):
    lamp = touches.Lamp(Made(sheet, **how).rows)
    rows, more, pairs = touches.judge(sheet, lamp)
    return {(row["n"], of): (right, why) for row, of, right, why in rows}, more, lamp


def main():
    failed = 0

    def expect(name, ok, got=""):
        nonlocal failed
        failed += not ok
        print(("PASS " if ok else "FAIL ") + name + ("" if ok else f": {got}"))
    sheet = sheet_of()
    wrongs = lambda got: {key: one for key, one in got.items() if one[0] is not True}
    good, more, _ = read(sheet)
    expect("a lamp that does all of it is right in all of it", not wrongs(good) and not more and len(good) == 26, (wrongs(good), len(good), more))
    # (what goes wrong, with which touch, for which program, what is said)
    for name, n, of, says in (("told as a rest", 1, "controls", "told as stroke"), ("told as two", 4, "controls", "told as 2"), ("twice", 1, "controls", "told twice"),
                              ("no end", 1, "controls", "end told 0"), ("two ends", 1, "controls", "end told 2"), ("the other pet", 3, "controls", "told as stroke"),
                              ("the other pet", 4, "controls", "a pet"), ("not felt", 1, "controls", "not felt"), ("not felt", 8, "controls", "not felt"),
                              ("stopped for nothing", 1, "gate", "nothing to stop"), ("never stopped", 6, "gate", "stopped 0"), ("stopped twice", 6, "gate", "stopped 2"),
                              ("talks on", 6, "gate", "a second later"), ("talks on", 7, "gate", "a second later"), ("goes on", 6, "gate", "went on with it 4.2"), ("goes on", 7, "gate", "went on with it 3."), ("stays awake", 8, "gate", "didn't fall asleep"),
                              ("wakes again", 8, "gate", "asleep, awake"), ("wakes by a tap", 9, "gate", "short touch woke"), ("ears stay shut", 9, "gate", "ears"),
                              ("sleeps on", 10, "gate", "didn't wake"), ("sounds while shut", 13, "gate", "sounded while shut")):
        got = read(sheet, spoil={n: name})[0]
        right, why = got[n, of]
        expect(f"touch {n}, {name}: wrong for the {of}", right is False and says in why, (right, why))
    got = read(sheet, spoil={6: "it wasn't speaking"})[0]
    expect("a stop with nothing to stop isn't counted for the gate, and the hand still for the controls", got[6, "gate"][0] is None and got[6, "controls"][0] is True, (got[6, "gate"], got[6, "controls"]))
    # Nobody is on time.
    long = sheet_of(4)
    draw = random.Random(3)
    slips = [draw.uniform(-2, 2) for _ in long]
    expect("a toucher who falls 0.7 s behind with each touch is followed", not wrongs(read(long, late=lambda k: 0.7 * k + slips[k])[0]), "")
    got, more, _ = read(long, late=lambda k: slips[k], spoil={17: "not felt", 18: "not felt", 30: "not felt"})
    expect("three that weren't felt are those three, and no other moves up", {n for n, of in wrongs(got) if of == "controls"} == {17, 18, 30} and not more, (wrongs(got), len(more)))
    got, more, _ = read(long, late=lambda k: slips[k], more=(305,))
    expect("a hand that nobody made is told, and moves no other", len(more) == 1 and not wrongs(got), (len(more), wrongs(got)))
    # A recording that stops, or lacks a stretch, says nothing of the lamp there.
    rows = [row for row in Made(long).rows if not WALL + 97 < row[0] < WALL + 125 and row[0] < WALL + 400]
    got = {(row["n"], of): (ok, why) for row, of, ok, why in touches.judge(long, touches.Lamp(rows))[0]}
    expect("a hole in the recording, and its end, are held against nobody", {one[0] for one in wrongs(got).values()} == {None} and (12, "controls") in wrongs(got) and (50, "controls") in wrongs(got)
           and all(97 < 10 * (n - 1) + 5 and 10 * (n - 1) < 128 or n > 39 for n, _ in wrongs(got)), wrongs(got))
    pair = [{"n": 1, "at_s": 0, "hand": "hold", "while": "quiet"}, {"n": 2, "at_s": 10, "hand": "tap", "while": "asleep"}, {"n": 3, "at_s": 14, "hand": "tap", "while": "asleep"}]
    made = Made(pair, spoil={3: "ears stay shut"})       # open from the tap before, and said no second time
    got = {(row["n"], of): (ok, why) for row, of, ok, why in touches.judge(pair, touches.Lamp([row for row in made.rows if not (row[1] == "gate/senses" and row[0] > WALL + 15.9)] + [(WALL + 16.5, "gate/muted", {"muted": True, "reason": "sleep"}), (WALL + 18.5, "gate/muted", {"muted": True, "reason": "sleep"})]))[0]}
    expect("ears that are open still from the tap before are open", got[3, "gate"][0] is True, got[3, "gate"])
    struck = [{**row, **({"made": False} if row["n"] == 5 else {})} for row in sheet]
    got, more, _ = read(struck, spoil={5: "never made"})
    expect("one struck out on the sheet is no occasion", (5, "controls") not in got and not more and not wrongs(got), (wrongs(got), more))
    # The sheet on paper: six lines, ten rounds each.
    def paper(spoil=None, short=0, more=(), raw=False):
        rows, at, lines = [], 10, []
        for line in "ABCDFG":
            lines.append((line, WALL + at - 2))
            for _ in range(10 - (short if line == "A" else 0) + (2 if line in more else 0)):
                for hand, now in [("hold", "quiet"), ("stroke", "asleep")] if line == "D" else [touches.LINES[line]]:
                    rows.append({"n": f"{line}{sum(r['n'][0] == line and r['hand'] == hand for r in rows) + 1}{hand[0]}", "at_s": at, "hand": hand, "while": now})
                    at += 6.5 if hand == "hold" else 9
        made = touches.Lamp(Made(rows, spoil=spoil).rows)
        wanted, pairs = touches.by_lines(lines + [("end", WALL + at)], made.hands)
        if raw:
            return wanted, made, pairs, []
        out, left, _ = touches.judge(wanted, made, pairs)
        return {(row["n"], of): (ok, why) for row, of, ok, why in out}, left
    got, left = paper()
    expect("the paper's six lines, all right: 70 for the controls, 70 for the gate", len(got) == 140 and not wrongs(got) and not left, (len(got), wrongs(got), len(left)))
    got, left = paper(short=1)
    expect("a line with nine hands in it lacks one", list(wrongs(got).values()) == [(False, "not felt at all")], wrongs(got))
    got, left = paper(more=("F",))
    expect("rounds done once more all count", len(got) == 144 and not wrongs(got), (len(got), wrongs(got)))
    got, left = paper(spoil={"D3h": "stays awake"})
    expect("one that doesn't fall asleep: wrong as that, and the hand behind it says nothing of waking", got["D3, to sleep", "gate"][0] is False and got["D3, awake", "gate"][0] is None and len(wrongs(got)) == 2, wrongs(got))
    def printed(**how):
        rows, lamp, pairs, lines = paper(raw=True, **how)
        touches.report(rows, lamp, lines.append, pairs)
        return lines
    lines = printed(spoil={"C2s": "not felt", "C7s": "not felt"})
    expect("two strokes not felt are two of line C's ten, whatever D's did", any(s.split()[:5] == ["C:", "stroke,", "quiet", "8", "of"] and "MISSED" in s for s in lines)
           and any(s.split()[:4] == ["D:", "stroke,", "asleep", "10"] and "HELD" in s for s in lines), lines[:12])
    for name, says in (("stops late", "still sounded a second later"), ("goes on", "went on with it 4.2 s later")):
        lines = printed(spoil={f"F{k}r": name for k in range(1, 11)})
        expect(f"line F, {name}: none of ten", any(s.split()[:4] == ["F:", "rest,", "talking", "0"] for s in lines) and sum(says in s for s in lines) == 10, lines[-30:])
    lines = printed(spoil={f"F{k}r": "says something else" for k in range(1, 11)})
    expect("something else said behind the stop is printed, and not judged", sum("said something else 4.2 s after" in s for s in lines) == 10 and any(s.startswith("  F:") and "HELD" in s for s in lines), lines[-24:])
    got, left = paper(spoil={"F4r": "talks on", "G2p": "never stopped", "B5i": "the other pet"})
    expect("each line's own fault is found on its line", set(wrongs(got)) == {("F4", "gate"), ("G2", "gate"), ("B5", "controls")}, wrongs(got))
    # The verdicts, and both ways of keeping a record.
    said = []
    ten = sheet_of(10)
    touches.report(ten, touches.Lamp(Made(ten, spoil={2: "twice", 8: "twice", 22: "twice"}).rows), said.append)
    verdict = {" ".join(s.split()[:4]): s.split()[-1] for s in said if s.startswith("  ") and not s.startswith("   ")}
    expect("nine of ten held, eight of ten missed", verdict.get("pat 9 of 10") == "HELD" and verdict.get("hold 8 of 10") == "MISSED", verdict)
    small = []
    touches.report(sheet, touches.Lamp(Made(sheet).rows), small.append)
    expect("fewer than ten have no verdict", not any(w in s for s in small for w in ("HELD", "MISSED")) and any("too few" in s for s in small), small)
    rows = Made(sheet).rows
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            out.writelines(json.dumps({"t": t, "at": int(at * 1e3), "b": b}) + "\n" for at, t, b in rows)
        with gzip.open(os.path.join(folder, "all.jsonl.gz"), "wt") as out:
            out.writelines(json.dumps({"header": {"topic": t, "at_unix_ms": int(at * 1e3)}, "payload_b64": base64.b64encode(json.dumps(b).encode()).decode()}) + "\n" for at, t, b in rows)
        with lzma.open(os.path.join(folder, "closed.jsonl.xz"), "wt") as out:
            out.write(open(os.path.join(folder, "bus.jsonl")).read())
        with open(os.path.join(folder, "odd.zst"), "wb") as out:
            out.write(b"\x28\xb5\x2f\xfd and more")
        try:
            touches.opened(os.path.join(folder, "odd.zst"))
            expect("one packed in a way it doesn't know is said", False)
        except ValueError:
            expect("one packed in a way it doesn't know is said", True)
        both = os.path.join(folder, "both")
        os.mkdir(both)
        plain = open(os.path.join(folder, "bus.jsonl")).read()
        for name, way in (("bus.jsonl", open), ("bus.jsonl.gz", gzip.open), ("bus.jsonl.xz", lzma.open)):
            with way(os.path.join(both, name), "wt") as out:
                out.write(plain)
        for whole, half in (("bus.jsonl", ("bus.jsonl.gz", "bus.jsonl.xz")), ("bus.jsonl.gz", ("bus.jsonl.xz",))):
            for name in half:       # still being written
                raw = open(os.path.join(both, name), "rb").read()
                open(os.path.join(both, name), "wb").write(raw[:len(raw) // 2])
            got = len(touches.rows_of([both])[0])
            expect(f"beside {' and '.join(half)}, half written, it's {whole} that is read", got == len(rows), (got, len(rows)))
            os.remove(os.path.join(both, whole))
            for name, way in (("bus.jsonl.gz", gzip.open), ("bus.jsonl.xz", lzma.open)):
                with way(os.path.join(both, name), "wt") as out:
                    out.write(plain)
        expect("the same file, packed and not packed beside it, is read once", len(touches.rows_of([both])[0]) == len(rows), len(touches.rows_of([both])[0]))
        for name in ("bus.jsonl", "all.jsonl.gz", "closed.jsonl.xz"):
            got, bad = touches.rows_of([os.path.join(folder, name)])
            expect(f"{name} reads whole", len(got) == len(rows) and not bad and not wrongs({(r["n"], of): (ok, why) for r, of, ok, why in touches.judge(sheet, touches.Lamp(got))[0]}), (len(got), len(rows), bad))
    print(f"{failed} failed")
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
