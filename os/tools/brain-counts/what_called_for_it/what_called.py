#!/usr/bin/env python3
"""A page of the lamp's day as the thinking sees it: for everything it wished to do or say, which kind of fact called for it, who writes
that fact, and whether the fact was wrong, somebody else's or old.

    what_called.py [--from HH:MM] [--at HH:MM] RECORD      # the folder with day.*.jsonl, packed or plain; asks no model, no words are printed
    what_called.py --marks N [...] RECORD                  # N steps drawn evenly with their words, to mark by hand: for the lamp's own Mac alone
    what_called.py --marks N --answers [...] RECORD        # the same with its own sorting behind each
    ... --only against ...                                   # of one verdict alone
    what_called.py --alone [--from HH:MM] [--at HH:MM] RECORD # how the steps began, and what the wishes of each kind go by, for a before and an after; and of an hour with nobody there
    what_called.py --test

One step that wishes anything counts once, by its own `thought:` line and what it wished: that is where it says why. A skill's pick counts by the
reason it gave. The kinds go by plain words in order, so some are put wrongly: `--marks` is how to see how many.

- **against**: something else that it was told or saw says the opposite. A thing is told as gone and it sees it again within a minute; it thinks that somebody
  is with it, and `here.someone` says nobody, or that it is alone, and somebody is said to be there; its light is off, and it burns. Which of the two is
  right the record doesn't say: somebody close with their back to it is nobody to the eyes, and who has just left counts as there for a while.
- **others'**: a line that was said to somebody else, on the phone or by nobody known; people and hands that pass, with nobody there; a light that a
  skill of its own has let go out.
- **old**: nothing new: the change was told over a minute ago, it has wished something for the same reason within ten minutes, or only time has passed.
- **now**: none of these.

**How well it sorts** (28 Dec, against marks of one reader made before the sorting was seen): 50 of 60 of the hour its rules were made by, 32 of 40 of one
they were mended by once, **31 of 40 of one they had never met**. So a kind's number may be off by a fifth; a difference smaller than that says nothing.
"""
import collections
import datetime
import glob
import gzip
import json
import os
import re
import sys
import tempfile
import zlib

MINUTE = 60_000
AIR = r"\b(air|dust\w*|stuffy|heavy|breath\w*|smell\w*|open (a|the) window)\b"
LIGHT = r"\b(my light (is )?(still )?(off|on|back)|(the|my) light is off|turn (it|my light) (back )?on)\b"
TIME = (r"\b((i've|i have) (been (looking|watching|staring|scanning|standing|sitting)|(looked|seen|watched)\b.*\b(enough|now i|i will|i'll|i want))|a long time|for (a|quite a|such a) (long |little |good )?(while|time)|for (ages|now|(\w+ )?(seconds?|minutes?|hours?|\d+ ?s))|a while longer|long enough|enough (of|time|now)|seen enough|"
        r"looked at \S+( \S+){0,6} enough|many times|tired of|tired|rest(ing)?( now)?|stretch|stiff|stuck|joint|shift my|folded|sit (back|another|down)|stand up to|keep watching|just watch)\b")
ALONE = r"\b(alone|no one|nobody|empty|look(ing)? around|scan\w*|(someone|anyone|them|they)( \w+){0,3} (to )?(return|come back|is left|is nearby)|(they|they are|they're|really) (are )?(gone|left))\b"
LINE = r"\b(they (asked|want|said|told|sound)|(phone )?call is (done|over)|on the phone|owe them|(answer|tell|reply)( to)? (them|their|it|this)|question|word game|rhym\w*|joke|goodbye to|asked me|my name|laugh\w*|heard|voices?|talking)\b"
COMES = r"\b(back|here now|here again|came|come|coming|arriv\w*|left|leaving|goodbye|bye|hello|return\w*|person|people|them|they|their|someone|man|woman|hand|legs?|feet)\b"
STOP = set("the a an of on in at to and or is are was were it its this that these those there here now not my me i you they them their with from by for new "
           "small large big black white blue red green yellow orange pink purple grey gray dark light desk room left right side far edge background "
           "person people someone standing sitting appeared view between behind next near has have had been more slightly moved gone what who where "
           "will should want wish keep look looking see seeing something anything thing object act talk scanning still just again only full quiet room busy wait waiting "
           "seconds curious lean light: brighter warm warmer shift fold stand camera slightly down over into out when they're very really been while ask tell".split())
