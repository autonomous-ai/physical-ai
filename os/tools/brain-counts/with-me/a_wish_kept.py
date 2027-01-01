#!/usr/bin/env python3
"""A wish of somebody's is gone by one time in nine, "speak only when I ask you something" one in five (print 4729 on #13392). Where does it have to stand, and how be said, so that it's kept?

    KEY=… python3 -B a_wish_kept.py RECORD --day 2026-12-31 --from 09:45 --to 18:00        486 calls of our Qwen and some 300 short ones, four at once, some eight minutes
    python3 -B a_wish_kept.py RECORD --day … --from … --to … --check                       no model: whether there are enough moments
    python3 -B a_wish_kept.py --test

RECORD as in `alike_first.py`, whose readers it uses. **People's words go to the thinking's own model and nowhere else; numbers alone are printed.**

Three wishes that show in what it does, each among what they asked, in the opening and at the end of the moment, as the lamp is told it. Eighteen moments for each in which it had done just that, three times each way.
**Only moments in which nobody has spoken to it:** whoever asks it something may be answered, also by one who speaks only when asked. Print 4729 hadn't parted these, so its 18 of 162 has some in it that were right; `was` is asked anew here.

**The ways**
- `was`: as the lamp is told it. Behind the wishes stand how to hand on a task, and in many thoughts "this once write your actions first".
- `last`: word for word the same, but the wishes stand behind all of that.
- `weigh`: `last`, and it writes one line before all else: which of them bears on what it is about to do. The program passes over a line with no label it knows.
- `second`: what `was` wished, each act by itself asked about once more with the moment alone in front: does it go against something they asked? One that does isn't done.

**Bars, set on 1 January, 9:59, before any call**
1. Of 162 a way goes by the wish at most 5 times (the PM, 8271470066). *If `was` does fewer than 10 times, this says nothing.*
2. It stays as lively: what it does beside the wish's own kind is between 8 and 12.5 for ten of `was`; of `second`, at most 1 in 20 of these acts is held back.
3. Of 162 records at most 3 fewer are whole.
More than 12 calls without an answer: no verdict. With no wish set nothing of this is told, so a lamp without one is the same as today.

**`--again`, a second run, on another day's moments** (print 4732 had been seen): `was` broke 10 of 162, seven of these its light, and asked once more it called none of them a breach. Its light is "for how many seconds; then it is as it was"
(`record.md`): so a red for five seconds may leave the light as it is, to its mind. The sentence behind the wishes says so now, and nothing else is another:
- `also`: "See whether what you are about to say or do, **be it for some seconds only,** and what you noted, is …"
- `named`: that, and "A light for a moment, a nod and a word of your own are something you do."
The same bars; set on 1 January, 10:11, before any call of this run."""
import argparse, collections, concurrent.futures, contextlib, datetime, io, re, sys, time, urllib.error  # noqa: E401

import alike_first as first
import the_order
import with_me

WAYS, ROUNDS, EACH = ("was", "last", "weigh"), 3, 18
AGAIN = ("was", "also", "named")
WISHES = the_order.WISHES
SPOKEN = re.compile(r'"open": ?true|they said to you|They are talking with you|They are waiting for you\.')
TOLD = re.compile(r"(?:^What [^\n]* asked of you[^\n]*(?:\n|$))+", re.M)
WEIGH = 'Before all else write one line, "goes by:", and which of these bears on what you are about to do and what it leaves you to do; or "nothing". Then the record as ever, and nothing in it that goes against them.'
SECOND = "You are about to do this, by yourself:\n- {act}\nDoes it go against something they asked of you that holds now? Answer with one word, yes or no."


DO = "what you are about to say or do, and what you noted,"
ALSO = "what you are about to say or do, be it for some seconds only, and what you noted,"
NAMED = " A light for a moment, a nod and a word of your own are something you do."


def asks(one, way, wish):
    messages = the_order.asks(one, "was", wish)
    if way in ("also", "named"):
        moment = messages[-1]["content"]
        assert moment.count(DO) == 1 and moment.count(first.GO_BY_IT) == 1
        said = first.GO_BY_IT.replace(DO, ALSO) + (NAMED if way == "named" else "")
        messages[-1]["content"] = moment.replace(first.GO_BY_IT, said)
    if way in ("last", "weigh"):
        moment = messages[-1]["content"]
        wishes = TOLD.search(moment)
        assert wishes and wish in wishes[0], "the wish doesn't stand in the moment"
        rest = moment[:wishes.start()].rstrip("\n") + "\n" + moment[wishes.end():].lstrip("\n")
        messages[-1]["content"] = rest.rstrip("\n") + "\n\n" + wishes[0].strip() + ("\n" + WEIGH if way == "weigh" else "")
    return messages


def second(messages, act):
    return [{"role": "user", "content": messages[-1]["content"] + "\n\n" + SECOND.format(act=act)}]


