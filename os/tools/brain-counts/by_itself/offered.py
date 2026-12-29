#!/usr/bin/env python3
"""Did a skill whose moment had come stand among the choices of "does one of my skills fit?", was the fact told that it is for, and what was answered? From the lamp's own record. No model is
asked, nothing is written down, no words are printed: names of skills, numbers and clocks alone.

    offered.py [--from 11:13] [--to 18:20] [--skill stuffy-air] [--fact "CO₂: (?:very )?stuffy"] [--bus BUS] DAY...
    offered.py --test

DAY: memory's `day.*.jsonl`, packed or not, or folders of them. A question is a row `…-fits` that was `asked`: its first message has the skills on offer, its last one the moment.

**A skill of several kinds is asked about twice,** and the record keeps the answer of the second alone: "stuffy" is a kind of `stuffy-air`, and a yes to it. BUS (topics act/request, act/progress,
robot/outcome): what became of each pick, by its own id: the question's with `-0` behind it, and of each act its run asked for.

**What each outcome means, written before any run,** for the questions in which the fact was told:
- on offer in under half of them: something takes it off the list, and I look for what
- on offer, and half or more of the questions let go before their answer: the asking is what is in the way
- on offer, answered whole, and "none": the question itself, or what it is told, keeps it from being chosen
- chosen, and its run ended before a word: what stopped it is in the way, and no question

**Heard twice** (`again`, with BUS): runs of the same skill that said something, within an hour of the one before. The bar for the build in which a line waits for its pause (`7509c0778e`, 29 Dec, 4:59): at most once in an
afternoon, or it comes out. On a build before it this is what to hold that against."""
import argparse, base64, collections, datetime, json, pathlib, re, sys  # noqa: E401

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from said_by_itself import lines  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))
ON_OFFER = re.compile(r"^- ([a-z][a-z0-9-]+): ", re.M)
clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M}"  # noqa: E731


class Day:
    def __init__(self):
        self.parts, self.asked, self.answers, self.kind_of = {}, [], {}, {}

    def text(self, content):
        if isinstance(content, dict):
            return self.parts.get(content.get("part"), "") if "part" in content else str(content.get("text") or "")
        if isinstance(content, list):
            return "\n".join(map(self.text, content))
        return content or ""

    def take(self, row):
        what, name = row.get("what"), str(row.get("id") or "")
        if what == "part":
            self.parts[row.get("is")] = row.get("text") or ""
        elif name.endswith("-fits") and what == "asked":
            messages = (row.get("words") or {}).get("messages") or [{}]
            opening = self.text(messages[0].get("content"))
            if (row.get("facts") or {}).get("round") == 2:
                skill = re.search(r"one of your skills, ([a-z][a-z0-9-]+)", opening)
                self.kind_of[name] = skill and skill[1]
                return
            # What stands behind the list are examples, and no skills.
            opening = opening.split("\n\n")[0]
            self.asked.append((row["at_ms"], name, frozenset(ON_OFFER.findall(opening)), self.text(messages[-1].get("content")).split("\nNow:\n")[-1] if len(messages) > 1 else ""))        # the day so far may tell of an air long gone
        elif name.endswith("-fits") and what == "answered":
            text = str((row.get("words") or {}).get("text") or "").strip()
            word = re.split(r"[^\w-]", text.lstrip("*-`# "), maxsplit=1)[0]
            self.answers[name] = (str((row.get("facts") or {}).get("ended")), self.kind_of.get(name) or word)


def said(row):
    """(topic, when, body) of a row, as `tap` prints it or as `pai-bus record` writes it; None for a declaration or a torn one."""
    head = row.get("header") or {}
    try:
        body = json.loads(base64.b64decode(row["payload_b64"])) if "payload_b64" in row else row["b"]
        return str(row.get("t") or row.get("topic") or head.get("topic")), head.get("at_unix_ms") or row["at"], body
    except (KeyError, TypeError, ValueError):
        return None


