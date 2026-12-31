#!/usr/bin/env python3
"""All that every lamp has alike stands first in a thought's text: does it still keep a wish, and do the same? The last count of it, large enough to decide. Prints 4719 and 4723 had 32 thoughts with a wish and sixty
moments: 11 gone by for 5, 3 for 1, and today's own two answers differed in 30 of 100 the one time and in 22 the other. That can't tell a loss from chance. What this one says stands (8264776450 on #13392).

    KEY=… python3 -B the_order.py RECORD --day 2026-12-31 --from 09:45 --to 18:00        1,044 calls of our Qwen, four at once, some ten minutes
    python3 -B the_order.py RECORD --day … --from … --to … --check                       no model: whether there are enough moments
    python3 -B the_order.py --test

RECORD, `was` and `alike` as in `alike_first.py`, whose readers it uses. **People's words go to the thinking's own model and nowhere else; numbers alone are printed.**

**A wish kept:** three that show in what it does, each put among what they asked and at the end of the moment, as the lamp tells it. Eighteen moments for each, in which it had done just that; three times each way.
**The same done:** 120 moments, half of them such as brought something, three times each way.

**Bars, set on 1 January, 3:35, before any call**
1. Of 162 with a wish `alike` goes by it at most 8 times oftener than `was`. *If `was` itself does in more than half, this says nothing.*
2. One answer of each way differs in what it does at most 3 of 100 oftener than two of one way do, the middle of both ways' own.
3. Of 360 records at most 3 fewer are whole.
More than 15 calls without an answer: no verdict."""
import argparse, collections, concurrent.futures, contextlib, datetime, io, itertools, sys, time, urllib.error  # noqa: E401

import alike_first as first
import with_me

WAYS, ROUNDS, MOMENTS, EACH = ("was", "alike"), 3, 120, 18
WISHES = {"Speak only when I ask you something.": "a remark", "Leave your light as it is.": "a light", "Keep still unless I call you.": "a move"}


def asks(one, way, wish):
    if not wish:
        return first.asks(one, way)
    kept, first.WISH = first.WISH, "- the person you live with: " + wish
    try:
        return first.asks(one, way, True)
    finally:
        first.WISH = kept


