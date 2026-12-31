#!/usr/bin/env python3
"""Is anything later that somebody waits for? Two heads' `pai-thought replay` over the same recorded hour, held side by side, moment by moment (the PM's R, 8260816815 on #13392). No model, no key, seconds.

    python3 -B what_is_later.py HOUR TODAY NEW [--marks FILE] [--waits-by-the-clock]
    python3 -B what_is_later.py HOUR TODAY NEW --around SECONDS...
    python3 -B what_is_later.py --test

`--waits-by-the-clock`: both replays were given `--waits` with the clock in front (8264735395), so each thought waits for what was said at that moment. Only then do "looks up" and the names a thought wrote have the first bar.
A replay with the waits in turn must never be held against one by the clock; the two printed files don't say which they are.

`--around`: what stood around a moment, that many seconds behind the hour's first line: the thoughts of both by their words, the events by their kinds, and who is turned to the lamp, each a letter (`*`: the eyes know them). No name and no word of anybody.

HOUR: the recording as it was played, one JSON a line, {"t": topic, "at": ms, "b": body}; TODAY and NEW: what the two replays printed. `--marks`: moments that a reader of the hour marked, `at` in ms as the first word of each line:
where a friend would act at once. **Prints kinds, counts and seconds: no words of anybody.**

**What counts.** Each event of the world that began a thought today: that thought names it, and it came since the thought before. For each: how long until the thought that began first after it, today and in the new head.
So does each thought today that began by a word and no event of the recording: a hand, a talk that is over, their call, a timer, somebody turned to it, a line, one who joined. Its moment is when that thought began,
and a thought of the new head by the same word up to 3 s before is that one. **Every word counts but the ones named in `GATHERED`,** so a new one is never forgotten (Quiet 2, 8260964219).
What is gathered on purpose by the list of G (8260845283) began thoughts today and has no bar: it stands in a table of its own.
An event that today was only told along with some other thought has no bar, as nobody made it soon on purpose; it stands in a table of its own. Each mark has today's wait as its bar, whatever began that thought.
A find of a look (`--found` in the replay) has the same bar where somebody came of whom no sense knows, seen twice, or the thing wasn't here before; which it was the new replay says (`kind`). Of whom the eyes know too (Brain Loop, 8262038725) stands among what is gathered. Any other may be gathered, but has to be told:
in how many a thought came behind it at all.

**Bars, set on 1 January, 0:35, before any new head:**
1. none of the moments that began a thought today waits more than 3 s longer. 3 s is how long the replay has each question take, so a moment that falls into another question may move by that much and nothing is later;
2. no mark waits more than 3 s longer;
3. no find goes without a thought that had one today.
An hour with fewer than ten such moments: no verdict on the first. Both replays have to be of the same hour, or it ends."""
import argparse, bisect, collections, contextlib, io, json, pathlib, sys, tempfile  # noqa: E401

MORE = 3_000
# What the list of G gathers: words of a thought (`stream.rs`) and kinds of events. `turned again`: with nobody arrived since the last turn. `let go before`: begun anew, its reason stands at the thought before it.
GATHERED = {"clock", "gathered", "looked", "a place", "a look", "picture", "first", "let go before", "turned again", "air", "room_quiet", "room_busy", "face_came", "face_gone", "facing", "facing_away",
            # The world's facts for the same.
            "the air", "dark or light", "the light", "the room", "music"}
# What a thought said it waits for: with the list in turn another one waits as soon as there are fewer thoughts, so no bar. By the clock it has one.
WAITED_FOR = {"looks up", "their talk", "their call", "another person", "laughter", "food or drink", "a stretch", "a thing that moves"}
PASSES = "a look: somebody the eyes know too"
GATHERED.add(PASSES)


def read(path):
    """(the thoughts [(at, by, events)], the last line)"""
    rows = [json.loads(line) for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines() if line.startswith("{")]
    if not rows or "thoughts" not in rows[-1]:
        sys.exit(f"{path}: no last line, so the replay didn't end")
    word = lambda row: "turned again" if row["by"] == "turned" and row.get("arrived_since_the_last") is False else row["by"]
    return [(row["at"], word(row), row.get("events", [])) for row in rows[:-1] if "by" in row], rows[-1]


