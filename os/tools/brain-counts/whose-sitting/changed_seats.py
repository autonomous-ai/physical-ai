#!/usr/bin/env python3
"""Two people change seats ten times in front of a real lamp, in an order known beforehand: does its world know who is back?

    python3 -B -I changed_seats.py --day YYYY-MM-DD --sat HH:MM:SS,... (eleven) [--order LLRRLRRRLLL] [--journal JOURNAL] FILE...
    python3 -B -I changed_seats.py --test

The sheet: one of two sits in view for 25 s, goes wholly out of view for 15 s, then whoever is next. The order says who, L and R: eleven sittings, ten changes.
--sat is when each sat down, as somebody wrote it down. FILE is the record with `humans/faces/tracked` and `world/state` whole.

Asked is the world and not the sitting: getting up ends a sitting on purpose, whoever comes back (Mirror PM and Stage on #13165, 30 Dec). `people[].face` has a
number `n` for the very face, and in `was` the numbers it had when it was here before, by the eyes' print alone. The world holds people for a while after they
have left, so only a face whose passing id is in the picture is looked at; of two in the picture the taller one.

- the same one again is right if `n`, or one in `was`, is a number of the sitting before, or one that sitting was tied to; the other one is right if none is.
  So two people the world has once taken for one stay one, until it says otherwise: one confusion may cost two changes
- where the world has a `person` for both, somebody it knows by name, that decides and not the numbers: equal is the same one. A name beats a print in
  `pai-world`, and such a face gets a new number each time with nothing in `was` (Mirror PM and Stage, 30 Dec). It's compared and never printed.
  What went by name says nothing of strangers, so both are counted apart
- judged by the last word within 10 s of sitting down. "At once" is the first word there was. No face told by then, or none in the sitting before: wrong, and
  shown by itself, never left out
- beside it, without a verdict: in how many sittings the face's number changed while they sat there; whether whoever sits there is tied to an earlier sitting of the *other* one; and with JOURNAL (`pai-seen`'s, its times as
  seconds since 1970) what the sitting did, with "ended by getting up" as a word of its own
Only the numbers of the changes and counts are printed: no number of a face, no passing id.

Bar, before anybody sat down: 9 of the 10 right by ten seconds. Beside it what lamps that never look would get. Ten are few: held is a good sign, no proof.
"""
import argparse, collections, contextlib, datetime, importlib.util, io, json, pathlib, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent


def beside(name):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


lamp, ws = beside("sittings_on_the_lamp"), beside("whose_sitting")
BEFORE_MS, SETTLED_MS, OLD_MS = 8_000, 10_000, 1_500   # they come into view before they sit; the bar's ten seconds; a look the world's word is held against
RIGHT, WRONG, NO_FACE, NONE_BEFORE = "right", "wrong", "wrong: no face told", "wrong: no face told the sitting before"
Word = collections.namedtuple("Word", "own numbers person")     # the face's number now, that and all it had before, and who it is if the world knows


def listed(text):
    found = ws.PEOPLE.search(text)
    return ws.DECODE(text, found.end())[0] if found else []


ws.people = listed      # `messages` gives the world's people as they are


def words(names, start, stop):
    """Each word of the world about the face in the picture: (when, all its numbers). And when the world said anything at all."""
    rows, broken = [], 0
    for name in names:
        last = 0
        for at, topic, body in ws.messages(name):
            broken += topic is None and start <= last <= stop       # elsewhere in the day, or at the end of a file still being written, it's no matter
            last = at or last
            if topic in (ws.FACES, ws.WORLD) and start <= at <= stop:
                rows.append((at, topic == ws.WORLD, len(rows), body))
    if broken:
        sys.exit(f"No count: {broken} lines of the record can't be read.")
    said, spoke, look, looked = [], [], {}, 0
    for at, world, _, body in sorted(rows, key=lambda row: row[:3]):
        if not world:
            look, looked = {face["id"]: face["ymax"] - face["ymin"] for face in body.get("faces") or []}, at
            continue
        spoke.append(at)
        if at - looked > OLD_MS:
            continue
        faces = [(one["face"], one.get("person")) for one in body if isinstance(one, dict) and one.get("face")]
        here = [(max(look[name] for name in face["ids"] if name in look), face, person) for face, person in faces if any(name in look for name in face["ids"])]
        if here:
            _, face, person = max(here, key=lambda one: one[0])
            said.append((at, Word(face["n"], frozenset([face["n"], *(face.get("was") or [])]), person or None)))
    return said, spoke


