#!/usr/bin/env python3
"""A skill was picked, its line was held back, and it was picked once more, seven times in forty minutes. How often is the lamp asked whether a skill fits, and what was it told of the
last time when it picked the same one again? From its own record; no model is asked, no words are printed.

    picked_again.py [--from 10:00] [--at 13:55] [--to 15:00] [--skill stuffy-air] DAY...
    picked_again.py --test

In thirty made moments, asked twice, it never picked the air again so soon (`three-airs/held_back.py`, 0 of 40 where it shouldn't). So either it is asked so often that one chance in a
hundred is enough, or the lamp's own questions say something else than the made ones. This tells the two apart.
- *asked:* each question whether a skill fits (`…-fits`), and in how many the skill stood among those offered
- *picked:* the `turn` of a skill that goes back to such a question
- *told of the last time:* in the day so far ("your act: skill …") by how that ended, and behind the skill's own sentence ("Last run …")

**What I'd take for shown, before any run:** *too many questions* if fewer than 5 in 100 of those asked within the hour after a held line pick it again, and at least 8 in 10 of the picks were told
that it was held · *a fact that is missing* if in 3 of 10 picks or more the last time isn't told at all, or as if it had been said."""
import argparse, collections, datetime, json, pathlib, re, sys  # noqa: E401

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from said_by_itself import HOUR, lines, seconds, tally  # noqa: E402


class Picks:
    def __init__(self, skills):
        self.skills, self.parts, self.asked, self.picked, self.ends = skills, {}, {}, [], {}

    def take(self, row):
        what, name, facts, words = row.get("what"), row.get("id") or "", row.get("facts") or {}, row.get("words") or {}
        if what == "part":
            # The openings alone: the rest of the parts is most of the record.
            if "these are your skills, each with what it is for" in row.get("text", "")[:400]:
                self.parts[row["is"]] = {skill: self.offer(row["text"], skill) for skill in self.skills}
        elif what == "asked" and name.endswith("-fits") and facts.get("round") == 1 and words.get("messages"):
            opening, told = words["messages"][0]["content"], words["messages"][-1]["content"]
            offered = self.parts.get(opening.get("part"), {}) if isinstance(opening, dict) else {skill: self.offer(opening, skill) for skill in self.skills}
            self.asked[name] = (row["at_ms"], {skill: said for skill, said in offered.items() if said}, self.told(told if isinstance(told, str) else ""))
        elif what == "turn" and facts.get("kind") == "skill" and facts.get("name") in self.skills and facts.get("cause") in self.asked:
            if not any(one[2] == name for one in self.picked):
                self.picked.append((facts["name"], facts["cause"], name))
        elif what == "did" and facts.get("why"):
            self.ends[name] = facts["why"]

    @staticmethod
    def offer(opening, skill):
        found = re.search(rf"^- {re.escape(skill)}: .*$", opening, re.M)
        if not found:
            return None
        last = re.search(r"Last run .* ago, (.*)\.$|(You last did it) ", found[0])
        return "nothing of a last time" if not last else "last run: " + last[1] if last[1] else "you last did it"

    def told(self, moment):
        out = {"somebody": "in view" if re.search(r"^In view \(", moment, re.M) else "here, not in view" if "Someone has been here with you" in moment else "nobody",
               "new line": bool(re.search(r"^  - \d+ s ago, (heard in the room|they said)", moment.partition("Just now, oldest first:")[2], re.M))}
        for skill in self.skills:
            ends = re.findall(rf"skill {re.escape(skill)}(?:, [\w-]+)? \((.*?)\)", moment)
            out[skill] = None if not ends else re.sub(r", your ask", "", ends[-1])
        return out