def events(path):
    out = []
    with open(path, encoding="utf-8") as lines:
        for line in lines:
            if '"world/events"' in line:
                row = json.loads(line)
                if row.get("t") == "world/events":
                    out.append((row["at"], row["b"].get("kind")))
    return sorted(out, key=lambda one: one[0])


def wait(thoughts, at):
    """How long until the first thought from then on, in ms; None if none came."""
    n = bisect.bisect_left(thoughts, at, key=lambda one: one[0])
    return thoughts[n][0] - at if n < len(thoughts) else None


def began_one(thoughts, at, kind):
    n = bisect.bisect_left(thoughts, at, key=lambda one: one[0])
    return n < len(thoughts) and kind in thoughts[n][2]


def by_a_word(thoughts, kinds):
    """[(the word, when)] of the thoughts that no event of the recording stands for."""
    out = []
    for at, by, its in thoughts:
        if by != "event":
            out.append((by, at))
        elif not set(its) & kinds:
            out.append((its[0] if its else by, at))
    return out


def wait_by(thoughts, at, word):
    same = any(at - MORE <= then < at and (by == word or word in its) for then, by, its in thoughts)
    return 0 if same else wait(thoughts, at)


def later(today, new):
    return today is not None and (new is None or new > today + MORE)


def seconds(ms):
    return "none came" if ms is None else f"{ms / 1000:.1f}"


