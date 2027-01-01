#!/usr/bin/env python3
"""Do the two fields a program waits for most, somebody is talking and how many are in view, hold still on a real lamp? Counted over a recording of the lamp's bus. Counts only: no name, no word, no picture, no time of day, nothing of how long anybody was there.

    steady_by_record.py RECORDING [--world WORLD]      a file of `pai-bus record-all`, packed (.gz) or not
    pai-world replay RECORDING --whole | steady_by_record.py RECORDING --world -
    steady_by_record.py --test

WORLD: what this train's pai-world would have said in that hour (`pai-world replay RECORDING --whole`); it counts in place of the recording's own `world/state`. Without it the recording has to be of a train that names what it can't tell (contract 0.607).

Each field is taken as `pai.world` gives it to a program: "unknown" where `world/state` names it so, and once `world/state` has been silent for 3 s. The first minute is left out.
- *known*: its share of the time. Of what is unknown, how much while its source (the eyes' faces; the hearing together with ears that could listen) was speaking itself
- *turned*: how often it became another: somebody or nobody in view, how many, somebody talking or not
- *to and fro*: away from a value and back to the very same within a few seconds: a program that greets or stops by it would do so twice. A line of talk ends for the world 2 s behind its last sound, so a "no" between two of them stands for a pause of 2 to 5 s

The bar, set before any run, 1 January 2027, for an hour:
- each field known 99 % of the time; less is no fault of the world's if its source was silent for it, and is said so
- unknown in between for 5 s or less, whatever it was before and after: at most once
- somebody, nobody, somebody within 5 s (or the other way): at most twice
- talking, not, talking within 3 s: after at most one in five of the times somebody talked
TOO FEW to say: under 20 minutes, somebody in view or gone fewer than 3 times, or talking begun fewer than 10 times.
"""
import argparse, base64, contextlib, gzip, io, itertools, json, sys  # noqa: E401

STATE, FACES, HEARD, EARS = "world/state", "humans/faces/tracked", "hearing/heard", "ears/classes"
S = 1_000_000
SILENT, FIRST, ENOUGH = 3 * S, 60 * S, 20 * 60 * S
LASTS = {FACES: 5 * S, HEARD: 1 * S, EARS: 3 * S}  # as pai-world has them
NEAR, PAUSE = 5 * S, 3 * S
U = "unknown"
broken = []  # lines that could not be read, as where a recording was cut off


def whole_lines(lines):
    """Each line; a packed file that was cut off ends where it was cut."""
    try:
        yield from lines
    except EOFError:
        broken.append("the packed file's end")


def words(path, topics):
    """(topic, when it was said, what) of each message on these topics; what: the two fields of world/state, whether the ears could listen for ears/classes."""
    with contextlib.nullcontext(sys.stdin) if str(path) == "-" else (gzip.open if str(path).endswith(".gz") else open)(path, "rt") as lines:
        for line in whole_lines(lines):
            if not any(topic in line for topic in topics):
                continue
            try:
                one = json.loads(line)
            except ValueError:
                broken.append(path)
                continue
            head = one.get("header") or {}
            if head.get("topic") not in topics:
                continue
            body = None
            if head["topic"] == STATE:
                if not one.get("payload_b64"):
                    continue
                whole = json.loads(base64.b64decode(one["payload_b64"]))
                names = whole.get("unknown")
                if not isinstance(names, list):
                    sys.exit("STOPPED: this world/state doesn't name what it can't tell (0.607); take --world with a newer pai-world")
                body = tuple(U if name in names else whole.get(name, U) for name in ("people_in_view", "someone_talking"))
            elif head["topic"] == EARS:
                body = json.loads(base64.b64decode(one.get("payload_b64") or "e30=")).get("status") == "scored"
            yield head["topic"], head["at_us"], body


