#!/usr/bin/env python3
"""The seven kinds of `pai-thought`'s row on the board, each with its own number: how many of its thoughts were new? From the lamp's own record; no model is asked.

    new_by_kind.py RECORD --from "2026-12-29 19:35" --to "2026-12-30 00:10" [--without "2026-12-30 01:26" "2026-12-30 02:27"]... [--bus FILE...]
    new_by_kind.py RECORD --stretch "2026-12-31 13:30" "2026-12-31 14:30" --stretch "2026-12-31 16:00" "2026-12-31 19:05" [--without ...] --bus FILE...
    new_by_kind.py --test

Prints numbers alone, never a word. What a thought is, and when it is new against its last ten minutes, is `what_it_sees.py`'s, beside this: each is held against *all* of the last ten minutes, of whatever kind.
**Which kind, by the world as the lamp had it when that thought was asked,** the first that fits, set before any run:

| | |
|---|---|
| *in a talk* | a talk with it is open. No kind of the row; shown beside it |
| right after a talk | none is, and one was within the last two minutes |
| a sound | `sudden_sound` within the last minute |
| somebody comes or goes | `arrived` or `left` within the last minute, the world's own words for a person. *Till 30 Dec, 11:00, `face_came` and `face_gone` as well: a face counts after half a second, so whoever walked by behind a desk made this kind of the minute of the one who sat at it (Reviewer 5, 8209055267). That table is printed below, for comparison* |
| people talk | a face is in view, and words were heard within the last half minute |
| somebody works | a face is in view |
| *somebody here, out of sight* | `here.someone` true or not known, and no face. No kind of the row; shown beside it. *Before 30 Dec, 03:50, these stood under the two above; that nobody can say what they do is dev.sh's (8199009612)* |
| nobody there | *alone*, or *at night*, by which hours are given. Words the ear makes out of an empty room don't put anybody there |

**With `--bus`** (world/doing world/state) a second table (Quiet 2, #13196, set on 30 Dec, 18:55, before any run). Two things are read off the lamp's senses and no longer off its thoughts:
- *somebody works* is also whoever the eyes read as working or reading just then (`world/doing`, which holds for 3 s), though others talk behind them. Until then a word anywhere in the room within half a minute made a talk of it, and five hours of an office had five such occasions.
- **what goes on between two thoughts** is read off `world/state` as well, every reading of it, by the same table (30 Dec, 22:55, before any run behind the door; Arena's twelve talks with a quiet between them were three, 8226067622 on #13270). A scene is over once it was another kind for a minute, whether a thought fell into that or not; and a talk that no thought fell into is one: what comes after it is *right after a talk*, one occasion for each talk. **Where nothing was recorded nobody knows, and that begins no scene and ends none; so with `world/state` missing for more than a tenth of the time there is no table, nor one without `world/doing` where somebody was in view**

**`--stretch`,** once for each time that one and the same build of the lamp ran, by the senses alone: each is counted by itself, of its own thoughts and its own part of the bus, and only then are the numbers added. In one run over all of it the build between would have its say, by a thought or a talk just before the second stretch (Arena, 8230214649 on #13270). `--without` is for what was played *within* a stretch: it isn't counted and still heard. Lacks one of them its senses, there is no sum.

*There* is as the thinking has it (`View::nobody_here`): a face in view, or `here.someone`. When something happened is when a thought had it for the first time.
**A kind with fewer than ten occasions counts 0** (the PM's ruling, 8202193815 on #13165; till 30 Dec, 05:38, it was ten thoughts). An occasion (Reviewer 5, 8202070901): thoughts of one moment hang together, and sixteen in one minute are no sixteen cases. A new one begins with a thought of a kind that has not been for a minute, thoughts that came to nothing counted as well (`goes_on`), for *a sound* with each
time one was heard, however many thoughts had it (Arena, 8202127590), for *somebody comes or goes* with each who came or left (8209275605; the PM's "one person who comes"), and where a kind lasts, every ten minutes, as a thought is held against no more than that. It belongs to its first thought: where that lies outside what is counted, it isn't counted again."""
import bisect
import collections
import itertools
import json
import pathlib
import sys
import tempfile

import what_it_sees as sees
from what_it_sees import with_me

MINUTE = 60_000
BESIDE = ("in a talk", "somebody here, out of sight")
KINDS = (BESIDE[0], "right after a talk", "a sound", "somebody comes or goes", "people talk", "somebody works", "nobody there", BESIDE[1])
UNKNOWN = "somebody here and words, what they do not recorded"
BY_A_LOOK = ("looked", "a place")
COMES = {"arrived", "left"}
FACES_TOO = COMES | {"face_came", "face_gone"}


def events(folder):
    """What happened, by the name the record has for it: each stands there once, and in a thought's world only by that name (`pai_ipc::day_record::world`). The first run took these names for events of no kind,
    and had not one arrival in a day among people."""
    out = {}
    for row in with_me.rows(folder):
        if row.get("what") == "part" and row["text"].startswith("{"):
            try:
                one = json.loads(row["text"])
            except ValueError:
                continue
            if isinstance(one, dict) and "kind" in one:
                out[row["is"]] = one
    return out


