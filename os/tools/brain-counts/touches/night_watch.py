#!/usr/bin/env python3
"""The new thinking in an empty room at night: what begins a thought, what does the lamp do then, does it meet the same place again and again, and does it lie
there like a thing or live?

    python3 -B -I night_watch.py --day FOLDER [BUS...] --from HH:MM[:SS] --to HH:MM[:SS] [--empty]
    python3 -B -I night_watch.py --test

FOLDER holds the thinking's own record, `day.*.jsonl`; BUS as for `nobody.py`, with `body/joint_states` and `act/progress`. Without a BUS the last two tables are
missing. No model is asked, nothing is started or written. It prints counts, times of day, and codes of our own (what was new, events, names of acts): **no
word that anybody said or the lamp wrote.** `--empty`: the room is known to have been empty, whatever the lamp believed.

- **A thought** is a row `asked` of the stream with `new` in it, `round` 1; what began it is that word, with the events that always begin one beside `event`. *"Nobody there"* is the world it was
  told (`here.someone` false). A small look's question stands there too, with `cause` `look`, and is none.
  **Nor is a question of one line, whether a skill fits or whether what a reminder waits for has come:** its `cause` is what it's for. Until 31 Dec, 3:25, this script counted both as thoughts, 81 of 147.
- **What the small look finds** (the PM, 31 Dec, 1:20: "in the empty room the small look sees people who aren't there"): of the looks that had an older picture beside them (`new` `another`) how many
  name a thing as new, gone, moved or changed, or somebody as come or left, read as the lamp reads it (`describe::read`); and how many write a person into the picture. **With `--empty` each of these
  is wrong.** Our own words for it alone are printed, never what it was.
  With `world/state` in the BUS each find is parted by what the lamp itself held since the older picture: somebody here at some time, nobody all along, or not known (it said nothing for over 3 s, or no
  yes or no). The mend for 9:45 (`brain-loop/nobody-was-there`) takes away the second alone.
- **What it did:** the acts, looks, lights, remarks and skills that its answer asks for, by our names of them. What the body really did stands on `act/progress`, by who asked.
- **In a window shorter than an hour** the bar of 40 goes by the rate. While a list of ours speaks to the lamp nobody is there and yet it's spoken to: only a stretch with nothing played says something about "alone".
- **A look round** is an act whose name says scan, around, round, peek or search. Two of them, the second beginning within three minutes of the first, are "one after another" (`AFTER_S`).
- **The same place:** where head and base stood as the thought was asked, pitch, roll and base each within 3 degrees of an earlier thought's (`SAME_DEG`; a picture is the same place for the lamp
  up to 5 of 100 of its width). A place met again within ten minutes is said by itself.
- **Alive or a thing:** a move is one of the three joints or the arm turned by 5 degrees or more within ten seconds. How many an hour, and the longest time with none. Breathing is none.

**Bars.** The PM's, 30 Dec 2026, 23:15: more than 40 thoughts in any hour with nobody there, or one look round after another, is said at once. Mine, before any run: no dance · a look round at
most every ten minutes in the middle · of the thoughts a look began, at most half at a place met in the ten minutes before · **not a thing:** no half hour without one move while it isn't asleep;
**not a machine:** at most 20 moves an hour with nobody there."""
import argparse, bisect, collections, glob, gzip, json, math, os, re, statistics, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

JOINTS, PROGRESS, WORLD = "body/joint_states", "act/progress", "world/state"
nobody.WANTED += (JOINTS, PROGRESS, WORLD)
HEAD, HOUR, MOST, AFTER_S, SAME_DEG, MOVE_DEG, STEP_S, AGAIN_S = ("head_pitch", "head_roll", "base_yaw"), 3600, 40, 180, 3.0, 5.0, 10.0, 600
ROUND, DANCE = re.compile(r"scan|a?round|peek|search", re.I), re.compile(r"danc|529|groov|boogie", re.I)
LINE = re.compile(r"^- *([a-z_ ]+?) *: *([^\n]*)", re.M)
NAMED = ("act", "look", "light", "body", "skill")
SAID = re.compile(r"^\W*(changed|thing|who|doing|seen)\W*:\s*(.*)$", re.I)
SOMEBODY = re.compile(r"\b(?:somebody|someone|persons?|people|man|men|woman|women|they|he|she|him|her|his|their|hands?|arms?|face|hair)\b", re.I)
NOBODY = re.compile(r"\b(?:nobody|no one|no-one|no (?:\w+ )?(?:person|people|one|hands?|face)|without (?:a |any )?(?:person|people|anybody|anyone)|empty of people)\b", re.I)


