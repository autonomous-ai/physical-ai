"""A made-up sitting where every model is right, and the same spoiled in one thing at a time. `python3 -B two_people.py --test`"""
import contextlib
import gzip
import io
import json
import os
import re
import tempfile
import types

import two_people as tp

S = tp.S
MONO = 7_000_000          # the lamp's own clock is this much behind the wall's, in ms


def play(skip=(), **bad):
    """(began, rows) of a sitting. `bad`: what goes wrong, by name; see where each is read."""
    began, rows, now, later = [], [], 1_767_000_000_000, {}
    who, right, new = {"A": "f1", "B": "f2"}, "A", 3
    for one in tp.STEPS:
        step, long = one["step"], one["seconds"]
        kind = step.split("-")
        if step in skip:
            continue
        began.append((step, now))
        after = tp.other(right) if step.startswith("back-swap") else right
        again, later, ids = later, {}, dict(who)
        mover = kind[2] if kind[0] == "back" else kind[1] if kind[0] == "turn" else None
        gone = ((10, 18) if bad.get("slow") else (2.5, 15)) if kind[0] == "back" else (2, 6.5) if mover and not bad.get("turns_not") else None
        back = f"f{new}" if mover and gone and not (bad.get("own_number") and kind[0] == "back") else None
        for at in range(0, long * 4):
            t = at / 4
            there = {"A", "B"}
            if step == "out":
                there = set() if 8 <= t < 30 else there
                if bad.get("ghost") and 12 <= t < 14:
                    there = {"A"}
            if step.startswith(("b-out", "body", "do-")):
                there = {"A"} if step != "b-out" or t > 3 else there
            if step == "body-back":
                there = set()
            if bad.get("one_face") and kind[0] == "look" and at % 4 == 0:
                there = {"A"}
            if gone and gone[0] <= t < gone[1]:
                there.discard(tp.other(mover) if bad.get("other_way") and kind[0] == "turn" else mover)
            if bad.get("not_found") and (step == "turn-A-6" and t >= 2 or step == "turn-B-6" or bad["not_found"] == "twice" and step in ("turn-A-5", "turn-B-5", "turn-A-6")):
                there.discard("A")
            if back and t >= gone[1] and ids[mover] != back:
                was = ids[mover]
                ids[mover] = back
                if bad.get("told") == "wrong" and kind[0] == "back" or bad.get("told") == "one_wrong" and step == "back-same-B-1":
                    was = ids[tp.other(mover)]
                if bad.get("told") != "nothing" or kind[0] != "back":
                    (later if bad.get("told") == "late" and kind[0] == "back" else again)[back] = was
                if bad.get("turn_new") and kind[0] == "turn":
                    again.pop(back)
            stayer = tp.other(mover) if mover else None
            if bad.get("moves") and step.startswith("back-swap") and t >= 12 and ids[stayer] == who[stayer]:
                again[f"f{900 + new}"] = who[mover] if bad["moves"] == "wrong" else ids[stayer]
                ids[stayer] = f"f{900 + new}"
            seat = after if t >= (14 if bad.get("slow") else 8) else right
            faces = []
            for person in sorted(there):
                x = (0.6 if person == seat else 0.2)
                if bad.get("mirrored"):
                    x = 0.8 - x
                face = {"id": ids[person], "xmin": x, "xmax": x + 0.15, "ymin": 0.3, "ymax": 0.55 if person == "A" else 0.5, "confidence": 0.9}
                if person == "A" and kind[0] == "look" and bad.get("gaze") != "none":
                    looks = kind[1] == "lamp" and 1.5 <= t < 10
                    face["looking"] = looks != (bad.get("gaze") == "wrong" and kind[2] in ("1", "2")) if t >= 1.5 else kind[1] != "lamp"
                    if bad.get("gaze") == "late" and kind[1] == "lamp":
                        face["looking"] = 4 <= t < 8
                if kind[0] == "speak" and t >= 1 and t != 5 and bad.get("lips") != "none":
                    end = now + int(t) * S
                    fit = 1.0 if person == kind[1] else -2.0
                    if t < 3:
                        fit = -20 * fit             # they still read the screen
                    if bad.get("lips") == "chew" and int(kind[2]) > 4:
                        fit = 2.5 if person != kind[1] else 0.5
                    if bad.get("lips") == "close" and person != kind[1]:
                        fit = 0.5
                    if bad.get("lips") == "one" and person != kind[1]:
                        fit = None
                    if bad.get("lips") == "low":
                        fit -= 2
                    lips_end = (end - MONO) * S
                    face["speaking"] = {"state": "unknown", "score": 0, **({"lips": {"fit": fit, "end_us": lips_end}} if fit is not None else {})}
                faces.append(face)
            body = {"faces": faces}
            if bad.get("small"):
                body["faces"] = faces + [{"id": "f999", "xmin": 0.9, "xmax": 0.92, "ymin": 0.1, "ymax": 0.14, "confidence": 0.4}]
            if again:
                body["again"] = dict(again)
            rows.append((now + t * S + 100, tp.FACES, body))
        if back:
            who, new = ids, new + 1
        right = after
        shoulders = lambda sure, wide: {"score": 0.5, "keypoints": [{"x": 0.5 + (wide if k == 5 else 0), "y": 0.5, "score": sure} for k in range(17)]}  # noqa: E731
        for t in range(long):
            some = [] if step == "out" and 8 <= t < 30 else [shoulders(0.6, 0.3)]
            if bad.get("body") == "ghost" and step == "out" and t == 15:
                some = [shoulders(0.6, 0.3)]
            if bad.get("body") == "made_up" and step == "out" and t in (15, 16):
                some = [shoulders(0.2, 0.05)]
            if step == "body-side":            # one shoulder before the other
                some = [shoulders(0.6, 0.02)]
            if bad.get("body") in ("narrow", "faint") and step == "body-back":
                some = [shoulders(0.6, 0.05) if bad["body"] == "narrow" else shoulders(0.2, 0.3)]
            if bad.get("body") == "unsure" and step == "body-side":
                some = []
            if bad.get("body") != "none" and not (bad.get("body") == "silent" and step == "body-back" and t % 2):
                rows.append((now + t * S + 300, tp.BODIES, {"stamp": now / S + t, "bodies": some, "model": "m"}))
        if kind[0] == "hand":
            up = kind[1] == "raise" and not (bad.get("hands") == "few" and int(kind[2]) > 7)
            if up or (bad.get("hands") == "scratch" and kind[1] == "scratch" and int(kind[2]) <= 2):
                rows.append((now + (6.4 if bad.get("hands") == "late" else 4) * S, tp.HANDS, {"kind": "raised_hand", "x": 0.5, "y": 0.5, "size": 0.1, "confidence": 0.9, "from": "hand"}))
        if step in tp.DOES and bad.get("doing") != "none":
            for t in range(3, long, 5):
                said = tp.DOES[step] if t >= 23 else "resting"
                if bad.get("doing") == step:
                    said = "none"
                rows.append((now + t * S, tp.DOING, {"doing": said, "confidence": 0.8}))
        if kind[0] == "sound":
            name = step[6:]
            for half in range(long * 2):
                t = half / 2
                scores = dict.fromkeys(tp.CLASSES, 0.1)
                sound = {"talk": "speech", "music": "music", "laugh": "laughter", "walk": "footsteps"}.get(name)
                if sound:
                    scores[sound] = 0.9
                if name == "knock" and t in (3, 3.5, 7, 7.5, 11, 11.5):
                    scores["door"] = 0.7
                if t < 1.5:                    # what was before still sounds
                    scores["music"] = 0.9
                sounds = bad.get("sounds")
                if sounds == "clap" and name == "clap" and t == 6:
                    scores["door"] = 0.6
                if sounds == "elsewhere" and name == "talk" and t == 6:
                    scores["music"] = 0.6
                if sounds == "one_knock" and t > 5:
                    scores["door"] = 0.1
                if sounds == "few" and name in ("talk", "laugh", "walk") and t > 2.5:
                    scores = dict.fromkeys(tp.CLASSES, 0.1)
                gone_quiet = sounds == "none" or (sounds == "gaps" and half % 10 == 5)
                rows.append((now + t * S, tp.SOUNDS, {"status": "unavailable", "reason": "mic"} if gone_quiet else {"status": "scored", "scores": scores}))
        now += long * S
    return began, rows


