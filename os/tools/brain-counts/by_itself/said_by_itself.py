#!/usr/bin/env python3
"""Nobody asks, and the lamp says something by itself: what called for it, how late it came, to whom, and what came of it. From its own record; no model is asked.

    said_by_itself.py --from 10:00 --at 13:55 [--to 15:00] DAY...     # numbers alone, no words
    said_by_itself.py --read --from 10:00 --at 13:55 DAY...           # on the screen, for the one who holds the record: each line said and what it was for, to mark what isn't true
    said_by_itself.py --test                                          # asks nothing, reads nothing

DAY: `day.*.jsonl` of memory's record, packed or not, or a folder of them. They hold what people said: they stay where they are, and nothing is written down.
`--at`, as often as builds changed: before and after are counted apart, by this computer's clock.

**One remark** is one ask to talk that no line of a person's called for (`turn`, kind `talk`), with every wording of it, or a line some program said without one.
What they had asked for before (a reminder, a timer, a task's result) stands by itself and is in no bar.
- *called for by:* the step or the question it goes back to, by `cause`. *How late:* from when that was asked to when its line went to the voice (`said`), so with the model's
  own time; the sound comes a moment behind. How old the newest picture was that it was given stands beside it.
- *with it:* a face in view · nobody in view, but a face, a hand or a word to it in the last two minutes · nobody. From the facts the words were made from
- *answered:* a line judged to be for the lamp, from the remark's first word to 20 s after its last, before the lamp's next. Who talked to somebody else is counted by itself
- *twice:* the same words, or most of them, as a line it had said by itself in the hour before

**Bars, before any run.** Of what was said aloud, for each build: *late* over 5 s in at most 1 of 10, over 15 s never · *to nobody* at most 1 of 10, a warning aside ·
*twice* never in the same words, nearly the same in at most 1 of 20 · *broken off* at most 1 of 10 · *untrue* at most 1 of 20, by whoever reads it (`--read`). No bar for *answered*, nor for
what was worded and kept back: the reasons are what is wanted there. With fewer than 20 remarks a build has no verdict, only its numbers."""
import argparse, collections, datetime, gzip, json, pathlib, re, sys  # noqa: E401

HOUR, WITH_IT_MS, ANSWER_MS = 3_600_000, 120_000, 20_000
LATE_MS, TOO_LATE_MS, FEWEST = 5_000, 15_000, 20
# Ours, those of today and the retired. They stand here so that this file can be run by itself; any other is somebody's own, and its name isn't printed.
SKILLS = set("act-it-out apart ask-grok bedtime-morning calendar comfort-break company-lean company-look core dance desk-tutor dusty-air faq feelings group guard- "
             "mode head-pat head-pat-wiggle kind laugh-glance light-out light-scenes light-show look-for-things mail meal-check morning-agenda morning-mail move "
             "music-sway night-sleep not-feeling-well onboarding point-light pose posture prepare-unplug quiet-focus reminders rest-your-eyes room-humidity room- "
             "temperature seen-celebrate seen-drink seen-eat seen-tired sip-of-water sit-back smoky-air stand-up startle stop stretch-break stuffy-air task-news "
             "tomorrows-plan watch-you-leave welcome-back who-was-here wind-down".split())
# What they had asked for before, by who asks for the line and by the voice's own name for it.
OWED = {"schedule", "tasks", "reminder"}
SMALL = set("a an and are as at be but by do for from had has have i i'm im in is it it's its me my of on or so that that's the their then there they this to up was we were what "
            "with you you're your".split())