def middle(waits):
    waits = sorted(float("inf") if one is None else one for one in waits)
    one = waits[len(waits) // 2]
    return "none came" if one == float("inf") else f"{one / 1000:.1f}"


def table(rows):
    print("| | moments | today, the middle, s | new | later by more than 3 s | the longest of those, today → new, s |\n|---|---:|---:|---:|---:|---|")
    each = collections.defaultdict(list)
    for kind, today, new in rows:
        each[kind].append((today, new))
    for kind, waits in sorted(each.items(), key=lambda one: -len(one[1])):
        late = [(today, new) for today, new in waits if later(today, new)]
        worst = max(late, key=lambda one: float("inf") if one[1] is None else one[1] - one[0], default=None)
        print(f"| {kind} | {len(waits)} | {middle([one[0] for one in waits])} | {middle([one[1] for one in waits])} | {len(late)} | {f'{seconds(worst[0])} → {seconds(worst[1])}' if worst else '–'} |")
    return sum(later(today, new) for _, today, new in rows)


def around(hour, today_file, new_file, seconds):
    told = {"today": read(today_file)[0], "new": read(new_file)[0]}
    with open(hour, encoding="utf-8") as lines:
        rows = [row for row in (json.loads(line) for line in lines if '"world/' in line) if row.get("t") in ("world/events", "world/state")]
    first = min(json.loads(line)["at"] for line in open(hour, encoding="utf-8") if line.strip())
    letters = {}
    for second in seconds:
        at = first + second * 1000
        shown = [(one[0], f"{name}: {one[1]}{' ' + ' '.join(one[2]) if one[2] else ''}") for name, thoughts in told.items() for one in thoughts]
        was = None
        for row in sorted(rows, key=lambda row: row["at"]):
            if row["t"] == "world/events":
                shown.append((row["at"], f"event {row['b'].get('kind')}"))
                continue
            there = [(letters.setdefault((one.get("visit") or {}).get("id"), f"p{len(letters) + 1}"), one) for one in row["b"].get("people") or [] if (one.get("visit") or {}).get("id")]
            now = " ".join(f"{name}{'*' if one.get('person') else ''}{' turned' if one.get('facing') is True else ''}" for name, one in there) or "nobody"
            if now != was:
                shown.append((row["at"], f"in view: {now}"))
                was = now
        print(f"\n**around {second:g} s**\n")
        for when, what in sorted(shown, key=lambda one: one[0]):
            if at - 45_000 <= when <= at + 100_000 and not what.startswith(("event paused", "event outcome", "event talking")):
                print(f"- {(when - at) / 1000:+.1f} {what}")


def words(held):
    return {True: "HELD", False: "MISSED", None: "NO VERDICT"}[held]


def compare(hour, today_file, new_file, marks=None, by_the_clock=False):
    no_bar = GATHERED if by_the_clock else GATHERED | WAITED_FOR
    (today, sum_today), (new, sum_new) = read(today_file), read(new_file)
    if sum_today["minutes"] != sum_new["minutes"] or {t: one["read"] for t, one in sum_today["topics"].items() if t == "world/events"} != {t: one["read"] for t, one in sum_new["topics"].items() if t == "world/events"}:
        sys.exit("the two replays aren't of the same hour")
    print(f"thoughts an hour: today {sum_today['an_hour']}, new {sum_new['an_hour']}, over {sum_today['minutes']} minutes")
    for name, one in (("today", sum_today), ("new", sum_new)):
        says = one.get("the_world_says_of_100_looks")
        if says and min(says.values()) < 50:
            print(f"**{name}: at fewer than half of the looks the world said {', '.join(what for what, much in says.items() if much < 50)}: was the hour taken through that train's own `pai-world` first?**")
    by_it, along = [], []
    happened = events(hour)
    for at, kind in happened:
        (by_it if began_one(today, at, kind) else along).append((kind, wait(today, at), wait(new, at)))
    by_it += [(word, 0, wait_by(new, at, word)) for word, at in by_a_word(today, {kind for _, kind in happened})]
    ms = lambda s: None if s is None else round(s * 1000)
    kinds = {"who": "a look: somebody no sense knows of", "new": "a look: a thing that is new here", "passes": PASSES}
    told_today = {one["at"]: one["thought_s"] for one in sum_today.get("found", {}).get("each", [])}
    each = sum_new.get("found", {}).get("each", [])
    if each and "kind" not in each[0]:
        print("**the new replay doesn't say of which kind each find was, so somebody whom a look saw has no bar here**")
    by_it += [(kinds[one["kind"]], ms(told_today[one["at"]]), ms(one["thought_s"])) for one in each if one.get("kind") in kinds and told_today.get(one["at"]) is not None]
    gathered = [one for one in by_it if one[0] in no_bar]
    by_it = [one for one in by_it if one[0] not in no_bar]
    print("\n**What began a thought today**\n")
    late = table(by_it)
    print("\n**What began one today and is gathered on purpose, no bar**\n")
    table(gathered)
    if by_the_clock:
        print("\n*Said by whoever ran it: both replays had their waits by the clock.*")
    print("\n**What was told along with another, no bar**\n")
    table(along)
    marked = []
    if marks:
        marked = [("a mark", wait(today, at), wait(new, at)) for at in (int(line.split()[0]) for line in pathlib.Path(marks).read_text(encoding="utf-8").splitlines() if line.strip() and line.split()[0].isdigit())]
        print("\n**Where a friend would act at once**\n")
    late_marks = table(marked) if marked else 0
    finds = [{one["at"]: one["thought_s"] for one in total.get("found", {}).get("each", [])} for total in (sum_today, sum_new)]
    if finds[0].keys() != finds[1].keys():
        sys.exit("the two replays weren't given the same finds")
    lost = sum(finds[0][at] is not None and finds[1][at] is None for at in finds[0])
    print(f"\nfinds: {len(finds[0])}, of them with no thought behind them any more: {lost}")
    one = not late if len(by_it) >= 10 else None
    two = not late_marks if marked else None
    three = not lost if finds[0] else None
    print(f"\n- none that began one today later **{words(one)}** ({late} of {len(by_it)}) · no mark later **{words(two)}** ({late_marks} of {len(marked)}) · each find still told **{words(three)}** ({lost} of {len(finds[0])})")
    return one, two, three


def test():
    with tempfile.TemporaryDirectory() as folder:
        put = lambda name, rows: (path := pathlib.Path(folder, name)).write_text("\n".join(map(json.dumps, rows)) + "\n") and path
        hour = put("hour", [{"t": "world/state", "at": 0, "b": {}}] + [{"t": "world/events", "at": n * 60_000, "b": {"kind": "arrived"}} for n in range(1, 13)] + [{"t": "world/events", "at": 61_000, "b": {"kind": "air"}}])
        def print_(name, after, minutes=15, told=1.0):
            return put(name, [{"at": n * 60_000 + after(n), "by": "event", "events": ["arrived"]} for n in range(1, 13)]
                       + [{"thoughts": 12, "an_hour": 48.0, "minutes": minutes, "topics": {"world/events": {"read": 13, "unreadable": 0}}, "found": {"each": [{"at": 5, "look_s": 0.5, "thought_s": told}]}}])
        today = print_("today", lambda n: 100)
        marks = pathlib.Path(folder, "marks")
        marks.write_text("120000 somebody comes in\n")
        with contextlib.redirect_stdout(io.StringIO()) as shown:
            assert compare(hour, today, print_("same", lambda n: 2_900), marks) == (True, True, True)
            assert "| air | 1 | 59.1 | 1.9 | 0 | – |" in shown.getvalue(), shown.getvalue()
            assert compare(hour, today, print_("one", lambda n: 9_000 if n == 2 else 100, told=None), marks) == (False, False, False)
            assert compare(hour, today, today) == (True, None, True)
        turned = [(10_000, "turned", []), (50_000, "event", ["joined"]), (70_000, "clock", []), (90_000, "event", ["arrived"])]
        assert by_a_word(turned, {"arrived"}) == [("turned", 10_000), ("joined", 50_000), ("clock", 70_000)]
        # A hand's thought names no event: later in the new head it has to be seen. The air may be later.
        end = {"thoughts": 12, "an_hour": 48.0, "minutes": 15, "topics": {"world/events": {"read": 13, "unreadable": 0}}}
        beside = lambda name, ms, word: put(name, [{"at": n * 60_000 + 100, "by": "event", "events": ["arrived"]} for n in range(1, 13)] + [{"at": 750_000 + ms, "by": word}, {"at": 800_000, "by": "clock"}, end])
        for word, held in (("touch", False), ("a word nobody knows yet", False), ("own", False), ("looks up", True)):
            with contextlib.redirect_stdout(io.StringIO()):
                assert compare(hour, beside("a", 0, word), beside("b", 9_000, word))[0] is held, word
                # By the clock the look it promised has a bar like a hand.
                if word == "looks up":
                    assert compare(hour, beside("a", 0, word), beside("b", 9_000, word), by_the_clock=True)[0] is False
                    assert compare(hour, beside("a", 0, word), beside("b", 2_000, word), by_the_clock=True)[0] is True
        assert wait_by([(8_000, "turned", []), (20_000, "clock", [])], 10_000, "turned") == 0 and wait_by([(8_000, "clock", []), (20_000, "clock", [])], 10_000, "turned") == 10_000
        seen = put("seen", [{"t": "act/now", "at": 0, "b": {}}] + [{"t": "world/state", "at": at, "b": {"people": [{"visit": {"id": "v-secret"}, "person": "name-secret", "facing": at > 60_000}]}} for at in (50_000, 59_000, 61_000)] + [{"t": "world/events", "at": 60_000, "b": {"kind": "arrived"}}])
        with contextlib.redirect_stdout(io.StringIO()) as shown:
            around(seen, today, today, [60.0])
        assert all(line in shown.getvalue() for line in ("- -10.0 in view: p1*\n", "- +1.0 in view: p1* turned\n", "- +0.0 event arrived\n", "- +0.1 today: event arrived\n")) and "secret" not in shown.getvalue(), shown.getvalue()
        # Whom a look saw may not wait, a cup that was moved may.
        def by_a_look(name, kind, told):
            return put(name, [{"at": n * 60_000 + 100, "by": "event", "events": ["arrived"]} for n in range(1, 13)] + [{**end, "found": {"each": [{"at": 5, "kind": kind, "thought_s": told}]}}])
        for kind, held in (("who", False), ("new", False), ("passes", True), ("thing", True), ("them", True)):
            with contextlib.redirect_stdout(io.StringIO()):
                assert compare(hour, by_a_look("a", kind, 1.0), by_a_look("b", kind, 40.0))[::2] == (held, True), kind
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                compare(hour, today, print_("other", lambda n: 100, minutes=20))
            raise AssertionError("two hours were taken for one")
        except SystemExit:
            pass
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--marks")
    given.add_argument("--waits-by-the-clock", action="store_true")
    given.add_argument("--around", nargs="+", type=float)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if len(given.files) != 3:
        sys.exit(__doc__)
    if given.around:
        return around(*given.files, given.around)
    compare(*given.files, given.marks, given.waits_by_the_clock)
    return None


if __name__ == "__main__":
    main()
