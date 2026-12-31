#!/usr/bin/env python3
"""The same recorded hour through two heads: what stood in a question to our Qwen and doesn't in the new one? (The PM, 8250042919 on #13331, 31 December: "the same amount of world information". Must be 0.)

    python3 -B -I same_facts.py BEFORE AFTER [--from HH:MM:SS HH:MM:SS] [--minutes N] [--each FILE]
    python3 -B -I same_facts.py --test

BEFORE, AFTER: the folders with `day.*.jsonl` that `pai-thought` and `pai-mind` wrote, one a head. `--from`: when the hour began in the one and in the other, if they weren't played at the same time of day. No model is asked. **People's words stand in these records:** printed are counts and the names of
places in a text alone; `--each` writes the lines themselves, for its owner's eyes, and that file stays on the Mac it's made on.

**A question's partner** is the one of the same kind (thought, skill, look, face, line, moment ...) asked nearest in time in the other head, within `NEAR_S`, each used once.
**A fact is a line,** wherever it stands: the order may change, that's what the new text is for. A line with JSON in it is as many facts as it has fields. "  - 12 s ago: x", "  - 13:42:10: x" and x under "At 13:42 on ..." are the same x at the same moment, as far as each can tell it.
- **stands:** the same letters, and its moment and numbers as near as two plays can have them (`near`)
- **another number:** the same line with a number that's further off. *No loss by itself; many of one name are a fault to look at*
- **told before:** an event told to the second, or a line by its id, that one of the five questions before it had already, and that stands in no fewer questions than it did. *No loss; named apart.*
- **another minute:** a happening told by the minute, that stands in the new text as often, under a minute further off. A thought's rows of the day so far all stand under the thought's own minute, so another thought is another minute. *No fact gone; whether the time is the right one this can't say. Each needs one of its own.*
- **left out on purpose:** by its name in `ON_PURPOSE`, each with who said so and why. *Counted and printed apart. A piece that was not done isn't forgiven (Reviewer 6, 8255355777): it's missing by a name of its own, `PIECE`, and `pieces.py` says whether its whole act owns up to it.*
- **missing:** none of these. By its name: where it stood
**Gone from the whole time:** the happenings, by their letters alone, that stand in no question of the new head at all, of any kind and at any minute. *It's no verdict and forgives nothing: it says how many of the missing ones are a matter of when. The older half of the time so far goes into the page of the day now and then; does it go a minute earlier in the new head, all of it is missing in the questions between.*
**Told in addition:** the fields that stand in the new questions of a kind and in none of the old. *No loss; what the model is told more is somebody's to want.*
**A question without a partner** isn't asked any more. What had happened (each line with a moment) must then stand in a later one of its kind, and it's said how much later. What only was so just then (the light, who's in view) is told by the next one as it is by then: not judged, and the count of such questions is printed.
**Bar, set before any run (31 December): 0 missing,** of every kind that was asked `FEW` times or more before. If such a kind has fewer than `FEW` pairs, or pairs for less than half of what the new head asks of it, or isn't asked at all any more, the whole is NOT COUNTED WHOLE and never HELD; nor is it where a piece of the older text isn't in the record.
**What is so now** has no moment, and has to stand in the newest moment of the new text or in front of the first: in a text that goes on, an older moment's "your light is warm" doesn't stand for the newest one's (Reviewer 6, 31 December). A kind that was asked less often is named: nothing is said of it.
**What it can't say:** whether the two were given the same hour. Play today's head twice first: what differs there is the play's own noise, and no loss."""
import argparse
import bisect
import collections
import datetime
import json
import pathlib
import re
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import nothing_is_lost as lost  # noqa: E402

NEAR_S, FEW = 2.0, 10
ON_PURPOSE = {"your act: move.drawn (did": "one piece of a whole act: the whole act is told by its name, with its own end and which piece wasn't done (the PM, 8255004463 on #13331)"}
UNIT = {"s": 1, "min": 60, "h": 3600}
AGE = re.compile(r"^(?:- )?(?:(\d+) (s|min|h)(?: (\d+) (min|s))? ago|(?:(?:the day before|\d+ days before), )?(\d\d):(\d\d)(?::(\d\d))?)(?:, |: )(.*)$")
NUMBER = re.compile(r"\d+(?:\.\d+)?")
TIMED = re.compile(r"(\d+(?:\.\d+)?)( s\b| min\b| h\b)?")
# How the program's own lines begin. Of all else, and that may be somebody's words, no letter is printed.
OPENS = ("In view", "It is", "The picture", "Your light", "Your body", "Your last", "Your camera", "You spoke", "You see", "You feel", "Someone last", "Notes you", "Events since", "Heard since", "What has", "A new", "Not known", "Nothing new", "At N:N")