def lines(file):
    """Each row that is whole: a file still being written has no end."""
    with open(file, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(file, "rb") as rows:
        while True:
            try:
                row = rows.readline()
            except EOFError:
                return
            if not row:
                return
            try:
                yield json.loads(row)
            except ValueError:
                continue


def with_it(world):
    """Who was with it, whether others have talked since, by a `world/state`. None where there was none."""
    if not world or "people_in_view" not in world:
        return None
    if world["people_in_view"]:
        return "in view", False
    ms = lambda *path: next((value for value in [of(world, path)] if isinstance(value, (int, float))), None)
    signs = [one for one in (ms("seen", "face_ms_ago"), ms("heard", "called_ms_ago"), ms("touch", "ms_ago")) if one is not None]
    spoke = ms("heard", "spoke_ms_ago")
    last = min(signs, default=None)
    where = "just before" if last is not None and last < WITH_IT_MS else "nobody"
    return where, spoke is not None and (last is None or spoke < last)


def of(value, path):
    for name in path:
        value = value.get(name) if isinstance(value, dict) else None
    return value


class Record:
    def __init__(self):
        self.talks, self.worded, self.said, self.ends, self.asked, self.causes, self.names, self.verdicts = {}, {}, [], {}, {}, {}, {}, []
        self.world, self.first, self.last, self.hours = None, None, None, collections.Counter()

    def take(self, row):
        what, by, at, name = row.get("what"), row.get("by"), row.get("at_ms"), row.get("id")
        facts, words = row.get("facts") or {}, row.get("words") or {}
        if what == "part" or not at:
            return
        self.first, self.last = min(at, self.first or at), max(at, self.last or at)
        self.hours[at // 60_000] += 1
        if what == "facts":
            told = with_it(words.get("world"))
            if told:
                self.world = (at, told)
            if by == "talker":
                self.wording(name, at, facts)["world"] = told
        elif what == "asked" and facts.get("round") == 1:
            if by == "talker":
                self.wording(name, at, facts)
            else:
                shown = [taken for taken in facts.get("pictures") or [] if isinstance(taken, int)]
                self.asked.setdefault(name, (at, (row.get("at_us", 0) - max(shown)) // 1000 if shown else None, facts.get("cause")))
        elif what == "answered" and by == "talker":
            self.wording(name, at, facts).update(text=words.get("text"), calls=bool(words.get("calls")), withheld=row.get("withheld"))
        elif what == "ended" and by == "talker":
            self.wording(name, at, facts).update(ended=at, said=facts.get("said"), quiet=facts.get("quiet"), sent=words.get("sent"), acts=bool(words.get("acts")))
        elif what == "turn":
            self.causes.setdefault(name, (at, facts.get("cause")))
            if facts.get("kind") == "skill":
                self.names[name] = facts.get("name")
            if facts.get("kind") == "talk" and facts.get("from") != "talk":
                talk = self.talks.setdefault(name, {"at": at, "from": facts.get("from"), "cause": facts.get("cause"), "asked_by": facts.get("asked_by"), "turns": []})
                talk["turns"].append((at, facts.get("turn"), facts.get("why")))
        elif what == "said" and not facts.get("answers"):
            self.said.append((at, name, facts, words.get("text"), self.world))
        elif what == "did":
            self.ends[name] = (at, facts)
        elif what == "verdict" and facts.get("settled"):
            self.verdicts.append((at, (facts.get("called") or {}).get("open") is True, facts.get("line")))

    def wording(self, name, at, facts):
        one = self.worded.setdefault(name, {"at": at, "cause": facts.get("cause"), "of": facts.get("cause_id")})
        one["cause"], one["of"] = facts.get("cause") or one["cause"], facts.get("cause_id") or one["of"]
        return one

    def root(self, cause):
        """What it goes back to: when that was asked or first told of, how old its picture was, what began it, and the skill on the way."""
        skill, first, seen = None, None, set()
        while cause and cause not in seen:
            seen.add(cause)
            skill = skill or self.names.get(cause)
            if cause in self.asked:
                return (*self.asked[cause], skill, cause)
            told = self.causes.get(cause)
            if not told:
                break
            first, cause = told[0], told[1]
        if skill is None and cause:
            skill = next((one for one in SKILLS if cause.startswith(one + "-")), None)
        return first, None, None, skill, cause

    def remarks(self):
        """Every remark, oldest first."""
        by_ask, wordings = collections.defaultdict(list), collections.defaultdict(list)
        for said in self.said:
            by_ask[re.sub(r"-s\d+$", "", said[1])].append(said)
        for name, one in self.worded.items():
            if one["cause"] not in ("line", None):
                wordings[one["of"]].append((name, one))
        out, taken = [], set()
        for ask in sorted(set(self.talks) | {of_ for of_ in wordings if of_}):
            talk, mine = self.talks.get(ask, {}), sorted(wordings.get(ask, []), key=lambda pair: pair[1]["at"])
            said = [(*one, name) for name in [ask] + [name for name, _ in mine] for one in by_ask.get(name, [])]
            taken.update(one[1] for one in said)
            out.append(self.remark(ask, talk, mine, sorted(said, key=lambda one: one[0])))
        # A person's line that is answered late has no `answers` on some; its wording says whose it was.
        lines_of = {name for name, one in self.worded.items() if one["cause"] == "line"}
        for one in self.said:
            if one[1] not in taken and re.sub(r"-s\d+$", "", one[1]) not in lines_of:
                out.append(self.remark(one[1], {"at": one[0], "from": one[2].get("own") or one[2].get("app") or "voice", "cause": None}, [], [(*one, one[1])]))
        return self.twice(sorted(out, key=lambda one: one["at"]))

    def remark(self, ask, talk, wordings, said):
        began, picture, cause, skill, root = self.root(talk.get("cause"))
        last = wordings[-1][1] if wordings else {}
        source = talk.get("from") or "talk"
        own, app = (said[0][2].get(field) if said else None for field in ("own", "app"))
        skill = skill or (app if app in SKILLS else None)
        if source in OWED or own in OWED or talk.get("asked_by"):
            kind = "asked for before"
        elif skill or source == "skill":
            kind = f"skill {skill if skill in SKILLS else 'whose name is not ours or not told'}"
        elif source == "thought":
            kind = "its own thought"
        else:
            kind = f"the program's own: {source}"
        at = talk.get("at") or (wordings and wordings[0][1]["at"]) or said[0][0]
        first = said[0] if said else None
        world = last.get("world") or (first and first[4] and first[0] - first[4][0] < 10_000 and first[4][1]) or None
        end = [self.ends[name] for name in ([first[1], ask] if first else [ask] + [f"{name}-s1" for name, _ in wordings]) if name in self.ends]
        one = {"ask": ask, "at": at, "kind": kind, "began": began, "picture": picture, "cause": cause, "root": root, "run": (re.match(r"(.+)-\d+(?:-fits)?$", root or "") or [None, None])[1], "world": world,
               "worded": bool(wordings) and any(w.get("text") for _, w in wordings), "text": (last.get("sent") or (first and first[3]) or last.get("text") or "").strip(),
               "said": first and first[0], "end": end[0] if end else None, "calls": any(w.get("calls") or w.get("acts") for _, w in wordings), "warning": skill == "smoky-air",
               "withheld": any(w.get("withheld") for _, w in wordings)}
        # Where the time went: the step's own answer, the wait for a turn, the wording with all that is asked beside it, and the voice's door.
        if first and began and wordings and last.get("ended") and talk.get("at"):
            stops = [began, talk["at"], wordings[-1][1]["at"], last["ended"], first[0]]
            one["parts"] = [later - before for before, later in zip(stops, stops[1:])]
        if first is None:
            passed = [why or turn for _, turn, why in talk.get("turns", []) if turn == "passed"]
            quiet = last.get("quiet") or (("its own [quiet]" if "[quiet]" in (last.get("text") or "") else None))
            dropped = end and f"{end[0][1].get('outcome')}: {end[0][1].get('why')}"
            one["kept"] = quiet or (passed and passed[-1]) or dropped or "no end in the record"
        return one

    def twice(self, remarks):
        before = []
        for one in remarks:
            bare = re.sub(r"\[[^\]]*\]", " ", one["text"].lower()).replace("’", "'")
            every = re.findall(r"[^\W_]+(?:'[^\W_]+)?", bare)
            one["wish"] = one["ask"]
            one["same"], one["words"] = None, (every, set(every) - SMALL)
            for other in reversed(before):
                if one["at"] - other["at"] > HOUR or not every:
                    break
                shared = one["words"][1] & other["words"][1]
                least = min(len(one["words"][1]), len(other["words"][1]))
                same = "same words" if every == other["words"][0] else "nearly" if least >= 3 and len(shared) * 5 >= least * 3 else None
                if same and not (one["warning"] and other["warning"]):
                    one["wish"] = other["wish"]
                    one["same"] = (same, one["at"] - other["at"], other["said"] is not None, bool(one["run"] and other["run"]) and one["run"] != other["run"])
                    if other["said"]:
                        break
            if every:
                before.append(one)
        spoken = [one["said"] for one in remarks if one["said"]]
        for one in remarks:
            if one["said"]:
                over = one["end"][0] if one["end"] else one["said"]
                until = min([over + ANSWER_MS] + [at for at in spoken if at > one["said"]])
                after = [to_it for at, to_it, _ in self.verdicts if one["said"] < at <= until]
                one["answer"] = "answered" if any(after) else "they talked to each other" if after else "nobody spoke"
        return remarks


def seconds(values):
    values = sorted(values)
    return "–" if not values else f"middle {values[len(values) // 2] / 1000:.1f} s, longest {values[-1] / 1000:.1f} s, of {len(values)}"


def tally(items):
    return " · ".join(f"{name} {count}" for name, count in collections.Counter(items).most_common()) or "none"


def checks(text, at_ms, one):
    """What a program can see that isn't so, without understanding a word more."""
    wrong, minute = [], datetime.datetime.fromtimestamp(at_ms / 1000)
    for hour, minutes in re.findall(r"\b(?:it's|it is) (\d{1,2}):(\d\d)\b", text.lower()):
        off = (int(hour) * 60 + int(minutes) - minute.hour * 60 - minute.minute) % 720
        wrong += ["another time than the clock's"] if min(off, 720 - off) > 2 else []
    if one["world"] and one["world"][0] == "nobody" and re.search(r"\b(welcome back|you're back|good morning|hello|hi there)\b", text.lower()):
        wrong.append("greets nobody")
    if re.search(r"\b(i'll|i will|let me)\b", text.lower()) and not one["calls"]:
        wrong.append("says it will do something, and called nothing")
    return wrong


def show(name, minutes, remarks):
    mine = [one for one in remarks if one["kind"] != "asked for before"]
    said, kept = [one for one in mine if one["said"]], [one for one in mine if not one["said"]]
    worded = [one for one in kept if one["worded"]]
    print(f"\n## {name}: {minutes} minutes in the record\n")
    print(f"By itself {len(mine)} remarks: said {len(said)}, worded and not said {len(worded)}, not even worded {len(kept) - len(worded)}. An hour: {len(said) * 60 / max(minutes, 1):.1f} said. "
          f"Asked for before: {len(remarks) - len(mine)}. Words left out of the record: {sum(one['withheld'] for one in mine)}.\n")
    print("| called for by | said | worded, not said | not worded |\n|---|---:|---:|---:|")
    for kind, _ in collections.Counter(one["kind"] for one in mine).most_common():
        print(f"| {kind} | {sum(one['kind'] == kind for one in said)} | {sum(one['kind'] == kind for one in worded)} | "
              f"{sum(one['kind'] == kind and not one['worded'] for one in kept)} |")
    late = [one["said"] - one["began"] for one in said if one["began"]]
    where = lambda items: tally(one["world"][0] + (", others talking" if one["world"][1] else "") if one["world"] else "not known" for one in items)
    pictures = [one["said"] - one["began"] + one["picture"] for one in said if one["began"] and one["picture"] is not None]
    cut = [one for one in said if one["end"] and one["end"][1].get("outcome") != "did"]
    print(f"\n- **How late:** {seconds(late)}. Over 5 s {sum(ms > LATE_MS for ms in late)}, over 15 s {sum(ms > TOO_LATE_MS for ms in late)}. The newest picture by then: {seconds(pictures)}")
    for n, part in enumerate(("the thinking, until it asks to talk", "the wait until it is worded", "the wording, and all asked beside it", "from there to the voice")):
        print(f"  - *{part}:* {seconds([one['parts'][n] for one in said if one.get('parts')])}")
    print(f"- **With it, said:** {where(said)}\n- **With it, worded and not said:** {where(worded)}")
    print(f"- **After it:** {tally(one['answer'] for one in said)}. Of those with a face in view: {tally(one['answer'] for one in said if one['world'] and one['world'][0] == 'in view')}")
    print(f"- **How it ended:** {tally('no end in the record' if not one['end'] else 'whole' if one not in cut else 'broken off: ' + str(one['end'][1].get('why')) for one in said)}")
    print(f"- **Why worded and not said:** {tally(one['kept'] for one in worded)}\n- **Why not even worded:** {tally(one['kept'] for one in kept if not one['worded'])}")
    again = [one for one in said if one["same"] and one["same"][2]]
    print(f"- **Said twice in an hour:** {tally(one['same'][0] + (', after a restart' if one['same'][3] else '') for one in again)}. Minutes between: {sorted(one['same'][1] // 60_000 for one in again)}")
    print(f"- **Wished again** though the first was kept back: said then {sum(bool(one['same']) and not one['same'][2] for one in said)}, kept back again {sum(bool(one['same']) and not one['same'][2] for one in worded)}. "
          f"Kept back, and it had said the same: {sum(bool(one['same']) and one['same'][2] for one in worded)}")
    wishes = collections.defaultdict(list)
    for one in said + worded:
        wishes[one["wish"]].append(one)
    many = [sorted(wish, key=lambda one: one["at"]) for wish in wishes.values() if len(wish) > 1]
    gaps = [later["at"] - before["at"] for wish in many for before, later in zip(wish, wish[1:])]
    print(f"- **How many different wishes those {len(said) + len(worded)} worded ones are:** {len(wishes)}. Wished more than once {len(many)}, up to {max(map(len, many), default=1)} times, "
          f"at last said {sum(any(one['said'] for one in wish) for wish in many)}. Between two times: {seconds(gaps)}")
    print(f"  - *whose:* {tally(wish[0]['kind'] for wish in many)}\n  - *kept back the time before, because:* {tally(before['kept'] for wish in many for before in wish[:-1] if not before['said'])}")
    print(f"- **Said to nobody, by whose it was:** {tally(one['kind'] for one in said if one['world'] and one['world'][0] == 'nobody')}")
    print(f"- **Not so, as far as a program sees it:** {tally(wrong for one in said for wrong in checks(one['text'], one['said'], one))}")
    if len(said) < FEWEST:
        print(f"- **Bars:** fewer than {FEWEST} said, so no verdict")
        return
    nobody = [one for one in said if one["world"] and one["world"][0] == "nobody" and not one["warning"]]
    bars = {"late": sum(ms > LATE_MS for ms in late) * 10 <= len(late) and not any(ms > TOO_LATE_MS for ms in late), "to nobody": len(nobody) * 10 <= len(said),
            "twice": not any(one["same"][0] == "same words" for one in again) and len(again) * 20 <= len(said), "broken off": len(cut) * 10 <= len(said)}
    print("- **Bars:** " + " · ".join(f"{bar} {'met' if met else 'MISSED'}" for bar, met in bars.items()) + " · untrue: by `--read`")


def test():
    import tempfile
    t, rows = 1_798_435_000_000, []
    add = lambda s, by, name, what, facts=None, words=None: rows.append({"at_ms": t + int(s * 1000), "at_us": int(s * 1e6) + 10**9, "by": by, "id": name, "what": what, "facts": facts or {}, "words": words or {}})
    view, empty = {"people_in_view": 1}, {"people_in_view": 0, "seen": {"face_ms_ago": 5_000_000}, "heard": {"spoke_ms_ago": 9000}}

    def remark(s, n, text, world, quiet=None, run="r1", end="did", waits=0.0, by_mark=False):
        step, d = f"{run}-{n}", f"d-{run}.{n}"
        add(s, "stream", step, "asked", {"cause": "clock", "round": 1, "pictures": [int((s - 2) * 1e6) + 10**9]})
        add(s + 1, "act", f"{step}-0", "turn", {"cause": step, "from": "thought", "kind": "talk", "turn": "waits" if waits else "given"})
        s += waits
        add(s + 1.1, "talker", d, "facts", {"cause": "moment", "cause_id": f"{step}-0"}, {"world": world})
        add(s + 1.1, "talker", d, "asked", {"cause": "moment", "cause_id": f"{step}-0", "round": 1})
        add(s + 1.6, "talker", d, "answered", {"cause": "moment", "cause_id": f"{step}-0", "ended": "whole"}, {"text": "[quiet]" if by_mark else text, "calls": []})
        add(s + 1.7, "talker", d, "ended", {"cause": "moment", "cause_id": f"{step}-0", "said": not quiet, "quiet": quiet}, {"sent": "" if quiet else text, "acts": []})
        if not quiet:
            add(s + 2, "act", f"{d}-s1", "said", {"by": "lamp", "source": "exact", "ask": f"{d}-s1", "elsewhere": True})
            add(s + 4, "act", f"{d}-s1", "did", {"outcome": end, "why": None if end == "did" else "user_interrupted", "what": "say", "who": "voice"})
    remark(0, 1, "What a lovely blue mug you have.", view)
    add(6, "act", "line-1", "verdict", {"line": "line-1", "settled": True, "called": {"open": True}})
    remark(100, 2, "Where did that parcel go?", empty, end="cut")
    add(105, "act", "line-2", "verdict", {"line": "line-2", "settled": True, "called": {"open": False}})
    remark(200, 3, "Did the parcel go somewhere?", empty, quiet="others_are_talking")
    remark(300, 4, "Where did that parcel go?", empty, run="r2", waits=20)
    remark(400, 5, "", view, quiet="unsaid", by_mark=True)
    add(500, "act", "r1-9-0", "turn", {"cause": "r1-9", "from": "thought", "kind": "talk", "turn": "passed", "why": "busy"})
    # A skill picked, with its own talk; a reminder; an answer to a person, which is none of these; one line of the voice's own.
    add(600, "stream", "r1-10-fits", "asked", {"cause": "skills", "round": 1})
    add(601, "act", "r1-10-fits-0", "turn", {"cause": "r1-10-fits", "from": "thought", "kind": "skill", "name": "sip-of-water", "turn": "given"})
    add(601, "act", "skill.1", "turn", {"cause": "r1-10-fits-0", "from": "skill", "kind": "talk", "turn": "given"})
    add(601, "talker", "d-7", "facts", {"cause": "moment", "cause_id": "skill.1"}, {"world": view})
    add(602, "talker", "d-7", "ended", {"cause": "moment", "cause_id": "skill.1", "said": True}, {"sent": "I'll get you some water.", "acts": []})
    add(602, "act", "d-7-s1", "said", {"by": "skill", "app": "mind", "ask": "d-7-s1"})
    add(700, "act", "due-1", "turn", {"cause": "due", "from": "schedule", "kind": "talk", "turn": "given"})
    add(701, "act", "due-1", "said", {"by": "lamp", "own": "reminder", "ask": "due-1"}, {"text": "Time to call."})
    add(710, "talker", "d-8", "asked", {"cause": "line", "cause_id": "line-3", "round": 1})
    add(711, "act", "d-8-s1", "said", {"by": "lamp", "source": "reply", "ask": "d-8-s1", "answers": "line-3"})
    add(720, "act", "voice", "said", {"by": "lamp", "own": "offline"}, {"text": "I can't reach the net."})
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "day.1.jsonl"
        packed = gzip.compress("".join(json.dumps(row) + "\n" for row in rows).encode())
        file.write_bytes(packed[:-9])     # as one still being written
        record = Record()
        for row in lines(file):
            record.take(row)
    found = {one["ask"]: one for one in record.remarks()}
    assert len(found) == 9, sorted(found)
    first, parcel, again, late = (found[f"{run}-{n}-0"] for run, n in (("r1", 1), ("r1", 2), ("r1", 3), ("r2", 4)))
    assert (first["said"] - first["began"], first["picture"], first["world"], first["answer"]) == (2000, 2000, ("in view", False), "answered"), first
    assert (parcel["world"], parcel["answer"], parcel["end"][1]["outcome"]) == (("nobody", True), "they talked to each other", "cut"), parcel
    assert again["said"] is None and again["worded"] and again["kept"] == "others_are_talking"
    assert late["said"] - late["began"] == 22_000 and late["same"] == ("same words", 200_000, True, True), late["same"]
    assert (first["parts"], late["parts"]) == ([1000, 100, 600, 300], [1000, 20_100, 600, 300]), (first["parts"], late["parts"])
    assert found["r1-5-0"]["kept"] == "unsaid" and not found["r1-9-0"]["worded"] and found["r1-9-0"]["kept"] == "busy"
    water = found["skill.1"]
    assert (water["kind"], water["said"] - water["began"]) == ("skill sip-of-water", 2000), water
    assert checks(water["text"], water["said"], water) == ["says it will do something, and called nothing"]
    assert found["due-1"]["kind"] == "asked for before" and found["voice"]["kind"] == "the program's own: offline"
    assert again["wish"] == parcel["wish"] == late["wish"] != first["wish"]
    show("a test", 12, record.remarks())
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from", dest="since", default="00:00")
    p.add_argument("--to", default="23:59")
    p.add_argument("--at", action="append", default=[])
    p.add_argument("--read", action="store_true")
    p.add_argument("--test", action="store_true")
    p.add_argument("days", nargs="*", type=pathlib.Path)
    args = p.parse_args()
    if args.test:
        return test()
    files = [file for path in args.days for file in (sorted(path.glob("day.*.jsonl*")) if path.is_dir() else [path])]
    record = Record()
    for file in files:
        for row in lines(file):
            record.take(row)
    if not record.first:
        sys.exit("no rows in there")
    day = datetime.datetime.fromtimestamp(record.last / 1000)
    clock = lambda told: int(day.replace(hour=int(told[:2]), minute=int(told[3:]), second=0, microsecond=0).timestamp() * 1000)
    edges = [clock(args.since), *sorted(map(clock, args.at)), clock(args.to)]
    remarks = record.remarks()
    for since, until in zip(edges, edges[1:]):
        name = f"{datetime.datetime.fromtimestamp(since / 1000):%H:%M} to {datetime.datetime.fromtimestamp(min(until, record.last) / 1000):%H:%M}"
        mine = [one for one in remarks if since <= one["at"] < until]
        if args.read:
            print(f"\n## {name}\n")
            for n, one in enumerate((one for one in mine if one["said"] and one["kind"] != "asked for before"), 1):
                print(f"{n:3} {datetime.datetime.fromtimestamp(one['said'] / 1000):%H:%M:%S} · {one['kind']} · {one['world'][0] if one['world'] else 'not known'} · step {one['root']} · {one['text']}")
        else:
            show(name, sum(since <= minute * 60_000 < until for minute in record.hours), mine)
    return None


if __name__ == "__main__":
    main()
