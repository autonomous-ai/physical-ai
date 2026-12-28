#!/usr/bin/env python3
"""Did a skill whose moment had come stand among the choices of "does one of my skills fit?", was the fact told that it is for, and what was answered? From the lamp's own record. No model is
asked, nothing is written down, no words are printed: names of skills, numbers and clocks alone.

    offered.py [--from 11:13] [--to 18:20] [--skill stuffy-air] [--fact "CO₂: (?:very )?stuffy"] DAY...
    offered.py --test

DAY: memory's `day.*.jsonl`, packed or not, or folders of them. A question is a row `…-fits` that was `asked`: its first message has the skills on offer, its last one the moment.

**What each outcome means, written before any run,** for the questions in which the fact was told:
- on offer in under half of them: something takes it off the list, and I look for what
- on offer, and half or more of the questions let go before their answer: the asking is what is in the way
- on offer, answered whole, and "none": the question itself, or what it is told, keeps it from being chosen"""
import argparse, collections, datetime, pathlib, re, sys  # noqa: E401

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from said_by_itself import lines  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))
ON_OFFER = re.compile(r"^- ([a-z][a-z0-9-]+): ", re.M)
clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M}"  # noqa: E731


class Day:
    def __init__(self):
        self.parts, self.asked, self.answers, self.picked = {}, [], {}, collections.Counter()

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
            # What stands behind the list are examples, and no skills.
            opening = opening.split("\n\n")[0]
            self.asked.append((row["at_ms"], name, frozenset(ON_OFFER.findall(opening)), self.text(messages[-1].get("content")).split("\nNow:\n")[-1] if len(messages) > 1 else ""))        # the day so far may tell of an air long gone
        elif name.endswith("-fits") and what == "answered":
            text = str((row.get("words") or {}).get("text") or "").strip()
            self.answers[name] = (str((row.get("facts") or {}).get("ended")), re.split(r"[^\w-]", text.lstrip("*-`# "), maxsplit=1)[0])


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
    show(day, 0, t * 2, "stuffy-air", "stuffy")
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--day", default="2026-12-28")
    p.add_argument("--from", dest="since", default="00:00")
    p.add_argument("--to", default="23:59")
    p.add_argument("--skill", default="stuffy-air")
    p.add_argument("--fact", default="CO₂: (?:very )?stuffy")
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
    return show(day, at(args.since), at(args.to), args.skill, args.fact)


if __name__ == "__main__":
    main()
