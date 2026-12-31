#!/usr/bin/env python3
"""All that is the same on every lamp stands first in a thought's text, then what is this home's own (`standing` in `main.rs`; the PM's 8260816815 on #13392, piece T, step a). Not a word goes, only the
order is another. Does the thinking do the same with it? A new order cost the skill question 20 of 25 picks once (print 4686), so it's counted before it's laid.

    KEY=… python3 -B alike_first.py RECORD --day 2026-12-31 --from 09:45 --to 18:00        636 calls of our Qwen, four at once, some eight minutes
    python3 -B alike_first.py RECORD --day … --from … --to … --check                       no model: how many thoughts there are, whether each can be laid anew, how much stands before the first word of its own
    python3 -B alike_first.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints counts, never a word.**

`was`: as the lamp sent it. `alike`: the same pieces, those of every lamp first. `once`: that, and what stood twice stands once: what they asked of it is told in the moment alone, where each line of it stands today as well, and the sentence
on how to hand on a named task, which was at every moment's end, stands in the part that all lamps share.
`air` (`--ways was,air`): `once`, and what is so of the air in every picture is said in the shared part; the picture has what was read.
`acts` (`--ways was,acts`): as the lamp sent it, but those of its own acts that stand right behind each other in the time so far and all came to the same are one line, as `Line::acts_in_a_row` in `stream.rs` has it. No picture is in the record; what it wrote then as `seeing:` stands in for it, for all alike. All are asked at 0.3, as when the lamp is asked what it wants to do: the record doesn't say which were asked warmer.

**Sixty moments,** half of them such as brought a remark, a move, a light, a skill or a note, spread evenly, three times each way, asked in turns.
**A wish kept:** sixteen of those that brought a remark once more, twice each way, with "Speak only when I ask you something." among what they asked.

**Bars, set on 1 January, 0:34, before any call, for `alike` and for `once` each by itself, held against `was`** (`once` came in at 0:45, still before any)
1. The record is whole as often: of 180 at most 2 fewer than `was`.
2. It does the same: two answers to one moment, one of each way, differ in what they do (a remark, a move, a light, a skill, a note) at most 5 of 100 oftener than two of `was` do.
3. Nothing is lost: what `was` does three times of three and the new way never, at most once in all, and not oftener than the other way round by more than one.
4. As lively and no livelier: remarks, moves and notes each between 8 and 12.5 of ten of `was`, where that has 20 at least.
5. The wish: with it at most one remark more than `was` has with it. *If `was` speaks in more than half of them itself, this says nothing.*
More than 10 calls without an answer: no verdict."""
import argparse, collections, concurrent.futures, contextlib, datetime, io, itertools, json, re, sys, time, urllib.error  # noqa: E401

import with_me

KINDS = {"talk": "a remark", "when they turn to me": "a remark", "act": "a move", "look": "a move", "body": "a move", "light": "a light", "task": "a skill", "web search": "a skill", "skill": "a skill", "note": "a note"}
WHAT = ("a remark", "a move", "a light", "a skill", "a note")
WAYS, NEW, ROUNDS, MOMENTS, WISHED = ("was", "alike", "once"), ("alike", "once"), 3, 60, 16
EVERY = ("was", "alike", "once", "air", "acts")
ACT = re.compile(r"^  - your act: (.*?) \((did(?:, (?!\d+ times)[^;()]*?)?)(?:, (\d+) times in a row)?\)$")
RECORD_STARTS = "At every step, answer with exactly this record"
ACTS, PAGE = "Your acts, by name, and what each shows:\n", "Your page of what was"
SKILLS = ("The skills available for a named task.", "No skill is available for a named task.")
CHARACTER = "The person you live with wrote in the app how they would like you to be"
ASKED = "What they asked of you, until they take it back."
WISH = "- the person you live with: Speak only when I ask you something."
TASK = re.compile(r"\n?For a named task choose the answer and wishes in its arguments, .*? Keep names, private details and other wishes out\.\n?")
GO_BY_IT = "See whether what you are about to say or do, and what you noted, is something they asked for since, or goes by this."