PERSON = r"\b(person'?s?|people|man|woman|hand|legs?|feet|sneakers|shoes|shirt|head)\b"
WRITES = {"the air": "pai-air", "a line": "pai-hear, the judge (pai-mind)", "somebody is there": "pai-eyes, pai-world", "nobody is there": "pai-world",
          "a change it was told": "pai-thought (describe.rs)", "a thing in the picture": "pai-eyes' picture", "only time has passed": "pai-thought (its eyes), pai-body",
          "its own light": "pai-light", "none of these": "-"}
VERDICTS = ("against", "others'", "old", "now")


def lines(path):
    with open(path, "rb") as file:
        data = file.read()
    if data[:2] != b"\x1f\x8b":
        yield from data.splitlines()
        return
    while data:
        unpack = zlib.decompressobj(31)
        try:
            text = unpack.decompress(data)
        except zlib.error:
            return
        yield from text.splitlines()
        data = unpack.unused_data


def files(folder):
    """The day's files, oldest first, packed or plain. One that lies there both ways, as while it is being packed, counts once."""
    plain = glob.glob(os.path.join(folder, "day.*.jsonl"))
    packed = [path for path in glob.glob(os.path.join(folder, "day.*.jsonl.gz")) if path[:-3] not in plain]
    return sorted(plain + packed, key=os.path.getmtime)


def rows(folder):
    for path in files(folder):
        for line in lines(path):
            try:
                yield json.loads(line)
            except ValueError:
                continue


def told(content, parts):
    if isinstance(content, dict):
        return parts.get(content.get("part"), "") or content.get("text", "")
    if isinstance(content, list):
        return "\n".join(told(one, parts) for one in content)
    return content or ""


def nouns(text):
    return {word.rstrip("s") for word in re.findall(r"[a-z]{3,}", text.lower())} - STOP


def steps(folder, since=0, until=1 << 62):
    """Each question of the thinking's with its answer: time, cause, what it was told last, and what it wrote."""
    parts, asked = {}, {}
    for row in rows(folder):
        what = row.get("what")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "asked":
            messages = (row.get("words") or {}).get("messages") or []
            asked[row["id"]] = (row["facts"].get("cause"), told(messages[-1]["content"], parts) if messages else "")
        elif what == "answered" and row["id"] in asked:
            cause, question = asked.pop(row["id"])
            text = (row.get("words") or {}).get("text")
            if text and row["facts"].get("ended") == "whole" and since <= row["at_ms"] < until:
                yield row["at_ms"], cause, question.split("\nFor a named task")[0], text


def wished(cause, text):
    """(what it wished, why) of one answer; None where it wished nothing."""
    if cause == "skills":
        first = text.strip().splitlines()[0]
        return None if re.match(r"\W*none\b", first, re.I) else (["skill"], first)
    if cause not in ("clock", "change") or "actions:" not in text:
        return None
    acts = re.findall(r"^- (.+)", text.split("actions:")[-1], re.M)
    acts = [act for act in acts if not re.match(r"none\b", act)]
    why = re.search(r"^thought: (.*)", text, re.M)
    kinds = [re.split(r"[: ]", act)[0] for act in acts]
    return (kinds, f"{why[1] if why else ''} | {' ; '.join(acts)}") if acts else None