def show(name, picks, since, until):
    asked = sorted((at, key, offered, told) for key, (at, offered, told) in picks.asked.items() if since <= at < until)
    print(f"\n## {name}\n\nAsked whether a skill fits {len(asked)} times" + (f", apart: {seconds([b[0] - a[0] for a, b in zip(asked, asked[1:])])}. " if len(asked) > 1 else ". ")
          + f"With a new line of somebody's in it {sum(told['new line'] for *_, told in asked)}.")
    for skill in picks.skills:
        mine = [(at, key, told) for at, key, offered, told in asked if skill in offered]
        got = [key for which, key, _ in picks.picked if which == skill]
        hits = [(at, key, told, picks.asked[key][1][skill]) for at, key, told in mine if key in got]
        print(f"\n**{skill}:** offered in {len(mine)}, picked in {len(hits)}.")
        if not hits:
            continue
        # Behind a pick, within the hour: how many questions it stood in, and how many of them picked it once more.
        first = hits[0][0]
        behind = [key for at, key, _ in mine if any(0 < at - hit[0] <= HOUR for hit in hits)]
        again = [hit for hit in hits if hit[0] > first and any(0 < hit[0] - other[0] <= HOUR for other in hits)]
        rate = 100 * len(again) / max(len(behind), 1)
        print(f"- Within the hour after a pick it stood in {len(behind)} questions, and {len(again)} of them picked it again: {rate:.1f} in 100")
        print(f"- *Of those, told in the day so far:* {tally(told[skill] or 'nothing of it' for _, _, told, _ in again)}\n- *behind its own sentence:* {tally(last for *_, last in again)}")
        print(f"- *somebody there, as it was told:* {tally(told['somebody'] for _, _, told, _ in hits)}. *With a new line in it:* {sum(told['new line'] for _, _, told, _ in hits)} of {len(hits)}")
        held = [told[skill] for _, _, told, _ in again if told[skill] and not re.match(r"did|cut|picked", told[skill])]
        missing = len(again) - len(held)
        if again:
            print(f"- **{'too many questions' if rate < 5 and len(held) * 10 >= len(again) * 8 else 'a fact that is missing' if missing * 10 >= len(again) * 3 else 'neither of the two'}:** "
                  f"told that it was held {len(held)} of {len(again)}")


def test():
    picks, t = Picks(["stuffy-air"]), 1_798_435_000_000
    opening = "You are a lamp on somebody's desk, and these are your skills, each with what it is for:\n- sip-of-water: Water.\n- stuffy-air: Says it, for somebody. {}\n\nYou are told"
    for n, last in enumerate(("", "Last run 1 min ago, speech did not start.")):
        picks.take({"what": "part", "is": str(n), "text": opening.format(last)})
    for n in range(100):
        day = "Now:\n" if n == 0 else "  - your act: skill stuffy-air, stuffy (dropped, others are talking, your ask)\n\nNow:\nSomeone has been here with you for 1 min.\nJust now, oldest first:\n  - 2 s ago, heard in the room: \"x\"\n"
        picks.take({"what": "asked", "id": f"r-{n}-fits", "at_ms": t + n * 5000, "facts": {"round": 1}, "words": {"messages": [{"content": {"part": str(min(n, 1))}}, {"content": day}]}})
        if n in (0, 50):
            for _ in range(2):
                picks.take({"what": "turn", "id": f"r-{n}-fits-0", "at_ms": t + n * 5000 + 900, "facts": {"kind": "skill", "name": "stuffy-air", "cause": f"r-{n}-fits", "turn": "given"}})
    assert len(picks.picked) == 2 and picks.asked["r-50-fits"][1] == {"stuffy-air": "last run: speech did not start"}, picks.asked["r-50-fits"]
    assert picks.asked["r-50-fits"][2] == {"somebody": "here, not in view", "new line": True, "stuffy-air": "dropped, others are talking"}
    assert picks.asked["r-0-fits"][2]["stuffy-air"] is None
    show("a test", picks, 0, t * 2)
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from", dest="since", default="00:00")
    p.add_argument("--to", default="23:59")
    p.add_argument("--at", action="append", default=[])
    p.add_argument("--skill", action="append")
    p.add_argument("--test", action="store_true")
    p.add_argument("days", nargs="*", type=pathlib.Path)
    args = p.parse_args()
    if args.test:
        return test()
    picks, last = Picks(args.skill or ["stuffy-air", "dusty-air"]), 0
    for file in [file for path in args.days for file in (sorted(path.glob("day.*.jsonl*")) if path.is_dir() else [path])]:
        for row in lines(file):
            last = max(last, row.get("at_ms") or 0)
            picks.take(row)
    if not last:
        sys.exit("no rows in there")
    day = datetime.datetime.fromtimestamp(last / 1000)
    clock = lambda told: int(day.replace(hour=int(told[:2]), minute=int(told[3:]), second=0, microsecond=0).timestamp() * 1000)
    edges = [clock(args.since), *sorted(map(clock, args.at)), clock(args.to)]
    for since, until in zip(edges, edges[1:]):
        show(f"{datetime.datetime.fromtimestamp(since / 1000):%H:%M} to {datetime.datetime.fromtimestamp(min(until, last) / 1000):%H:%M}", picks, since, until)
    return None


if __name__ == "__main__":
    main()
