"""The lamp moves and nobody asked for it. What was the *body* doing by itself just then? (D5 on #13196, 30 December: 19 moves in an hour alone, 8 with no asker.)

    python3 -B -I by_itself.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--empty] [--all]
    python3 -B -I by_itself.py FILE... --tries [--from ...] [--to ...] [--empty]     the tries alone: which joint, how often, and what its goal did around some of them
    python3 -B -I by_itself.py --test

FILE as for `nobody.py`, with `body/joint_states`, `body/posture`, `body/now`, `act/progress`, `body/gaze_command`, `world/state`; `act/request`, `hearing/line`,
`call/verdict` and `thought/step` for what came before. No model is asked, nothing is started or written. It prints times, degrees, the lamp's own words for
its acts and nobody's: no word, no id, no name.

- **A move:** one of the five joints turns by 2 degrees a second or more, breaks shorter than 0.6 s in it, and it goes 3 degrees or more
  in all. How big it looks in centimetres is `restless/how_big.py`'s to say, and who asked for an act `restless.py`'s; here it's the body's half.
- **What it was,** the first of these that's true of it:
  1. **getting up, lying down:** the stand went up or down by 5 percent or more. Beside it what the bus had last before it, up to 10 s: that's when, no proof of why
  2. **an act:** `body/now` has an ask, another's move or a reflex in it, or one ended within a second before. By `act/progress`: who asked
  3. **it follows:** in it a gaze had a face or a thing (`body/gaze_command`). *Most of them have nothing: `pai-attention` says one after each look (Moves, 30 Dec)*
  4. **told to stop, and slipped:** the goal of the joint that turned farthest came back by 10 counts or more to where the joint stood
  5. **moved with its goal still:** that joint's goal stayed within a degree. It sank, or something moved it; a hand if `body/hand` says so
  6. **the way home from a look:** its own goal turned, and the last thing it followed was less than 15 s before: 6 s until it lets go, up to 8 for the way
     (Moves). Nobody asked, and still it's the glance's and not the body's
  - **its breath,** before all but 2 to 5: up, down, up, down, four or more in a row in one joint, each beginning within 4 s of the end of the one before, none more than twice as big as the next,
    and its goal went along. In the hour alone of 31 December that was 1,370 times "getting up" and "lying down" (tests-9674): the shoulder went by 4 degrees every 5.2 s, at 3 a second.
    *How many, how far and how often stands below the table: an arm that trembles by its own goals would be found there, and is not judged*
  7. **its own goal turned:** a pose, a shift at rest, a mood. The body's or the feelings', and the bus doesn't say which
- **Somebody there** by `world/state`'s `here`, at its beginning. **`--empty`: the room is known to have been empty,** and all of it counts as nobody there: in the
  hour that this was written for the lamp believed that it had company for 56 of 60 minutes (Light, 30 Dec).
- **Tries nobody sees:** a goal 15 counts or more ahead of a joint that doesn't turn, and *at once,* from one reading to the next, back by 10 or more to where the
  joint stands: told to stop, it had pushed at something. Counted by the hour, as such a push is heard, and since 30 December, evening, there may be more of
  them (a wait that grows, in place of five minutes). *A goal that glides back is its breath: the first version took each breath of a head that hangs a little
  under its goal for one, 684 an hour (tests-9674). Within a quarter of a second a deep breath glides that far, too: the shoulder's and the elbow's goal, 3 to 4 counts a reading, made 1,276 of
  4,343 in the hour alone of 31 December. The other 3,067, the head's, jumped back by 17 at once.*

**Bars, set before any run (30 Dec 2026),** for time with nobody there: of 4, 5 and 7 together at most 2 an hour; tries at most 4 an hour. Getting up is counted
and not judged: whether there was a reason is for whoever has the ears and the eyes. Under half an hour with nobody there: no verdict."""
import argparse, collections, math, os, sys  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

