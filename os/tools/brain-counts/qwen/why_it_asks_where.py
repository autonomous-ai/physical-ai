#!/usr/bin/env python3
"""Our Qwen is asked "where a thing is" some 70 times in an hour among people (31 December, 9:45, the PM's 8246635975 on #13331; wanted: 15). Since 30 December an answer counts for each later picture that shows the same there. So why is it still asked, what does the answer tell that wasn't known, and does the head go by it? From the lamp's own bus; no model is asked. It prints no thing by name.

    why_it_asks_where.py --bus FILE... [--from "2026-12-31 09:45" --to "2026-12-31 10:45"]      mind/state thought/step body/joint_states body/gaze_command
    why_it_asks_where.py --test

An answer with a place is each new `attends.at` in `mind/state` that is whole thousandths, as only the model writes them, and isn't the last answer once more; "it isn't there" and a failed call leave no trace on the bus and are missing here. For each:
- **why:** the step that named the thing is another one (`find` forgets all it knew with it): the same thing by other words, if both names share a word that is no small one, or another thing · the head stood elsewhere, 5 % and more (`same_place`) · neither: something was different there.
- **what it told:** how far it lies from where the last place would be now, by the joints alone (`picture_moved`): under 5 % of the picture it told nothing.
- **whether the head was sent there:** `body/gaze_command` with a `thing` at that place before the next answer. `pai-attention` is the only one that reads the place.

**What it's for, written before any run (Moves, 31 December):** half and more that nobody went by: it is to be asked once the head is wanted there, and not behind the thought · else half and more the same thing by other words: what is known of it stays · else half and more behind a turned head and under 5 %: the joints say it. None of them: another cause. Under fifteen: no verdict."""
import argparse, bisect, calendar, collections, json, math, pathlib, re, sys, tempfile, time  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "restless"))
import real_talk  # noqa: E402

TOPICS = ("mind/state", "thought/step", "body/joint_states", "body/gaze_command")
NAMES = ("base_yaw", "head_pitch", "shoulder", "elbow", "head_roll")
# Half the camera's picture in counts of a servo, across and down (`CAMERA_TURN`).
WIDE, HIGH = (2 * counts * 2 * math.pi / 4096 for counts in (760, 555))
SMALL = set("the a an of on in at by to and or with near next its his her their that this it is small large big little white black grey gray left right front behind back side one other".split())
SAME, FEW = 0.05, 15
OTHER_WORDS, ANOTHER, FIRST, TURNED, DIFFERENT = "the same thing by other words", "another thing", "the first one", "the head stood elsewhere", "something was different there"


def aim(pose):
    return pose["base_yaw"], pose["head_pitch"] + pose["shoulder"] - pose["elbow"]


def moved(was, now):
    return max(abs(aim(was)[0] - aim(now)[0]) / WIDE, abs(aim(was)[1] - aim(now)[1]) / HIGH, *(abs(was[name] - now[name]) / HIGH for name in NAMES[1:]))


def pose_at(times, poses, at):
    n = bisect.bisect_left(times, at)
    near = min((m for m in (n - 1, n) if 0 <= m < len(times)), key=lambda m: abs(times[m] - at), default=None)
    return poses[near] if near is not None and abs(times[near] - at) <= 400 else None


def words(name):
    return set(re.findall(r"[^\W\d_]+", str(name or "").lower())) - SMALL


