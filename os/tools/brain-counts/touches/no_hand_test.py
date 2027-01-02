"""Made-up hours for `no_hand.py`: who was there, which joint it was, what came of it, and nothing said that isn't on the record."""
import gzip, json, os, re, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import no_hand  # noqa: E402

T = 1_798_700_000.0


def hour(hands, seen=(), more=(), taken=False, eyes=True):
    """An hour; `hands` are seconds at which the body says one for half a second, `seen` those with somebody in view."""
    out = [(k / 5, "body/hand", {"pushed": any(h <= k / 5 < h + 0.5 for h in hands)}) for k in range(5 * 3600)]
    out += [(k, "world/state", {"people_in_view": int(k in seen), "here": {"someone": True}}) for k in range(3600)] if eyes else []
    for h in hands:
        for k in range(12):
            went = k * 4 / no_hand.COUNTS
            goal, place = (0, went) if taken else (went, 0)
            out.append((h - 0.7 + k * 0.06, "body/joint_states", {"name": ["base_yaw", "head_roll", "head_pitch"], "commanded": [0, goal, 0], "position": [0, place, 0], "effort": [0, -0.16, 0]}))
    return [*out, *more]


def main():
    failed = 0

    def check(name, right, shown=""):
        nonlocal failed
        failed += not right
        print(("PASS " if right else "FAIL ") + name + ("" if right else f": {shown}"))

    def counted(rows, empty=False, each=False, **more):
        with tempfile.TemporaryDirectory() as folder:
            files = {}
            for at, topic, body in sorted(rows, key=lambda row: row[0]):
                files.setdefault(topic.replace("/", "_") if each else "bus", []).append(json.dumps({"header": {"topic": topic, "at_unix_ms": int((T + at) * 1e3)}, "payload": body}))
            for name, lines in files.items():
                with gzip.open(os.path.join(folder, name + ".jsonl.gz"), "wt") as file:
                    file.write("\n".join(lines))
            said = []
            return no_hand.count([folder], empty=empty, say=said.append, **more), "\n".join(said)

    hands = [200 + 300 * k for k in range(11)]
    for each in (False, True):
        got, said = counted(hour(hands), each=each)
        alone = got["nobody there"]
        check(f"eleven with nobody there, {'a file each' if each else 'one file'}", alone["n"] == 11 and 0.9 < alone["h"] <= 1 and alone["which"] == {("head_roll", "stood"): 11}, got)
    check("`world/state`'s own someone isn't asked", got["somebody, or not known"]["n"] == 0, got)
    check("a joint that was taken is told as that", counted(hour(hands, taken=True))[0]["nobody there"]["which"] == {("head_roll", "taken"): 11})
    got = counted(hour(hands, seen={150, 2010}))[0]
    check("somebody seen up to two minutes before, or just behind, is somebody", got["nobody there"]["n"] == 9, got)
    got = counted(hour(hands, more=[(190, "hearing/line", {"final": True, "words": "x"}), (510, "controls/touch", {})]))[0]
    check("a line or a touch is somebody too, with the pictures as well", got["nobody there"]["n"] == 9, got)
    got = counted(hour(hands, eyes=False))[0]
    check("with no word of the eyes nobody knows", got["nobody there"]["n"] == 0 and got["somebody, or not known"]["n"] == 11, got)
    check("but whoever has the pictures", counted(hour(hands, eyes=False), empty=True)[0]["nobody there"]["n"] == 11)
    more = [(h + 3, "thought/step", {}) for h in hands[:6]] + [(hands[8] - 35, "thought/step", {}), (hands[0] + 5, "act/request", {"from": "thought", "action": {"kind": "act"}}), (hands[1] + 5, "act/request", {"from": "talk", "action": {"kind": "act"}})]
    more += [(hands[2] + 0.1, "act/progress", {"status": "stopped", "why": "hand", "kind": "move"}), (hands[3] + 2, "act/progress", {"status": "started", "kind": "speech"})]
    got, said = counted(hour([*hands, hands[4] + 20], more=more))
    alone = got["nobody there"]
    check("what came behind it, and by chance", (alone["a thought"], alone["a move or sound it asks for itself"], alone["it speaks"], alone["ended"], alone["again"]) == ((6, 1), (1, 0), (1, 0), 1, 1), alone)
    # Each move brings a thought by itself, 5 s behind its start, with a hand or without: then the hand has brought none.
    move = lambda name, a: [(a, "act/progress", {"id": name, "what": "act.nod", "kind": "move", "status": "started"}), (a + 3, "act/progress", {"id": name, "what": "act.nod", "kind": "move", "status": "done"}), (a + 5, "thought/step", {})]
    busy = [row for k, h in enumerate(hands) for row in move(f"with {k}", h - 1) + move(f"without {k}", h + 120)]
    alone = counted(hour(hands, more=busy))[0]["nobody there"]
    check("a move that brings a thought anyway isn't the hand's", alone["a thought"] == (11, 0) and alone["fair"] == 11 and alone["fair", "a thought"] == (11, 11.0), alone)
    alone = counted(hour(hands, more=busy + [(h + 2, "act/request", {"from": "thought", "action": {"kind": "act"}}) for h in hands]))[0]["nobody there"]
    check("and what only the hand brings is", alone["fair", "a move or sound it asks for itself"] == (11, 0), alone)
    check("the time of day is nowhere", not re.search(r"\d:\d\d", said), said)
    check("under ten no rate", "an hour" not in counted(hour(hands[:4]))[1])
    print(f"{failed} failed")
    return failed


if __name__ == "__main__":
    sys.exit(main())