JOINTS, POSTURE, NOW, PROGRESS, GAZE, WORLD = "body/joint_states", "body/posture", "body/now", "act/progress", "body/gaze_command", "world/state"
BEFORE = {"act/request": "an ask", "hearing/line": "a line", "call/verdict": "a verdict on a line", "thought/step": "a thought"}
nobody.WANTED += (JOINTS, POSTURE, NOW, PROGRESS, GAZE, WORLD, *BEFORE)
SPEED, OVER_S, BREAK_S, SIZE, SHARE, AHEAD, BACK, COUNT = 2.0, 0.4, 0.6, 3.0, 5, 15 * 360 / 4096, 10 * 360 / 4096, 360 / 4096
BREATH = "its breath"
BREATHES = ("getting up", "lying down", "the way home from a look", "its own goal turned")
KINDS = ("getting up", "lying down", "an act", "it follows", "told to stop, and slipped", "moved with its goal still", "the way home from a look", "its own goal turned")
OWN, HALF_HOUR, HOME_S, STEP_S = (KINDS[4], KINDS[5], KINDS[7]), 1800, 15.0, 0.25
IN_A_ROW, NEXT_S = 4, 4.0


def breathes(moves):
    """Those that go to and fro in a row are its breath: `moves` with their kind put right."""
    row = []
    for move in [*moves, None]:
        last = row[-1] if row else None
        follows = move and move["kind"] in BREATHES and (last is None or move["joint"] == last["joint"] and move["to"] * last["to"] < 0 and move["at"] - last["at"] - last["s"] <= NEXT_S
                                                        and max(abs(move["to"]), abs(last["to"])) <= 2 * min(abs(move["to"]), abs(last["to"])))
        if not follows:
            for one in row if len(row) >= IN_A_ROW else ():
                one["kind"], one["why"] = BREATH, ""
            row = []
        if move and move["kind"] in BREATHES:
            row.append(move)
    return moves