def count(rows, inside=lambda at: True):
    """([{why, new, sent}] of each answer, how many steps named a thing, how many messages of each topic)"""
    rows = sorted(rows, key=lambda row: row[0])
    seen = collections.Counter(topic for _, topic, _ in rows)
    times, poses, names, answers, sent, clock = [], [], {}, [], [], None
    for at, topic, body in rows:
        if topic == "body/joint_states":
            pose = dict(zip(body.get("name") or (), body.get("position") or ()))
            if all(name in pose for name in NAMES):
                times.append(at)
                poses.append(pose)
        elif topic == "thought/step":
            attends = body.get("attends") or {}
            if attends.get("to") == "thing":
                names[str(body.get("id"))] = attends.get("what")
        elif topic == "body/gaze_command" and isinstance(body.get("thing"), dict):
            sent.append((at, body["thing"]["x"], body["thing"]["y"]))
    # When its place was last told of a newer picture, though it is the same.
    last = said = told_at = seen_us = None
    for at, topic, body in rows:
        attends = body.get("attends") if topic == "mind/state" else None
        if not attends or attends.get("to") != "thing" or not attends.get("at"):
            continue
        place = attends["at"]["x"], attends["at"]["y"]
        before_at = told_at
        if seen_us != attends.get("seen_at_us"):
            told_at, seen_us = at, attends.get("seen_at_us")
        if last and (last["step"], last["place"]) == (attends["step"], place):
            continue
        # Between two answers the place breathes with the lamp and comes back to the answer's own numbers: that is no new one (print 1349: 116 for 70 calls).
        by_model = said != (attends["step"], place) and all(abs(part * 1_000 - round(part * 1_000)) < 0.01 for part in place)
        # Its picture was taken so long before it was said: both on the lamp's own clock, if the message has the time.
        said_us = body.get("at_us")
        taken = at - (said_us - attends["seen_at_us"]) / 1_000 if said_us and attends.get("seen_at_us") else at - 600
        one = {"at": at, "step": attends["step"], "place": place, "pose": pose_at(times, poses, taken), "asked": by_model, "before_at": before_at}
        if by_model:
            said = attends["step"], place
            answers.append((one, last))
        last = one
    out = []
    for n, (one, before) in enumerate(answers):
        if not inside(one["at"]):
            continue
        until = answers[n + 1][0]["at"] if n + 1 < len(answers) else math.inf
        same_stand = before and one["pose"] and before["pose"] and moved(before["pose"], one["pose"]) <= SAME
        if not before:
            why = FIRST
        elif before["step"] != one["step"]:
            why = OTHER_WORDS if words(names.get(before["step"])) & words(names.get(one["step"])) else ANOTHER
        else:
            why = DIFFERENT if same_stand or not (one["pose"] and before["pose"]) else TURNED
        told = off = None
        if before and why != ANOTHER and one["pose"] and before["pose"]:
            (yaw, down), (yaw_was, down_was) = aim(one["pose"]), aim(before["pose"])
            off = max(abs(one["place"][0] - before["place"][0] - ACROSS * (yaw - yaw_was) / WIDE), abs(one["place"][1] - before["place"][1] - DOWN * (down - down_was) / HIGH))
            told = off >= SAME
        went = any(one["at"] <= at < until and abs(x - (2 * one["place"][0] - 1)) < 0.003 and abs(y - (2 * one["place"][1] - 1)) < 0.003 for at, x, y in sent)
        # Whether only the head and the base have turned since, so that the joints can say where it lies now.
        arm = bool(before and one["pose"] and before["pose"]) and moved(before["pose"], {**one["pose"], "base_yaw": before["pose"]["base_yaw"], "head_pitch": before["pose"]["head_pitch"]}) <= SAME
        out.append({"why": why, "new": told, "sent": went, "at": one["at"], "since": one["before_at"], "off": off, "arm_stands": arm})
    return out, sum(inside(at) and topic == "thought/step" and (body.get("attends") or {}).get("to") == "thing" for at, topic, body in rows), seen


def tell(found, named, seen):
    missing = [topic for topic in TOPICS if not seen[topic]]
    if missing:
        print("not in this recording: " + " ".join(missing))
    print(f"{len(found)} answers with a place; {named} thoughts named a thing\n\n| why it was asked | answers | told under 5 % | told more | can't be said | the head was sent there |\n|---|---:|---:|---:|---:|---:|")
    for why in (OTHER_WORDS, ANOTHER, TURNED, DIFFERENT, FIRST):
        some = [one for one in found if one["why"] == why]
        print(f"| {why} | {len(some)} | " + " | ".join(str(sum(one["new"] is new for one in some)) for new in (False, True, None)) + f" | {sum(one['sent'] for one in some)} |")
    unused = sum(not one["sent"] for one in found)
    by_words = sum(one["why"] == OTHER_WORDS for one in found)
    by_joints = sum(one["why"] == TURNED and one["new"] is False for one in found)
    said = ("no verdict: too few, or a topic is missing" if len(found) < FEW or missing
            else "ASK ONCE THE HEAD IS WANTED THERE" if 2 * unused >= len(found)
            else "WHAT IS KNOWN STAYS WITH THE THING" if 2 * by_words >= len(found)
            else "THE JOINTS SAY IT" if 2 * by_joints >= len(found) else "another cause")
    print(f"\n**nobody went by {unused} of {len(found)} · by other words {by_words} · told by the joints {by_joints}: {said}**")
    return said