def nothing(folder):
    """(when, whether anybody was in view) of each thought that was asked and came to nothing: let go, failed or refused. In order."""
    worlds, asked = {}, {}
    for row in with_me.rows(folder):
        name = row.get("id")
        if row.get("by") != "stream":
            continue
        if row["what"] == "facts":
            worlds[name] = with_me.of(row, "words", "world") or {}
        elif row["what"] == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            asked[name] = row["at_ms"]
        elif row["what"] == "answered" and row["facts"].get("ended") == "whole":
            asked.pop(name, None)
    return sorted((at, (worlds.get(name, {}).get("people_in_view") or 0) > 0) for name, at in asked.items())


def goes_on(last, at, seen, lost):
    """Whether from `last` to `at` there was no gap over a minute, the thoughts counted that came to nothing with somebody in view as now, or nobody (`lost`). Else the same scene began anew only because some were cut (Arena, 8218092104)."""
    times = [last, *(when for when, there in lost[bisect.bisect_right(lost, (last, True)):bisect.bisect_left(lost, (at, False))] if there == seen), at]
    return all(b - a <= MINUTE for a, b in zip(times, times[1:]))


def read(files):
    """([(when, whether they work)] by the eyes, [(when, the world)]) of the bus, in order."""
    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "restless"))
    import real_talk
    real_talk.WANTED = ("world/doing", "world/state")
    works, worlds = [], []
    for name in files:
        for at, topic, body in real_talk.rows(name):
            if topic == "world/doing":
                works.append((at, body.get("kind") in ("working", "reading")))
            else:
                worlds.append((at, {name: body.get(name) for name in ("people_in_view", "heard", "here", "conversation_open")}))
    return sorted(works), sorted(worlds, key=lambda one: one[0])