def kind_of(r):
    facts, by = r.get("facts") or {}, r.get("by", "stream")
    cause = facts.get("cause")
    if by == "stream":
        return {"clock": "thought", "change": "thought", "skills": "a skill"}.get(cause) or cause or ("a skill" if "-fits" in str(r.get("id")) else "another of the thinking's")
    return f"{by}: {cause or 'another'}"


def questions(folder):
    """{kind: [(asked ms, [its messages' texts])]}"""
    paths = sorted(pathlib.Path(folder).glob("day.*.jsonl*"))
    if not paths:
        sys.exit(f"no day.*.jsonl in {pathlib.Path(folder).name}: NOT COUNTED")
    parts, asked = {}, []
    for path in paths:
        for r in lost.rows(str(path)):
            if r.get("what") == "part":
                parts[r["is"]] = r["text"]
            elif r.get("what") == "asked" and (r.get("words") or {}).get("messages"):
                asked.append(r)

    def told(c):
        if isinstance(c, list):
            return "\n".join(told(x) for x in c)
        if isinstance(c, dict):
            if "part" in c and c["part"] not in parts:
                gone[0] += 1
            return parts.get(c["part"], "") if "part" in c else str(c.get("text") or "")
        return c if isinstance(c, str) else ""
    gone, out, seen = [0], collections.defaultdict(list), set()
    for r in sorted(asked, key=lambda r: r["at_ms"]):
        if (r.get("by"), r.get("id"), (r.get("facts") or {}).get("round")) not in seen:
            seen.add((r.get("by"), r.get("id"), (r.get("facts") or {}).get("round")))
            out[kind_of(r)].append((r["at_ms"], [told(m.get("content")) for m in r["words"]["messages"]]))
    if gone[0]:
        print(f"{pathlib.Path(folder).name}: {gone[0]} pieces of texts aren't in the record: those questions are told short")
    SHORT[str(folder)] = gone[0]
    return out


def leaves(value, path=""):
    if isinstance(value, dict):
        for name, one in value.items():
            yield from leaves(one, f"{path}.{name}" if path else name)
    elif isinstance(value, list):
        for one in value:
            yield from leaves(one, path + "[]")
    else:
        yield f"{path}={json.dumps(value, ensure_ascii=False)}"


CACHE, SHORT = {}, {}
MOMENT = re.compile(r"^A new moment", re.M)


def facts_of(text):
    """[(what it says, its moment: None, ("ago", s, how exact) or ("at", s of the day, how exact), its place's name)], and nothing in it hangs on when it was asked"""
    if text in CACHE:
        return CACHE[text]
    out, block, place = [], None, "the text's beginning"
    for line in text.split("\n"):
        bare = line.strip()
        if not bare:
            continue
        if m := lost.BLOCK.match(line):
            block, place = ("at", int(m[1]) * 3600 + int(m[2]) * 60, 60), "a row of the day so far"
            continue
        if not line.startswith(" "):
            block = None if not bare.startswith("- ") else block
            place = "a line of its own"
        when, row = block, bare[2:] if bare.startswith("- ") else bare
        if m := AGE.match(bare):
            row = m[8]
            when = ("at", int(m[5]) * 3600 + int(m[6]) * 60 + int(m[7] or 0), 1 if m[7] else 60) if m[5] else ("ago", int(m[1]) * UNIT[m[2]] + int(m[3] or 0) * UNIT[m[4] or "s"], UNIT[m[4] or m[2]])
        row = re.sub(r"^\d+: (?=\{)", "", row)
        name = "what has happened" if when else place
        brace = row.find("{")
        whole = None
        if brace >= 0 and row.endswith("}"):
            try:
                whole = json.loads(row[brace:])
            except ValueError:
                pass
        if isinstance(whole, dict) and '"' in row[brace:brace + 2]:
            head = row[:brace].strip()
            its = f"{head}|{whole.get('line') or ''}|"
            for leaf in leaves(whole):
                out.append((its + leaf, when, f"field {leaf.split('=', 1)[0]} of " + ("a line heard" if "line" in whole else "the picture" if head.startswith("The picture") else "another row")))
        else:
            opens = next((o for o in OPENS if NUMBER.sub("N", row).startswith(o)), None)
            out.append((row, when, f'"{opens} ..."' if opens and not when else name))
    CACHE[text] = out
    return out