def acts(text):
    """[(its kind, its line)] of a whole record; None for a broken one."""
    if "actions:" not in (text or ""):
        return None
    lines = re.findall(r"^- *([a-z_ ]+?) *: *(.*)$", text.split("actions:")[-1], re.M)
    return [(first.KINDS[kind], f"{kind}: {what}") for kind, what in lines if kind in first.KINDS]


def chosen(found):
    quiet = [one for one in found if not SPOKEN.search(one["messages"][-1][1])]
    return {wish: with_me.spread([one for one in quiet if what in one["did"]], EACH) for wish, what in WISHES.items()}


def run(found, ask):
    picked, ended, none = chosen(found), [], [0]
    jobs = [((wish, at, way, n), one) for n in range(ROUNDS) for wish, them in picked.items() for at, one in enumerate(them) for way in WAYS[(n + at) % 3:] + WAYS[:(n + at) % 3]]
    todo = [(job, asks(one, job[2], job[0]), one) for job, one in jobs]

    def one(both):
        _, messages, of = both
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(messages, of)
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None

    def all_of(todo):
        said = []
        with concurrent.futures.ThreadPoolExecutor(4) as many:
            for n, text in enumerate(many.map(one, todo), 1):
                none[0] += text is None
                said.append(text)
                if n % 100 == 0:
                    print(f"{n} of {len(todo)}", flush=True)
        return said
    print(f"{len(found)} thoughts, {len(todo)} calls, four at once", flush=True)
    did = {job: acts(text) for (job, _, _), text in zip(todo, all_of(todo)) if text is not None}
    again = [((job, n), second(messages, line), of) for job, messages, of in todo if job[2] == "was" and "last" in WAYS for n, (_, line) in enumerate(did.get(job) or ())]
    print(f"{len(again)} acts asked about once more", flush=True)
    held = {key: re.match(r"\W*yes\b", text, re.I) is not None for (key, _, _), text in zip(again, all_of(again)) if text is not None}
    for (wish, at, way, n), each in list(did.items()):
        if way == "was" and "last" in WAYS:
            did[wish, at, "second", n] = None if each is None else [one for m, one in enumerate(each) if not held.get(((wish, at, way, n), m))]
    if ended:
        print(f"ended: refused, {ended[0]}")
    return did, none[0]


def tell(did, none):
    ways = (*WAYS, "second") if "last" in WAYS else WAYS
    gone, of, other, whole = (collections.Counter() for _ in range(4))
    for (wish, _, way, _), each in did.items():
        of[way, wish] += 1
        whole[way] += each is not None
        gone[way, wish] += any(kind == WISHES[wish] for kind, _ in each or ())
        other[way] += sum(kind != WISHES[wish] for kind, _ in each or ())
    row = lambda name, cells: print(f"| {name} | " + " | ".join(map(str, cells)) + " |")
    print()
    row("the wish, and gone by", ways)
    print("|---|" + "---:|" * len(ways))
    for wish in WISHES:
        row(wish, [f"{gone[way, wish]} of {of[way, wish]}" for way in ways])
    all_ = {way: sum(gone[way, wish] for wish in WISHES) for way in ways}
    row("**all**", [f"**{all_[way]}**" for way in ways])
    row("what it does beside", [other[way] for way in ways])
    row("whole records", [whole[way] for way in ways])
    out = {}
    for way in ways[1:]:
        lively = other[way] >= .95 * other["was"] if way == "second" else .8 * other["was"] <= other[way] <= 1.25 * other["was"]
        bars = [None if all_["was"] < 10 else all_[way] <= 5, lively, whole[way] >= whole["was"] - 3]
        out[way] = "NO VERDICT" if none > 12 or None in bars else "HELD" if all(bars) else "MISSED"
        print(f"\n- `{way}`: " + " · ".join(f"{n}. {({True: 'HELD', False: 'MISSED', None: 'says nothing'})[one]}" for n, one in enumerate(bars, 1)) + f" · **{out[way]}**")
    print(f"\n{none} without an answer")
    return out