def runs(moments, end):
    """[value, from, to] one behind the other, no two beside each other alike; silent for 3 s is unknown."""
    out = []

    def add(value, a, b):
        if b <= a:
            return
        if out and out[-1][0] == value and type(out[-1][0]) is type(value):
            out[-1][2] = b
        else:
            out.append([value, a, b])

    for (at, value), (after, _) in zip(moments, moments[1:] + [(end, None)]):
        add(value, at, min(after, at + SILENT))
        add(U, at + SILENT, after)
    return out


def spoke(rows, topic):
    """[from, to] in which this topic's word was good; the ears' own "I can't" ends theirs."""
    spans = []
    for its, at, body in sorted((row for row in rows if row[0] == topic), key=lambda row: row[1]):
        if body is False:
            if spans:
                spans[-1][1] = min(spans[-1][1], at)
        elif spans and at <= spans[-1][1]:
            spans[-1][1] = at + LASTS[topic]
        else:
            spans.append([at, at + LASTS[topic]])
    return spans


def both(one, other):
    """Where two lists of spans, each in order, lie over one another."""
    out, i, k = [], 0, 0
    while i < len(one) and k < len(other):
        a, b = max(one[i][0], other[k][0]), min(one[i][1], other[k][1])
        if a < b:
            out.append([a, b])
        if one[i][1] <= other[k][1]:
            i += 1
        else:
            k += 1
    return out


def back(run, within):
    """Away from a value to another and back to it, with no more than `within` in between."""
    return sum(1 for (x, _, _), (y, a, b), (z, _, _) in zip(run, run[1:], run[2:]) if x == z != U and y != U and b - a <= within)


def lost(run, within):
    """Known, unknown, known again, be it the same value or another, with no more than `within` in between."""
    return sum(1 for (x, _, _), (y, a, b), (z, _, _) in zip(run, run[1:], run[2:]) if U not in (x, z) and y == U and b - a <= within)


def field(moments, end, source, as_one=lambda value: value):
    run = runs([(at, value if value == U else as_one(value)) for at, value in moments], end)
    known = [r for r in run if r[0] != U]
    values = [r[0] for r in known]
    dark = sum(b - a for value, a, b in run if value == U)
    return {
        "dark": dark,
        "beside": sum(b - a for a, b in both([[a, b] for value, a, b in run if value == U], source)),
        "turned": sum(x != y for x, y in zip(values, values[1:])),
        "lost": lost(run, NEAR),
        "fro": back(run, NEAR),
        "pause": sum(1 for (x, _, _), (y, a, b), (z, _, _) in zip(run, run[1:], run[2:]) if x is True and z is True and y is False and b - a <= PAUSE),
        "began": sum(x is False and y is True for x, y in zip(values, values[1:])),
    }


def counts(rows):
    moments = [(at, body) for topic, at, body in rows if topic == STATE]
    moments.sort(key=lambda one: one[0])
    if not moments:
        return None
    begin, end = moments[0][0] + FIRST, moments[-1][0]
    moments = [one for one in moments if one[0] >= begin]
    if not moments:
        return None
    eyes, heard = spoke(rows, FACES), both(spoke(rows, HEARD), spoke(rows, EARS))
    people, talk = ([(at, body[k]) for at, body in moments] for k in (0, 1))
    return {
        "took": end - moments[0][0],
        "waits": sum(b - a >= SILENT for (a, _), (b, _) in zip(moments, moments[1:])),
        "missing": [topic for topic in LASTS if not any(its == topic for its, _, _ in rows)],
        "view": field(people, end, eyes, lambda n: n > 0),
        "many": field(people, end, eyes),
        "talk": field(talk, end, heard),
    }


def word(did):
    """(each thing missed, whether there was enough to say so)"""
    hours = did["took"] / 3600 / S
    missed = []
    for key, name in (("view", "how many are in view"), ("talk", "somebody is talking")):
        one = did[key]
        if one["beside"] > 0.01 * did["took"]:
            missed.append(f"{name}: unknown for more than 1 % though its source spoke")
        if one["lost"] > max(1, hours):
            missed.append(f"{name}: unknown in between")
    if did["view"]["fro"] > max(2, 2 * hours):
        missed.append("somebody and nobody in view, to and fro")
    if did["talk"]["pause"] * 5 > did["talk"]["began"] and did["talk"]["pause"] > 1:
        missed.append("talking and not, to and fro")
    enough = did["took"] >= ENOUGH and did["view"]["turned"] >= 3 and did["talk"]["began"] >= 10
    return missed, enough and not did["missing"]


