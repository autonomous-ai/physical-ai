#!/usr/bin/env python3
"""Does the world tell of the desk what the eyes' own topics tell? Counted over a recording of the lamp's bus, for #13399. Counts only: no name, no picture, no time of day.

    desk_by_record.py RECORDING [--world WORLD]      a file of `pai-bus record-all`, packed (.gz) or not
    pai-world-replay replay RECORDING --whole | desk_by_record.py RECORDING --world -
    desk_by_record.py --test

WORLD: what this train's pai-world would have said in that hour, from `pai-world replay RECORDING --whole`; it counts in place of the recording's own `world/state`. So any past hour will do. Without it, the recording has to be of the train itself.

Nothing is taken from silence: each standing up of the eyes' (`room/stood_up`) has to be found in the world by its own time.
- *told*: within 5 s a `world/state` has it in `signals.stood_up` with the very same time. *Missed*: the world spoke in these seconds and never had it. *Not known*: the world said nothing at all in them; then it counts for neither, and stands beside a HELD: with the eyes' own topic gone, pai-seen would lose it
- *made up*: a standing up in the world that the eyes never told of in this recording
- *the sitting*: at each word of the world's, since when somebody sits, beside the eyes' last `room/activity` (3 s old at most). *Apart*: by more than 2 s, or one of the two has nobody there, for a second or longer: the eyes say it once a second and the world a moment behind them

HELD: three told at least, 60 words of the world's at least in which both have somebody sitting, and nothing missed, made up or apart. Bar set before any run, 1 January 2027.
"""
import argparse, base64, contextlib, gzip, itertools, json, sys  # noqa: E401

STATE, DESK, STOOD = "world/state", "room/activity", "room/stood_up"
WITHIN, FRESH, SAME, LASTING = 5_000_000, 3_000_000, 2_000_000, 1_000_000
ENOUGH, SAT = 3, 60


def words(path, topics):
    """(number, topic, when it was said, what) of each message on these topics."""
    with contextlib.nullcontext(sys.stdin) if str(path) == "-" else (gzip.open if str(path).endswith(".gz") else open)(path, "rt") as lines:
        for line in lines:
            if not any(topic in line for topic in topics):
                continue
            one = json.loads(line)
            head = one.get("header") or {}
            if head.get("topic") in topics and one.get("payload_b64"):
                yield one["n"], head["topic"], head["at_us"], json.loads(base64.b64decode(one["payload_b64"]))


def told(path, world=None):
    own = (DESK, STOOD) if world else (STATE, DESK, STOOD)
    slim = []
    for n, topic, at, body in itertools.chain(words(path, own), words(world, (STATE,)) if world else ()):  # one at a time: an hour of the world's is 38,000 of 20 kB
        if topic == STATE:
            signals = body.get("signals") or {}
            body = ((signals.get("desk") or {}).get("sitting_since_us"), (signals.get("stood_up") or {}).get("at_us"))
        elif topic == DESK:
            body = None if body.get("state") == "away" else at - body.get("sitting_s", 0) * 1_000_000
        slim.append((n, topic, at, body))
    return sorted(slim, key=lambda row: row[0])


def counts(rows):
    did = dict.fromkeys(("told", "missed", "not known", "made up", "sat", "apart", "words"), 0)
    ups = [at for _, topic, at, _ in rows if topic == STOOD]
    world = [(at, body) for _, topic, at, body in rows if topic == STATE]
    behind = []
    for up in ups:
        after = [(at, body[1]) for at, body in world if up < at <= up + WITHIN]
        has = [at for at, stood in after if stood == up]
        did["told" if has else "missed" if after else "not known"] += 1
        behind += [min(has) - up] if has else []
    first = min((at for _, _, at, _ in rows), default=0)
    did["made up"] = len({body[1] for _, body in world if body[1] and body[1] >= first} - set(ups))
    eyes, since, said = None, None, False
    for _, topic, at, body in rows:
        if topic == DESK:
            eyes = (at, body)
        if topic != STATE or eyes is None or at - eyes[0] > FRESH:
            continue
        did["words"] += 1
        sits, by_eyes = body[0], eyes[1]
        did["sat"] += sits is not None and by_eyes is not None
        same = sits is by_eyes is None or (None not in (sits, by_eyes) and abs(sits - by_eyes) <= SAME)
        if same:
            since, said = None, False
        elif since is None:
            since = at
        elif at - since >= LASTING and not said:
            said = True
            did["apart"] += 1
    return did, sorted(behind)


def word(did):
    if did["missed"] or did["made up"] or did["apart"]:
        return "NOT HELD: the two are not the same"
    if did["told"] < ENOUGH or did["sat"] < SAT:
        return "TOO FEW to say"
    return f"HELD, but the world said nothing at all as {did['not known']} more stood up: those pai-seen would lose" if did["not known"] else "HELD"


