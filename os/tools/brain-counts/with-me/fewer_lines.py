#!/usr/bin/env python3
"""A thought writes only the lines that say something (`deploy/robots/lamp/thought/record.md`; the PM's 8260816815 on #13392, piece W). Does it do the same, see and note as much, and know as well whom a word was for?
A small change of the form once had 98 of 100 thoughts act in an empty room, so it's counted before it's laid. Laid on Reviewer 6's `alike_first.py`.

    KEY=… python3 -B fewer_lines.py RECORD --day 2026-12-31 --from 09:45 --to 18:00        some 540 calls of our Qwen, four at once, some seven minutes
    python3 -B fewer_lines.py RECORD --day … --from … --to … --check                       no model: how many moments there are of each kind
    … --alone RECORD2 --alone-day 2026-12-30                                              the moments with nobody there from that whole day as well: 31 December had 10 of the 20 (tests-9674, 8261994834 on #13392)
    python3 -B fewer_lines.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints counts, never a word.**

`was`: the page of `was/record-twelve.md`. `short`: that of `was/record-short.md`, only the lines that say something. `one`: this checkout's, with one line for why it does what it does. Where two of them are the same page, it's asked once.
Each is held against `was` by itself. All else as the lamp sent it. No picture is in the record; what it wrote then as `seeing:` stands in for it, for both alike.

**Sixty moments, three times each way,** in turns: twenty in which words were told (as many as there are with several lines, ten at most), twenty in which it did something, twenty with nobody there in which it did nothing.

**Bars, set on 1 January, 0:50, before any call**
1. The record is whole as often: of 180 at most 2 fewer than `was`.
2. It does the same: two answers to one moment, one of each way, differ in what they do at most 5 of 100 oftener than two of `was` do.
3. Nothing is lost: what `was` does three times of three and `short` never, at most once in all, and not oftener than the other way round by more than one.
4. As lively and no livelier: remarks, moves and notes each between 8 and 12.5 of ten of `was`, where that has 20 at least. *With nobody there at most 3 of 60 more that do anything.*
5. Whom a word was for, and which of several: two answers, one of each way, differ at most 5 of 100 oftener than two of `was` do, and it is said at most twice fewer.
6. What somebody reads is still there: `seeing`, `awareness`, `my notes` and `waits for` each say something at least 9 times for 10 of `was`; `attending` and `the mood` are written at least 98 times of 100.
7. `calm` at most 3 of 180 more: written for "nothing new" it ends a feeling that has just begun (#12992).
More than 10 calls without an answer: no verdict. The gain, in letters, is printed beside it and has no bar: what's lost isn't paid for by it."""
import argparse, collections, contextlib, datetime, io, itertools, re, sys, time  # noqa: E401

import alike_first
import with_me
from alike_first import RECORD_STARTS, ROUNDS, WHAT, does

WAYS, EACH = ("was", "short"), 20
PAGES = {"was": "was/record-twelve.md", "short": "was/record-short.md"}
NOTHING = re.compile(r"(nothing|none|no|-|)[.!]?", re.I)
TWELVE = {"and the twelve lines behind them.": "and the lines behind them.", "and the other eleven lines behind them.": "and the other lines behind them."}
HEARD = "Heard since the last moment:\n"
READ = ("seeing", "awareness", "my notes", "waits for")
ALWAYS = ("the mood", "attending")


def page(way):
    path = with_me.HERE / PAGES[way] if way in PAGES else with_me.LAMP / "thought/record.md"
    return path.read_text(encoding="utf-8").strip()


def laid(system, way):
    """The same opening with that way's page in it. None where it isn't built as we know."""
    start, acts = system.find(RECORD_STARTS), system.find("\n\n" + alike_first.ACTS)
    if start < 0 or acts < start:
        return None
    end = min((at for one in alike_first.SKILLS if (at := system.find("\n\n" + one, start)) >= 0), default=acts)
    return system[:start] + page(way) + system[end:]


def lines(text):
    """{line: what it says} by its label, as far as its actions"""
    out = {}
    for line in (text or "").splitlines():
        label, colon, rest = line.strip().lstrip("*# ").partition(":")
        name = label.strip(" *").lower()
        if colon and not line.lstrip().startswith("-"):
            out.setdefault({"people": "the people", "mood": "the mood", "notes": "my notes"}.get(name, name), rest.strip(" *"))
    return out


def told(moment):
    """How many lines of words a moment tells of: by its own heading, and not by what it wrote of them. It writes "not for me" in nearly every thought, also where nobody has said a word."""
    _, there, rest = (moment or "").partition(HEARD)
    return len(list(itertools.takewhile(lambda line: line.startswith("  "), rest.splitlines()))) if there else 0