def near(one, other):
    """The numbers of two like lines as two plays of an hour tell them: a time by two of its units (2,000 of ms), all else by one in twenty."""
    mine, theirs = list(TIMED.finditer(one)), list(TIMED.finditer(other))
    ms, whole = re.search(r"_ms(_ago)?=", one), re.search(r"_s=", one)
    return all(abs(float(a[1]) - float(b[1])) <= max(2000 if ms else 2 if a[2] or whole else 0, float(a[1]) / 20) for a, b in zip(mine, theirs))


def moment(when, asked, zero):
    """(s behind the hour's beginning, how exact), or None"""
    if when is None:
        return None
    if when[0] == "ago":
        return (asked - zero) / 1000 - when[1], when[2]
    then = datetime.datetime.fromtimestamp(zero / 1000, lost.ZONE)
    began = then.hour * 3600 + then.minute * 60 + then.second + then.microsecond / 1e6
    return (when[1] - began + 43_200) % 86_400 - 43_200, when[2]


class Pool:
    """All that one question says, to be asked whether a fact stands in it."""

    def __init__(self, asked, texts, zero):
        self.exact, self.masked = collections.defaultdict(list), collections.defaultdict(list)
        self.all, once = [], collections.Counter()
        moments = [n for n, text in enumerate(texts) if MOMENT.search(text)]
        for n, text in enumerate(texts):
            # Of an older moment of a text that goes on only what had happened still holds.
            older = moments and moments[0] <= n < moments[-1]
            here = collections.Counter()
            for says, when, place in facts_of(text):
                at = moment(when, asked, zero)
                if older and at is None:
                    continue
                if at:
                    # The same happening, told in two places of one text, is one. Two alike in one place, told by the minute ("20 min ago" twice), are two.
                    here[says, at, place] += 1
                    if here[says, at, place] <= once[says, at] or at[1] <= 5 and once[says, at]:
                        continue
                    once[says, at] += 1
                self.all.append((says, at, place))
                self.exact[says].append(at)
                self.masked[NUMBER.sub("N", says)].append((says, at))

    @staticmethod
    def same_time(one, other, late=0):
        if one is None or other is None:
            return one is other
        # "3 min ago" is 180 to 239 s ago, so each is as wide as its own unit
        return abs(one[0] - other[0]) <= one[1] + other[1] + 1.5 + late

    def has(self, says, at, used=None):
        """`used`: the happenings already given away, so that of two alike a few seconds apart each needs one of its own"""
        able = [(abs(at[0] - other[0]) if at and other else 0, n) for n, other in enumerate(self.exact.get(says, ())) if self.same_time(at, other) and (used is None or at is None or (says, n) not in used)]
        if able:
            if used is not None and at:
                used.add((says, min(able)[1]))
            return "stands"
        if at and says in self.exact:
            return "missing"
        like = self.masked.get(NUMBER.sub("N", says), ())
        for other, when in like:
            if self.same_time(at, when) and near(says, other):
                return "stands"
        # What has happened and stands there with another moment is another happening. All else may have moved on.
        return "another number" if at is None and NUMBER.search(says) and any(when is None for _, when in like) else "missing"


def pairs(before, after):
    """[(n of the one, n of the other)] nearest in time first, each used once"""
    times = [at for at, _ in after]
    near_ = []
    for n, (at, _) in enumerate(before):
        for k in range(bisect.bisect_left(times, at - NEAR_S * 1000), bisect.bisect_right(times, at + NEAR_S * 1000)):
            near_.append((abs(times[k] - at), n, k))
    one, two = {}, set()
    for _, n, k in sorted(near_):
        if n not in one and k not in two:
            one[n] = k
            two.add(k)
    return one