class Tries:
    """What each joint's goal and place were from 0.5 s before a try to 0.5 s behind it, for some of them, a like number out of each tenth of the time."""

    def __init__(self):
        self.rows, self.open, self.kept, self.of, self.spans = collections.deque(), [], [], collections.Counter(), []

    def take(self, at, joints, tries):
        self.rows.append((at, joints))
        while at - self.rows[0][0] > 0.5:
            self.rows.popleft()
        for one in self.open:
            one["rows"].append((at, joints[one["joint"]]) if one["joint"] in joints else (at, None))
        self.kept += [one for one in self.open if at - one["at"] > 0.5]
        self.open = [one for one in self.open if at - one["at"] <= 0.5]
        for when, name, alone in tries:
            self.of[name] += 1
            self.spans.append((when, name))
            if self.of[name] % 97 == 1:
                self.open.append({"at": when, "joint": name, "rows": [(t, row.get(name)) for t, row in self.rows]})

    def show(self, whole_s):
        print("\n| joint | tries | an hour | between two of them, s: middle |\n|---|---:|---:|---:|")
        for name, n in self.of.most_common():
            times = [at for at, joint in self.spans if joint == name]
            gaps = sorted(b - a for a, b in zip(times, times[1:]))
            print(f"| {name} | {n} | {3600 * n / max(whole_s, 1):.0f} | {gaps[len(gaps) // 2] if gaps else 0:.1f} |")
        step = max(1, len(self.kept) // 12)
        print("\nms from the try: goal, place, in counts from where the joint stood then")
        for one in self.kept[::step][:12]:
            zero = next((row[1] for at, row in one["rows"] if at >= one["at"] and row), 0)
            print(f"{nobody.clock(one['at'])} {one['joint']}: " + "  ".join(f"{1000 * (at - one['at']):+.0f}: {(row[0] - zero) / COUNT:+.0f}, {(row[1] - zero) / COUNT:+.0f}" for at, row in one["rows"] if row))


class Body:
    def __init__(self, empty=False):
        self.empty, self.traces = empty, Tries()
        self.joints, self.moves, self.tries, self.topics = collections.deque(), [], [], collections.Counter()
        self.now, self.last_move, self.here, self.acts, self.before = None, -9.0, None, {}, collections.deque(maxlen=60)
        self.stands, self.gazed, self.hand, self.share, self.ahead = collections.deque(maxlen=400), -9.0, False, None, {}
        self.alone_s, self.whole_s, self.last = 0.0, 0.0, None

    def take(self, at, topic, body):
        self.topics[topic] += 1
        if topic == JOINTS and body.get("commanded"):
            self.turn(at, {n: (math.degrees(g), math.degrees(p)) for n, g, p in zip(body["name"], body["commanded"], body["position"])})
        elif topic == POSTURE:
            self.stands.append((at, body["share"], body["stand"]))
        elif topic == NOW:
            plays = body.get("ask") and ("ask", body["ask"]) or body.get("other") and ("other", None) or body.get("reflex") and ("reflex", body["reflex"]) or None
            if plays:
                self.now, self.last_move = plays, at
            elif self.now:
                self.now, self.last_move = None, at
                self.was = plays
            if plays:
                self.was = plays
        elif topic == PROGRESS:
            who = body.get("asked_by") or (body.get("from") if isinstance(body.get("from"), str) else None) or "?"
            self.acts[body.get("id")] = f"{body.get('what')} ({who})"
        elif topic == GAZE:
            if body.get("thing") or body.get("face") and not body.get("let_go"):
                self.gazed = at
        elif topic == nobody.HAND:
            self.hand = bool(body.get("pushed"))
        elif topic == WORLD:
            here = (body.get("here") or {}).get("someone")
            if here is not None and self.here is not None and here != self.here:
                self.before.append((at, "somebody is there" if here else "nobody is there any more"))
            self.here = here if here is not None else self.here
        if topic in BEFORE:
            self.before.append((at, BEFORE[topic]))

    def alone(self):
        return self.empty or self.here is False

    def turn(self, at, joints):
        if self.last is not None and at - self.last <= 1.0:
            self.whole_s += at - self.last
            self.alone_s += (at - self.last) * (self.alone())
        elif self.last is not None:
            self.joints.clear()
        self.last = at
        self.joints.append((at, joints))
        while at - self.joints[0][0] > OVER_S:
            self.joints.popleft()
        first_at, first = self.joints[0]
        tried = len(self.tries)
        fast = [n for n in joints if n in first and at - first_at >= OVER_S / 2 and abs(joints[n][1] - first[n][1]) >= SPEED * (at - first_at)]
        for n, (goal, is_) in joints.items():
            before = [row[n] for when, row in list(self.joints)[-2:-1] if at - when <= STEP_S and n in row]
            came = any(abs(g - p) >= AHEAD and abs(goal - g) >= BACK and abs(goal - is_) <= AHEAD / 2 and abs(is_ - p) <= 6 * COUNT for g, p in before)
            if came and at - self.ahead.get(n, -9.0) > 1.0:
                self.tries.append((at, n, self.alone()))
                self.ahead[n] = at
        self.traces.take(at, joints, self.tries[tried:])
        move = self.moves[-1] if self.moves and at - self.moves[-1]["till"] <= BREAK_S else None
        if fast and move is None:
            move = {"at": first_at, "till": at, "rows": list(self.joints), "alone": self.alone(), "plays": None, "gaze": False, "home": first_at - self.gazed <= HOME_S, "hand": False, "here": self.here,
                    "before": [what for when, what in self.before if first_at - 10 <= when <= first_at][-1:]}
            self.moves.append(move)
        if move is not None:
            if fast:
                move["till"] = at
            if not move["rows"] or move["rows"][-1][0] != at:
                move["rows"].append((at, joints))
            if self.now or at - self.last_move <= 1.0 and getattr(self, "was", None):
                move["plays"] = move["plays"] or self.now or self.was
            move["gaze"] |= at - self.gazed <= 0.5
            move["hand"] |= self.hand
            shares = [share for when, share, _ in self.stands if move["at"] - 0.3 <= when <= at]
            if shares:
                move["share"] = (shares[0], shares[-1])

    def done(self):
        out = []
        for move in self.moves:
            rows = [row for row in move["rows"] if row[0] <= move["till"]]
            went = {n: max(r[1][n][1] for r in rows if n in r[1]) - min(r[1][n][1] for r in rows if n in r[1]) for n in rows[0][1]}
            most = max(went, key=went.get)
            if went[most] < SIZE:
                continue
            pairs = [r[1][most] for r in rows if most in r[1]]
            goals = [g for g, _ in pairs]
            back = any(abs(g - p) >= AHEAD and abs(h - g) >= BACK and min(abs(h - p), abs(h - q)) <= BACK for (g, p), (h, q) in zip(pairs, pairs[1:]))
            up = move.get("share", (0, 0))
            if up[1] - up[0] >= SHARE:
                kind, why = KINDS[0], (move["before"] or ["nothing in 10 s before"])[0]
            elif up[0] - up[1] >= SHARE:
                kind, why = KINDS[1], (move["before"] or ["nothing in 10 s before"])[0]
            elif move["plays"]:
                sort, name = move["plays"]
                kind, why = KINDS[2], self.acts.get(name, "an ask nobody told of") if sort == "ask" else f"reflex {name}" if sort == "reflex" else "another's move"
            elif move["gaze"]:
                kind, why = KINDS[3], ""
            elif back:
                kind, why = KINDS[4], ""
            elif max(goals) - min(goals) <= 1.0:
                kind, why = KINDS[5], "a hand, by the arm" if move["hand"] else ""
            elif move["home"]:
                kind, why = KINDS[6], ""
            else:
                kind, why = KINDS[7], ""
            out.append({"at": move["at"], "s": move["till"] - move["at"], "joint": most, "deg": went[most], "to": pairs[-1][1] - pairs[0][1], "kind": kind, "why": why, "alone": move["alone"]})
        return breathes(out)


def show(body, every=False):
    moves = body.done()
    print("read: " + ", ".join(f"{topic} {body.topics[topic]}" for topic in (JOINTS, POSTURE, NOW, PROGRESS, GAZE, WORLD)))
    print(f"{body.whole_s / 60:.0f} minutes, {body.alone_s / 60:.0f} of them with nobody there")
    table = collections.Counter((move["kind"], move["alone"]) for move in moves)
    print("\n| what it was | nobody there | an hour | somebody there |\n|---|---:|---:|---:|")
    for kind in KINDS:
        print(f"| {kind} | {table[kind, True]} | {3600 * table[kind, True] / max(body.alone_s, 1):.1f} | {table[kind, False]} |")
    breath = [move for move in moves if move["kind"] == BREATH]
    if breath:
        middle = lambda row: sorted(row)[len(row) // 2]  # noqa: E731
        every_s = [b["at"] - a["at"] for a, b in zip(breath, breath[2:]) if b["at"] - a["at"] <= 4 * NEXT_S]
        print(f"| *{BREATH}: {', '.join(f'{joint} {n}' for joint, n in collections.Counter(one['joint'] for one in breath).most_common())}; {middle([one['deg'] for one in breath]):.1f} degrees, once in "
              f"{middle(every_s):.1f} s* | {table[BREATH, True]} | {3600 * table[BREATH, True] / max(body.alone_s, 1):.1f} | {table[BREATH, False]} |")
    alone = [one for one in body.tries if one[2]]
    print(f"| *tries at a stop, nobody sees them* | {len(alone)} | {3600 * len(alone) / max(body.alone_s, 1):.1f} | {len(body.tries) - len(alone)} |")
    whys = collections.Counter((move["kind"], move["why"]) for move in moves if move["alone"] and move["why"])
    print("\nnobody there, by what stood beside it: " + ("; ".join(f"{kind}, {why}: {n}" for (kind, why), n in whys.most_common(20)) or "nothing"))
    print("\n| at | s | joint | degrees | what it was | beside it |\n|---|---:|---|---:|---|---|")
    for move in moves:
        if (every or move["alone"]) and move["kind"] != BREATH:
            print(f"| {nobody.clock(move['at'])} | {move['s']:.1f} | {move['joint']} | {move['deg']:.0f} | {move['kind']} | {move['why']} |")
    if body.alone_s < HALF_HOUR:
        print("\nunder half an hour with nobody there: no verdict")
        return None
    own = 3600 * sum(table[kind, True] for kind in OWN) / body.alone_s
    tries = 3600 * len(alone) / body.alone_s
    print(f"\nnobody there, by the body itself {own:.1f} an hour, bar 2: {'held' if own <= 2 else 'MISSED'}; tries {tries:.1f} an hour, bar 4: {'held' if tries <= 4 else 'MISSED'}")
    return own <= 2, tries <= 4


def test():
    rad = math.radians
    body, told = Body(), []
    say = lambda at, topic, what: told.append((at, topic, what))  # noqa: E731
    say(0.0, WORLD, {"here": {"someone": False}}), say(3300.0, WORLD, {"here": {"someone": True}})

    def course(t):
        """Goal and position of the shoulder and the roll, and the share of the stand."""
        shoulder = min(max((t - 100) * 10, 0), 30) - min(max((t - 200) * 10, 0), 30)  # Up at 100, down at 200.
        roll = [0.0, 0.0]
        if 300 <= t < 302:  # An act.
            roll = [5 * math.sin((t - 300) * math.pi), 5 * math.sin((t - 300) * math.pi)]
        if 400 <= t < 400.6:  # It sticks, is told to stop, and slips.
            roll = [(t - 400) * 12, 0.0]
        elif 400.6 <= t < 500:
            roll = [0.0, min((t - 400.6) * 20, 4.0)]
        if 500 <= t < 600:  # It sinks: its goal stands still.
            roll = [0.0 if t < 510 else -4.0, max(4 - (t - 500) * 4, -4)]
        if 600 <= t < 700:
            roll = [min(-4 + (t - 600) * 5, 3), min(-4 + (t - 600) * 5, 3)]  # A pose of its own.
        if 1000 <= t < 1100:
            there = min(max((t - 1000.4) * 10, 0), 9) - min(max((t - 1010) * 5, 0), 9)
            roll = [3.0 + there, 3.0 + there]
        elif t >= 700:
            roll = [3.0 + (3 if 800 <= t < 801 or 900 <= t < 901 else 0), 3.0]  # Two tries that nobody sees.
            if 1200 <= t < 3000:  # It hangs a little under its goal, and breathes.
                roll = [3.0 + 1.3 + 0.8 * math.sin(t * 1.2), 3.0]
        return shoulder, roll

    for n in range(int(3600 * 12)):
        t = n / 12
        if 60 < t < 3000 and not any(a - 2 <= t <= a + 12 for a in (100, 200, 300, 400, 500, 600, 700, 800, 900, 1000, 1010)) and not 1200 <= t < 1500:
            if n % 6:
                continue
        shoulder, roll = course(t)
        say(t, JOINTS, {"name": ["shoulder", "head_roll"], "commanded": [rad(shoulder), rad(roll[0])], "position": [rad(shoulder), rad(roll[1])]})
        if n % 12 == 0 or 100 <= t <= 104 or 200 <= t <= 204:
            say(t, POSTURE, {"share": round(shoulder / 30 * 100), "stand": "standing"})
            say(t, NOW, {"ask": "a1" if 300 <= t < 302 else None})
    # Most gazes have nothing to follow; at 700 one has a thing, the head goes there, and home by itself some seconds later.
    for t in range(0, 3000):
        say(t + 0.05, GAZE, {"face": None, "thing": None} if t % 2 else {"face": {"track": "f"}, "let_go": True})
    say(1000.5, GAZE, {"thing": {"x": 1}}), say(1000.9, GAZE, {"thing": {"x": 1}})
    say(96.0, "hearing/line", {}), say(299.9, PROGRESS, {"id": "a1", "what": "move.nod", "asked_by": "thought"}), say(299.95, NOW, {"ask": "a1"})
    for at, topic, what in sorted(told, key=lambda row: row[0]):
        body.take(1_798_474_000 + at, topic, what)
    moves = body.done()
    assert [(round(move["at"] - 1_798_474_000), move["kind"]) for move in moves] == [
        (100, "getting up"), (200, "lying down"), (300, "an act"), (400, "told to stop, and slipped"), (500, "moved with its goal still"), (600, "its own goal turned"),
        (1000, "it follows"), (1010, "the way home from a look")], [
            (round(move["at"] - 1_798_474_000, 1), move["kind"], move["why"]) for move in moves]
    assert moves[0]["why"] == "a line" and moves[1]["why"] == "nothing in 10 s before" and moves[2]["why"] == "move.nod (thought)", moves
    assert [round(at - 1_798_474_000) for at, *_ in body.tries] == [510, 801, 901], body.tries  # The goal taken back behind the sinking, and the two; no breath.
    assert show(body) == (False, True)
    body.traces.show(body.whole_s)
    assert body.traces.of == {"head_roll": 3} and [round(one["at"] - 1_798_474_000) for one in body.traces.kept] == [510], body.traces.kept
    assert min(at for at, _ in body.traces.kept[0]["rows"]) < body.traces.kept[0]["at"] - 0.4 < body.traces.kept[0]["at"] + 0.4 < max(at for at, _ in body.traces.kept[0]["rows"])
    company = [(at, topic, {"here": {"someone": True}} if topic == WORLD else what) for at, topic, what in told]
    for empty, alone in ((False, 0), (True, 8)):  # It believes that it has company, and the room is known to be empty.
        body = Body(empty)
        for at, topic, what in sorted(company, key=lambda row: row[0]):
            body.take(1_798_474_000 + at, topic, what)
        assert sum(move["alone"] for move in body.done()) == alone and (body.alone_s > 3000) == empty
    test_breath()
    print("ok")


def test_breath():
    """The hour of 31 December: the shoulder breathes by 4 degrees in 5.2 s. In it it gets up once, and once it nods to and fro by an act; two turns of its own are no breath."""
    rad, t0 = math.radians, 1_798_474_000

    def seen(course, acts=()):
        body = Body(True)
        for n in range(12 * 400):
            t = n / 12
            goal, is_ = course(t)
            if n % 12 == 0:
                body.take(t0 + t, NOW, {"ask": "a" if any(a <= t < z for a, z in acts) else None})
                body.take(t0 + t, POSTURE, {"share": round(50 + 2 * is_), "stand": "standing"})
            body.take(t0 + t, JOINTS, {"name": ["shoulder"], "commanded": [rad(goal)], "position": [rad(is_)]})
        return body
    breath = lambda t: 2.1 * math.sin(2 * math.pi * t / 5.2)  # noqa: E731
    up = lambda t: min(max((t - 200) * 10, 0), 25)  # noqa: E731
    kinds = lambda body: collections.Counter(move["kind"] for move in body.done())  # noqa: E731
    calm = seen(lambda t: (1.6 * breath(t), breath(t)))
    assert set(kinds(calm)) == {BREATH} and 145 <= kinds(calm)[BREATH] <= 156, kinds(calm)
    show(calm)
    # By the traces of that hour (0916-t-by-itself-0500-0600-31dec-tries): the shoulder hangs 25 counts and more behind its goal as that turns, stands still while it glides past, and follows. No try. And the
    # head's roll: its goal goes out to 17 counts, the joint stands, and after 1.5 s the goal is back at the joint. Each a try.
    late = [0.0]

    def hangs(t):
        goal = 3.4 * math.sin(2 * math.pi * t / 5.2)
        late[0] = min(max(late[0], goal - 2.6), goal + 0.0)
        return goal, late[0]
    glides = seen(hangs)
    assert not glides.tries, len(glides.tries)
    jumps = seen(lambda t: (17 * COUNT * math.sin(math.pi / 2 * (t % 1.6) / 1.5) if t % 1.6 < 1.5 else 0.0, 0.0))
    assert 245 <= len(jumps.tries) <= 251, len(jumps.tries)
    risen = kinds(seen(lambda t: (breath(t) + up(t), breath(t) + up(t))))
    assert risen["getting up"] == 1 and set(risen) == {BREATH, "getting up"} and risen[BREATH] >= 140, risen
    # Of its own, once there and back; and an act that goes to and fro.
    turned = kinds(seen(lambda t: (5 * (100 <= t < 130),) * 2))
    assert BREATH not in turned and sum(turned.values()) == 2, turned
    nods = kinds(seen(lambda t: (4 * math.sin(2 * math.pi * t / 4) * (100 <= t < 120),) * 2, acts=[(99, 121)]))
    assert BREATH not in nods, nods
    # Its goal stands still and the arm swings: that's no breath.
    shaken = kinds(seen(lambda t: (0.0, breath(t))))
    assert BREATH not in shaken, shaken


if __name__ == "__main__":
    args = argparse.ArgumentParser()
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--all", action="store_true", help="also the moves with somebody there")
    args.add_argument("--empty", action="store_true", help="the room is known to have been empty, whatever the lamp believed")
    args.add_argument("--tries", action="store_true", help="the tries at a stop alone, with what the goal did around some of them")
    args.add_argument("--test", action="store_true")
    said = args.parse_args()
    if said.test:
        sys.exit(test())
    seen = Body(said.empty)
    for when, on, what in nobody.rows(said.files, said.first, said.last):
        if on is not None and isinstance(what, dict):
            seen.take(when, on, what)
    if said.tries:
        print(f"{seen.whole_s / 60:.0f} minutes, joint states {seen.topics[JOINTS] / max(seen.whole_s, 1):.1f} a second")
        seen.traces.show(seen.whole_s)
    else:
        show(seen, said.all)