def made_of(works, worlds):
    """(works, [(when, whether anybody is in view)] one a 10 s, and to the moment the kinds that last (`runs`) and the talks with it)."""
    there = {at // 10_000: (at, (world["people_in_view"] or 0) > 0) for at, world in worlds}
    return works, sorted(there.values()), runs((at, lasting(world, at, works)) for at, world in worlds), talks(at for at, world in worlds if world["conversation_open"])


def senses(files):
    return made_of(*read(files))


def no_table(there, works, begin, end):
    """Why the senses of that time can't be counted by, or nothing."""
    if missing(there, begin, end) > 0.1:
        return f"NO TABLE, `world/state` is missing for {100 * missing(there, begin, end):.0f} of 100 of that time. Is its bus among the files?"
    if sum(in_view for at, in_view in there if begin <= at < end) >= 6 and not any(begin <= at < end for at, _ in works):
        return "NO TABLE, somebody was in view and there is no `world/doing` of that time."


def by_stretches(found, named, lost, bus, spans, without=()):
    """[(why there is no table, or None, its count)] of each stretch by itself, as if nothing had been recorded before it and behind it. `found`: each thought with what it waited for."""
    out = []
    for begin, end in spans:
        within = lambda rows: [row for row in rows if begin <= row[0] < end]  # noqa: E731,B023
        works, there, lasts, had = made_of(*map(within, bus))
        its = [(one, why) for one, why in found if begin <= one[0] < end]
        out.append((no_table(there, works, begin, end), count(kinds([one for one, _ in its], named, lost=within(lost), works=works, lasts=lasts, had=had), without, [why for _, why in its])))
    return out


def at_work(works, at):
    """Whether they work, by the eyes; None where nothing was said of it just then. A "no" is said each second as well as a yes, and either is good for three (`WorldDoing::LASTS`)."""
    n = bisect.bisect_right(works, (at, True))
    return works[n - 1][1] if n > 0 and at - works[n - 1][0] <= 3_000 else None


def lasting(world, at, works):
    """Which of the kinds that last it is, by the world as it is at `at`; the first that fits. The other three go by what happened a while ago."""
    ms = with_me.of(world, "heard", "spoke_ms_ago")
    seen = (world.get("people_in_view") or 0) > 0
    if world.get("conversation_open"):
        return "in a talk"
    if seen and isinstance(ms, (int, float)) and ms < MINUTE / 2:
        work = at_work(works, at)
        if not works or work is False:
            return "people talk"
        if work is None:
            return UNKNOWN
    return "somebody works" if seen else BESIDE[1] if with_me.of(world, "here", "someone") is not False else "nobody there"


def runs(readings):
    """[[from, to, kind]] of (when, kind), in order: each kind for as long as it lasted, till the reading that says another. Over a hole of more than 20 s nobody knows, and none lasts across it."""
    out = []
    for at, kind in readings:
        if out and at - out[-1][1] <= 20_000:
            out[-1][1] = at
            if out[-1][2] == kind:
                continue
        out.append([at, at, kind])
    return out


def was_otherwise(last, at, kind, lasts):
    """Whether the senses show, between `last` and `at`, a minute of anything but `kind`, to the moment: by one reading in ten seconds 55 s were a minute or none as the clock's tens fell (Arena, 8227767310). What they don't know is neither."""
    since = until = None
    for begin, end, other in lasts[max(0, bisect.bisect_right(lasts, [last, 10**16]) - 1):bisect.bisect_left(lasts, [at])]:
        begin, end = max(begin, last), min(end, at)
        if other == kind:
            since = None
        elif other != UNKNOWN and end >= begin:
            since = begin if since is None or begin - until > 20_000 else since
            until = end
            if until - since >= MINUTE:
                return True
    return False


def talks(open_at):
    """[[begin, end]] of each talk with it, by all the times at which one stood open. One that is open again within a minute has gone on."""
    out = []
    for when in open_at:
        if out and when - out[-1][1] <= MINUTE:
            out[-1][1] = when
        else:
            out.append([when, when])
    return out


def missing(there, begin, end):
    """The share of the time from `begin` to `end` of which `world/state` isn't among the files."""
    have = {when // 10_000 for when, _ in there if begin <= when < end}
    slots = range(int(begin // 10_000) + 1, int(end // 10_000))
    return sum(slot not in have for slot in slots) / max(1, len(slots))


def kinds(found, named, whoever=COMES, credited=None, lost=(), works=(), lasts=(), had=()):
    """(when, its words, its kind) of each whole thought. In `credited`, for each occasion of somebody who came or left, when it was first known: when its first thought came."""
    talk, sound, comes, known = -10**15, -10**15, -10**15, None
    began, just = {}, None
    for at, _, _, _, world, text, _ in found:
        told = [named.get(one["part"], {}) if "part" in one else one for one in with_me.of(world, "happened", "entries") or []]
        entries = {(one.get("n"), one.get("kind"), one.get("at_us")) for one in told}
        # What stood there before the first thought of all came at a time nobody knows.
        new = {kind for _, kind, _ in entries - known} if known is not None else set()
        known = entries if known is None else known | entries
        sound, comes = at if "sudden_sound" in new else sound, at if new & whoever else comes
        seen = (world.get("people_in_view") or 0) > 0
        n = bisect.bisect_right(had, [at, 10**16])
        if n:
            talk = max(talk, min(at, had[n - 1][1]))
        if world.get("conversation_open"):
            talk, kind = at, "in a talk"
        elif at - talk <= 2 * MINUTE:
            kind = "right after a talk"
        elif at - sound <= MINUTE:
            kind = "a sound"
        elif at - comes <= MINUTE:
            kind = "somebody comes or goes"
        else:
            kind = lasting(world, at, works)
        words, first = sees.bag(sees.field(text, "thought")), False
        if len(words) >= 2:
            since, last, before = began.get(kind, (None, None, None))
            its = {"a sound": sound, "somebody comes or goes": comes, "right after a talk": had[n - 1][0] if n else None}.get(kind)
            if not lasts:
                stays = goes_on(last, at, seen, lost) if last is not None else False
            else:
                # By the senses alone; what hangs on one thing that happened, by that thing (`its`). A kind that lasts and that no thought fell out of has gone on.
                # A minute that the senses saw otherwise comes before all that was asked meanwhile and came to nothing (Arena, 8226914727).
                stays = last is not None and (kind in ("a sound", "somebody comes or goes", "right after a talk") or not was_otherwise(last, at, kind, lasts) and (just == kind or goes_on(last, at, seen, lost)))
            first = not stays or at - since >= sees.TEN_MIN or before != its
            began[kind] = (at if first else since, at, its)
            if first and credited is not None and kind == "somebody comes or goes":
                credited[comes] = at
            # What nobody knows is no scene of its own and ends none.
            just = just if kind == UNKNOWN else kind
        yield at, words, kind, first


def pages(folder):
    """(when by the day's clock, when by the lamp's own, the world) of each page the thinking was given, also of one that no whole thought came of."""
    return [(row["at_ms"], row["at_us"], with_me.of(row, "words", "world") or {}) for row in with_me.rows(folder) if row.get("by") == "stream" and row.get("what") == "facts"]


def who_came(found, named, seen, whoever=COMES):
    """(when, came or went, whether a face was in view within the minute around it) of each new one, as a whole thought first had it. The world's own "somebody is here" is no witness: it is set in the very step that says that somebody came, by a voice alone as well
    (Arena, 8209875267): in the hour alone of 30 December four came and went, and nobody did. The face is looked for in `seen`, all pages, around the last sign of them (`since_us`): the world says "left" a minute after that and later (Reviewer 5, 8210164970).
    When that was is told by the page that first had it, whose two clocks are one moment, and not by when a thought was whole (Arena, 8210501909)."""
    told = lambda world: {(one.get("n"), one.get("kind"), one.get("at_us")): one.get("since_us") or one.get("at_us") for one in (named.get(one["part"], {}) if "part" in one else one for one in with_me.of(world, "happened", "entries") or [])}  # noqa: E731
    faces, signs = [], {}
    for at_ms, at_us, world in seen:
        if (world.get("people_in_view") or 0) > 0:
            faces.append(at_ms)
        for one, sign in told(world).items():
            signs.setdefault(one, at_ms - max(0, at_us - (sign or at_us)) / 1_000)
    known, out = None, []
    for at, _, _, _, world, _, _ in found:
        entries = set(told(world))
        for one in sorted(entries - (entries if known is None else known), key=str):
            if one[1] in whoever:
                out.append((at, one[1], any(abs(face - signs.get(one, at)) <= MINUTE for face in faces)))
        known = entries if known is None else known | entries
    return out


def count(found, without=(), whys=None):
    """`whys`: what each of them waited for, in the same order."""
    late, of, new, occasions = collections.deque(), collections.Counter(), collections.Counter(), collections.Counter()
    looked = collections.Counter()
    for (at, words, kind, first), why in itertools.zip_longest(found, whys or ()):
        while late and at - late[0][0] > sees.TEN_MIN:
            late.popleft()
        if len(words) < 2:
            continue
        if not any(since <= at < until for since, until in without):
            of[kind] += 1
            occasions[kind] += first
            is_new = not any(sees.alike(words, past) for _, past in late)
            # With nobody there, what only the camera has found can be borne out by nobody: a thought about it is one, and none that is new (the PM, 8241184410 on #13270, 31 December).
            new[kind] += is_new and not (why in BY_A_LOOK and kind == "nobody there")
            if why in BY_A_LOOK:
                looked[kind, "all"] += 1
                looked[kind, "new"] += is_new
        late.append((at, words))
    return (of, new, occasions) if whys is None else (of, new, occasions, looked)


def tell_looked(looked):
    """Beside the table: how many of the new ones were begun by its small look alone. In an empty office seven of sixteen such finds were nothing at all, and the thoughts about them are as new as any (the PM, 8230387568 on #13270)."""
    print("\nOf these, begun by its small look alone, and how many of them say something new; with nobody there none of those stands as new in the table: " + (" · ".join(f"{kind} {looked[kind, 'all']}, new {looked[kind, 'new']}" for kind in KINDS if looked[kind, "all"]) or "none"))


def tell(of, new, occasions):
    print("| | whole thoughts | new | of 100 | occasions | |\n|---|---:|---:|---:|---:|---|")
    for kind in KINDS:
        n = of[kind]
        print(f"| {f'*{kind}, no kind of the row*' if kind in BESIDE else kind} | {n} | {new[kind]} | {f'{100 * new[kind] / n:.1f}' if n else '-'} | {occasions[kind]} | {'too few: counts 0' if occasions[kind] < 10 else ''} |")
    if of[UNKNOWN]:
        between = of["people talk"] + of["somebody works"] + of[UNKNOWN]
        print(f"\n{of[UNKNOWN]} more: {UNKNOWN}. " + ("**NO SCORE for *people talk* and *somebody works*:** that is over a tenth of the three together, and could decide either." if of[UNKNOWN] * 10 > between else "Under a tenth of the three together."))
    return {kind: new[kind] / of[kind] if occasions[kind] >= 10 else 0.0 for kind in KINDS}


def test():
    def day(steps, **more):
        """Steps of (second, thought, the world)."""
        rows = []
        for n, (at, thought, world) in enumerate(steps):
            # As the record has it: each thing that happened apart, by a name.
            happened = [json.dumps(one) for one in with_me.of(world, "happened", "entries") or []]
            rows += [{"what": "part", "is": f"p{hash(one)}", "text": one} for one in happened]
            world = {**world, "happened": {"entries": [{"part": f"p{hash(one)}"} for one in happened]}}
            base = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000_000 + at * 1_000}
            rows += [{**base, "what": "facts", "words": {"world": world}}, {**base, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": "now"}]}},
                     {**base, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"thought: {thought}\nactions: none"}}]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            found = list(kinds(sees.thoughts(folder, 0, 10**13), events(folder)))
            return [kind for _, _, kind, _ in found], count(found, **more)

    empty = {"people_in_view": 0, "here": {"someone": False}}
    one = {"people_in_view": 1, "here": {"someone": True}}
    event = lambda n, kind: {"happened": {"entries": [{"n": 1, "kind": "left", "at_us": 1}, {"n": n, "kind": kind, "at_us": n}]}}  # noqa: E731
    old = event(1, "left")
    got = day([(0, "a red cup", {**empty, **old}),                                  # left before anybody looked: no news
               (10, "a grey sky", {**empty, **old, "heard": {"spoke_ms_ago": 2_000}}),    # words out of noise put nobody there
               (20, "who is that", {**one, **event(2, "arrived")}), (79, "nice coat", {**one, **event(2, "arrived")}), (81, "they type again", {**one, **event(2, "arrived")}),
               (90, "they talk much", {**one, "heard": {"spoke_ms_ago": 20_000}}), (100, "a red cup", {**one, "heard": {"spoke_ms_ago": 40_000}}),
               (110, "a loud bang", {**one, **event(3, "sudden_sound")}), (180, "they ask me", {**one, "conversation_open": True}),
               (250, "that was fun", one), (299, "their red cup", {**one, **event(4, "sudden_sound")}), (320, "a red cup", one), (1_000, "a red cup", {"people_in_view": 0})])
    assert got[0] == ["nobody there", "nobody there", *["somebody comes or goes"] * 2, "somebody works", "people talk", "somebody works", "a sound", "in a talk", "right after a talk", "right after a talk", "a sound", BESIDE[1]], got[0]
    of, new, _ = got[1]
    assert (of["nobody there"], new["nobody there"], of["somebody works"], new["somebody works"], new["a sound"]) == (2, 2, 2, 1, 1), got[1]
    # Somebody at the desk, and every 55 s a face behind them: they work, and nobody came.
    behind = [(at, "a grey sky", {**one, "happened": {"entries": [{"n": n, "kind": ("face_came", "face_gone")[n % 2], "at_us": n} for n in range(at // 55 + 1)]}}) for at in range(0, 2_400, 5)]
    assert set(day(behind)[0]) == {"somebody works"}
    many = [(n * 10, f"q{chr(97 + n)}q w{chr(97 + n)}w", empty) for n in range(20)]
    # Left out of the count, and still what others are held against.
    of, new, _ = day([*many, *((n + 300, words, world) for n, words, world in many)], without=[(0, 1_000_000 + 200_000), (1_000_000 + 200_000, 1_000_000 + 300_000)])[1]
    assert (of["nobody there"], new["nobody there"]) == (20, 0)
    apart = lambda n: [(at * 100, words, world) for at, (_, words, world) in enumerate(many[:n])]  # noqa: E731
    assert [tell(*day(steps)[1])["nobody there"] for steps in (apart(10), apart(9), many)] == [1.0, 0.0, 0.0], "twenty thoughts in one moment are one case"
    # One sound in ten pictures is one occasion, ten heard one after the other are ten, ten first seen together one.
    heard = lambda *ns: {**one, "happened": {"entries": [{"n": 1, "kind": "left", "at_us": 1}, *({"n": n, "kind": "sudden_sound", "at_us": n} for n in ns)]}}  # noqa: E731
    before = (0, "a red cup", {**one, **old})
    sounds = lambda worlds: day([before, *((n * 4 + 4, f"q{chr(97 + n)}q w{chr(97 + n)}w", world) for n, world in enumerate(worlds))])[1][2]["a sound"]  # noqa: E731
    assert [sounds([heard(2)] * 10), sounds([heard(*range(2, n + 3)) for n in range(10)]), sounds([heard(*range(2, 12))] * 10)] == [1, 10, 1]
    # Ten who come and go 90 s apart are ten, however close each minute lies to the next.
    comers = [(at, "a grey sky", {**one, "happened": {"entries": [{"n": n, "kind": ("arrived", "left")[n % 2], "at_us": n} for n in range(at // 90 + 1)]}}) for at in range(0, 990, 5)]
    assert day(comers)[1][2]["somebody comes or goes"] == 10, day(comers)[1][2]
    world = lambda n, seen, **more: {"people_in_view": seen, "here": {"someone": True}, "happened": {"entries": [{"n": k, "kind": "arrived", "at_us": k} for k in range(n)]}, **more}  # noqa: E731
    steps = ((0, 1, 0, False), (10, 2, 0, False), (100, 2, 0, False), (200, 3, 0, False), (230, 3, 1, False), (900, 4, 0, True), (1_100, 4, 0, False))
    found, credited = [(at * 1_000, 0, 0, 0, world(n, seen, conversation_open=talk), "thought: a grey sky", 0) for at, n, seen, talk in steps], {}
    # Told as it came about: its page's own clock stands at the entry's time.
    seen_pages = [(at, n - 1, given) for (at, _, _, _, given, _, _), (_, n, _, _) in zip(found, steps)]
    assert who_came(found, {}, seen_pages) == [(10_000, "arrived", False), (200_000, "arrived", True), (900_000, "arrived", False)], who_came(found, {}, seen_pages)
    assert list(kinds(found, {}, credited=credited)) and credited == {10_000: 10_000, 200_000: 200_000}, "the one in a talk is no occasion"
    # Somebody in view goes: their face last seen 55 s before the last sign of them, "left" told 70 s after it, and the first whole thought 0, 5, 10 and 40 s behind that. The two clocks begin elsewhere.
    def gone(seen, late):
        given = lambda s: {"people_in_view": seen if s <= 45 else 0, "happened": {"entries": [{"n": 1, "kind": "left", "at_us": 170 * 10**6, "since_us": 100 * 10**6}] if s >= 170 else []}}  # noqa: E731
        its = [(9_000_000 + s * 1_000, s * 10**6, given(s)) for s in range(0, 300, 5)]
        return who_came([(at, 0, 0, 0, one, "", 0) for at, us, one in its if not 170 * 10**6 <= us < (170 + late) * 10**6], {}, its)
    assert [gone(1, late) for late in (0, 5, 10, 40)] == [[(9_170_000 + late * 1_000, "left", True)] for late in (0, 5, 10, 40)] and gone(0, 10) == [(9_180_000, "left", False)]
    # An hour alone is six of ten minutes, and whoever is gone for over a minute has begun anew.
    alone = [(n * 20, f"q{n}", empty) for n in range(180)]
    assert day([(at, "a grey sky", world) for at, _, world in alone])[1][2]["nobody there"] == 6
    assert day([(at, "a grey sky", empty) for at in (0, 50, 100, 161, 200)])[1][2]["nobody there"] == 2
    # Arena's desk: somebody works all the time, and seven thoughts in a row come to nothing, nine times. One scene. Who was really gone meanwhile, or came to nothing with nobody there, begins anew.
    desk = [(n * 10_000, n % 40 < 7) for n in range(360)]
    whole = [(at, 0, 0, 0, one, "thought: a grey sky", 0) for at, cut in desk if not cut]
    works = lambda lost: count(kinds(whole, {}, lost=lost))[2]["somebody works"]  # noqa: E731
    assert [works([(at, there) for at, cut in desk if cut]) for there in (True, False)] == [6, 9] and works(()) == 9, [works([(at, True) for at, cut in desk if cut]), works(())]
    # A door that lets fifty thoughts an hour through: by the senses the still hour is one scene again, and whoever was out of view for a while begins a new one. A minute of talk between is a scene between.
    few = [(at, 0, 0, 0, {**one, "heard": {"spoke_ms_ago": 1_000 if talks else 90_000}}, "thought: a grey sky", 0) for at, talks in ((n * 72_000, False) for n in range(50))]
    view = [(at, True) for at in range(0, 3_600_000, 10_000)]
    as_kinds = lambda its: runs((at, "somebody works" if yes else "nobody there") for at, yes in its)  # noqa: E731
    gone = [(at, not 1_000_000 < at < 1_200_000) for at, _ in view]
    say = [(*few[21][:4], {**one, "heard": {"spoke_ms_ago": 1_000}}, *few[21][5:]) if n == 21 else each for n, each in enumerate(few)]
    works = lambda these, **more: count(kinds(these, {}, **more))[2]["somebody works"]  # noqa: E731
    assert [works(few), works(few, lasts=as_kinds(view)), works(few, lasts=as_kinds(gone)), works(say, lasts=as_kinds(view))] == [50, 6, 7, 7], [works(few), works(few, lasts=as_kinds(view)), works(few, lasts=as_kinds(gone)), works(say, lasts=as_kinds(view))]
    # Others talk behind somebody who types: they work, by the eyes, and only for as long as that is said.
    assert [at_work([(0, True)], at) for at in (3_000, 3_001)] == [True, None] and at_work([(0, False)], 10) is False and at_work([], 0) is None
    # Arena's second: speech in the room all hour, and just the readings before every other thought are missing. Never more scenes of work for it, and none of talk, and too much is unknown for a score.
    speech = [(*one_[:4], {**one, "heard": {"spoke_ms_ago": 1_000}}, *one_[5:]) for one_ in few]
    eyes = [(at, True) for at in range(0, 3_600_000, 1_000)]
    holes = [(at, yes) for at, yes in eyes if not 68_000 < at % 144_000 <= 72_000]
    for given, thoughts, scenes in ((eyes, 50, 6), (holes, 25, 5)):
        of, _, occasions = count(kinds(speech, {}, works=given, lasts=as_kinds(view)))
        assert (of["somebody works"], occasions["somebody works"], of["people talk"], of[UNKNOWN]) == (thoughts, scenes, 0, 50 - thoughts), (of, occasions)
    # A "no" of the eyes is one: they talk.
    assert {kind for _, _, kind, _ in kinds(speech, {}, works=[(at, False) for at, _ in eyes], lasts=runs((at, "people talk") for at, _ in view))} == {"people talk"}
    # Arena's: half the recording is missing, or all of it is another hour's. That nobody knows is no scene, and it is said.
    half = [one for one in view if one[0] < 1_800_000]
    assert works(few, lasts=as_kinds(half)) == 6 and round(missing(half, 0, 3_600_000), 1) == 0.5 and missing(view, 0, 3_600_000) == 0
    assert missing([(at + 3_600_000, yes) for at, yes in view], 0, 3_600_000) == 1
    # Out of view for half a minute, or for two moments far apart with nothing known between, is no minute.
    blink = [(at, not 1_000_000 < at < 1_030_000) for at, _ in view]
    assert works(few, lasts=as_kinds(blink)) == 6 and works(few, lasts=as_kinds([(at, at not in (1_000_000, 1_200_000)) for at in (*range(0, 1_000_001, 10_000), *range(1_200_000, 3_600_000, 10_000))])) == 6
    noisy = [(at, 0, 0, 0, {**one, "heard": {"spoke_ms_ago": 1_000}}, "thought: a grey sky", 0) for at in (0, 2_000, 40_000)]
    assert [kind for _, _, kind, _ in kinds(noisy, {}, works=[(0, True)])] == ["somebody works", "somebody works", UNKNOWN] and [kind for _, _, kind, _ in kinds(noisy[:1], {}, works=[(0, False)])] == ["people talk"]
    # Behind a door no thought falls into the quiet between (Arena, 8226067622): twelve times others talk for 40 s, two minutes apart, three thoughts each. Twelve, as with a thought in each quiet; and one where they never stop.
    # Read from a bus as it lies on the disk, both topics each second.
    def scenes(heard_until, open_until=0, thinks=(5, 15, 25), eyes_say=False, every=120, cut=(), later=0):
        world = lambda s: {**one, "conversation_open": s % every < open_until, "heard": {"spoke_ms_ago": 1_000 if s % every < heard_until else 90_000}}  # noqa: E731
        its = [(s, (s + later) * 1_000) for s in range(12 * every)]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "bus.jsonl").write_text("\n".join(json.dumps({"t": topic, "at": at, "b": body}) for s, at in its for topic, body in (("world/doing", {"kind": "working" if eyes_say else "sitting"}), ("world/state", world(s)))))
            works, _, lasts, had = senses([str(pathlib.Path(folder, "bus.jsonl"))])
        thought = [(at, 0, 0, 0, world(s), "thought: a grey sky", 0) for s, at in its if s % every in thinks]
        return count(kinds(thought, {}, lost=[(at, True) for s, at in its if s % every in cut], works=works, lasts=lasts, had=had))
    assert [scenes(40)[2]["people talk"], scenes(40, thinks=(5, 15, 25, 80))[2]["people talk"], scenes(120)[2]["people talk"], scenes(40, eyes_say=True)[2]["people talk"]] == [12, 12, 3, 0]
    # Two that were let go in each quiet make no talk of it (Arena, 8226914727); nor do they part one that never stops.
    assert [scenes(until, cut=(60, 90))[2]["people talk"] for until in (40, 120)] == [12, 3]
    # A talk with it, of which no thought was asked: what comes behind each is right after a talk, twelve times, however many thoughts, and nobody only works there.
    of, _, occasions = scenes(0, open_until=30, thinks=(35, 60, 100))
    assert of["right after a talk"] == 36 and occasions["right after a talk"] == 12 and not of["somebody works"], (of, occasions)
    # So is one of four seconds, wherever the clock's tens fall (Arena's second).
    for later in range(10):
        of, _, occasions = scenes(180, open_until=5, thinks=(6, 8), every=180, later=later)
        assert (of["right after a talk"], sum(of.values()), occasions["right after a talk"]) == (24, 24, 12), (later, of, occasions)
    # Whether a quiet lasted a minute doesn't hang on where the clock's tens fall (Arena, 8227767310): speech till 35 s is one till 65, so of 120 there are 55 left, and of 125 a minute.
    for later in range(10):
        assert [scenes(65, every=every, later=later)[2]["people talk"] for every in (120, 124, 125)] == [3, 3, 12], later
    # The thoughts in one talk are one, though they lie minutes apart; and a quiet of under a minute ends nothing.
    assert scenes(0, open_until=120)[2]["in a talk"] == 3 and scenes(0, open_until=80, thinks=(5, 70))[2]["in a talk"] == 3
    # Two stretches of one build, and another build between them that has a thought, a talk and a sitter just before the second (Arena, 8230214649): nothing of it is counted, and nothing of it changes what is.
    def split(between):
        world = lambda s: {**one, "conversation_open": between and 1_790 <= s < 1_800, "heard": {"spoke_ms_ago": 90_000}}  # noqa: E731
        bus = [(s * 1_000, True) for s in range(3_600)], [(s * 1_000, world(s)) for s in range(3_600)]
        its = [(s * 1_000, 0, 0, 0, {**one, "happened": {"entries": []}}, f"thought: {word} cup, {word} sky", 0) for s, word in ((100, "red"), (200, "green"), (1_810, "yellow"), (1_900, "purple"))]
        its += [(1_795_000, 0, 0, 0, world(1_795), "thought: yellow cup, yellow sky", 0)] if between else []
        return by_stretches([(one, None) for one in sorted(its, key=lambda one: one[0])], {}, [], bus, [(0, 600_000), (1_800_000, 3_600_000)])
    alone, beside = split(False), split(True)
    assert alone == beside and [(why, sums[0]["somebody works"], sums[1]["somebody works"], sums[2]["somebody works"]) for why, sums in alone] == [(None, 2, 2, 1)] * 2, (alone, beside)
    assert by_stretches([], {}, [], ([], []), [(0, 600_000)])[0][0].startswith("NO TABLE")
    # What its small look alone began is a thought like any, and with nobody there none that says something new. With somebody there it may be, and they can tell.
    dreams = [(0, {"mouse", "moved"}, "nobody there", True), (1_000, {"mouse", "moved"}, "nobody there", False), (2_000, {"quiet", "night"}, "nobody there", False)]
    assert count(dreams, whys=["looked", "a place", "an hour"]) == (count(dreams)[0], count(dreams)[1] - collections.Counter({"nobody there": 1}), count(dreams)[2], collections.Counter({("nobody there", "all"): 2, ("nobody there", "new"): 1})), count(dreams, whys=[])
    by_day = [(at, words, "somebody works", first) for at, words, _, first in dreams]
    assert count(by_day, whys=["looked", "a place", "an hour"])[:3] == count(by_day) and count(by_day)[1]["somebody works"] == 2 == count(dreams)[1]["nobody there"]
    assert sees.moment_of("2026-12-31 16:00:30") - sees.moment_of("2026-12-31 16:00") == 30_000
    # Asked in one millisecond: a thought its look began, a question beside it, one that came to nothing, and one an hour began. Each keeps its own word, however they stand in the file (Arena, 8234512100).
    asks = [("s-1", "clock", "looked", "whole", "red cup"), ("s-1-skills", "skills", "an hour", "whole", "yes"), ("s-2", "clock", "a place", "let go", ""), ("s-3", "clock", "an hour", "whole", "grey sky")]
    for order in itertools.permutations(asks):
        rows = [row for name, cause, new, ended, words in order for row in ({"by": "stream", "id": name, "at_ms": 5_000, "what": "facts", "words": {"world": empty}}, {"by": "stream", "id": name, "at_ms": 5_000, "what": "asked", "facts": {"round": 1, "cause": cause, "new": new}, "words": {}},
                                                                            {"by": "stream", "id": name, "at_ms": 5_100, "what": "answered", "facts": {"ended": ended}, "words": {"text": f"thought: a {words}"}})]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            its, whys = zip(*sees.thoughts_and_why(folder, 0, 10**13))
            assert sorted(whys) == ["an hour", "looked"] and count(kinds(its, {}), whys=whys)[3] == {("nobody there", "all"): 1, ("nobody there", "new"): 1}, order
    # Over a boundary it counts once in both windows together.
    parts = [day([(at, "a grey sky", empty) for at in range(0, 300, 20)], without=[without])[1][2]["nobody there"] for without in ((0, 1_150_000), (1_150_000, 10**13))]
    assert sum(parts) == 1, parts
    print("test: green")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        clock = sees.moment_of
        out = [(clock(sys.argv[n + 1]), clock(sys.argv[n + 2])) for n, word in enumerate(sys.argv) if word == "--without"]
        spans = [(clock(sys.argv[n + 1]), clock(sys.argv[n + 2])) for n, word in enumerate(sys.argv) if word == "--stretch"]
        if spans:
            if "--bus" not in sys.argv or any(end <= begin for begin, end in spans) or any(a[1] > b[0] for a, b in zip(sorted(spans), sorted(spans)[1:])):
                sys.exit("--stretch needs --bus, and each stretch behind the one before")
            its = by_stretches(list(sees.thoughts_and_why(sys.argv[1], min(spans)[0], max(end for _, end in spans))), events(sys.argv[1]), nothing(sys.argv[1]), read(sys.argv[sys.argv.index("--bus") + 1:]), sorted(spans), out)
            for (begin, end), (why, sums) in zip(sorted(spans), its):
                print(f"\n{' to '.join(sees.datetime.datetime.fromtimestamp(at / 1_000, with_me.ZONE).strftime('%H:%M:%S') for at in (begin, end))}, by the senses, by itself:\n")
                print(why) if why else (tell(*sums[:3]), tell_looked(sums[3]))
            print("\n**All of them, added:**\n")
            if any(why for why, _ in its):
                sys.exit("NO SUM: one of them has no table")
            *sums, looked = (sum((sums[n] for _, sums in its), collections.Counter()) for n in range(4))
            tell(*sums)
            tell_looked(looked)
            sys.exit()
        both = list(sees.thoughts_and_why(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00")))
        found, whys = [one for one, _ in both], [why for _, why in both]
        named = events(sys.argv[1])
        credited = {}
        given = pages(sys.argv[1])
        lost = nothing(sys.argv[1])
        tell(*count(kinds(found, named, credited=credited, lost=lost), out))
        without = count(kinds(found, named), out)[2]
        print("\nOf the occasions, begun anew only because thoughts between had come to nothing, and left out above: " + (", ".join(f"{kind} {more}" for kind, more in ((kind, without[kind] - count(kinds(found, named, lost=lost), out)[2][kind]) for kind in KINDS) if more) or "none"))
        since = sees.clock("--from", "2026-01-01 00:00")
        inside = lambda at: at >= since and not any(a <= at < b for a, b in out)  # noqa: E731
        came = who_came(found, named, given)
        print("\nEach who came or left, whether a face was in view within a minute of it (of the last sign of them, for who left), and the first thought of its occasion; none where a talk or a sound went before:\n\n| | | a face | its occasion began, seconds after |\n|---|---|---|---|")
        # By number and not by the clock: the prints are public.
        for n, (at, kind, face) in enumerate((one for one in came if inside(one[0])), 1):
            print(f"| {n} | {kind} | {'yes' if face else 'no'} | {f'{(credited[at] - at) / 1_000:.0f}' if at in credited else '-'} |")
        seen = {at for at, _, face in came if face}
        its = [at for at, first in credited.items() if inside(first)]
        print(f"\n**{sum(at in seen for at in its)} of the {len(its)} occasions with a face in view.** One without is a case only if somebody in the room says so.")
        if "--bus" in sys.argv:
            works, there, lasts, had = senses(sys.argv[sys.argv.index("--bus") + 1:])
            # Without a time given it is the thoughts' own.
            begin, end = max(since, found[0][0] if found else since), min(sees.clock("--to", "2099-01-01 00:00"), found[-1][0] if found else since)
            inside_ = [yes for at, yes in works if begin <= at < end and inside(at)]
            gone, why = missing(there, begin, end), no_table(there, [one for one in works if inside(one[0])], begin, end)
            if why:
                print(f"\nBy the senses (`--bus`): {why}")
            else:
                print(f"\nBy the senses (`--bus`); `world/state` is missing for {100 * gone:.0f} of 100; the eyes said what somebody does {len(inside_)} times, working or reading in {100 * sum(inside_) / max(1, len(inside_)):.0f} of 100:\n")
                *sums, looked = count(kinds(found, named, lost=lost, works=works, lasts=lasts, had=had), out, whys)
                tell(*sums)
                tell_looked(looked)
        print("\nAs it was till 30 Dec, 11:00, with each face that came or went; no row stands on it:\n")
        tell(*count(kinds(found, named, FACES_TOO, lost=lost), out))
