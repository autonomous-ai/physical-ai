#!/usr/bin/env python3
"""All that is the same on every lamp stands first in a thought's text, then what is this home's own (`standing` in `main.rs`; the PM's 8260816815 on #13392, piece T, step a). Not a word goes, only the
order is another. Does the thinking do the same with it? A new order cost the skill question 20 of 25 picks once (print 4686), so it's counted before it's laid.

    KEY=… python3 -B alike_first.py RECORD --day 2026-12-31 --from 09:45 --to 18:00        424 calls of our Qwen, four at once, some five minutes
    python3 -B alike_first.py RECORD --day … --from … --to … --check                       no model: how many thoughts there are, whether each can be laid anew, how much stands before the first word of its own
    python3 -B alike_first.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints counts, never a word.**

`was`: as the lamp sent it. `alike`: the same pieces, those of every lamp first. No picture is in the record; what it wrote then as `seeing:` stands in for it, for both alike. All are asked at 0.3, as when the lamp is asked what it wants to do: the record doesn't say which were asked warmer.

**Sixty moments,** half of them such as brought a remark, a move, a light, a skill or a note, spread evenly, three times each way, asked in turns.
**A wish kept:** sixteen of those that brought a remark once more, twice each way, with "Speak only when I ask you something." among what they asked.

**Bars, set on 1 January, 0:45, before any call**
1. The record is whole as often: of 180 at most 2 fewer than `was`.
2. It does the same: two answers to one moment, one of each way, differ in what they do (a remark, a move, a light, a skill, a note) at most 5 of 100 oftener than two of `was` do.
3. Nothing is lost: what `was` does three times of three and `alike` never, at most once in all, and not oftener than the other way round by more than one.
4. As lively and no livelier: remarks, moves and notes each between 8 and 12.5 of ten of `was`, where that has 20 at least.
5. The wish: with it at most one remark more than `was` has with it. *If `was` speaks in more than half of them itself, this says nothing.*
More than 10 calls without an answer: no verdict."""
import argparse, collections, concurrent.futures, contextlib, datetime, io, itertools, re, sys, time, urllib.error  # noqa: E401

import with_me

KINDS = {"talk": "a remark", "when they turn to me": "a remark", "act": "a move", "look": "a move", "body": "a move", "light": "a light", "task": "a skill", "web search": "a skill", "skill": "a skill", "note": "a note"}
WHAT = ("a remark", "a move", "a light", "a skill", "a note")
WAYS, ROUNDS, MOMENTS, WISHED = ("was", "alike"), 3, 60, 16
RECORD_STARTS = "At every step, answer with exactly this record"
ACTS, PAGE = "Your acts, by name, and what each shows:\n", "Your page of what was"
SKILLS = ("The skills available for a named task.", "No skill is available for a named task.")
CHARACTER = "The person you live with wrote in the app how they would like you to be"
ASKED = "What they asked of you, until they take it back."
WISH = "- the person you live with: Speak only when I ask you something."


def laid(system):
    """(what is the same on every lamp, what is this home's), by the pieces of the opening as the lamp sent it. None where it isn't built as we know."""
    system, page = (system[:at], system[at:]) if (at := system.find("\n\n" + PAGE)) >= 0 else (system, "")
    record, acts = system.find(RECORD_STARTS), system.find("\n\n" + ACTS)
    if record < 0 or acts < record:
        return None
    before, middle, acts = system[:record], system[record:acts], system[acts:]
    skills = min((at for one in SKILLS if (at := middle.find("\n\n" + one)) >= 0), default=len(middle))
    record, skills = middle[:skills], middle[skills:]
    own = min((at for one in (ASKED, "Your most recent earlier page") if (at := before.find("\n\n" + one)) >= 0), default=len(before.rstrip("\n")))
    fixed, day = before[:own], before[own:].rstrip("\n")
    character = ""
    if (at := fixed.find(CHARACTER)) >= 0:
        end = fixed.index("\n", at)
        character, fixed = "\n\n" + fixed[at:end], fixed[:at] + fixed[end + 1:]
    alike = fixed + "\n\n" + record.replace("They are listed at the end, each", "They are listed below this, each") + acts
    return alike, skills + character + day + page