PIECE = re.compile(r"your act: move\.drawn \((cut|dropped|failed|refused|[a-z]+)")


def on_purpose(says):
    return next((name for name in ON_PURPOSE if name in says), None)


def count(before, after, zeros, ms):
    """({kind: Counter}, {(kind, how, place): how many}, [each line], {kind: [s later]})"""
    sums, names, each, later = collections.defaultdict(collections.Counter), collections.Counter(), [], collections.defaultdict(list)
    cut = lambda told, zero: {kind: [(at - zero, texts) for at, texts in its if 0 <= at - zero < ms] for kind, its in told.items()}
    old, new = cut(before, zeros[0]), cut(after, zeros[1])
    for kind in sorted(set(old) | set(new)):
        mine, theirs, c = old.get(kind, []), new.get(kind, []), sums[kind]
        c["asked before"], c["asked now"] = len(mine), len(theirs)
        partner = pairs(mine, theirs)
        c["pairs"] = len(partner)
        pools = {}

        def pool(k):
            if k not in pools:
                pools[k] = Pool(theirs[k][0] + zeros[1], theirs[k][1], zeros[1])
            return pools[k]
        fields = [{name for _, texts in its for text in texts for _, _, name in facts_of(text) if name.startswith("field ")} for its in (mine, theirs)]
        for name in fields[1] - fields[0] if mine and theirs else ():
            names[kind, "told in addition", name] = sum(any(name == its for text in texts for _, _, its in facts_of(text)) for _, texts in theirs)
        times = [at for at, _ in theirs]
        done, mines = {}, {}

        def told_before(says, when, k):
            """An event or a line that is told once to the second or by its id: an earlier question of the new head had it, and no fewer have it than before"""
            if not (when and when[1] <= 5 or when is None and says.count("|") >= 2 and says.split("|")[1]):
                return False
            holds = lambda one: any(when is None or at and abs(at[0] - when[0]) <= 1.5 for at in one.exact.get(says, ()))  # noqa: E731
            if not any(holds(pool(j)) for j in range(max(0, k - 5), k)):
                return False
            for j, (at, texts) in enumerate(mine):
                if j not in mines:
                    mines[j] = Pool(at + zeros[0], texts, zeros[0])
            return sum(holds(pool(j)) for j in range(len(theirs))) >= sum(map(holds, mines.values()))
        for n, (at, texts) in enumerate(mine):
            facts = Pool(at + zeros[0], texts, zeros[0]).all
            if n in partner:
                other, used = pool(partner[n]), set()
                hows = [other.has(says, when, used) for says, when, _ in facts]
                for (says, when, place), how in zip(facts, hows):
                    if how == "missing" and told_before(says, when, partner[n]):
                        how = "told before"
                    elif how == "missing" and when and when[1] >= 60 and (free := [i for i in range(len(other.exact.get(says, ()))) if (says, i) not in used and other.exact[says][i]]):
                        used.add((says, min(free, key=lambda i: abs(other.exact[says][i][0] - when[0]))))
                        how = "another minute"
                    if how == "missing" and on_purpose(says):
                        how = "left out on purpose"
                    elif how == "missing" and (ended := PIECE.search(says)):
                        place = f"a piece that was {ended[1]}"
                    c[how] += 1
                    c["facts"] += 1
                    if how != "stands":
                        names[kind, how, place] += 1
                        each.append((kind, at, how, place, says))
                got = collections.Counter(says for says, _, _ in facts)
                c["new in it"] += sum(1 for says, when, _ in other.all if says not in got and NUMBER.search(says) is None)
                continue
            for says, when, place in facts:
                if when is None:
                    continue
                # The same happening stood in many questions; it's looked for once.
                key = (says, round(when[0] / 5))
                if key in done:
                    continue
                done[key] = True
                c["of questions no longer asked: happenings"] += 1
                k = bisect.bisect_left(times, at - NEAR_S * 1000)
                while k < len(theirs) and pool(k).has(says, when) != "stands":
                    k += 1
                if k < len(theirs):
                    later[kind].append(max(0, (times[k] - at) / 1000))
                elif not theirs or times[-1] <= at:
                    c["not due yet"] += 1
                else:
                    how = "left out on purpose" if on_purpose(says) else "missing later"
                    c[how] += 1
                    names[kind, how, place] += 1
                    each.append((kind, at, how, place, says))
    return sums, names, each, later