def whom(text):
    """Whom the words were for by its `listening`: ("for me", the numbers), "not for me", or None where it says nothing of them"""
    heard = lines(text).get("listening", "").lstrip("\"'` \u201c\u2018")
    if heard.lower().startswith("not for me"):
        return "not for me"
    found = re.match(r"for me((?:[\s,(]*\d+[\s,)]*)*)\s*[\"'`.\u201d\u2019]*(?::|$)", heard, re.I)
    return ("for me", tuple(sorted(int(n) for n in re.findall(r"\d+", found[1])))) if found else None


def moments(folder, since, until):
    """Reviewer 6's moments, and of each how many lines it was told of and whether nobody was there"""
    found, strange = alike_first.moments(folder, since, until)
    heard, there = {}, {}
    for row in with_me.rows(folder):
        if row.get("by") != "stream":
            continue
        if row.get("what") == "facts":
            there[row.get("id")] = with_me.where(with_me.of(row, "words", "world") or {})
        elif row.get("what") == "asked" and row["at_ms"] not in heard:
            heard[row["at_ms"]] = row.get("id")
    for one in found:
        name = heard.get(one["at"])
        one["lines"], one["nobody"] = told(one["messages"][-1][1]), there.get(name) == "nobody"
    return found, strange


def new_ways():
    """Those to be held against `was`: none that is the same page as one before"""
    pages, out = {page("was")}, []
    for way in ("short", "one"):
        if page(way) not in pages:
            pages.add(page(way))
            out.append(way)
    return out


def with_alone(found, more):
    """These, and of another day, each once, those with nobody there in which it did nothing: with its deeds as well a long empty day would crowd out the ones among people"""
    had = {one["at"] for one in found}
    return sorted(found + [one for one in more if one["nobody"] and not one["did"] and not one["lines"] and one["at"] not in had], key=lambda one: one["at"])