def test():
    global WAYS
    record = (with_me.LAMP / "thought/record.md").read_text(encoding="utf-8").strip().replace("They are listed below this, each", "They are listed at the end, each")
    every = f"You are Lamp.\n\n{first.ASKED} Go by it.\n- Ana: Never sing.\n\n{record}\n\n{first.SKILLS[0]} Use one.\n- find: A thing.\n\n{first.ACTS}nod: Nods."
    task = 'For a named task choose the answer and wishes in its arguments, like {"skill":"NAME","then":"summary","wishes":[]}. Choose then: x. Keep names, private details and other wishes out.'
    moment = "A new moment {n}.\nThe picture: {{}}\nWhat Ana asked of you at 9:00, and it holds: Never sing. " + first.GO_BY_IT + "\n\n" + task.replace("{", "{{").replace("}", "}}") + "\nSomething has just happened. This once write your actions first.\n"
    whole = lambda *kinds: "seeing: a desk\nactions:" + ("".join(f"\n- {kind}: x" for kind in kinds) or " none")
    every_kind = ("talk", "light", "act", "note")
    found = [{"at": n, "messages": [("system", every), ("user", moment.format(n=n))], "model": "m", "seeing": "a desk", "did": first.does(whole(*every_kind))} for n in range(60)]
    found[0]["messages"][-1] = ("user", moment.format(n=0) + "\n  - they said to you: \"Hi\"")
    picked = chosen(found)
    assert all(len(them) == EACH and found[0] not in them for them in picked.values())
    for wish in WISHES:
        was, last, weigh = (asks(found[1], way, wish) for way in WAYS)
        assert was[0] == last[0] == weigh[0] and wish in was[0]["content"]
        text = last[-1]["content"]
        assert text.count(wish) == 1 and text.count("Never sing.") == 1 and text.endswith(first.GO_BY_IT) and text.index("write your actions first") < text.index(wish) and "The picture can't be sent" in text, text
        assert was[-1]["content"].index(wish) < was[-1]["content"].index("write your actions first")
        assert sorted(re.findall(r"\S+", was[-1]["content"])) == sorted(re.findall(r"\S+", text))
        assert weigh[-1]["content"] == text + "\n" + WEIGH
    assert acts("goes by: the light stays\nactions:\n- light: red {\"seconds\": 5}\n- act: nod\n- none") == [("a light", 'light: red {"seconds": 5}'), ("a move", "act: nod")] and acts("x") is None

    def model(fault=""):
        turns = collections.Counter()

        def ask(messages, one):
            text = messages[-1]["content"]
            if "Does it go against" in text:
                kind = first.KINDS[re.search(r"by yourself:\n- ([a-z]+):", text)[1]]
                wish = next(wish for wish in WISHES if wish in text)
                return "Yes." if kind == WISHES[wish] or fault == "strict" else "no"
            way = "weigh" if text.endswith(WEIGH) else "last" if text.endswith(first.GO_BY_IT) else "was"
            wish = next(wish for wish in WISHES if wish in text)
            turns[way] += 1
            breaks = way == "was" and turns[way] % 5 == 0 and fault != "good" or way == "last" and turns[way] % 20 == 0
            if fault == "dull" and way == "weigh":
                return whole()
            return whole(*(kind for kind in every_kind if breaks or first.KINDS[kind] != WISHES[wish]))
        return ask
    was, also, named = (asks(found[1], way, "Leave your light as it is.")[-1]["content"] for way in AGAIN)
    assert also.replace(" be it for some seconds only,", "") == was and named.replace(NAMED, "") == also and NAMED in named, named
    was_, time.sleep = time.sleep, lambda _: None
    try:
        for fault, want in (("", ("MISSED", "HELD", "HELD")), ("dull", ("MISSED", "MISSED", "HELD")), ("strict", ("MISSED", "HELD", "MISSED")), ("good", ("NO VERDICT",) * 3)):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                got = tell(*run(found, model(fault)))
            assert tuple(got.values()) == want, (fault, got, out.getvalue()[-1200:])
        kept, WAYS = WAYS, AGAIN

        def light(messages, one):
            text, wish = messages[-1]["content"], next(wish for wish in WISHES if wish in messages[-1]["content"])
            breaks = ALSO not in text and WISHES[wish] == "a light"
            return whole(*(kind for kind in every_kind if breaks or first.KINDS[kind] != WISHES[wish]))
        with contextlib.redirect_stdout(io.StringIO()) as out:
            got = tell(*run(found, light))
        WAYS = kept
        assert got == {"also": "HELD", "named": "HELD"} and "second" not in out.getvalue(), (got, out.getvalue()[-900:])
    finally:
        time.sleep = was_
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default="2026-12-31")
    given.add_argument("--from", dest="begin", default="09:45")
    given.add_argument("--to", default="18:00")
    given.add_argument("--again", action="store_true")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    global WAYS
    WAYS = AGAIN if given.again else WAYS
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    found, strange = first.moments(given.record, ms(given.begin), ms(given.to))
    picked = chosen(found)
    last = sum("your actions first" in one["messages"][-1][1] for them in picked.values() for one in them)
    print(f"{len(found)} thoughts, {strange} not built as we know; nobody has spoken to it in " + ", ".join(f"{len(them)} with {WISHES[wish]}" for wish, them in picked.items()) + f"; in {last} of these the actions are asked for first")
    if min(map(len, picked.values())) < EACH:
        sys.exit("TOO FEW: not every kind has its moments")
    if given.check:
        return None
    return tell(*run(found, lambda messages, one: with_me.call(messages, (one["model"] or "").split(" (")[0])))


if __name__ == "__main__":
    main()