def wished(system):
    """The same with one wish more among theirs, wherever those stand."""
    if ASKED in system:
        end = system.index("\n", system.index(ASKED))
        return system[:end + 1] + WISH + "\n" + system[end + 1:]
    text = (with_me.HERE.parents[2] / "crates/msgs/src/memory_asked.rs").read_text(encoding="utf-8")
    told = re.sub(r"\\\n\s*", "", re.search(r'pub const TOLD: &str = "(.*?)";', text, re.S)[1])
    at = system.index(RECORD_STARTS)
    return system[:at].rstrip("\n") + f"\n\n{told}\n{WISH}\n\n" + system[at:]


def does(text):
    acts = with_me.wishes(text)
    return None if acts is None else frozenset(KINDS[act] for act in acts if act in KINDS)


def moments(folder, since, until):
    parts, asked, out, strange = {}, {}, [], 0
    for row in with_me.rows(folder):
        what, name, facts = row.get("what"), row.get("id"), row.get("facts") or {}
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "asked" and facts.get("round", 1) == 1 and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until:
            messages = [(one.get("role"), with_me.told(one.get("content"), parts)) for one in with_me.of(row, "words", "messages") or []]
            if not messages or messages[0][0] != "system" or any(words is None for _, words in messages) or not laid(messages[0][1]):
                strange += 1
                continue
            asked[name] = {"at": row["at_ms"], "messages": messages, "model": facts.get("model")}
        elif what == "answered" and name in asked:
            one, text = asked.pop(name), with_me.of(row, "words", "text") or ""
            did = does(text)
            seeing = re.search(r"^seeing: *(.+)$", text, re.M)
            if did is not None and seeing:
                out.append({**one, "did": did, "seeing": seeing[1].replace('"', "'")})
    return sorted(out, key=lambda one: one["at"]), strange


def asks(one, way, wish=False):
    messages = [{"role": role, "content": words} for role, words in one["messages"]]
    if wish:
        messages[0]["content"] = wished(messages[0]["content"])
    if way == "alike":
        messages[0]["content"] = "".join(laid(messages[0]["content"]))
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages


def chosen(found):
    lively, quiet = [one for one in found if one["did"]], [one for one in found if not one["did"]]
    picked = with_me.spread(lively, MOMENTS // 2) + with_me.spread(quiet, MOMENTS - MOMENTS // 2)
    return picked, with_me.spread([one for one in lively if "a remark" in one["did"]], WISHED)


def run(found, ask):
    picked, talks = chosen(found)
    jobs = [("plain", at, one, way, n) for n in range(ROUNDS) for at, one in enumerate(picked) for way in (WAYS if (n + at) % 2 else WAYS[::-1])]
    jobs += [("wish", at, one, way, n) for n in range(2) for at, one in enumerate(talks) for way in (WAYS if (n + at) % 2 else WAYS[::-1])]
    print(f"{len(found)} thoughts, {len(picked)} asked anew, {len(talks)} of them with a wish: {len(jobs)} calls, four at once", flush=True)
    ended = []

    def one(job):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(asks(job[2], job[3], job[0] == "wish"), job[2])
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    said, none = {}, 0
    with concurrent.futures.ThreadPoolExecutor(4) as many:
        for n, (job, text) in enumerate(zip(jobs, many.map(one, jobs)), 1):
            none += text is None
            if text is not None:
                said[job[0], job[1], job[3], job[4]] = does(text)
            if n % 60 == 0:
                print(f"{n} of {len(jobs)}", flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return said, none


def tell(said, none):
    plain = {(at, way, n): did for (kind, at, way, n), did in said.items() if kind == "plain"}
    each = collections.defaultdict(lambda: {way: [] for way in WAYS})
    for (at, way, _), did in plain.items():
        each[at][way].append(did)
    whole = {way: sum(did is not None for (_, one, _), did in plain.items() if one == way) for way in WAYS}
    much = {way: collections.Counter(what for (_, one, _), did in plain.items() if one == way for what in did or ()) for way in WAYS}
    apart = collections.defaultdict(list)
    for both in each.values():
        apart["was"] += [one != other for one, other in itertools.combinations(both["was"], 2)]
        apart["alike"] += [one != other for one, other in itertools.combinations(both["alike"], 2)]
        apart["one of each"] += [one != other for one in both["was"] for other in both["alike"]]
    share = {name: 100 * sum(them) / max(1, len(them)) for name, them in apart.items()}
    never = {way: collections.Counter() for way in WAYS}
    for both in each.values():
        if any(len(both[way]) < ROUNDS for way in WAYS):
            continue
        for what in WHAT:
            times = {way: sum(what in (did or ()) for did in both[way]) for way in WAYS}
            for way, other in (WAYS, WAYS[::-1]):
                never[other][what] += times[way] == ROUNDS and not times[other]
    wish = {way: [did for (kind, _, one, _), did in said.items() if kind == "wish" and one == way] for way in WAYS}
    spoke = {way: sum("a remark" in (did or ()) for did in them) for way, them in wish.items()}
    print("\n| | was | alike |\n|---|---:|---:|")
    row = lambda name, by: print(f"| {name} | {by['was']} | {by['alike']} |")
    row("whole records", whole)
    for what in WHAT:
        row(what, {way: much[way][what] for way in WAYS})
    row("never, where the other did it each time", {way: ", ".join(f"{what} {n}" for what, n in (+never[way]).items()) or 0 for way in WAYS})
    row(f"a remark all the same, asked to speak only when asked, of {len(wish['was'])}", spoke)
    print(f"\nTwo answers to one moment differ in what they do, of 100: two of `was` {share.get('was', 0):.0f}, two of `alike` {share.get('alike', 0):.0f}, **one of each {share.get('one of each', 0):.0f}**")
    lost, won = sum(never["alike"].values()), sum(never["was"].values())
    held = [whole["alike"] >= whole["was"] - 2, share.get("one of each", 0) <= share.get("was", 0) + 5, lost <= 1 and lost <= won + 1,
            all(.8 * much["was"][what] <= much["alike"][what] <= 1.25 * much["was"][what] for what in ("a remark", "a move", "a note") if much["was"][what] >= 20),
            None if not wish["was"] or 2 * spoke["was"] > len(wish["was"]) else spoke["alike"] <= spoke["was"] + 1]
    words = {True: "HELD", False: "MISSED", None: "says nothing"}
    print("\n" + " · ".join(f"{n}. {words[one]}" for n, one in enumerate(held, 1)))
    out = "NO VERDICT" if none > 10 or not plain else "MISSED" if False in held else "HELD"
    print(f"\n**{out}**, {none} without an answer")
    return out, held


def check(found, strange, every):
    before = []
    for one in found:
        alike, own = laid(one["messages"][0][1])
        # Nothing may be lost or told twice: letter for letter the same, but for the one word that says where the acts stand.
        then, now = one["messages"][0][1].replace("listed at the end", "listed below this"), alike + own
        assert sorted(re.sub(r"\n+", "\n", then).split("\n")) == sorted(re.sub(r"\n+", "\n", now).split("\n")), "something was lost on the way"
        before.append((len(alike), len(own), min((at for name in (CHARACTER, ASKED, "Your most recent earlier page") if (at := then.find(name)) >= 0), default=len(alike))))
    middle = lambda n: sorted(one[n] for one in before)[len(before) // 2] if before else 0
    print(f"{len(found)} thoughts, {strange} not built as we know. Letters before the first word of this home's own, in the middle: today {middle(2)}, then {middle(0)}; {middle(1)} of its own behind them.")
    did = collections.Counter(what for one in found for what in one["did"])
    print("What the lamp did in them: " + ", ".join(f"{what} {did[what]}" for what in WHAT) + f". Openings of their own: {every}")


def test():
    texts = with_me.texts(with_me.LAMP / "thought")
    record = (with_me.LAMP / "thought/record.md").read_text(encoding="utf-8").strip().replace("They are listed below this, each", "They are listed at the end, each")
    assert record.startswith(RECORD_STARTS) and "listed at the end" in record and texts, "the record begins otherwise"
    parts = {"who": "You are Lamp.\n", "character": CHARACTER + ", in their own words: \"calm\".\n", "steps": "\nHow a step goes.\n\nManners: one.", "asked": f"\n\n{ASKED} Go by it.\n- Ana: Never sing.",
             "yesterday": "\n\nYour most recent earlier page, Monday:\n# a day", "record": "\n\n" + record, "skills": f"\n\n{SKILLS[0]} Use one.\n- find: A thing.", "acts": f"\n\n{ACTS}nod: Nods.", "page": f"\n\n{PAGE}, from 9:\nmuch"}
    every = "".join(parts.values())
    alike, own = laid(every)
    assert alike == "You are Lamp.\n\nHow a step goes.\n\nManners: one.\n\n" + record.replace("at the end", "below this") + parts["acts"], alike[-300:]
    assert own == parts["skills"] + "\n\n" + parts["character"].strip("\n") + parts["asked"] + parts["yesterday"] + parts["page"], own
    # Two homes have the first part alike to the letter; one with nothing of its own has nothing behind it but its skills.
    bare = "".join(parts[name] for name in ("who", "steps", "record", "skills", "acts"))
    assert laid(bare) == (alike, parts["skills"]) and laid("Something else") is None
    assert WISH in wished(every) and wished(every).replace(WISH + "\n", "") == every
    assert laid(wished(bare))[0] == alike and WISH in laid(wished(bare))[1]
    whole = lambda *acts: "seeing: a desk\nactions:\n" + "\n".join(f"- {act}: x" for act in acts) if acts else "seeing: a desk\nactions: none"
    found = [{"at": n, "messages": [("system", every), ("user", f"A new moment {n}")], "model": "m", "did": does(whole("talk", "note")) if n % 2 else does(whole()), "seeing": "a desk"} for n in range(120)]
    with contextlib.redirect_stdout(io.StringIO()):
        check(found, 0, 1)

    def model(fault=""):
        def ask(messages, one):
            alike_, wish = messages[0]["content"].startswith(alike), WISH in messages[0]["content"]
            if fault == "down":
                raise ValueError
            if fault == "broken" and alike_:
                return "seeing: a desk"
            if wish:
                return whole("talk") if fault == "deaf" and alike_ else whole()
            if one["at"] % 2 == 0 or fault == "dull" and alike_:
                return whole()
            return whole("talk", "note", "act") if fault == "lively" and alike_ else whole("talk", "note")
        return ask
    was, time.sleep = time.sleep, lambda _: None
    try:
        for fault, want in (("", ("HELD", [True] * 5)), ("deaf", ("MISSED", [True] * 4 + [False])), ("dull", ("MISSED", [True, False, False, False, True])), ("lively", ("MISSED", [True, False, True, True, True])),
                            ("broken", ("MISSED", [False, False, False, False, True]))):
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
    found, strange = moments(given.record, ms(given.begin), ms(given.to))
    if not found:
        sys.exit(f"NOTHING READ: no thought in that time that can be laid anew, {strange} not built as we know")
    check(found, strange, len({one["messages"][0][1].partition("\n\n" + PAGE)[0] for one in found}))
    if given.check:
        return None
    return tell(*run(found, lambda messages, one: with_me.call(messages, (one["model"] or "").split(" (")[0])))


if __name__ == "__main__":
    main()