class Day:
    """What has been told and wished so far, for how old a fact is."""

    def __init__(self):
        self.changes, self.before, self.air_ms = [], {}, None

    def hears(self, at_ms, question):
        for ago, unit, what in re.findall(r"- (\d+) (s|min) ago, you looked where .*? different there now: \"(.*)\"", question):
            if not any(what == old for _, old in self.changes[-8:]):
                self.changes.append((at_ms - int(ago) * (1_000 if unit == "s" else MINUTE), what))

    def kind(self, at_ms, why):
        """The kind of fact that called for it, and the change it goes by, if one does."""
        low = why.lower()
        thought = low.split(" | ")[0]
        if re.search(LIGHT, thought):
            return "its own light", None
        if re.search(TIME, thought):
            return "only time has passed", None
        if re.search(AIR, low):
            return "the air", None
        about = nouns(low)
        for told_ms, what in reversed(self.changes):
            if at_ms - told_ms > 3 * MINUTE:
                break
            # Somebody passes, and right after it thinks of a person: by that, though no thing is named in both.
            person = re.search(PERSON, what.lower()) and re.search(PERSON, thought) and not re.search(ALONE, thought) and at_ms - told_ms <= MINUTE / 3
            if about & nouns(what) or person:
                return "a change it was told", (told_ms, what)
        if re.search(LINE, thought) and not re.search(ALONE, thought):
            return "a line", None
        if re.search(ALONE, thought):
            return "nobody is there", None
        if re.search(COMES, thought):
            return "somebody is there", None
        return ("a thing in the picture", None) if about else ("none of these", None)

    def verdict(self, at_ms, kind, change, question, why, sees):
        low = why.lower().split(" | ")[0]
        nobody = '"here":{"someone":false' in question or '"someone":false' in question
        known = (kind, frozenset(nouns(why.split(" | ")[0])) if kind == "a thing in the picture" else None)
        again = self.again(at_ms, known)
        if kind == "a change it was told":
            told_ms, what = change
            gone = [one.split(" on ")[0].split(" from ")[0] for one in re.findall(r"([^.,]+?) (?:is|are|has|have) (?:now )?(?:gone|disappeared)", what.lower())]
            if gone and any(0 < at - told_ms <= MINUTE and nouns(" ".join(gone)) & nouns(seen) for at, seen in sees):
                return "against"
            if nobody and re.search(PERSON, what.lower()):
                return "others'"
            return "old" if at_ms - told_ms > MINUTE else "now"
        if kind == "a line":
            whose = re.findall(r'"said_to":"(\w+)"', question)
            if whose and whose[-1] in ("person", "phone", "nobody", "unknown"):
                return "others'"
            return "now" if re.search(r"Heard since|They are talking with you", question) else "old"
        if kind == "somebody is there" and nobody:
            return "against" if re.search(r"\b(they are (here|back|right|so|standing|finally)|hello|you're)\b", low) else "others'"
        if kind == "nobody is there" and not nobody and re.search(r"\b(alone|empty|no one|nobody|(they|they are|they're) (gone|left))\b", low):
            return "against"
        if kind == "its own light":
            if "off" in low and "Your light now: off" not in question:
                return "against"
            if "Your light now: off, the light of the skill" in question:
                return "others'"
        if kind == "only time has passed":
            return "old"
        return "old" if again else "now"

    def again(self, at_ms, known):
        """Whether it wished something of the same before, and nothing new was told since: for ten minutes."""
        kind, about = known
        same = [at for (its, other), at in self.before.items() if its == kind and (about is None or len(about & other) >= 2)]
        self.before[known] = at_ms
        return any(0 < at_ms - at <= 10 * MINUTE for at in same)


def judge(day):
    """Each wish: time, what, kind, verdict, whether anybody was there, why."""
    sees = [(at, " ".join(re.findall(r"^seeing: (.*)", text, re.M))) for at, _, _, text in day]
    past, out = Day(), []
    for at_ms, cause, question, text in day:
        past.hears(at_ms, question)
        wish = wished(cause, text)
        if not wish:
            continue
        kinds, why = wish
        kind, change = past.kind(at_ms, why)
        near = [one for one in sees if 0 <= one[0] - at_ms <= 2 * MINUTE or 0 <= at_ms - one[0] <= 10 * MINUTE] if change else []
        verdict = past.verdict(at_ms, kind, change, question, why, near)
        out.append((at_ms, kinds, kind, verdict, '"someone":false' in question, why))
    return out


def table(found, title):
    print(f"\n{title}: {len(found)}")
    print(f"{'the fact that called for it':<26}{'who writes it':<36}{'all':>5}" + "".join(f"{one:>9}" for one in VERDICTS) + f"{'nobody there':>14}")
    by = collections.defaultdict(list)
    for one in found:
        by[one[2]].append(one)
    for kind, some in sorted(by.items(), key=lambda item: -len(item[1])):
        count = collections.Counter(one[3] for one in some)
        print(f"{kind:<26}{WRITES[kind]:<36}{len(some):>5}" + "".join(f"{count[one]:>9}" for one in VERDICTS) + f"{sum(one[4] for one in some):>14}")
    count = collections.Counter(one[3] for one in found)
    print(f"{'all':<62}{len(found):>5}" + "".join(f"{count[one]:>9}" for one in VERDICTS) + f"{sum(one[4] for one in found):>14}")


ASKS = r"\b(what|who|where|why|wonder|if)\b"