def show(did, behind):
    print(f"- somebody stood up, by the eyes: {did['told'] + did['missed'] + did['not known']}; the world told of it: {did['told']}, missed: {did['missed']}, not known: {did['not known']}")
    if behind:
        print(f"- the world is behind by {behind[len(behind) // 2] // 1000} ms in the middle, {behind[-1] // 1000} at most")
    print(f"- standings up only the world has: {did['made up']}")
    print(f"- since when they sit: {did['words']} words of the world's beside the eyes', both with somebody sitting in {f'{SAT} or more' if did['sat'] >= SAT else f'fewer than {SAT}'}; times apart: {did['apart']}")
    print(word(did))


def test():
    s = 1_000_000

    def day(ups=(100, 200, 300), hangs=(), drops=(), other=0, extra=()):
        """Somebody sits, stands up at each of `ups` and is back 30 s later; the world hangs in `hangs`, passes over `drops`, and is `other` seconds off."""
        rows, stood, sat, n = [], None, 0, 0
        for t in range(0, 400):
            if t in ups:
                n += 1
                rows.append((n, STOOD, t * s, {}))
                stood, sat = (stood if t in drops else t * s), None
            if sat is None and any(t == up + 30 for up in ups):
                sat = t
            rows.append((n := n + 1, DESK, t * s, None if sat is None else sat * s))
            if t not in hangs:
                rows.append((n := n + 1, STATE, t * s + 40_000, (None if sat is None else (sat + other) * s, stood)))
        return rows + [(n + 1 + k, *one) for k, one in enumerate(extra)]

    did, behind = counts(day())
    assert (did["told"], did["missed"], did["apart"], did["made up"], word(did)) == (3, 0, 0, 0, "HELD") and behind[-1] == 40_000, did
    did, _ = counts(day(hangs=range(0, 400)))
    assert did["told"] == 0 and did["not known"] == 3 and word(did) == "TOO FEW to say", "a world that says nothing proves nothing"
    did, _ = counts(day(hangs=range(195, 210)))
    assert (did["told"], did["not known"], word(did)) == (2, 1, "TOO FEW to say"), did
    did, _ = counts(day(ups=(50, 100, 200, 300), hangs=range(195, 210)))
    assert (did["told"], did["not known"]) == (3, 1) and word(did).startswith("HELD, but the world said nothing at all as 1 more"), did
    did, _ = counts(day(drops=(200,)))
    assert did["missed"] == 1 and word(did).startswith("NOT HELD")
    did, _ = counts(day(other=5))
    assert did["apart"] >= 1 and word(did).startswith("NOT HELD")
    did, _ = counts(day(other=1))
    assert did["apart"] == 0
    did, _ = counts(day(extra=[(STATE, 399 * s + 50_000, (330 * s, 350 * s))]))
    assert did["made up"] == 1 and word(did).startswith("NOT HELD")
    assert word(counts(day(ups=()))[0]) == "TOO FEW to say"
    assert word(counts([])[0]) == "TOO FEW to say"
    import pathlib, tempfile  # noqa: E401
    pack = lambda n, topic, at, body: json.dumps({"n": n, "recv_us": at, "header": {"topic": topic, "at_us": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})  # noqa: E731
    with tempfile.TemporaryDirectory() as folder:
        one, other = pathlib.Path(folder, "a.jsonl"), pathlib.Path(folder, "w.jsonl")
        view = lambda since, up: {"signals": {"desk": {"sitting_since_us": since}, "stood_up": {"at_us": up, "sitting_s": 4}}}  # noqa: E731
        one.write_text("\n".join([json.dumps({"recording": {"format": 1}}), json.dumps({"topic": STOOD, "declaration": {}}), pack(1, DESK, 9 * s, {"state": "at_desk", "sitting_s": 4}), pack(2, STATE, 9 * s, view(1, 2)),
                                  pack(3, STOOD, 10 * s, {"sitting_s": 5}), pack(4, DESK, 40 * s, {"state": "away", "sitting_s": 0})]))
        other.write_text(pack(2, STATE, 9 * s, view(5 * s, None)))
        assert told(one) == [(1, DESK, 9 * s, 5 * s), (2, STATE, 9 * s, (1, 2)), (3, STOOD, 10 * s, {"sitting_s": 5}), (4, DESK, 40 * s, None)]
        assert told(one, other)[1] == (2, STATE, 9 * s, (5 * s, None)), "the replayed world in place of the old one"
    print("ok")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("recording", nargs="?")
    ask.add_argument("--world")
    ask.add_argument("--test", action="store_true")
    args = ask.parse_args()
    if args.test:
        return test()
    if not args.recording:
        ask.error("a recording is needed")
    rows = told(args.recording, args.world)
    if missing := {STATE, DESK} - {topic for _, topic, _, _ in rows}:
        sys.exit(f"STOPPED: {' and '.join(sorted(missing))} isn't in it, so there's nothing to compare")
    show(*counts(rows))


main()