def show(did):
    if did is None:
        print("STOPPED: world/state isn't in it, or for less than a minute")
        return
    took = did["took"]
    print(f"- {took / 60 / S:.0f} minutes counted; world/state silent for 3 s or more: {did['waits']} times")
    for key, name, source in (("view", "how many are in view", "the eyes"), ("talk", "somebody is talking", "the hearing and the ears")):
        one = did[key]
        print(f"- {name}: known {100 * (1 - one['dark'] / took):.2f} % of the time; unknown while {source} spoke: {100 * one['beside'] / took:.2f} %; unknown in between for 5 s or less: {one['lost']}")
    view, many, talk = did["view"], did["many"], did["talk"]
    print(f"- somebody or nobody in view turned {view['turned']} times, to and fro within 5 s: {view['fro']}; the number itself {many['turned']} and {many['fro']}")
    print(f"- talking began {talk['began']} times; a \"no\" of 3 s or less between two: {talk['pause']}")
    for topic in did["missing"]:
        print(f"- {topic} isn't in this recording at all: what goes by it says nothing of a lamp that has it")
    missed, enough = word(did)
    dark = [name for key, name in (("view", "how many are in view"), ("talk", "somebody is talking")) if did[key]["dark"] > 0.01 * took]
    if broken:
        print(f"- lines left out as they could not be read, as where a recording was cut off: {len(broken)}")
    if not enough:
        print("TOO FEW to say")
    elif missed:
        print("NOT HELD: " + "; ".join(missed))
    else:
        print("HELD" + (f", but known for less than 99 %, its source silent or not listening: {', '.join(dark)}" if dark else ""))