def of(row, *path):
    for one in path:
        row = row.get(one) if isinstance(row, dict) else None
    return row


def day_rows(folder):
    names = nobody.once(glob.glob(os.path.join(folder, "day.*.jsonl*")))
    if not names:
        raise SystemExit(f"NO RESULT: no day.*.jsonl in {os.path.basename(folder.rstrip('/'))}")
    for name in names:
        # The lamp's own are packed, though they are called .jsonl (Pipeline, 30 Dec): by the bytes and not by the name.
        with nobody.opened(name) as lines:
            for line in lines:
                if '"stream"' not in line:
                    continue
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                if row.get("by") == "stream" and isinstance(row.get("at_ms"), int):
                    yield row


def deeds(text):
    """[(kind, our name of it or nothing)] that an answer asks for. A remark's words are never kept."""
    out = []
    for kind, what in LINE.findall((text or "").split("actions:")[-1]) if "actions:" in (text or "") else ():
        kind = kind.strip().replace(" ", "_")
        name = re.match(r"[a-z0-9_.-]+(?: (?:a?round|left|right|up|down|home))?", what.strip().lower())
        if kind != "none":
            out.append((kind, name[0] if name and kind in NAMED else ""))
    return out


small = []  # The questions of one line that the last `thoughts` came by, which are none: (when, what for).


def look_said(text):
    """What a small look's answer names, by its own form: (its word for a thing, its word for somebody, whether a person is in what it wrote down)."""
    said = {label.lower(): rest.strip() for label, rest in (found.groups() for found in map(SAID.match, (text or "").splitlines()) if found)}
    if said.get("changed", "").lower().startswith("no"):
        return "", "", None
    word = lambda label, form: next((one for one in form if re.match(rf"\W*{one}\b", said.get(label, ""), re.I)), "")  # noqa: E731
    seen = said.get("seen")
    return word("thing", ("new", "gone", "moved", "changed")), word("who", ("came", "left")), None if not seen else bool(SOMEBODY.search(NOBODY.sub("", seen)))


def since(row, which=min):
    """When the older of a look's two pictures was taken, by the wall; with `max` the newer."""
    pictures = of(row, "facts", "pictures")
    if isinstance(pictures, list) and len(pictures) > 1 and isinstance(row.get("at_us"), int):
        return row["at_ms"] / 1000 - (row["at_us"] - which(pictures)) / 1e6
    return None


def held(told, first, last):
    """What `world/state` held of `here.someone` from `first` to `last`; `told`: [(when, it)], by time."""
    n = max(0, bisect.bisect_right(told, (first, 2)) - 1)
    inside = [one for one in told[n:bisect.bisect_right(told, (last, 2))]]
    if any(it == 1 for _, it in inside):
        return "somebody here"
    times = [first, *(max(at, first) for at, _ in inside), last]
    if not inside or inside[0][0] > first or any(it == -1 for _, it in inside) or any(b - a > nobody.GAP_S for a, b in zip(times, times[1:])):
        return "not known"
    return "nobody all along"