def sittings(said, spoke, sat):
    """Of each sitting: the world's first word of who is there, the last within ten seconds, the last by the end, and whether its number changed."""
    out = []
    for n, at in enumerate(sat):
        end = sat[n + 1] - BEFORE_MS if n + 1 < len(sat) else at + 25_000
        if not any(at - BEFORE_MS <= when <= at + SETTLED_MS for when in spoke):
            sys.exit(f"No count: the record has no word of the world around sitting {n + 1}.")
        mine = [one for one in said if at - BEFORE_MS <= one[0] < end]
        soon = [word for when, word in mine if when <= at + SETTLED_MS]
        # A number of the sitting is each the face had while it was there; what the world had tied it to counts as it stood at the end, a guess taken back doesn't.
        out.append((soon[0] if soon else None, soon[-1] if soon else None, mine[-1][1] if mine else None, len({word.own for _, word in mine}) > 1))
    return out


def by_name(now, before):
    return bool(now and before and now.person and before.person)


def judged(same, now, before):
    if not now:
        return NO_FACE
    if not before:
        return NONE_BEFORE
    one = now.person == before.person if by_name(now, before) else bool(now.numbers & before.numbers)
    return RIGHT if one == same else WRONG


def never_look(sames):
    """How lamps that never look would do on this order."""
    last = [True, *sames[:-1]]
    ways = {"always the same one": [True] * len(sames), "always somebody new": [False] * len(sames), "as last time": last, "not as last time": [not one for one in last],
            "by turns": [n % 2 == 0 for n in range(len(sames))], "by turns, the other way": [n % 2 == 1 for n in range(len(sames))]}
    return {name: sum(a == b for a, b in zip(way, sames)) for name, way in ways.items()}