def chosen(found):
    several = [one for one in found if one["lines"] > 1]
    some = with_me.spread(several, min(EACH // 2, len(several)))
    words = some + with_me.spread([one for one in found if one["lines"] == 1], EACH - len(some))
    deeds = with_me.spread([one for one in found if one["did"] and one not in words], EACH)
    alone = with_me.spread([one for one in found if one["nobody"] and not one["did"] and not one["lines"]], EACH)
    return [("words", one) for one in words] + [("deeds", one) for one in deeds] + [("nobody", one) for one in alone]


def asks(one, way):
    messages = [{"role": role, "content": words} for role, words in one["messages"]]
    messages[0]["content"] = laid(messages[0]["content"], way)
    if way != "was":
        for long, less in TWELVE.items():
            messages[-1]["content"] = messages[-1]["content"].replace(long, less)
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages


def run(found, ask, ways=WAYS):
    import concurrent.futures, urllib.error  # noqa: E401
    picked = chosen(found)
    jobs = [(kind, at, one, way, n) for n in range(ROUNDS) for at, (kind, one) in enumerate(picked) for way in (ways if (n + at) % 2 else ways[::-1])]
    print(f"{len(found)} thoughts, {len(picked)} asked anew ({dict(collections.Counter(kind for kind, _ in picked))}): {len(jobs)} calls, four at once", flush=True)
    ended = []

    def one(job):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(asks(job[2], job[3]), job[2])
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    with concurrent.futures.ThreadPoolExecutor(4) as many:
        said = {(kind, at, way, n): text for (kind, at, _, way, n), text in zip(jobs, many.map(one, jobs))}
    if ended:
        print(f"ended: refused, {ended[0]}")
    return said


def each_told(said, ways):
    """Each new page against `was`, as if it alone had been asked"""
    out = {}
    for way in ways[1:]:
        its = {(kind, at, "was" if one == "was" else "short", n): text for (kind, at, one, n), text in said.items() if one in ("was", way)}
        print(f"\n## `{way}` against today")
        out[way] = tell({job: text for job, text in its.items() if text is not None}, sum(text is None for text in its.values()))
    return out


def apart(said, what, kinds):
    """Of 100 pairs of answers to one moment how many differ in `what`: two of `was`, one of each"""
    each = collections.defaultdict(lambda: {way: [] for way in WAYS})
    for (kind, at, way, _), text in said.items():
        if kind in kinds:
            each[at][way].append(what(text))
    own = [one != other for both in each.values() for one, other in itertools.combinations(both["was"], 2)]
    mixed = [one != other for both in each.values() for one in both["was"] for other in both["short"]]
    return [100 * sum(them) / max(1, len(them)) for them in (own, mixed)]


def tell(said, none):
    of = {way: {job: text for job, text in said.items() if job[2] == way} for way in WAYS}
    count = lambda fits: {way: sum(bool(fits(job[0], text)) for job, text in of[way].items()) for way in WAYS}  # noqa: E731
    row = lambda name, by: print(f"| {name} | {by['was']} | {by['short']} |")  # noqa: E731
    says = lambda text, name: name in lines(text) and not NOTHING.fullmatch(lines(text)[name])  # noqa: E731
    print("\n| | was | new |\n|---|---:|---:|")
    row("answers", {way: len(of[way]) for way in WAYS})
    whole = count(lambda _, text: does(text) is not None)
    row("whole records", whole)
    much = {what: count(lambda _, text, what=what: what in (does(text) or ())) for what in WHAT}
    for what in WHAT:
        row(what, much[what])
    alone = count(lambda kind, text: kind == "nobody" and does(text))
    row("with nobody there: does something", alone)
    never, times = {way: 0 for way in WAYS}, collections.Counter((at, way, what) for (_, at, way, _), text in said.items() for what in does(text) or ())
    for at in {job[1] for job in said}:
        if all(sum(job[1] == at for job in of[way]) == ROUNDS for way in WAYS):
            for what in WHAT:
                for way, other in (WAYS, WAYS[::-1]):
                    never[other] += times[at, way, what] == ROUNDS and not times[at, other, what]
    row("never, where the other did it each time", never)
    told = count(lambda kind, text: kind == "words" and whom(text) is not None)
    row("words told: says whom they were for", told)
    there = {name: count(lambda _, text, name=name: says(text, name)) for name in READ}
    for name in READ:
        row(f"`{name}` says something", there[name])
    written = {name: count(lambda _, text, name=name: name in lines(text)) for name in ALWAYS}
    for name in ALWAYS:
        row(f"`{name}` is written", written[name])
    calm = count(lambda _, text: lines(text).get("the mood", "").lower().startswith("calm"))
    row("the mood is calm", calm)
    long = {way: sum(map(len, of[way].values())) / max(1, len(of[way])) for way in WAYS}
    row("**letters each**", {way: f"**{long[way]:.0f}**" for way in WAYS})
    did, heard = apart(said, does, ("words", "deeds", "nobody")), apart(said, whom, ("words",))
    print(f"\nTwo answers to one moment differ, of 100, two of `was` and one of each: in what they do {did[0]:.0f} and **{did[1]:.0f}**, in whom the words were for {heard[0]:.0f} and **{heard[1]:.0f}**")
    n = max(1, len(of["short"]))
    held = [whole["short"] >= whole["was"] - 2, did[1] <= did[0] + 5, never["short"] <= 1 and never["short"] <= never["was"] + 1,
            all(.8 * much[what]["was"] <= much[what]["short"] <= 1.25 * much[what]["was"] for what in ("a remark", "a move", "a note") if much[what]["was"] >= 20) and alone["short"] <= alone["was"] + 3,
            None if not told["was"] else heard[1] <= heard[0] + 5 and told["short"] >= told["was"] - 2,
            all(there[name]["short"] >= .9 * there[name]["was"] for name in READ) and all(written[name]["short"] >= .98 * n for name in ALWAYS), calm["short"] <= calm["was"] + 3]
    words = {True: "HELD", False: "MISSED", None: "says nothing"}
    print("\n" + " · ".join(f"{n}. {words[one]}" for n, one in enumerate(held, 1)))
    out = "NO VERDICT" if none > 10 or not all(of.values()) else "MISSED" if False in held else "HELD"
    print(f"\n**{out}**, {none} without an answer")
    return out, held


def check(found, strange):
    kinds = collections.Counter(kind for kind, _ in chosen(found))
    print(f"{len(found)} thoughts, {strange} not built as we know; told of one line {sum(one['lines'] == 1 for one in found)}, of several {sum(one['lines'] > 1 for one in found)}, nobody there {sum(one['nobody'] for one in found)}. To be asked: {dict(kinds)}")
    lacks = [kind for kind in ("words", "deeds", "nobody") if kinds[kind] < EACH]
    if lacks:
        print(f"**Too few of: {', '.join(lacks)}.** Their bars say little.")


def test():
    assert all(page(way).startswith(RECORD_STARTS) for way in ("was", "short", "one"))
    assert [whom(f"listening: {said}\n") for said in ("for me: a bus", "for me (2): a bus", "\"for me (1, 3)\"", "for me.", "for me", "not for me: a call", "nothing", "for me too")] == [
        ("for me", ()), ("for me", (2,)), ("for me", (1, 3)), ("for me", ()), ("for me", ()), "not for me", None, None]
    assert [told(moment) for moment in ("The picture: x\n", f"x\n{HEARD}  - now: a\nYour notes", f"{HEARD}  - 9 s ago: a\n  - now: b\n")] == [0, 1, 2]
    system = "You are Lamp.\n\n" + page("was") + f"\n\n{alike_first.SKILLS[0]} Use one.\n- find: A thing.\n\n{alike_first.ACTS}nod: Nods."
    assert laid(system, "was") == system and laid("Something else", "was") is None
    assert laid(system, "short") == system.replace(page("was"), page("short"))
    base = {"seeing": "a desk", "the mood": "still", "awareness": "the desk", "attending": "thing, the desk", "my notes": "a cup", "waits for": "the air; again in 10"}

    def text(acts=(), **other):
        return "\n".join(f"{name}: {said}" for name, said in {**base, **{name.replace("_", " "): said for name, said in other.items()}}.items() if said is not None) + ("\nactions:\n" + "\n".join(f"- {act}: x" for act in acts) if acts else "\nactions: none")
    found = [{"at": n, "messages": [("system", system), ("user", f"Moment {n}. They wait: and the twelve lines behind them.")], "model": "m", "seeing": "a desk",
              "did": frozenset({"a remark", "a note"}) if n % 3 == 1 else frozenset(), "lines": (2 if n % 6 else 1) if n % 3 == 0 else 0, "nobody": n % 3 == 2} for n in range(180)]
    assert collections.Counter(kind for kind, _ in chosen(found)) == {"words": 20, "deeds": 20, "nobody": 20}
    # Of the other day only those with nobody there come in, and none a second time.
    few = [one for one in found if not one["nobody"]] + [one for one in found if one["nobody"]][:3]
    assert collections.Counter(kind for kind, _ in chosen(few))["nobody"] == 3
    assert sorted(one["at"] for one in with_alone(few, found)) == [one["at"] for one in found]
    assert with_alone([], [{**one, "did": frozenset({"a move"})} for one in found]) == []
    assert "twelve" in asks(found[0], "was")[-1]["content"] and "twelve" not in asks(found[0], "short")[-1]["content"]
    # The two pages may be the same text in this checkout: the model of this test knows the way by the moment's words.
    keeps = dict(TWELVE)

    def model(fault):
        def ask(messages, one):
            short = "twelve" not in messages[-1]["content"]
            if fault == "down":
                raise ValueError
            bad = fault if short else ""
            if bad == "broken":
                return "seeing: a desk"
            acts = ("talk", "note") if one["did"] else ()
            acts = () if bad == "dull" else ("act",) if bad == "stirs" and one["nobody"] else acts
            heard = None if not one["lines"] else "for me (1):" if bad == "wrong one" else "for me (2):" if one["lines"] > 1 else "for me:"
            return text(acts, listening=heard, my_notes=None if bad == "blank" else "a cup", the_mood="calm" if bad == "calm" else "still")
        return ask
    was, time.sleep = time.sleep, lambda _: None
    try:
        for fault, missed in (("", set()), ("broken", {1, 2, 3, 4, 5, 6}), ("dull", {2, 3, 4}), ("stirs", {2, 3, 4}), ("wrong one", {5}), ("blank", {6}), ("calm", {7})):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                verdict, held = each_told(run(found, model(fault)), WAYS)["short"]
            got = {n for n, one in enumerate(held, 1) if one is False}
            assert (verdict == "HELD") == (not missed) and (got == missed or fault == "stirs" and {2, 4} <= got), (fault, got, out.getvalue()[-1500:])
        with contextlib.redirect_stdout(io.StringIO()):
            assert each_told(run(found, model("down")), WAYS)["short"][0] == "NO VERDICT"
            # Three pages in one run: each has its own verdict.
            both = each_told(run(found, model(""), ("was", "short", "one")), ("was", "short", "one"))
            assert list(both) == ["short", "one"] and all(verdict == "HELD" for verdict, _ in both.values())
            check(found, 0)
    finally:
        time.sleep = was
    assert keeps == TWELVE
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default="2026-12-31")
    given.add_argument("--from", dest="begin", default="09:45")
    given.add_argument("--to", default="18:00")
    given.add_argument("--alone")
    given.add_argument("--alone-day", default="2026-12-30")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not new_ways():
        sys.exit("NOTHING TO COUNT: every page here is the one with twelve lines")
    ms = lambda clock, day=given.day: int(datetime.datetime.strptime(f"{day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1000)  # noqa: E731
    found, strange = moments(given.record, ms(given.begin), ms(given.to))
    if given.alone:
        more, others = moments(given.alone, ms("00:00", given.alone_day), ms("00:00", given.alone_day) + 24 * 60 * 60_000)
        found, strange = with_alone(found, more), strange + others
    if not found:
        sys.exit(f"NOTHING READ: no thought in that time that can be laid anew, {strange} not built as we know")
    check(found, strange)
    if given.check:
        return None
    ways = ("was", *new_ways())
    return each_told(run(found, lambda messages, one: with_me.call(messages, (one["model"] or "").split(" (")[0]), ways), ways)


if __name__ == "__main__":
    main()