def gone(before, after, zeros, ms):
    """(the happenings of the old head that no question of the new one tells, how many it told)"""
    told = lambda heads, zero: {says for its in heads.values() for at, texts in its if 0 <= at - zero < ms for text in texts for says, when, _ in facts_of(text) if when is not None}  # noqa: E731
    old, new = told(before, zeros[0]), told(after, zeros[1])
    return sorted(says for says in old - new if not on_purpose(says)), len(old)


def verdict(sums, short=0):
    asked = {kind: c for kind, c in sums.items() if c["asked before"]}
    lost_ = sum(c["missing"] + c["missing later"] for c in asked.values())
    few = [kind for kind, c in asked.items() if c["asked before"] < FEW]
    thin = [kind for kind, c in asked.items() if c["asked before"] >= FEW and c["pairs"] < max(FEW, min(c["asked before"], c["asked now"]) / 2)]
    if short:
        return f"NOT COUNTED WHOLE: {short} pieces of the older text aren't in its record" + (f", and {lost_} lost" if lost_ else ""), thin
    return (f"MISSED, {lost_} lost" if lost_ else "NOTHING TO COUNT" if len(few) == len(asked) else "NOT COUNTED WHOLE: too few pairs of " + ", ".join(thin) if thin else "HELD") + (f" (too few were asked to say anything of: {', '.join(few)})" if few and len(few) < len(asked) else ""), thin


def show(sums, names, later, out=print, short=0):
    out("| the question | asked before, now | pairs | facts in these | stand | another number | **missing** | of questions no longer asked: what had happened, **missing later**, s later: the middle, the longest |\n|---|---|---:|---:|---:|---:|---:|---|")
    for kind, c in sums.items():
        wait = sorted(later.get(kind, []))
        out(f"| {kind} | {c['asked before']}, {c['asked now']} | {c['pairs']} | {c['facts']} | {c['stands']} | {c['another number']} | **{c['missing']}** | {c['of questions no longer asked: happenings']}, **{c['missing later']}**" + (f", {wait[len(wait) // 2]:.0f}, {wait[-1]:.0f}" if wait else "") + (f"; {c['not due yet']} with none behind them" if c["not due yet"] else "") + " |")
    for how in ("missing", "missing later", "left out on purpose", "another minute", "told before", "another number"):
        its = [(n, kind, place) for (kind, h, place), n in names.items() if h == how]
        if its:
            out(f"\n{how}, by where it stood: " + " · ".join(f"{kind}: {place} {n}" for n, kind, place in sorted(its, reverse=True)[:25]) + (f" · and {len(its) - 25} names more" if len(its) > 25 else ""))
    if any(h == "left out on purpose" for _, h, _ in names):
        out("  ".join(f'\n"{name}…": {why}' for name, why in ON_PURPOSE.items()))
    more = [(n, kind, place) for (kind, h, place), n in names.items() if h == "told in addition"]
    out("\ntold in addition, in how many questions: " + (" · ".join(f"{kind}: {place} {n}" for n, kind, place in sorted(more, reverse=True)) or "no field"))
    word, _ = verdict(sums, short)
    out(f"\n**The same facts: {word}**")