def alone(day):
    """How a step began, and of its wishes how many go by time and how many ask themselves something. A skill's pick is left out. 148 wishes marked by hand (28 Dec): good were 17 of 17 that somebody's doing began, 32 of 38 that ask, 1 of 47 that go by time."""
    began = {f"{how}, {who} there": [] for how in ("something happened", "by the clock") for who in ("somebody", "nobody")}
    for at_ms, cause, question, text in day:
        if cause in ("clock", "change"):
            nobody = '"someone":false' in question
            began[list(began)[2 * (cause == "clock") + nobody]].append((at_ms, wished(cause, text)))
    print(f"{'how the step began':<34}{'steps':>7}{'wished':>8}{'by time':>9}{'ask':>6}{'new':>6}   {'of 100 steps: wished':>21}{'by time':>9}{'ask':>6}{'new':>6}")
    for name, some in began.items():
        why = [wish[1].split(" | ")[0].lower() for _, wish in some if wish]
        time = sum(bool(re.search(TIME, one)) for one in why)
        asks = sum(bool(re.search(ASKS, one)) and not re.search(TIME, one) for one in why)
        # The same question over and over is one: new is one that names something no other of the last ten minutes did.
        before, new = [], 0
        for at_ms, wish in some:
            thought = wish[1].split(" | ")[0].lower() if wish else ""
            if not re.search(ASKS, thought) or re.search(TIME, thought):
                continue
            before = [one for one in before if at_ms - one[0] <= 10 * MINUTE]
            new += not any(nouns(thought) <= about for _, about in before)
            before.append((at_ms, nouns(thought)))
        of = [100 * n / max(1, len(some)) for n in (len(why), time, asks, new)]
        print(f"{name:<34}{len(some):>7}{len(why):>8}{time:>9}{asks:>6}{new:>6}   {of[0]:>21.1f}{of[1]:>9.1f}{of[2]:>6.1f}{of[3]:>6.1f}")


def an_hour(day):
    """With nobody there, whatever began a step: (hours, steps, wished, by time, for another reason, asks) of an hour each but the first. "Of 100 steps"
    says nothing between two builds that think unequally often. The time to the next step counts as the room was at the one before it, ten minutes at most."""
    begun = [step for step in day if step[1] != "skills"]
    ms, some = 0, []
    for step, then in zip(begun, [*begun[1:], None]):
        if '"someone":false' in step[2]:
            ms += min(then[0] - step[0], 10 * MINUTE) if then else 0
            some.append(wished(step[1], step[3]))
    why = [wish[1].split(" | ")[0].lower() for wish in some if wish]
    time = sum(bool(re.search(TIME, one)) for one in why)
    asks = sum(bool(re.search(ASKS, one)) and not re.search(TIME, one) for one in why)
    hours = ms / 60 / MINUTE
    return (hours, *(n / hours if hours else 0 for n in (len(some), len(why), time, len(why) - time, asks)))


def still(day):
    """The longest time with nobody there in which it wished nothing, in minutes, and when it began. A gap of over a minute between two steps ends it."""
    longest, since, last = (0, 0), None, None
    for at_ms, cause, question, text in day:
        if cause not in ("clock", "change"):
            continue
        if last is None or at_ms - last > MINUTE or '"someone":false' not in question or wished(cause, text):
            since = at_ms
        last = at_ms
        longest = max(longest, (at_ms - since, since))
    return longest[0] / MINUTE, longest[1]


def clock(at_ms):
    return datetime.datetime.fromtimestamp(at_ms / 1000).strftime("%H:%M:%S")