def thoughts(folder, inside):
    worlds, asked, found, looks = {}, {}, [], []
    small.clear()
    for row in day_rows(folder):
        what, name, at = row.get("what"), row.get("id"), row["at_ms"] / 1000
        if what == "facts":
            world = of(row, "words", "world")
            worlds[name] = of(json.loads(world) if isinstance(world, str) else world, "here", "someone")
        elif what == "asked" and of(row, "facts", "round") in (1, None) and inside(at):
            if of(row, "facts", "cause") == "look":
                asked[name] = one = {"at": at, "beside": row["facts"].get("new") == "another", "said": None, "since": since(row), "newer": since(row, max)}
                looks.append(one)
                continue
            if of(row, "facts", "cause") not in ("clock", "change"):
                small.append((at, of(row, "facts", "cause") or "?"))
                continue
            asked[name] = one = {"at": at, "new": row["facts"]["new"], "events": row["facts"].get("events") or [], "someone": worlds.pop(name, None), "does": None, "took": None}
            found.append(one)
        elif what == "answered" and name in asked and of(row, "facts", "ended") == "whole" and "said" in asked[name]:
            asked[name]["said"] = look_said(of(row, "words", "text"))
        elif what == "answered" and name in asked and of(row, "facts", "ended") == "whole":
            asked[name].update(does=deeds(of(row, "words", "text")), took=at - asked[name]["at"])
    return sorted(found, key=lambda one: one["at"]), sorted(looks, key=lambda one: one["at"])


def most_in(times, long):
    """The most of `times` in any stretch of so many seconds, and when that began."""
    return max(((bisect.bisect_right(times, at + long) - n, at) for n, at in enumerate(times)), default=(0, None))


class Body:
    def __init__(self):
        self.world = []
        self.at, self.pose, self.moves, self.acts, self.read, self.kept = [], [], [], {}, 0.0, collections.deque()

    def take(self, at, topic, body):
        if topic == WORLD:
            self.world.append((at, {True: 1, False: 0}.get((body.get("here") or {}).get("someone"), -1)))
            return
        if topic == PROGRESS:
            self.acts.setdefault(body.get("id"), (at, body.get("what"), body.get("asked_by")))
            return
        pose = {name: math.degrees(is_) for name, is_ in zip(body["name"], body["position"])}
        if self.at and at - self.at[-1] <= nobody.GAP_S:
            self.read += at - self.at[-1]
        self.at.append(at), self.pose.append(pose), self.kept.append((at, pose))
        while at - self.kept[0][0] > STEP_S:
            self.kept.popleft()
        if any(abs(pose[name] - old.get(name, pose[name])) >= MOVE_DEG for _, old in list(self.kept)[::5] for name in pose):
            if self.moves and at - self.moves[-1][1] <= 2.0:
                self.moves[-1][1] = at
            else:
                self.moves.append([at, at])

    def stood(self, at):
        n = bisect.bisect_right(self.at, at) - 1
        return self.pose[n] if n >= 0 and at - self.at[n] <= 5 else None


def places(found, body):
    """For each thought whose pose is known: (thought, seconds since one stood at the same place, or None)."""
    seen, out = [], []
    for one in found:
        pose = body.stood(one["at"])
        if pose is None or any(name not in pose for name in HEAD):
            continue
        same = [at for at, old in seen if all(abs(pose[name] - old[name]) <= SAME_DEG for name in HEAD)]
        out.append((one, one["at"] - same[-1] if same else None))
        seen.append((one["at"], pose))
    return out