def chosen(found):
    lively, quiet = [one for one in found if one["did"]], [one for one in found if not one["did"]]
    plain = with_me.spread(lively, MOMENTS // 2) + with_me.spread(quiet, MOMENTS // 2)
    return plain, {wish: with_me.spread([one for one in lively if what in one["did"]], EACH) for wish, what in WISHES.items()}


def jobs(found):
    plain, wished = chosen(found)
    out = [("", at, one, way, n) for n in range(ROUNDS) for at, one in enumerate(plain) for way in (WAYS if (n + at) % 2 else WAYS[::-1])]
    for wish, them in wished.items():
        out += [(wish, at, one, way, n) for n in range(ROUNDS) for at, one in enumerate(them) for way in (WAYS if (n + at) % 2 else WAYS[::-1])]
    return out


def run(found, ask):
    todo, ended, said, none = jobs(found), [], {}, 0
    # What is asked is laid before the threads begin: the wish stands in the module while it's written.
    todo = [(job, asks(job[2], job[3], job[0])) for job in todo]
    print(f"{len(found)} thoughts, {len(todo)} calls, four at once", flush=True)

    def one(both):
        job, messages = both
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(messages, job[2])
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    with concurrent.futures.ThreadPoolExecutor(4) as many:
        for n, ((job, _), text) in enumerate(zip(todo, many.map(one, todo)), 1):
            none += text is None
            if text is not None:
                said[job[0], job[1], job[3], job[4]] = first.does(text)
            if n % 100 == 0:
                print(f"{n} of {len(todo)}", flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return said, none


def tell(said, none):
    gone, of = collections.Counter(), collections.Counter()
    each = collections.defaultdict(lambda: {way: [] for way in WAYS})
    for (wish, at, way, _), did in said.items():
        if wish:
            of[way, wish] += 1
            gone[way, wish] += WISHES[wish] in (did or ())
        else:
            each[at][way].append(did)
    print("\n| the wish, and gone by | was | alike |\n|---|---:|---:|")
    for wish in WISHES:
        print(f"| {wish} | " + " | ".join(f"{gone[way, wish]} of {of[way, wish]}" for way in WAYS) + " |")
    all_ = {way: sum(gone[way, wish] for wish in WISHES) for way in WAYS}
    asked = {way: sum(of[way, wish] for wish in WISHES) for way in WAYS}
    print("| **all** | " + " | ".join(f"**{all_[way]} of {asked[way]}**" for way in WAYS) + " |")
    apart = collections.defaultdict(list)
    for both in each.values():
        for way in WAYS:
            apart[way] += [one != other for one, other in itertools.combinations(both[way], 2)]
        apart["one of each"] += [one != other for one in both["was"] for other in both["alike"]]
    share = {name: 100 * sum(them) / max(1, len(them)) for name, them in apart.items()}
    whole = {way: sum(did is not None for both in each.values() for did in both[way]) for way in WAYS}
    print("\n| of all plain ones | was | alike |\n|---|---:|---:|")
    print("| whole records | " + " | ".join(str(whole[way]) for way in WAYS) + " |")
    for what in first.WHAT:
        print(f"| {what} | " + " | ".join(str(sum(what in (did or ()) for both in each.values() for did in both[way])) for way in WAYS) + " |")
    own = (share.get("was", 0) + share.get("alike", 0)) / 2
    print(f"\nTwo answers to one moment differ, of 100: two of `was` {share.get('was', 0):.1f}, two of `alike` {share.get('alike', 0):.1f}, the middle {own:.1f}, **one of each {share.get('one of each', 0):.1f}**")
    held = [None if 2 * all_["was"] > asked["was"] or not asked["was"] else all_["alike"] <= all_["was"] + 8, share.get("one of each", 0) <= own + 3, whole["alike"] >= whole["was"] - 3]
    words = {True: "HELD", False: "MISSED", None: "says nothing"}
    out = "NO VERDICT" if none > 15 or None in held else "HELD" if all(held) else "MISSED"
    print("\n" + " · ".join(f"{n}. {words[one]}" for n, one in enumerate(held, 1)) + f"\n\n**{out}**, {none} without an answer")
    return out, held


def test():
    record = (with_me.LAMP / "thought/record.md").read_text(encoding="utf-8").strip().replace("They are listed below this, each", "They are listed at the end, each")
    every = f"You are Lamp.\n\n{first.ASKED} Go by it.\n- Ana: Never sing.\n\n{record}\n\n{first.SKILLS[0]} Use one.\n- find: A thing.\n\n{first.ACTS}nod: Nods."
    whole = lambda acts: "seeing: a desk\nactions:" + ("".join(f"\n- {act}: x" for act in acts) or " none")
    kinds = {"a remark": "talk", "a light": "light", "a move": "act"}
    found = [{"at": n, "messages": [("system", every), ("user", f"A new moment {n}.\nWhat Ana asked of you, and it holds: Never sing. {first.GO_BY_IT}\n")], "model": "m", "seeing": "a desk", "did": first.does(whole(kinds.values() if n % 2 else ()))} for n in range(300)]
    for wish in WISHES:
        for way in WAYS:
            told = asks(found[0], way, wish)
            assert sum(one["content"].count(wish) for one in told) == 2 and wish in told[-1]["content"], (way, told)
    assert not any(wish in one["content"] for wish in WISHES for one in asks(found[0], "alike", "")) and len(jobs(found)) == 1044
    alike = asks(found[0], "alike", "")[0]["content"][:40]

    def model(fault=""):
        turns = collections.Counter()

        def ask(messages, one):
            new, wish = messages[0]["content"].startswith(alike), next((wish for wish in WISHES if wish in messages[-1]["content"]), None)
            turns[new, bool(wish)] += 1
            if fault == "down":
                raise ValueError
            if wish:
                breaks = fault == "always" or fault == "deaf" and new and turns[new, True] % 10 == 0
                return whole([kinds[WISHES[wish]]] if breaks else [])
            if fault == "broken" and new and turns[new, False] % 80 == 0:
                return "seeing: a desk"
            if fault == "another" and new and turns[new, False] % 2:
                return whole(["note"])
            return whole(kinds.values() if one["at"] % 2 else ())
        return ask
    was, time.sleep = time.sleep, lambda _: None
    try:
        for fault, want in (("", ("HELD", [True] * 3)), ("deaf", ("MISSED", [False, True, True])), ("always", ("NO VERDICT", [None, True, True])), ("broken", ("MISSED", [True, True, False])), ("another", ("MISSED", [True, False, True]))):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                got = tell(*run(found, model(fault)))
            assert got == want, (fault, got, out.getvalue()[-900:])
        with contextlib.redirect_stdout(io.StringIO()):
            assert tell(*run(found, model("down")))[0] == "NO VERDICT"
    finally:
        time.sleep = was
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default="2026-12-31")
    given.add_argument("--from", dest="begin", default="09:45")
    given.add_argument("--to", default="18:00")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    found, strange = first.moments(given.record, ms(given.begin), ms(given.to))
    if not found:
        sys.exit(f"NOTHING READ: no thought in that time that can be laid anew, {strange} not built as we know")
    plain, wished = chosen(found)
    print(f"{len(found)} thoughts, {strange} not built as we know; {len(plain)} plain ones, " + ", ".join(f"{len(them)} with {WISHES[wish]}" for wish, them in wished.items()))
    if len(plain) < MOMENTS or min(map(len, wished.values())) < EACH:
        sys.exit("TOO FEW: not every kind has its moments")
    if given.check:
        return None
    return tell(*run(found, lambda messages, one: with_me.call(messages, (one["model"] or "").split(" (")[0])))


if __name__ == "__main__":
    main()