def test():
    def day(minutes=40, view=lambda t: 1, talk=lambda t: False, eyes=lambda t: True, ears=lambda t: True, world=lambda t: True):
        rows = []
        for t in range(minutes * 60 * 2):  # two a second
            t, at = t / 2, t * S // 2
            if eyes(t):
                rows.append((FACES, at, None))
            if ears(t) is not None:
                rows += [(HEARD, at, None), (EARS, at, ears(t))]
            if world(t):
                rows.append((STATE, at + 1000, (view(t), talk(t))))
        return rows

    came = lambda t: int(t % 600 < 300)  # noqa: E731
    talks = lambda t: t % 60 < 10  # noqa: E731
    did = counts(day(view=came, talk=talks))
    assert word(did) == ([], True) and did["view"]["turned"] == 7 and did["talk"]["began"] >= 38 and did["view"]["dark"] == 0, did
    assert word(counts(day())) == ([], False), "nobody came or went, so nothing is said"
    assert word(counts(day(minutes=10, view=came, talk=talks)))[1] is False
    # A face lost for 2 s, every five minutes.
    did = counts(day(view=lambda t: 0 if t % 300 >= 298 else 1, talk=talks))
    assert did["view"]["fro"] == 7 and word(did)[0] == ["somebody and nobody in view, to and fro"], did
    # Two and one in turn is the number alone.
    did = counts(day(view=lambda t: 2 if 100 <= t % 600 < 102 else came(t), talk=talks))
    assert did["view"]["fro"] == 0 and did["many"]["fro"] == 4 and word(did)[0] == [], did
    # Each line of talk with a "no" of 2 s in it.
    did = counts(day(view=came, talk=lambda t: t % 60 < 10 and not 4 <= t % 60 < 6))
    assert did["talk"]["pause"] >= 38 and word(did)[0] == ["talking and not, to and fro"], did
    # A "no" of 4 s is a pause and no fault.
    assert word(counts(day(view=came, talk=lambda t: t % 60 < 12 and not 4 <= t % 60 < 8)))[0] == []
    # Unknown though the eyes speak, and with the eyes away.
    dark = lambda t: U if 600 <= t < 720 else came(t)  # noqa: E731
    did = counts(day(view=dark, talk=talks))
    assert word(did)[0] == ["how many are in view: unknown for more than 1 % though its source spoke"], did
    did = counts(day(view=dark, talk=talks, eyes=lambda t: not 594 <= t < 720))
    assert word(did) == ([], True) and did["view"]["dark"] == 120 * S and did["view"]["beside"] < S, did
    # Muted: the hearing speaks on, the ears say that they can't.
    did = counts(day(view=came, talk=lambda t: U if 600 <= t < 720 else talks(t), ears=lambda t: not 600 <= t < 720))
    assert word(did) == ([], True) and did["talk"]["dark"] == 120 * S and did["talk"]["beside"] < S, did
    did = counts(day(view=came, talk=talks, ears=lambda t: None))
    assert did["missing"] == [HEARD, EARS] and word(did) == ([], False), did
    assert both([[0, 5], [8, 9]], [[3, 8], [8, 20]]) == [[3, 5], [8, 9]]
    # Unknown for a moment, again and again.
    did = counts(day(view=came, talk=lambda t: U if 30 <= t % 300 < 31 else talks(t)))
    assert did["talk"]["lost"] == 7 and word(did)[0] == ["somebody is talking: unknown in between"], did
    # The same where it comes back as another value.
    did = counts(day(view=lambda t: U if 299 <= t % 300 else came(t), talk=talks))
    assert did["view"]["lost"] == 7 and did["view"]["fro"] == 0, did
    # Too short to say, whatever was seen in it.
    told = io.StringIO()
    with contextlib.redirect_stdout(told):
        show(counts(day(minutes=5, view=lambda t: 0 if t % 60 < 2 else 1, talk=talks)))
    assert told.getvalue().endswith("TOO FEW to say\n") and "within 5 s: 3;" in told.getvalue(), told.getvalue()
    # The world silent for 10 s: known for 3 s of them, unknown for the rest.
    did = counts(day(view=came, talk=talks, world=lambda t: not 1000 <= t < 1010))
    assert did["waits"] == 1 and 7 * S <= did["view"]["dark"] <= 7.6 * S and did["talk"]["dark"] == did["view"]["dark"], did
    assert runs([(0, True), (1, 1)], 2) == [[True, 0, 1], [1, 1, 2]], "yes is not one"
    assert counts([]) is None

    import pathlib, tempfile  # noqa: E401

    pack = lambda topic, at, body: json.dumps({"n": 1, "recv_us": at, "header": {"topic": topic, "at_us": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})  # noqa: E731
    with tempfile.TemporaryDirectory() as folder:
        one = pathlib.Path(folder, "a.jsonl.gz")
        with gzip.open(one, "wt") as out:
            out.write("\n".join([json.dumps({"recording": {"format": 1}}), json.dumps({"topic": STATE, "declaration": {}}), pack(FACES, 5, {}), pack(STATE, 7, {"people_in_view": 2, "someone_talking": False, "unknown": ["someone_talking"]}), pack("voice/state", 8, {"x": STATE})]))
        assert list(words(one, (STATE, FACES))) == [(FACES, 5, None), (STATE, 7, (2, U))] and not broken
        cut = pathlib.Path(folder, "b.jsonl")
        cut.write_text(pack(FACES, 5, {}) + "\n" + pack(FACES, 9, {})[:-9])
        assert list(words(cut, (FACES,))) == [(FACES, 5, None)] and len(broken) == 1
        cut = pathlib.Path(folder, "c.jsonl.gz")
        cut.write_bytes(one.read_bytes()[:-12])
        list(words(cut, (FACES,)))
        assert len(broken) >= 2
        broken.clear()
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
    own = tuple(LASTS) if args.world else (STATE, *LASTS)
    show(counts(list(itertools.chain(words(args.recording, own), words(args.world, (STATE,)) if args.world else ()))))


main()