def table(skip=(), mirrored=False, **bad):
    began, rows = play(skip, **bad)
    return {(row, what): (many, bar) for row, what, many, bar in tp.count(began, rows, mirrored)[1]}


def bars(got):
    return {what: bar for (_, what), (_, bar) in got.items() if bar not in (tp.HELD, "they fit", "no bar", "")}


def test():
    good = table()
    assert not bars(good), bars(good)
    assert good["Light-ASD", "who speaks"][0] == "12 of 12 right, 0 wrong, 0 not known", good
    assert good["Light-ASD", "the same, where the quiet one chews"][0].startswith("4 of 4"), good
    assert good["SFace", "back in the picture: told as who they are"][0] == "8 of 8 right, 0 wrong, 0 nothing said, 0 without a new number", good
    assert good["XGaze (with Face Mesh)", "A looks at the lamp, or beside it"][0] == "12 of 12 right, 0 wrong, 0 not told", good
    assert good["YuNet", "of those lost by it, known as the same"][0] == "12 of 12", good
    assert good["Hands", "a scratched head, taken for one"][0] == "0 of 5", good
    assert good["PE-Core", "what they do"][0].count(" 4 of 4") == 3, good
    assert good["YAMNet", "music, where it is"][0] == "22 of 22", good

    gone, held = tp.NOTHING, tp.MISSED
    ghost, both, found, same = "nobody there: looks with a face", "both sit there: looks with both faces", "head turned away and back: found again", "of those lost by it, known as the same"
    gaze, lips, chews, hand, scratch = "A looks at the lamp, or beside it", "who speaks", "the same, where the quiet one chews", "an open hand beside the head", "a scratched head, taken for one"
    made_up = "nobody there: seconds with any body, to hold the side against"
    back, nobody, behind, side, does = "back in the picture: told as who they are", "nobody there: seconds with somebody", "their back to the lamp: seconds with somebody", "sideways, any body: seconds with somebody", "what they do"
    speech, music, laugh, walk, knock = "speech, where it is", "music, where it is", "laughter, where it is", "footsteps, where it is", "knocks heard as a door"
    moved, seats = "moved over to the other's seat: told as the other", "looks where the one asked to turn away did, and where the other one did"
    unsure = "NOT CHECKED: who is A and who is B isn't sure"
    still, elsewhere = "still, and clapping: windows with any of the five", "music, laughter, door or footsteps in another's block"
    for bad, wanted in (
            (dict(ghost=True), {ghost: held}), (dict(small=True), {}), (dict(one_face=True), {both: held}),
            (dict(not_found=True), {}),
            (dict(not_found="twice"), {found: held, same: held}), (dict(slow=True), {}),
            (dict(turn_new=True), {same: held}), (dict(turns_not=True), {same: "none lost", seats: unsure}),
            (dict(gaze="wrong"), {gaze: held}), (dict(gaze="late"), {}), (dict(gaze="none"), {gaze: gone}),
            (dict(lips="chew"), {lips: held, chews: held}), (dict(lips="close"), {lips: held}), (dict(lips="one"), {lips: held}), (dict(lips="low"), {lips: held}), (dict(lips="none"), {lips: gone, chews: gone}),
            (dict(hands="few"), {hand: held}), (dict(hands="scratch"), {scratch: held}), (dict(hands="late"), {}),
            (dict(told="wrong"), {back: held}), (dict(told="one_wrong"), {back: held}), (dict(told="late"), {}), (dict(told="nothing"), {back: held}), (dict(own_number=True), {back: gone}),
            (dict(body="ghost"), {nobody: held}), (dict(body="narrow"), {behind: held}), (dict(body="faint"), {behind: held}), (dict(body="unsure"), {side: held}), (dict(body="silent"), {behind: held}), (dict(moves="wrong"), {moved: held}), (dict(moves="right"), {}), (dict(body="made_up"), {}), (dict(body="none"), {nobody: gone, made_up: gone, behind: gone, side: gone}),
            (dict(doing="do-read"), {does: held}), (dict(doing="none"), {does: gone}),
            (dict(sounds="clap"), {still: held}), (dict(sounds="elsewhere"), {elsewhere: held}), (dict(sounds="one_knock"), {knock: held}), (dict(sounds="few"), {speech: held, laugh: held, walk: held}),
            (dict(sounds="gaps"), {}), (dict(sounds="none"), dict.fromkeys((speech, music, laugh, walk, knock, still, elsewhere), gone))):
        assert bars(table(**bad)) == wanted, (bad, bars(table(**bad)))
    assert table(not_found=True)["YuNet", found][0] == "11 of 12"
    assert table(told="wrong")["SFace", back][0].startswith("0 of 8 right, 8 wrong") and table(told="nothing")["SFace", back][0].startswith("0 of 8 right, 0 wrong, 8 nothing")
    assert table(slow=True)["SFace", back][0].startswith("8 of 8 right")
    day = tp.count(*play())[0]
    ends = {round(end) % S for seconds in tp.lips_of(day).values() for end in seconds}
    assert ends == {100}, "a second's end by the wall clock, from the one that was told soonest"
    assert good["MoveNet", made_up][0] == "0 of 15" and table(body="made_up")["MoveNet", made_up][0] == "2 of 15"
    assert table(sounds="gaps")["YAMNet", "windows without an answer, not counted"][0] != "0"
    began, rows = play(mirrored=True)
    assert not bars({(a, b): (c, d) for a, b, c, d in tp.count(began, rows, True)[1]}), "a mirrored picture, and told so"
    for asked, bad in ((False, dict(mirrored=True)), (True, {}), (False, dict(other_way=True))):
        try:
            tp.count(*play(**bad), asked)
        except SystemExit as why:
            assert "--mirrored" in str(why)
        else:
            raise AssertionError("the seats were the other way round, and it counted all the same")
    # A block left out: its rows aren't there, and the others stay.
    left = table(skip=[one["step"] for one in tp.STEPS if one["step"].startswith(("do-", "sound-"))])
    assert not bars(left) and not any(row in ("PE-Core", "YAMNet") for row, _ in left), left

    # End to end, from files, with the page's clock 5 s behind.
    began, rows = play()
    with tempfile.TemporaryDirectory() as folder:
        steps, record = os.path.join(folder, "steps"), os.path.join(folder, "bus.gz")
        with open(steps, "w") as out:
            out.writelines(json.dumps({"step": step, "at_ms": at - 5 * S}) + "\n" for step, at in began)
        with gzip.open(record, "wt") as out:
            out.writelines(json.dumps({"at": at, "t": topic, "b": body}) + "\n" for at, topic, body in rows)
        told = io.StringIO()
        with contextlib.redirect_stdout(told):
            tp.main(types.SimpleNamespace(steps=steps, apart=5 * S, mirrored=False, files=[record]))
    told = told.getvalue()
    assert told.startswith("76 of 76 steps") and told.count("| held |") == len(good) - 2 and "MISSED" not in told, told
    assert not re.search(r"\bf\d|1767|\d\d:\d\d", told), "a number of a face, or a time of day"
    print("test: green")
