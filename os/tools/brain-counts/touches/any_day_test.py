"""Made-up days for `any_day.py`, by the lamp of `touches_test.py`: one where all is right, and each way to be wrong or not counted."""
import contextlib, gzip, io, json, lzma, os, random, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import any_day, touches, touches_test  # noqa: E401, E402

WALL = touches_test.WALL


def verdicts(spoil=None, more=(), without=()):
    made = touches_test.Made(touches_test.sheet_of(), spoil)
    last = max(row[0] for row in made.rows)
    rows = [row for row in made.rows + [(WALL + at, topic, body) for at, topic, body in more] if row[1] not in without]
    # The act's state is said each second, as on a lamp.
    if "act/now" not in without:
        rows += [(WALL + k + 0.5, "act/now", {"head": {"now": None}}) for k in range(-4, int(last - WALL))]
    day = any_day.Day(sorted(rows, key=lambda row: row[0]))
    return day, [any_day.verdict(day, hand) for hand in day.hands]


def main():
    failed = 0

    def check(name, right, shown):
        nonlocal failed
        failed += not right
        print(("PASS " if right else "FAIL ") + name + ("" if right else f": {shown}"))

    day, all_right = verdicts()
    wrong = [one for one in all_right if one[2] is not True]
    check("a day where all is right", len(all_right) == len(touches_test.SHEET) and not wrong, wrong)
    want = [(("talking" if now == "talking" else now or ("shut" if hand == "slide_shut" else "open")), "slide" if hand.startswith("slide") else hand) for hand, now in touches_test.SHEET]
    check("each hand for what it was, without a sheet", [one[:2] for one in all_right] == want, list(zip([one[:2] for one in all_right], want)))
    check("nothing woke by itself", not any_day.by_itself(day), any_day.by_itself(day))

    gone = [(2000 + k, topic, body) for k in range(6) for topic, body in (("gate/muted", {"muted": k < 3, **({"reason": "sleep"} if k < 3 else {})}), ("gate/senses", {"open": k >= 3}))]
    check("a sleep that goes with nothing behind it is told", len(any_day.by_itself(verdicts(more=gone)[0])) == 1, "")
    check("one that a line ended isn't", not any_day.by_itself(verdicts(more=gone + [(1998, "call/verdict", {})])[0]), "")

    # The third hand, a pet at 20 s, while it dances: the gate is to ask a stop, and the dance to end.
    def dance(stop, until):
        act = {"id": "a", "from": "talk", "what": "music_waltz"}
        more = [(k / 4 + 0.01, "act/now", {"head": {"now": act if k / 4 < until else None}}) for k in range(60, 104)]
        more += [(20.05, "act/request", {"from": "gate", "action": {"kind": "stop", "what": "touch"}})] if stop else []
        return next(one for one in verdicts(more=more, without=())[1] if one[0] == "acting")
    for name, stop, until, right in (("a dance that a hand ended", True, 20.4, True), ("one that went on", True, 30, False), ("one nobody stopped", False, 30, False)):
        try:
            got = dance(stop, until)
        except StopIteration:
            got = None
        check(name, got is not None and got[2] is right, got)

    # A record copied while it was still being written ends in the middle of a packed file: read as far as it goes, and said.
    lines = [json.dumps({"t": topic, "at": int(at * 1e3), "b": {**body, "pad": random.Random(k).random()}}) for k, (at, topic, body) in enumerate(touches_test.Made(touches_test.sheet_of()).rows)]
    lines += [json.dumps({"t": "world/state", "at": int((WALL + k) * 1e3), "b": {"here": {"someone": True}}}) for k in range(0, 400, 2)]
    whole = "\n".join(sorted(lines, key=lambda line: json.loads(line)["at"])).encode()
    for way, pack in (("gz", gzip.compress), ("xz", lzma.compress)):
        packed = pack(whole)
        for name, end in (("half of it", len(packed) // 2), ("but its last bytes", len(packed) - 4), ("whole", None)):
            with tempfile.TemporaryDirectory() as folder:
                file = os.path.join(folder, "bus.jsonl." + way)
                with open(file, "wb") as out:
                    out.write(packed[:end])
                touches.CUT.clear()
                said = io.StringIO()
                try:
                    with contextlib.redirect_stdout(said):
                        rows, bad = touches.rows_of([folder])
                        hands = any_day.Day(rows).hands
                        who = any_day.somebody([folder], hands)
                except Exception as why:  # noqa: BLE001
                    check(f"{way}, {name}", False, repr(why))
                    continue
                right = len(rows) > 50 and hands and any(who.values()) and said.getvalue().count("CUT OFF") == (end is not None)
                check(f"{way}, {name}", bool(right), (len(rows), bad, len(hands), who, said.getvalue()))
    # The slide is shut at 120 s and opened at 130. Pushed open and back at 125, that one says nothing, and the others still do.
    fro = [one for one in verdicts(more=[(125.0, "gate/senses", {"open": True, "why": None})])[1] if one[1] == "slide"]
    check("the slide pushed to and fro is judged by where it stays", [(one[0], one[2]) for one in fro] == [("shut", True), ("open", None), ("shut", True), ("open", True)], fro)
    check("without any hand's end told the last word of it serves", all(one[2] is not None for one in verdicts(without=("controls/touch_ended",))[1]), "")
    stop = [(0.05, "act/request", {"from": "gate", "action": {"kind": "stop", "what": "touch"}})]
    check("a stop with nothing to stop is wrong", verdicts(more=stop)[1][0][2] is False, verdicts(more=stop)[1][0])
    check("and not counted where the record has no acts", verdicts(more=stop, without=("act/now",))[1][0][2] is None, "")
    lines = []
    any_day.report(day, None, True, lines.append)
    check("with --count no time is printed", not any(":" in line.replace(": ", "").replace("---:", "").replace("|---", "") for line in lines if line.startswith("|") and "---" not in line), lines)
    print(f"{failed} failed")
    return failed


if __name__ == "__main__":
    sys.exit(main())