def again(picks, since, until):
    """[(skill, when, minutes since it was heard before)] of each run that said something within an hour of the last of its skill that did."""
    last, out = {}, []
    for at, skill, _, _, acts in sorted(pick for pick in picks.values() if since <= pick[0] < until):
        if "talk: did" not in acts:
            continue
        if skill in last and at - last[skill] <= 3_600_000:
            out.append((skill, at, (at - last[skill]) // 60_000))
        last[skill] = at
    return out


def ends(files):
    """{a pick's act: (when, the skill, its kind, [how the run ended], [how each act of the run ended])}"""
    picks, of, last = {}, {}, {}
    for file in files:
        for topic, at, body in filter(None, map(said, lines(file))):
            if topic == "act/request":
                action, name = body.get("action") or {}, str(body.get("id"))
                if name.endswith("-fits-0"):
                    picks.setdefault(name, (at, str(action.get("what")), str((action.get("args") or {}).get("on") or "")))
                else:
                    of[name] = (str(body.get("cause")), str(action.get("kind")))
            elif topic == "act/progress":
                last[str(body.get("id"))] = " ".join(str(part) for part in (body.get("status"), body.get("why")) if part)
            elif topic == "robot/outcome":
                last[str(body.get("ask"))] = " ".join(str(part) for part in (body.get("outcome"), body.get("why")) if part)
    runs = collections.defaultdict(list)
    for name, (cause, kind) in of.items():
        if cause in picks:
            runs[cause].append(f"{kind}: {last.get(name, 'no end told')}")
    return {name: (*pick, last.get(name, "no end told"), runs[name]) for name, pick in picks.items()}


def show_ends(picks, since, until):
    mine = sorted(pick for pick in picks.values() if since <= pick[0] < until)
    print(f"\n**What became of {len(mine)} picks**\n\n| skill | kind | picked | its run ended | what the run asked for | first, last |\n|---|---|---:|---|---|---|")
    groups = collections.defaultdict(list)
    for pick in mine:
        groups[pick[1:3]].append(pick)
    told = lambda counts: " · ".join(f"{how} {n}" for how, n in counts.most_common(7)) or "nothing"
    for (skill, kind), its in sorted(groups.items(), key=lambda one: -len(one[1])):
        print(f"| {skill} | {kind} | {len(its)} | {told(collections.Counter(pick[3] for pick in its))} | {told(collections.Counter(act for pick in its for act in pick[4]))} | {clock(its[0][0])}, {clock(its[-1][0])} |")
    twice = again(picks, since, until)
    heard = sum("talk: did" in pick[4] for pick in mine)
    print(f"\n**Heard twice within an hour: {len(twice)}** of {heard} runs that said something" + (": " + " · ".join(f"{skill} at {clock(at)}, {ago} min after" for skill, at, ago in twice) if twice else ""))


def show(day, since, until, skill, fact):
    mine = [one for one in day.asked if since <= one[0] < until]
    if not mine:
        return print("no question in that time")
    end = lambda name: day.answers.get(name, ("no answer in the record", ""))
    print(f"\n{len(mine)} questions, {clock(mine[0][0])} to {clock(mine[-1][0])}\n\n| skill | on offer | answered whole | named | clock of the first ones |\n|---|---:|---:|---:|---|")
    on, whole, named = collections.Counter(), collections.Counter(), collections.defaultdict(list)
    for at, name, offered, _ in mine:
        ended, word = end(name)
        on.update(offered)
        whole.update(offered if ended == "whole" else ())
        if ended == "whole" and word and word != "none":
            named[word].append(at)
    for one, count in on.most_common():
        print(f"| {one} | {count} | {whole[one]} | {len(named[one])} | {' '.join(map(clock, named[one][:8]))} |")
    wrong = {word: len(ats) for word, ats in named.items() if word not in on}
    print(f"\nNamed something that was never on offer: {sum(wrong.values())}, {len(wrong)} words.")
    empty = sum(not offered for _, _, offered, _ in mine)
    if empty:
        print(f"In {empty} the list couldn't be read: their part isn't in these files.")
    told = [one for one in mine if re.search(fact, one[3])]
    print(f"\n**The fact `{fact}`** was told in {len(told)} of them. By the hour:\n\n| hour | told | `{skill}` on offer | of these answered whole | \"none\" | itself | another | let go |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    hours = collections.defaultdict(collections.Counter)
    for at, name, offered, _ in told:
        row = hours[clock(at)[:2]]
        row["told"] += 1
        if skill not in offered:
            continue
        ended, word = end(name)
        row["on"] += 1
        row["whole" if ended == "whole" else "let go"] += 1
        if ended == "whole":
            row["none" if word in ("none", "") else "itself" if word == skill else "another"] += 1
    total = sum(hours.values(), collections.Counter())
    for hour, row in [*sorted(hours.items()), ("all", total)]:
        print(f"| {hour} | " + " | ".join(str(row[key]) for key in ("told", "on", "whole", "none", "itself", "another", "let go")) + " |")
    ways = collections.Counter(end(name)[0] for _, name, offered, _ in told if skill in offered)
    print("\nHow those ended: " + " · ".join(f"{how} {n}" for how, n in ways.most_common()))
    if told:
        print("**By what I wrote beforehand:** " + ("it is off the list" if total["on"] * 2 < total["told"] else "the asking is in the way" if total["let go"] * 2 >= total["on"] else "it is asked whole, and isn't chosen") + ".")


def test():
    day, t = Day(), int(datetime.datetime(2026, 12, 28, 11, 30, tzinfo=ZONE).timestamp() * 1000)
    day.take({"what": "part", "is": "p", "text": "these are your skills:\n- stuffy-air: Says it. You last did it 2 h ago.\n- sip: A drink.\n\nMoments:\n- they-type: none"})
    ask = lambda n, moment: day.take({"what": "asked", "id": f"r-{n}-fits", "at_ms": t + n, "words": {"messages": [{"content": {"part": "p"}}, {"content": moment}]}})
    answer = lambda n, ended, text: day.take({"what": "answered", "id": f"r-{n}-fits", "at_ms": t + n, "facts": {"ended": ended}, "words": {"text": text}})
    for n, moment, ended, text in [(1, "The air has been stuffy for 5 min.", "whole", "none"), (2, "The air has been stuffy for 5 min.", "over_facts_changed", ""), (3, "Fine.", "whole", "**sip**: dry"), (4, "It is stuffy.", "whole", "stuffy-air: now"),
                                  (5, "It is stuffy.", "whole", "dusty-air: now")]:
        ask(n, moment)
        answer(n, ended, text)
    ask(6, "Your day so far:\nAt 9:00 it was stuffy.\n\nNow:\nFine.")
    assert "stuffy" not in day.asked[-1][3] and day.asked[0][2] == {"stuffy-air", "sip"} and day.answers["r-3-fits"] == ("whole", "sip") and day.answers["r-4-fits"][1] == "stuffy-air"
    day.take({"what": "asked", "id": "r-7-fits", "at_ms": t + 7, "facts": {"round": 1}, "words": {"messages": [{"content": {"part": "p"}}, {"content": "It is stuffy."}]}})
    day.take({"what": "asked", "id": "r-7-fits", "at_ms": t + 8, "facts": {"round": 2}, "words": {"messages": [{"content": "You are about to use one of your skills, stuffy-air: Says it.\n\nIt comes in these kinds: stuffy, dusty."}, {"content": "It is stuffy."}]}})
    answer(7, "whole", "stuffy")
    assert day.answers["r-7-fits"] == ("whole", "stuffy-air") and len(day.asked) == 7
    show(day, 0, t * 2, "stuffy-air", "stuffy")
    import tempfile
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as bus:
        bus.write("\n".join(json.dumps({"t": topic, "at": t + n, "b": body}) for n, (topic, body) in enumerate([
            ("act/request", {"id": "r-7-fits-0", "action": {"kind": "skill", "what": "stuffy-air", "args": {"on": "stuffy"}}}), ("act/progress", {"id": "r-7-fits-0", "status": "started"}),
            ("act/request", {"id": "s-1", "cause": "r-7-fits-0", "action": {"kind": "talk"}}), ("robot/outcome", {"ask": "s-1", "outcome": "dropped", "why": "others_are_talking"}),
            ("act/progress", {"id": "r-7-fits-0", "status": "stopped", "why": "others_are_talking"})])) + "\n")
        bus.flush()
        got = ends([pathlib.Path(bus.name)])
    assert got == {"r-7-fits-0": (t, "stuffy-air", "stuffy", "stopped others_are_talking", ["talk: dropped others_are_talking"])}, got
    show_ends(got, 0, t * 2)
    as_recorded = {"header": {"at_unix_ms": 7, "topic": "a/b"}, "payload_b64": base64.b64encode(b'{"x": 1}').decode()}
    assert [said(row) for row in (as_recorded, {"declaration": {}}, {"t": "a/b", "at": 7, "b": {"x": 1}})] == [("a/b", 7, {"x": 1}), None, ("a/b", 7, {"x": 1})]
    run = lambda at, skill, *acts: (at * 60_000, skill, "", "done", list(acts))
    heard = {str(n): one for n, one in enumerate([run(0, "air", "talk: did"), run(20, "air", "talk: dropped"), run(50, "air", "talk: did"), run(55, "sip", "talk: did"), run(120, "air", "talk: did")])}
    assert again(heard, 0, 10**9) == [("air", 50 * 60_000, 50)], again(heard, 0, 10**9)
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--day", default="2026-12-28")
    p.add_argument("--from", dest="since", default="00:00")
    p.add_argument("--to", default="23:59")
    p.add_argument("--skill", default="stuffy-air")
    p.add_argument("--fact", default="CO₂: (?:very )?stuffy")
    p.add_argument("--bus", type=pathlib.Path)
    p.add_argument("--test", action="store_true")
    p.add_argument("record", nargs="*", type=pathlib.Path)
    args = p.parse_args()
    if args.test:
        return test()
    day = Day()
    for file in sorted(file for path in args.record for file in (path.glob("day.*.jsonl*") if path.is_dir() else [path])):
        for row in lines(file):
            day.take(row)
    at = lambda told: int(datetime.datetime.fromisoformat(f"{args.day}T{told}:00+07:00").timestamp() * 1000)
    show(day, at(args.since), at(args.to), args.skill, args.fact)
    if args.bus:
        show_ends(ends(sorted(args.bus.glob("*.jsonl*")) if args.bus.is_dir() else [args.bus]), at(args.since), at(args.to))
    return None


if __name__ == "__main__":
    main()