# A still thing goes the other way in the picture (`picture_moved`).
ACROSS, DOWN = -1, -1


def test():
    def play(steps):
        """(second, step, name, place, yaw, is the head sent there)"""
        rows = []
        for at, step, name, place, yaw, goes in steps:
            attends = {"step": step, "to": "thing", "at": {"x": place[0], "y": place[1]}, "seen_at_us": at * 1_000_000 - 500_000}
            rows += [(at * 1_000 - 500, "body/joint_states", {"name": list(NAMES), "position": [yaw, 0, 0, 0, 0]}), (at * 1_000 - 300, "thought/step", {"id": step, "attends": {"to": "thing", "what": name}}),
                     (at * 1_000, "mind/state", {"at_us": at * 1_000_000, "attends": attends}), (at * 1_000 + 100, "body/gaze_command", {"thing": {"x": 2 * place[0] - 1, "y": 2 * place[1] - 1}} if goes else {})]
        return rows
    shift = ACROSS * 0.3 / WIDE
    turned = round(0.4 + shift, 3)
    found, named, seen = count(play([(10, "s-1", "the mug", (0.4, 0.5), 0, True), (20, "s-2", "the white mug", (0.41, 0.5), 0, False), (30, "s-2", "the white mug", (0.41, 0.5), 0, False),
                                     (40, "s-2", "the white mug", (turned, 0.5), 0.3, False), (50, "s-2", "the white mug", (turned, 0.9), 0.3, False), (60, "s-3", "the door", (0.1, 0.1), 0.3, True),
                                     (70, "s-3", "the door", (0.10123, 0.1), 0.3, False), (80, "s-3", "the door", (0.1, 0.1), 0.3, False)]))
    assert [(one["why"], one["new"], one["sent"]) for one in found] == [(FIRST, None, True), (OTHER_WORDS, False, False), (TURNED, False, False), (DIFFERENT, True, False), (ANOTHER, None, True)], found
    assert named == 8 and tell(found, named, seen).startswith("no verdict")
    many = lambda why, new, sent: [{"why": why, "new": new, "sent": sent}] * 20  # noqa: E731
    assert [tell(some, 20, collections.Counter(TOPICS)) for some in (many(ANOTHER, None, False), many(OTHER_WORDS, False, True), many(TURNED, False, True), many(ANOTHER, None, True))] == ["ASK ONCE THE HEAD IS WANTED THERE", "WHAT IS KNOWN STAYS WITH THE THING", "THE JOINTS SAY IT", "another cause"]
    assert tell(many(ANOTHER, None, False), 20, collections.Counter(TOPICS[:3])).startswith("no verdict")
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "bus.jsonl"
        file.write_text("".join(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in play([(10, "s-1", "the mug", (0.4, 0.5), 0, True)])), encoding="utf-8")
        assert len(count(read([str(file)]))[0]) == 1


def read(files):
    real_talk.WANTED = TOPICS
    return [row for name in files for row in real_talk.rows(name)]


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--bus", nargs="+", default=[])
    given.add_argument("--from", dest="since")
    given.add_argument("--to", dest="until")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if not given.bus:
        sys.exit("usage: why_it_asks_where.py --bus FILE... | --test")
    # The lamp's hours are those of Vietnam, seven ahead, wherever this runs.
    ms = lambda text: (calendar.timegm(time.strptime(text, "%Y-%m-%d %H:%M")) - 7 * 3_600) * 1_000  # noqa: E731
    since, until = ms(given.since) if given.since else 0, ms(given.until) if given.until else math.inf
    return tell(*count(read(given.bus), lambda at: since <= at < until)) and None


if __name__ == "__main__":
    sys.exit(main())