def show(found, looks, body, first, last, empty):
    say = lambda held: "held" if held else "MISSED"  # noqa: E731
    clock, hours = nobody.clock, (last - first) / HOUR
    alone = [one for one in found if empty or one["someone"] is False]
    print(f"{clock(first)} to {clock(last)}, {hours:.2f} h; {len(found)} thoughts, {len(alone)} with nobody there{' (the room is known to be empty)' if empty else ''}; it believed in company at {sum(one['someone'] is True for one in found)}; small looks asked {len(looks)}")
    most, when = most_in([one["at"] for one in alone], HOUR)
    out = {"most": most <= MOST and (hours >= 1 or len(alone) / hours <= MOST)}
    print(f"**thoughts with nobody there: {len(alone) / hours:.0f} an hour, the most in {'one hour' if hours >= 1 else 'these minutes'} {most}{f' from {clock(when)}' if when else ''}; bar {MOST}: {say(out['most'])}**")
    tens = collections.Counter(int((one["at"] - first) // 600) for one in alone)
    print("questions of one line beside them, no thoughts: " + (", ".join(f"{name} {n}" for name, n in collections.Counter(what for _, what in small).most_common()) or "none"))
    print("in each ten minutes: " + " ".join(str(tens[n]) for n in range(math.ceil((last - first) / 600))) + "\n")
    print("| what began it | thoughts | that asked for something | acts, looks | lights | remarks | skills |\n|---|---:|---:|---:|---:|---:|---:|")
    kinds = collections.defaultdict(list)
    for one in alone:
        kinds["event: " + ", ".join(sorted(set(one["events"]))) if one["new"] == "event" and one["events"] else one["new"]].append(one)
    for name, those in sorted(kinds.items(), key=lambda row: -len(row[1])):
        does = [deed for one in those for deed in one["does"] or ()]
        count = lambda *which: sum(kind in which for kind, _ in does)  # noqa: E731,B023
        print(f"| {name} | {len(those)} | {sum(bool(one['does']) for one in those)} | {count('act', 'body', 'look')} | {count('light')} | {count('talk', 'say', 'remark', 'when_they_turn_to_me')} | {count('skill', 'task', 'web_search')} |")
    took = [one["took"] for one in alone if one["took"] is not None]
    print(f"\nnot whole: {sum(one['does'] is None for one in alone)}; took {statistics.median(took) if took else 0:.1f} s in the middle")
    named = collections.Counter(f"{kind}: {name}" if name else kind for one in alone for kind, name in one["does"] or ())
    print("asked for: " + (", ".join(f"{name} {n}" for name, n in named.most_common(25)) or "nothing"))
    if body.acts:
        inside = [act for act in body.acts.values() if first <= act[0] <= last]
        done = collections.Counter(f"{what} ({by})" for _, what, by in inside)
        print("really begun, by who asked: " + (", ".join(f"{name} {n}" for name, n in done.most_common(25)) or "nothing"))
        rounds, dances = sorted(at for at, what, _ in inside if ROUND.search(what or "")), [what for _, what, _ in inside if DANCE.search(what or "")]
    else:
        rounds = [one["at"] for one in alone for kind, name in one["does"] or () if kind in ("act", "look", "body") and ROUND.search(name)]
        dances = [name for one in alone for _, name in one["does"] or () if DANCE.search(name)]
    whole = [one["said"] for one in looks if one["said"]]
    beside = [one["said"] for one in looks if one["said"] and one["beside"]]
    finds = [said for said in beside if said[0] or said[1]]
    wrote = [said[2] for said in whole if said[2] is not None]
    by = collections.Counter(word for said in finds for word in said[:2] if word)
    print(f"\n**small looks: {len(looks)}, {len(looks) / hours:.0f} an hour, {len(whole)} whole; {len(beside)} had an older picture beside them, {len(finds)} of these found something** ({', '.join(f'{word} {n}' for word, n in by.most_common()) or 'nothing'}); "
          f"**a person written into {sum(wrote)} of {len(wrote)}{'. The room was empty: each of these is wrong' if empty else ''}**; thoughts begun by `looked`: {sum(one['new'] == 'looked' for one in alone)}")
    if body.world:
        parted = collections.Counter(held(body.world, one["since"], one["at"]) if one["since"] else "not known" for one in looks if one["said"] and one["beside"] and (one["said"][0] or one["said"][1]))
        print("the finds, by what the lamp held since the older picture: " + (", ".join(f"{name} {n}" for name, n in parted.most_common()) or "none"))
    gaps = [b - a for a, b in zip(rounds, rounds[1:])]
    out["rounds"], out["dances"] = not any(gap <= AFTER_S for gap in gaps) and (not gaps or statistics.median(gaps) >= 600), not dances
    print(f"\n**looks round: {len(rounds)}, {sum(gap <= AFTER_S for gap in gaps)} within three minutes of the one before, {f'{statistics.median(gaps) / 60:.0f} min apart in the middle' if gaps else 'no two'}: {say(out['rounds'])}; dances {len(dances)}: {say(out['dances'])}**")
    if not body.at:
        print("no `body/joint_states`: nothing said about places and moves")
        return out
    where = places(alone, body)
    looked = [since for one, since in where if one["new"] in ("looked", "a look", "place", "a place")]
    again = [since for _, since in where if since is not None]
    soon = sum(since is not None and since <= AGAIN_S for since in looked)
    out["places"] = soon * 2 <= len(looked)
    print(f"**places: {len(where)} thoughts at {len(where) - len(again)} places; {sum(since <= AGAIN_S for since in again)} at one met in the ten minutes before; of the {len(looked)} that a look began {soon}: {say(out['places'])}**")
    moves = [one for one in body.moves if first <= one[0] <= last]
    edges = [first, *(at for one in moves for at in one), last]
    still = max(((b - a, a) for a, b in zip(edges[::2], edges[1::2])), default=(0, first))
    each = len(moves) / (body.read / HOUR) if body.read else 0
    out["thing"], out["machine"] = still[0] < 1800, each <= 20
    print(f"**moves of 5 degrees and more: {len(moves)}, {each:.0f} an hour, bar 20: {say(out['machine'])}; the longest without one {still[0] / 60:.0f} min from {clock(still[1])}, bar 30: {say(out['thing'])}** *(asleep, that's as it should be)*; joints read for {body.read / 60:.0f} min")
    return out


def test():
    began = 1_798_654_500.0  # 31 Dec, 01:15
    rows, body = [], Body()

    def think(at, new, text, events=(), someone=False, n=[0]):
        n[0] += 1
        head = {"by": "stream", "id": f"s-{n[0]}"}
        rows.extend([{**head, "what": "facts", "at_ms": int(at * 1000), "facts": {}, "words": {"world": {"here": {"someone": someone}}}},
                     {**head, "what": "asked", "at_ms": int(at * 1000), "facts": {"round": 1, "cause": "change", "new": new, "events": list(events)}, "words": {}},
                     {**head, "what": "answered", "at_ms": int(at * 1000) + 2000, "facts": {"round": 1, "ended": "whole"}, "words": {"text": text}}])

    assert deeds("seeing: x\nactions:\n- act: scanning\n- talk: Oh, a secret\n- look: left\n- light: warm {}") == [("act", "scanning"), ("talk", ""), ("look", "left"), ("light", "warm")]
    assert deeds("actions: none") == [] and deeds("- act: nod") == []
    for n in range(30):  # A calm two hours: a thought each four minutes, a glance with each fifth, the base turned a little further each time.
        think(began + 240 * n, "looks up", "actions:\n- look: left" if n % 5 == 0 else "actions: none")
    think(began + 100, "event", "actions: none", ["sudden_sound"], True)
    calm = [(float(n), 0) for n in range(100)]
    assert held(calm, 10.0, 50.0) == "nobody all along" and held(sorted([*calm, (30.5, 1)]), 10.0, 50.0) == "somebody here"
    assert held(sorted([*calm, (30.5, -1)]), 10.0, 50.0) == held(calm[:20] + calm[40:], 10.0, 50.0) == held([], 1.0, 2.0) == held(calm, 90.0, 120.0) == "not known"
    assert abs(since({"at_ms": 100_000, "at_us": 50_000_000, "facts": {"pictures": [40_000_000, 49_000_000]}}) - 90) < 1e-6 and since({"at_ms": 1, "at_us": 1, "facts": {"pictures": [1]}}) is None
    said = ("changed: no", "changed: yes\nthing: moved, a secret\nwho: no\nseen: A desk, nobody there.", "changed: yes\nthing: no\nwho: came, a secret\nseen: Somebody at the desk.", "seen: A desk with no person at it.")
    for n, text in enumerate(said):
        head = {"by": "stream", "id": f"l-{n}-look", "at_ms": int((began + 5 + n) * 1000)}
        rows += [{**head, "what": "asked", "facts": {"round": 1, "cause": "look", "new": "never seen" if n == 3 else "another", "events": []}, "words": {}},
                 {**head, "what": "answered", "facts": {"round": 1, "ended": "whole"}, "words": {"text": text}}]
    rows += [{"by": "stream", "id": f"f-{n}", "what": "asked", "at_ms": int((began + 9 + n) * 1000), "facts": {"round": 1, "cause": "a skill", "new": "a skill", "events": []}, "words": {}} for n in range(50)]
    turned = lambda t: 10.0 * (t // 1200)  # noqa: E731
    for t in range(0, 7200):
        body.take(began + t, JOINTS, {"name": [*HEAD, "shoulder"], "position": [0.0, 0.0, math.radians(turned(t)), 0.0]})
    body.take(began + 50, PROGRESS, {"id": "a", "what": "move.nod", "asked_by": "thought"})
    with tempfile.TemporaryDirectory() as folder:
        with gzip.open(os.path.join(folder, "day.2026-12-31.jsonl"), "wt") as file:  # Packed, as the lamp's own.
            file.write("".join(json.dumps(row) + "\n" for row in rows) + '{"by": "stream" broken\n')
        found, looks = thoughts(folder, lambda at: began <= at < began + 7200)
    assert (len(found), len(looks), len(small)) == (31, 4, 50) and sum(one["someone"] is False for one in found) == 30
    assert [one["said"] for one in looks] == [("", "", None), ("moved", "", False), ("", "came", True), ("", "", False)], looks
    assert all(show(found, looks, body, began, began + 7200, False).values())
    assert [since is None for _, since in places(found, body)].count(True) == 6
    # A lamp that scans every minute, back and forth between two places, begun by its own looks: each bar must fall but for the thing's.
    busy, wild = [{"at": began + 60 * n, "new": "looked", "events": [], "someone": False, "does": [("act", "scanning")], "took": 2.0} for n in range(120)], Body()
    for t in range(0, 7200):
        wild.take(began + t, JOINTS, {"name": list(HEAD), "position": [0.0, 0.0, math.radians(20.0 * (t // 60 % 2))]})
    for n in range(120):
        wild.take(began + 60 * n, PROGRESS, {"id": n, "what": "move.scanning" if n else "move.dance_529", "asked_by": "thought"})
    got = show(busy, [], wild, began, began + 7200, False)
    assert got == {"most": False, "rounds": False, "dances": False, "places": False, "thing": True, "machine": False}, got
    # In half an hour 25 are as many as 50 in a whole one.
    assert show(busy[:25], [], Body(), began, began + 1800, False)["most"] is False and show(busy[:15], [], Body(), began, began + 1800, False)["most"] is True
    dead = Body()
    for t in range(0, 7200):
        dead.take(began + t, JOINTS, {"name": list(HEAD), "position": [0.0, 0.0, 0.0]})
    assert show(found, looks, dead, began, began + 7200, True)["thing"] is False
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--day")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--empty", action="store_true")
    args.add_argument("--test", action="store_true")
    said = args.parse_args()
    if said.test:
        return test()
    if not (said.day and said.first and said.last):
        args.error("--day, --from and --to, please")
    a, z = nobody.seconds(said.first), nobody.seconds(said.last)
    found, looks = thoughts(said.day, lambda at: a <= (at + 7 * 3600) % 86400 < z)
    body = Body()
    told = [(at, n, topic, what) for name in nobody.each_file(said.files) for n, (at, topic, what) in enumerate(nobody.messages(name))
            if topic in (JOINTS, PROGRESS, WORLD) and a - (1800 if topic == WORLD else 0) <= (at + 7 * 3600) % 86400 < z]
    for at, _, topic, what in sorted(told, key=lambda row: row[:2]):
        body.take(at, topic, what)
    if not found:
        return "NO RESULT: no thought in the day's record between these times. A lamp that thinks nothing would look the same: is it the right folder, and the right day?"
    if said.files and not body.at:
        return "NO RESULT: no body/joint_states between these times"
    known = [one["at"] for one in found] + body.at
    day = max(known) - (max(known) + 7 * 3600) % 86400
    if min(known) < day:
        return "NO RESULT: more than one day in it; give the folder or the files of the one night"
    # Up to now, if the hour is still going on.
    show(found, looks, body, day + a, min(day + z, max(known)) if max(known) - day < z - 120 else day + z, said.empty)


if __name__ == "__main__":
    sys.exit(main())