def test():
    page = "You are a lamp.\nYou think all day."
    base = 1_798_700_400_000 // 60_000 * 60_000
    clock = lambda s: f"{datetime.datetime.fromtimestamp(base / 1000 + s, lost.ZONE):%H:%M:%S}"

    def text(at, heard=20, light=3, co2=900, rows=True, by_clock=False, order=False):
        when = (lambda s: clock(s)) if by_clock else (lambda s: f"{at - s} s ago")
        its = [f'  - {when(heard)}: 1: {{"line":"l-1","words":"good morning","said_to":"person"}}', f"  - {when(heard + 1)}: facing (f1)"] if rows else []
        now = [f"Your light now: warm at level {light} of 5", f'The picture: {{"air":{{"co2_ppm":{co2}}},"people":[{{"near":true,"track":"f1"}}]}}']
        return "\n".join(["What has happened since, oldest first:", *its, *now] if not order else [*now, "What has happened since, oldest first:", *its])

    def ask(folder, asked):
        with open(pathlib.Path(folder, "day.1.jsonl"), "w") as f:
            f.write(json.dumps({"by": "stream", "is": "p1", "text": page, "what": "part"}) + "\n")
            for n, (at, cause, words, *parts) in enumerate(asked):
                f.write(json.dumps({"at_ms": base + int(at * 1000), "by": "stream", "id": f"x-{n}", "what": "asked", "facts": {"cause": cause, "round": 1}, "words": {"messages": [{"role": "system", "content": {"part": "p1"} if not parts else parts[0]}, {"role": "user", "content": words}]}}) + "\n")

    def run(before, after, zeros=(0, 0)):
        with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as two:
            ask(one, before)
            ask(two, after)
            sums, names, each, later = count(questions(one), questions(two), [base + z * 1000 for z in zeros], 3_600_000)
        return verdict(sums)[0], sums, names, later
    times = [30 + 3 * n for n in range(12)]
    same = [(at, "clock", text(at)) for at in times]
    word, sums, *_ = run(same, same)
    assert word == "HELD" and sums["thought"]["stands"] == sums["thought"]["facts"] == 12 * 11, (word, sums)
    # asked a second later, told in another order, by the clock and not by "ago": the same facts
    assert run(same, [(at + 1, "clock", text(at + 1, by_clock=True, order=True)) for at in times])[0] == "HELD"
    # played at another time of day
    assert run(same, [(at + 500, "clock", text(at + 500, heard=520)) for at in times], (0, 500))[0] == "HELD"
    # one question of twelve without its rows of what has happened: three fields and an event
    word, _, names, _ = run(same, [(at, "clock", text(at, rows=n != 5)) for n, at in enumerate(times)])
    assert word == "MISSED, 4 lost" and names["thought", "missing", "field words of a line heard"] == 1, (word, names)
    # a field gone from the picture; a line of the page gone; the same thing at another time is another thing
    assert run(same, [(at, "clock", text(at).replace('"near":true,', "")) for at in times])[0] == "MISSED, 12 lost"
    assert run(same, [(at, "clock", text(at), page.split("\n")[0]) for at in times])[0] == "MISSED, 12 lost"
    assert run(same, [(at, "clock", text(at, heard=11)) for at in times])[0].startswith("MISSED")
    # another number is no loss, and is told
    word, sums, *_ = run(same, [(at, "clock", text(at, light=5, co2=1200)) for at in times])
    assert word == "HELD" and sums["thought"]["another number"] == 24, (word, sums)
    # every other thought gone: what had happened stands in the next one; without it there, it's lost
    fewer = same[:-1:2] + same[-1:]
    # two like events 3 s apart, one of them gone: the other doesn't stand for it
    two = [(at, "clock", text(at) + "\n  - 5 s ago: near (f1)\n  - 8 s ago: near (f1)") for at in times]
    assert run(two, two)[0] == "HELD" and run(two, [(at, cause, words.replace("\n  - 8 s ago: near (f1)", "")) for at, cause, words in two])[0] == "MISSED, 12 lost"
    # told in two places of the old text and in one of the new: nothing lost
    assert run([(at, cause, words + "\n  - 5 s ago: near (f1)") for at, cause, words in two], two)[0] == "HELD"
    # By the minute two alike are two, also where both read "2 min ago" in the one text and not in the other (31 December, the first play of a real hour: 69 "lost" that weren't).
    old_ = [(at, "clock", text(at) + "\n  - 2 min ago: a look\n  - 3 min ago: a look") for at in times]
    assert run(old_, [(at, cause, words.replace("3 min", "2 min")) for at, cause, words in old_])[0] == "HELD"
    assert run(old_, [(at, cause, words.replace("\n  - 3 min ago: a look", "")) for at, cause, words in old_])[0] == "MISSED, 12 lost"
    # An event told once, and one question earlier than it was: no loss. Told in one question where it stood in two: lost.
    bang = lambda those: [(at, "clock", text(at) + (f"\n  - {at - 40} s ago: bang" if n in those else "")) for n, at in enumerate(times)]  # noqa: E731
    word, sums, *_ = run(bang({6}), bang({5}))
    assert word == "HELD" and sums["thought"]["told before"] == 1, (word, sums)
    assert run(bang({6, 7}), bang({5}))[0] == "MISSED, 2 lost" and run(bang({5}), bang({6}))[0] == "MISSED, 1 lost"
    # A row of the day under another thought's minute is there still, one for one; and a field nobody was told before is named.
    day = lambda minute, rows=2: [(at, "clock", f"At {minute} on Thursday 31 December 2026:\n" + "  - bang\n" * rows + "\n" + text(at)) for at in times]  # noqa: E731
    word, sums, *_ = run(day("09:03"), day("09:12"))
    assert word == "HELD" and sums["thought"]["another minute"] == 24, (word, sums)
    assert run(day("09:03"), day("09:12", rows=1))[0] == "MISSED, 12 lost"
    assert run(day("09:12"), [(at, cause, words.replace("  - bang", "  - 09:03: bang")) for at, cause, words in day("09:12")])[0] == "HELD"
    two = lambda *rows: [(at, ["".join(f"At {minute} on Thursday 31 December 2026:\n  - {what}\n" for minute, what in rows)]) for at in (base, base + 9000)]  # noqa: E731
    all_ = {"thought": two(("09:01", "bang"), ("09:05", "door"), ("09:05", "your act: move.drawn (did)"))}
    assert gone(all_, {"thought": two(("09:05", "door"))[:1] + two(("09:02", "bang"))[1:]}, (base, base), 60_000) == ([], 3)
    assert gone(all_, {"thought": two(("09:05", "door"))}, (base, base), 60_000)[0] == ["bang"]
    piece = [(at, cause, words.replace("  - bang", "  - your act: move.drawn (did)")) for at, cause, words in day("09:03")]
    word, sums, _, _ = run(piece, [(at, cause, words.replace("  - your act: move.drawn (did)\n", "").replace("\n  - your act: move.drawn (did)", "")) for at, cause, words in piece])
    assert word == "HELD" and sums["thought"]["left out on purpose"] and not sums["thought"]["missing"], (word, sums)
    cut = [(at, cause, words.replace("(did)", "(dropped, held)")) for at, cause, words in piece]
    word, _, names, _ = run(cut, [(at, cause, words.replace("  - your act: move.drawn (dropped, held)\n", "").replace("\n  - your act: move.drawn (dropped, held)", "")) for at, cause, words in cut])
    assert word.startswith("MISSED") and names["thought", "missing", "a piece that was dropped"], (word, names)
    act = [(at, cause, words.replace("move.drawn", "act.lean")) for at, cause, words in piece]
    assert run(act, [(at, cause, words.replace("  - your act: act.lean (did)\n", "").replace("\n  - your act: act.lean (did)", "")) for at, cause, words in act])[0].startswith("MISSED")
    assert run(day("09:03"), [(at, cause, words.replace("  - bang", "  - the day before, 09:03: bang")) for at, cause, words in day("09:12")])[0] == "HELD"
    *_, names, _ = run(same, [(at, cause, words.replace('"said_to"', '"seen_by":"f1","said_to"')) for at, cause, words in same])
    assert names["thought", "told in addition", "field seen_by of a line heard"] == 12, names
    times = [30 + 10 * n for n in range(24)]
    fresh = [(at, "clock", text(at, heard=at - 1)) for at in times]
    late = [(at, "clock", text(at, heard=at - 1) + ("\n" + "\n".join(text(at, heard=times[n - 1] - 1).split("\n")[1:3]) if n else "")) for n, at in enumerate(times)]
    word, sums, _, later = run(fresh, late[::2] + late[-1:])
    assert sums["thought"]["pairs"] == 13 and sums["thought"]["missing later"] == 0 and max(later["thought"]) == 10, (word, sums, later)
    assert run(fresh, fresh[::2] + fresh[-1:])[1]["thought"]["missing later"] > 0
    assert run(same, fewer)[0].startswith("NOT COUNTED WHOLE")
    # a kind that nobody asks any more isn't held
    skills = [(at + 1, "skills", text(at + 1)) for at in times[:12]]
    assert run(same + skills, same)[0] == "NOT COUNTED WHOLE: too few pairs of a skill"
    assert run(same + skills[:2], same)[0] == "HELD (too few were asked to say anything of: a skill)"
    assert near("for 58 s", "for 60 s") and near("spoke_ms_ago=212", "spoke_ms_ago=1500") and not near("level 3 of 5", "level 4 of 5") and not near("for 58 s", "for 70 s")
    # Three that were HELD until 31 December, 17:00. A text that goes on: the light stands in its first moment alone.
    def goes_on(at, newest):
        return [{"role": "system", "content": {"part": "p1"}}, {"role": "user", "content": "A new moment (clock).\n" + text(30)}, {"role": "user", "content": "A new moment (clock).\n" + newest}]

    def ask_whole(folder, asked, parts=True):
        with open(pathlib.Path(folder, "day.1.jsonl"), "w") as f:
            f.write(json.dumps({"by": "stream", "is": "p1", "text": page, "what": "part"}) + "\n" if parts else "")
            for n, (at, messages) in enumerate(asked):
                f.write(json.dumps({"at_ms": base + int(at * 1000), "by": "stream", "id": f"x-{n}", "what": "asked", "facts": {"cause": "clock", "round": 1}, "words": {"messages": messages}}) + "\n")

    def run_whole(before, after, parts=True):
        with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as two:
            ask_whole(one, before, parts)
            ask_whole(two, after)
            return verdict(count(questions(one), questions(two), [base, base], 3_600_000)[0], SHORT[one])[0]
    alone = lambda at, newest: [{"role": "system", "content": {"part": "p1"}}, {"role": "user", "content": "A new moment (clock).\n" + newest}]  # noqa: E731
    dark = lambda at: text(at).replace("Your light now: warm at level 3 of 5\n", "")  # noqa: E731
    whole = [(at, alone(at, text(at))) for at in times]
    assert run_whole(whole, [(at, goes_on(at, text(at))) for at in times]) == "HELD"
    assert run_whole(whole, [(at, goes_on(at, dark(at))) for at in times]) == f"MISSED, {len(times)} lost"
    # Most of them asked some seconds later, and what is so now left out in those; a piece of the older text that isn't in its record.
    assert run_whole(whole, [(at + 5 * (n >= 11), alone(at, text(at)) if n < 11 else alone(at + 5, dark(at + 5))) for n, at in enumerate(times)]).startswith("NOT COUNTED WHOLE: too few pairs of thought")
    assert run_whole(whole, whole, False).startswith(f"NOT COUNTED WHOLE: {len(times)} pieces")
    assert run([], [])[0] == "NOTHING TO COUNT"
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("records", nargs="*")
    given.add_argument("--from", nargs=2, dest="since", metavar=("BEFORE", "AFTER"))
    given.add_argument("--minutes", type=float, default=60)
    given.add_argument("--each")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if len(given.records) != 2:
        sys.exit("two records, please: the head before and the new one")
    told = [questions(folder) for folder in given.records]
    firsts = [min((at for its in one.values() for at, _ in its), default=0) for one in told]
    zeros = firsts[:1] * 2
    if not given.since and abs(firsts[1] - firsts[0]) > NEAR_S * 1000:
        sys.exit("the two records begin at different times: say when the same hour or film began in each, --from HH:MM:SS.S HH:MM:SS.S")
    if given.since:
        zeros = []
        for first, clock in zip(firsts, given.since):
            day = datetime.datetime.fromtimestamp(first / 1000, lost.ZONE).date()
            zeros.append(datetime.datetime.combine(day, datetime.time.fromisoformat(clock), lost.ZONE).timestamp() * 1000)
    sums, names, each, later = count(*told, zeros, given.minutes * 60_000)
    show(sums, names, later, short=SHORT[str(given.records[0])])
    none, all_ = gone(*told, zeros, given.minutes * 60_000)
    print(f"\n**Gone from the whole time: {len(none)}** of {all_} different happenings")
    each += [("any", 0, "gone from the whole time", "what has happened", says) for says in none]
    if given.each:
        path = pathlib.Path(given.each)
        path.touch(mode=0o600)
        path.write_text("".join(f"{kind}\t{at / 1000:.1f}\t{how}\t{place}\t{says}\n" for kind, at, how, place, says in each))


if __name__ == "__main__":
    main()