def test():
    with tempfile.TemporaryDirectory() as folder:
        for name, pack in (("day.1.jsonl", True), ("day.2.jsonl", True), ("day.2.jsonl", False), ("day.3.jsonl", False)):
            text = ('{"n": %s}\n' % name[4]).encode()
            path = os.path.join(folder, name + (".gz" if pack else ""))
            with open(path, "wb") as file:
                file.write(gzip.compress(text) if pack else text)
            os.utime(path, (int(name[4]), int(name[4])))
        assert [row["n"] for row in rows(folder)] == [1, 2, 3]
    day = Day()
    question = '- 2 s ago, you looked where you had looked 40 s before, and this is different there now: "the white bowl on the desk is gone"\n"here":{"someone":false}'
    day.hears(100_000, question)
    assert day.kind(100_000, "I have been looking at the bowl for a while | look: up")[0] == "only time has passed"
    assert day.verdict(9, "its own light", None, "Your light now: off, the light of the skill light-out", "my light is off", []) == "others'"
    kind, change = day.kind(100_000, "where did the bowl go? | talk: Where did the bowl go?")
    assert kind == "a change it was told" and change[0] == 98_000
    assert day.verdict(100_000, kind, change, question, "where did the bowl go?", [(130_000, "a bowl")]) == "against"
    assert day.verdict(100_000, kind, change, question, "where did the bowl go?", [(130_000, "a cup")]) == "now"
    assert day.verdict(200_000, kind, change, question, "where did the bowl go?", []) == "old"
    assert day.kind(1, "the air feels heavy | talk: It's stuffy")[0] == "the air"
    assert day.verdict(1, "the air", None, "", "the air feels heavy", []) == "now"
    assert day.verdict(300_000, "the air", None, "", "so dusty in here", []) == "old"
    assert day.verdict(9, "somebody is there", None, '"someone":false', "they are back, I should say hello", []) == "against"
    assert day.verdict(9, "a line", None, 'Heard since: {"said_to":"phone"}', "they asked for tea", []) == "others'"
    assert wished("clock", "thought: quiet\nactions:\n- none") is None and wished("skills", "none: nothing fits") is None
    assert wished("clock", "thought: hm\nactions:\n- light: warm {}") == (["light"], "hm | light: warm {}")
    quiet, act = "thought: quiet\nactions:\n- none", "thought: hm\nactions:\n- look: up"
    alone_there = '"someone":false'
    kept = [(n * 30_000, "clock", alone_there, act if n == 1 else quiet) for n in range(6)]
    assert still(kept) == (2.0, 30_000) and still([*kept, (400_000, "clock", alone_there, quiet)]) == (2.0, 30_000)
    twice = [*kept, (6 * 30_000, "clock", '"someone":true', act), (7 * 30_000, "change", alone_there, "thought: I have been looking at the bowl for a while\nactions:\n- look: up")]
    hours, *each = an_hour(twice)
    assert abs(hours - 0.05) < 1e-9 and [round(n) for n in each] == [140, 40, 20, 20, 0], (hours, each)
    print("ok")


def main(args):
    if "--test" in args:
        return test()
    by_beginning = "--alone" in args
    args = [one for one in args if one != "--alone"]
    bounds, marks, answers, verdict, rest = {"--from": None, "--at": None}, 0, False, None, []
    args = iter(args)
    for one in args:
        if one in bounds:
            bounds[one] = next(args)
        elif one == "--answers":
            answers = True
        elif one == "--only":
            verdict = next(args)
        elif one == "--marks":
            marks = int(next(args))
        else:
            rest.append(one)
    everything = list(steps(rest[0]))
    if not everything:
        sys.exit("no step of the thinking's in this record")
    date = datetime.datetime.fromtimestamp(everything[-1][0] / 1000).strftime("%Y-%m-%d ")
    at = {key: datetime.datetime.strptime(date + value, "%Y-%m-%d %H:%M").timestamp() * 1000 for key, value in bounds.items() if value}
    day = [step for step in everything if at.get("--from", 0) <= step[0] < at.get("--at", 1 << 62)]
    if by_beginning:
        alone(day)
        hours, *each = an_hour(day)
        print(f"an hour with nobody there, of {hours:.2f}: " + " · ".join(f"{name} {n:.0f}" for name, n in zip(("steps", "wished", "by time", "for another reason", "ask"), each)))
        minutes, since = still(day)
        if since:
            print(f"the longest with nobody there and nothing wished: {minutes:.1f} min, from {clock(since)}")
        return None
    found = judge(day)
    if verdict:
        found = [one for one in found if one[3] == verdict]
    if marks:
        for one in found[:: max(1, len(found) // marks)][:marks]:
            print(clock(one[0]), "+".join(one[1]), "| nobody" if one[4] else "| somebody", "|", one[5][:200], *(["|", one[2], "|", one[3]] if answers else []))
        return None
    thinks = sum(cause in ("clock", "change") for _, cause, _, _ in day)
    print(f"{clock(day[0][0])} to {clock(day[-1][0])}: {thinks} steps, {len(found)} of its answers wished something, {sum(one[4] for one in found)} of them with nobody there")
    table(found, "everything it wished")
    table([one for one in found if "talk" in one[1] or "when" in one[1]], "of these, to say something")
    table([one for one in found if "skill" in one[1]], "of these, a skill picked")
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