def journal(name, sat):
    """What `pai-seen` wrote of the sitting between one sitting down and ten seconds after the next."""
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    found = [set() for _ in sat]
    with (lamp.gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        for text in lines:
            line = lamp.LINE.match(text)
            if not line:
                if "the sitting's timers" in text and lamp.SEEN.search(text):
                    sys.exit("No count: the journal's times aren't seconds since 1970.")
                continue
            at, said = float(line[1]) * 1000, line[3]
            how = "ended by getting up" if "(stood_up)" in said else next((how for begins, how in lamp.ENDS if said.startswith(begins)), None)
            for n in range(1, len(sat)):
                if how and sat[n - 1] + SETTLED_MS < at <= sat[n] + SETTLED_MS:
                    found[n].add(how)
    return found


def show(all_said, order, steps=None):
    print("**Ten changes of two people: does the lamp's world know who is back?**\n")
    print("| change | who sits down | at once | by ten seconds | by | tied to a sitting of the other one |" + (" its sitting |" if steps else ""))
    print("|---:|---|---|---|---|---|" + ("---|" if steps else ""))
    first, settled, sames, named, crossed = [], [], [], [], 0
    for n in range(1, len(order)):
        same, (once, soon, _, _), before = order[n] == order[n - 1], all_said[n], all_said[n - 1][2]
        first.append(judged(same, once, before))
        settled.append(judged(same, soon, before))
        sames.append(same)
        theirs = [all_said[k][2] for k in range(n) if order[k] != order[n] and all_said[k][2]]
        tied = bool(soon) and any(judged(True, soon, one) == RIGHT for one in theirs)
        named.append(by_name(soon, before))
        crossed += tied
        print(f"| {n} | {'the same one' if same else 'the other'} | {first[-1]} | {'right' if settled[-1] == RIGHT else f'**{settled[-1]}**'} | {'name' if named[-1] else 'print'} |"
              + f" {'yes' if tied else 'no'} |"
              + (f" {', '.join(sorted(steps[n])) or 'nothing'} |" if steps else ""))
    n, right = len(settled), settled.count(RIGHT)
    print(f"\n- right by ten seconds: {right} of {n}; at once {first.count(RIGHT)}; put right in between {sum(a != RIGHT and b == RIGHT for a, b in zip(first, settled))}")
    for same, name in ((True, "the same one"), (False, "the other")):
        here = [what for one, what in zip(sames, settled) if one == same]
        print(f"- {name} sat down: right {here.count(RIGHT)} of {len(here)}")
    for by, word in ((False, "no name on both sides, so by print"), (True, "by name")):
        here = [what for one, what in zip(named, settled) if one == by]
        print(f"- {word}: right {here.count(RIGHT)} of {len(here)}")
    print(f"- sittings in which the face's number changed: {sum(one[3] for one in all_said)} of {len(all_said)}")
    print(f"- no face told: {settled.count(NO_FACE)}; none the sitting before: {settled.count(NONE_BEFORE)}; tied to a sitting of the other one: {crossed}")
    guess = never_look(sames)
    print("- lamps that never look: " + ", ".join(f"{name} {hits}" for name, hits in guess.items()))
    verdict = "no verdict, who never looks gets there too" if max(guess.values()) * 10 >= n * 9 else "held" if right * 10 >= n * 9 else "**missed**"
    print(f"- 9 of 10 right, of ten: {'too few' if n < 10 else verdict}")


def test():
    zero, order = 1_798_110_000_000, "LLRRLRRRLLL"
    truth = [a == b for a, b in zip(order, order[1:])]
    assert (len(truth), sum(truth), max(never_look(truth).values())) == (10, 6, 7)
    sat = [zero + n * 40_000 for n in range(len(order))]

    def play(faces, late=None, blind=(), stay=True, gap=None, wrapped=False, known="", tail=""):
        """faces: of each sitting (n, was). late: from then on another word. The one before stays in the world's list for a while."""
        rows = []
        for i, at in enumerate(sat):
            for ms in range(-2_000, 25_000, 500):
                n, was = late[i][1] if late and i in late and ms >= late[i][0] else faces[i]
                people = [{"track": "a", "near": True, "ids": [f"f{i}"], **({} if i in blind else {"face": {"n": n, "ids": [f"f{i}"], "was": was}}), **({"person": order[i]} if order[i] in known else {})}]
                if stay and i:
                    people.insert(0, {"track": "b", "ids": [f"f{i - 1}"], "face": {"n": faces[i - 1][0], "ids": [f"f{i - 1}"], "was": faces[i - 1][1]}})
                look = {"faces": [{"id": f"f{i}", "xmin": 0.4, "xmax": 0.5, "ymin": 0.3, "ymax": 0.5}]}
                rows += [(at + ms, ws.FACES, look), (at + ms + 50, ws.WORLD, {"now": 1, "people": people})] if i != gap else []
            rows += [(at + ms, ws.FACES, {"faces": []}) for ms in range(25_000, 38_000, 500)]
        def line(at, topic, body):
            if wrapped:
                return {"header": {"at_unix_ms": at, "at_us": at * 1000, "topic": topic}, "payload_b64": lamp_b64(json.dumps(body))}
            return {"at": at, "t": topic, "b": body}
        with tempfile.TemporaryDirectory(prefix="changed-seats-test-") as folder, contextlib.redirect_stdout(io.StringIO()) as said:
            name = pathlib.Path(folder) / "record"
            name.write_text("".join(json.dumps(line(*row)) + "\n" for row in rows) + tail)
            show(sittings(*words([name], sat[0] - 20_000, sat[-1] + 40_000), sat), order)
        return said.getvalue()

    def lamp_b64(text):
        return ws.base64.b64encode(text.encode()).decode()
    good = [(i, [k for k in range(i) if order[k] == order[i]]) for i in range(len(order))]
    assert "ten seconds: 10 of 10; at once 10" in play(good) and play(good).rstrip().endswith("held") and "of the other one: 0" in play(good)
    assert play(good, wrapped=True) == play(good), "both kinds of record"
    assert "ten seconds: 4 of 10" in play([(i, []) for i in range(11)]), "never knows anybody again"
    assert "ten seconds: 6 of 10" in play([(1, [])] * 11), "takes all for the same"
    assert "ten seconds: 10 of 10" in play([(ord(who), []) for who in order]), "the number itself may stay"
    late = {i: (4_000, good[i]) for i in (1, 3)}
    some = [(i, []) if i in late else one for i, one in enumerate(good)]
    assert "ten seconds: 10 of 10; at once 8; put right in between 2" in play(some, late)
    assert "ten seconds: 8 of 10" in play(some, {i: (13_000, good[i]) for i in (1, 3)}), "after ten seconds is too late"
    assert "ten seconds: 8 of 10" in play(good, blind=(4,)) and "no face told: 1; none the sitting before: 1" in play(good, blind=(4,))
    back = [(i, [*was, 0]) if order[i] == "R" else (i, was) for i, was in good]     # R is taken for the very first L
    assert "ten seconds: 6 of 10" in play(back) and "of the other one: 9" in play(back), "the two are one to it from then on"
    # Somebody the lamp knows by name has a new number each time and nothing in `was`.
    for known, by_print in (("L", 7), ("R", 7), ("LR", 0)):
        some = [(i, []) if order[i] in known else one for i, one in enumerate(good)]
        said = play(some, known=known)
        assert "ten seconds: 10 of 10" in said and f"by print: right {by_print} of {by_print}" in said, said
    assert "ten seconds: 4 of 10" in play([(i, []) for i in range(11)], known="") and "ten seconds: 6 of 10" in play([(1, [])] * 11, known="R"), "one known, no help"
    assert "number changed: 2 of 11" in play(good, {i: (12_000, (i + 50, [*good[i][1], i])) for i in (1, 3)})
    assert play(good, tail='{"at": 17981') == play(good) and play(good, tail='{"at": 1, "t": "world/state", "b": {"peo') == play(good), "a file still being written"
    try:
        play(good, gap=6)
    except SystemExit as no:
        assert str(no).startswith("No count"), no
    else:
        raise AssertionError("counted over a hole in the record")
    say = "lamp pai-seen[5]: pai-seen: the sitting's timers"
    with tempfile.TemporaryDirectory(prefix="changed-seats-test-") as folder:
        name = pathlib.Path(folder) / "journal"
        name.write_text(f"{zero // 1000 + 26}.500000 {say} wiped at once (stood_up)\n{zero // 1000 + 81}.500000 {say} goes on: the gate opened again within 120 s\n")
        assert journal(name, sat)[:4] == [set(), {"ended by getting up"}, {"went on"}, set()]
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day", required=True)
    ask.add_argument("--sat", required=True)
    ask.add_argument("--order", default="LLRRLRRRLLL")
    ask.add_argument("--journal")
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    sat = [int(datetime.datetime.fromisoformat(f"{args.day}T{at.strip()}").replace(tzinfo=ws.ZONE).timestamp() * 1000) for at in args.sat.split(",")]
    if set(args.order) != {"L", "R"} or len(sat) != len(args.order):
        sys.exit(f"No count: {len(sat)} times for the {len(args.order)} sittings of the order.")
    if any(b - a < 20_000 for a, b in zip(sat, sat[1:])):
        sys.exit("No count: two of the times are less than 20 s apart, or not in order.")
    said = sittings(*words(args.files, sat[0] - 20_000, sat[-1] + 40_000), sat)
    show(said, args.order, journal(args.journal, sat) if args.journal else None)


if __name__ == "__main__":
    try:
        main()
    except SystemExit as no:
        if isinstance(no.code, str):
            print(no.code)
        raise