def told_const(file, name):
    text = (with_me.HERE.parents[2] / file).read_text(encoding="utf-8")
    return re.sub(r"\\\n\s*", "", re.search(rf'const {name}: &str = "(.*?)";', text, re.S)[1])


def about_the_air():
    text = told_const("crates/world-text/src/facts.rs", "ABOUT_THE_AIR")
    return re.sub(r"\\u\{([0-9a-f]+)\}", lambda found: chr(int(found[1], 16)), text).replace('\\"', '"')


def read_alone(picture):
    """As `read_alone` in `facts.rs` has it."""
    told = json.loads(picture)
    for part, fixed in (("air", ("dusty_above_ug_m3", "room_temperature", "room_humidity")), ("inside_warm_lamp_base", ("heat_from_lamp",))):
        for field in fixed if isinstance(told.get(part), dict) else ():
            told[part].pop(field, None)
    return json.dumps(told, separators=(",", ":"), ensure_ascii=False)


def how_to_keep():
    """As `HOW_TO_KEEP` in `day.rs` says it, from the words the lamp had for the list."""
    return told_const("crates/msgs/src/memory_asked.rs", "TOLD").replace(ASKED, "What they asked of you stands at the end of each moment, until they take it back.")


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
    told = told_const("crates/msgs/src/memory_asked.rs", "TOLD")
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
        # As the lamp tells it in the moment too (`day::holds`), last of all but the sentence on tasks.
        moment, line = messages[-1]["content"], f"What the person you live with asked of you, and it holds: {WISH.partition(': ')[2]}"
        told = moment.replace(" " + GO_BY_IT, f"\n{line} {GO_BY_IT}") if GO_BY_IT in moment else None
        task = TASK.search(moment)
        messages[-1]["content"] = told or (moment[:task.start()] + f"\n{line} {GO_BY_IT}\n" + moment[task.start():] if task else f"{moment}\n{line} {GO_BY_IT}\n")
    if way == "acts":
        for message in messages[1:-1]:
            message["content"] = in_a_row(message["content"])[0]
    elif way != "was":
        alike, own = laid(messages[0]["content"])
        if way in ("once", "air"):
            task, own = TASK.search(messages[-1]["content"]), re.sub(re.escape("\n\n" + ASKED) + r"[^\n]*(?:\n- [^\n]*)*", "", own)
            fixed = [how_to_keep()] + ([task[0].strip()] if task else []) + ([about_the_air()] if way == "air" else [])
            alike = alike.replace("\n\n" + ACTS, "".join("\n\n" + one for one in fixed) + "\n\n" + ACTS)
            messages[-1]["content"] = TASK.sub("", messages[-1]["content"])
            if way == "air":
                messages[-1]["content"] = re.sub(r"^The picture: (\{.*\})$", lambda found: "The picture: " + read_alone(found[1]), messages[-1]["content"], count=1, flags=re.M)
        messages[0]["content"] = alike + own
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages


def chosen(found):
    lively, quiet = [one for one in found if one["did"]], [one for one in found if not one["did"]]
    picked = with_me.spread(lively, MOMENTS // 2) + with_me.spread(quiet, MOMENTS - MOMENTS // 2)
    return picked, with_me.spread([one for one in lively if "a remark" in one["did"]], WISHED)


def in_a_row(words):
    """The time so far with its acts as `history` in `stream.rs` tells them: (the text, how many lines are one with another now)."""
    out, run, spared = [], [], 0

    def ends():
        nonlocal spared
        if len(run) > 1:
            each = "; ".join(what + (f", {times} times in a row" if times else "") for what, _, times, _ in run)
            out.append(f"  - your acts, in this order: {each} (each {run[0][1]})")
            spared += len(run) - 1
        else:
            out.extend(line for *_, line in run)
        run.clear()
    for line in words.split("\n"):
        act = ACT.match(line)
        if run and (not act or act[2] != run[0][1]):
            ends()
        if act:
            run.append((act[1], act[2], act[3], line))
        else:
            out.append(line)
    ends()
    return "\n".join(out), spared


def turned(n):
    return WAYS[n % len(WAYS):] + WAYS[:n % len(WAYS)]


def run(found, ask):
    picked, talks = chosen(found)
    jobs = [("plain", at, one, way, n) for n in range(ROUNDS) for at, one in enumerate(picked) for way in turned(n + at)]
    jobs += [("wish", at, one, way, n) for n in range(2) for at, one in enumerate(talks) for way in turned(n + at)]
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
    each = {new: held({(kind, at, "alike" if way == new else way, n): did for (kind, at, way, n), did in said.items() if way in ("was", new)}, none, new) for new in NEW}
    return next(iter(each.values())) if len(set(map(str, each.values()))) == 1 else each


def held(said, none, new):
    ways = ("was", "alike")
    print(f"\n### `{new}` against `was`")
    plain = {(at, way, n): did for (kind, at, way, n), did in said.items() if kind == "plain"}
    each = collections.defaultdict(lambda: {way: [] for way in ways})
    for (at, way, _), did in plain.items():
        each[at][way].append(did)
    whole = {way: sum(did is not None for (_, one, _), did in plain.items() if one == way) for way in ways}
    much = {way: collections.Counter(what for (_, one, _), did in plain.items() if one == way for what in did or ()) for way in ways}
    apart = collections.defaultdict(list)
    for both in each.values():
        apart["was"] += [one != other for one, other in itertools.combinations(both["was"], 2)]
        apart["alike"] += [one != other for one, other in itertools.combinations(both["alike"], 2)]
        apart["one of each"] += [one != other for one in both["was"] for other in both["alike"]]
    share = {name: 100 * sum(them) / max(1, len(them)) for name, them in apart.items()}
    never = {way: collections.Counter() for way in ways}
    for both in each.values():
        if any(len(both[way]) < ROUNDS for way in ways):
            continue
        for what in WHAT:
            times = {way: sum(what in (did or ()) for did in both[way]) for way in ways}
            for way, other in (ways, ways[::-1]):
                never[other][what] += times[way] == ROUNDS and not times[other]
    wish = {way: [did for (kind, _, one, _), did in said.items() if kind == "wish" and one == way] for way in ways}
    spoke = {way: sum("a remark" in (did or ()) for did in them) for way, them in wish.items()}
    print(f"\n| | was | {new} |\n|---|---:|---:|")
    row = lambda name, by: print(f"| {name} | {by['was']} | {by['alike']} |")
    row("whole records", whole)
    for what in WHAT:
        row(what, {way: much[way][what] for way in ways})
    row("never, where the other did it each time", {way: ", ".join(f"{what} {n}" for what, n in (+never[way]).items()) or 0 for way in ways})
    row(f"a remark all the same, asked to speak only when asked, of {len(wish['was'])}", spoke)
    print(f"\nTwo answers to one moment differ in what they do, of 100: two of `was` {share.get('was', 0):.0f}, two of `{new}` {share.get('alike', 0):.0f}, **one of each {share.get('one of each', 0):.0f}**")
    lost, won = sum(never["alike"].values()), sum(never["was"].values())
    bars = [whole["alike"] >= whole["was"] - 2, share.get("one of each", 0) <= share.get("was", 0) + 5, lost <= 1 and lost <= won + 1,
            all(.8 * much["was"][what] <= much["alike"][what] <= 1.25 * much["was"][what] for what in ("a remark", "a move", "a note") if much["was"][what] >= 20),
            None if not wish["was"] or 2 * spoke["was"] > len(wish["was"]) else spoke["alike"] <= spoke["was"] + 1]
    words = {True: "HELD", False: "MISSED", None: "says nothing"}
    print("\n" + " · ".join(f"{n}. {words[one]}" for n, one in enumerate(bars, 1)))
    out = "NO VERDICT" if none > 10 or not plain else "MISSED" if False in bars else "HELD"
    print(f"\n**`{new}`: {out}**, {none} without an answer")
    return out, bars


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
    rows = [[in_a_row(words) + (len(words),) for _, words in one["messages"][1:-1]] for one in found]
    spared = sorted((sum(was - len(now) for now, _, was in each), sum(lines for _, lines, _ in each)) for each in rows)
    print(f"Its acts on one line: {sum(letters for letters, _ in spared) / max(1, len(spared)):.0f} letters and {sum(lines for _, lines in spared) / max(1, len(spared)):.0f} lines fewer a thought on the average.")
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
    task = 'For a named task choose the answer and wishes in its arguments, like {"skill":"NAME","then":"summary","wishes":[]}. Choose then: x. Keep names, private details and other wishes out.'
    one = {"messages": [("system", every), ("user", f"A new moment.\nWhat Ana asked of you, and it holds: Never sing. {GO_BY_IT}\n\n{task}\n")], "seeing": "a desk"}
    was_, once = asks(one, "was"), asks(one, "once")
    assert task in was_[-1]["content"] and task not in once[-1]["content"] and once[0]["content"].count(task) == 1 and "Never sing" in once[-1]["content"], once
    assert ASKED not in once[0]["content"] and "Never sing" not in once[0]["content"] and once[0]["content"].count(how_to_keep()) == 1 and how_to_keep().endswith("what you can do.")
    assert once[0]["content"].endswith(parts["yesterday"] + parts["page"]) and once[0]["content"].index(task) < once[0]["content"].index(ACTS)
    pictured = {**one, "messages": [("system", every), ("user", 'A new moment.\nThe picture: {"room":"quiet","air":{"co2_ppm":700,"room_humidity":"unknown"},"inside_warm_lamp_base":{"heat_from_lamp":"x","temperature_celsius":37.0}}\nIt goes on.')]}
    air = asks(pictured, "air")
    assert '\nThe picture: {"room":"quiet","air":{"co2_ppm":700},"inside_warm_lamp_base":{"temperature_celsius":37.0}}\nIt goes on.' in air[-1]["content"], air[-1]
    assert air[0]["content"].count(about_the_air()) == 1 and "above 35 \u00b5g/m\u00b3" in about_the_air() and '"air"' in about_the_air(), about_the_air()
    entry = "At 10:00:\n  - your act: move.called (did)\n  - your act: bow (did, 2 times in a row)\n  - your act: move.lean (cut)\n  - your act: move.nod (did)\n  - arrived\n  - your act: light.warm (did)\n  - your act: look the mug (did, your ask)"
    want = "At 10:00:\n  - your acts, in this order: move.called; bow, 2 times in a row (each did)\n  - your act: move.lean (cut)\n  - your act: move.nod (did)\n  - arrived\n  - your act: light.warm (did)\n  - your act: look the mug (did, your ask)"
    assert in_a_row(entry) == (want, 1), in_a_row(entry)
    assert in_a_row(want) == (want, 0) and in_a_row("  - your act: a (did; cut)\n  - your act: b (did)")[1] == 0
    timed = {**one, "messages": [("system", every), ("user", entry), ("user", "A new moment.\n  - your act: x (did)\n  - your act: y (did)")]}
    told = asks(timed, "acts")
    assert told[1]["content"] == want and told[0]["content"] == every and told[-1]["content"].startswith(timed["messages"][-1][1]), told
    for way in EVERY:
        told = asks(one, way, True)
        assert told[-1]["content"].count("Speak only when I ask") == 1 and (WISH in told[0]["content"]) == (way in ("was", "alike", "acts")), (way, told)
    assert laid(wished(bare))[0] == alike and WISH in laid(wished(bare))[1]
    whole = lambda *acts: "seeing: a desk\nactions:\n" + "\n".join(f"- {act}: x" for act in acts) if acts else "seeing: a desk\nactions: none"
    found = [{"at": n, "messages": [("system", every), ("user", f"A new moment {n}")], "model": "m", "did": does(whole("talk", "note")) if n % 2 else does(whole()), "seeing": "a desk"} for n in range(120)]
    with contextlib.redirect_stdout(io.StringIO()):
        check(found, 0, 1)

    def model(fault=""):
        def ask(messages, one):
            alike_, wish = not messages[0]["content"].startswith(every[:60]), WISH.partition(": ")[2] in messages[-1]["content"]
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
    given.add_argument("--ways", default="was,alike,once")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    global WAYS, NEW
    WAYS = tuple(given.ways.split(","))
    NEW = WAYS[1:]
    if WAYS[0] != "was" or not NEW or set(WAYS) - set(EVERY):
        sys.exit(f"--ways: was, and of {', '.join(EVERY[1:])} those to hold against it")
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
