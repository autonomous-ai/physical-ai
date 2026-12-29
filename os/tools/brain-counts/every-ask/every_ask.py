"""Every ask on the bus gets its end (the PM's table of 28 December 2026, #13038): which didn't, whose they are, and the worst by clock.
usage: python3 -B -I every_ask.py BUS... [--from WHEN] [--to WHEN] [--switched WHEN-WHEN ...] [--show 5]
WHEN: HH:MM on the first day of the record, or 29T08:55, that day of the month, for a record of several days. `--to` takes that whole minute.
BUS: a folder with bus.jsonl(.gz), or with one file a topic, or such a file, a line {"t": topic, "at": unix ms, "b": body}, or as `pai-bus record` writes it. Only that
one still has each message's number, so only there it is counted how many of them the recording itself lost. Times are the lamp's zone, Asia/Ho_Chi_Minh.
--switched: while another build was put on. What was under way then lost its program, and is counted apart.

It prints topics, programs, codes, ids, counts and times. Never a word: what a talk, a task, a timer or a note is about isn't read out.

What an end is, by the contract. An act (`act/request`) has one end on `act/progress` under its id: done, failed or stopped. None by
contract: note, feel, withdraw, stop, intention, search, and the light of a feeling. A line that is over is settled on `call/verdict`.
A line that calls gets a decision, and an answer that was said is told as over. A talk that sounded at the speaker is told as ended there;
one let go before its first sample never gets there."""
import base64, collections, datetime, gzip, json, os, re, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
ENDS = ("done", "failed", "stopped")
# No part tells an end of these (`Ended::of` in pai-act).
WITHOUT = {"note", "feel", "withdraw", "stop", "intention", "search"}
# Their `what` is words, or may be.
WORDS = {"talk", "task", "timer", "search", "note"}
# Stopped, and not because somebody or something had the turn: its part gave no answer, couldn't be reached or refused it, or nobody can say.
NOBODY = {"no_answer", "not_sent", "not_known", "not_said", "not_reached", "not_ready", "no_speech", "refused", "expired", "failed", "lost", "unsaid", "voice_failed",
          # A wish to speak that found no words: the model failed or had none left to give, they came too late, or the voice took none,
          # or nobody could tell in time whether they fitted (`quiet` in pai-mind).
          "no_verdict", "model_failed", "model_empty", "usage_limit", "late", "voice"}
TOPICS = ("act/request", "act/progress", "hearing/turn", "hearing/line", "call/verdict", "mind/decision", "speaker/played", "voice/saying",
          "tasks/progress", "schedule/due", "body/now")
# A skill that reads its owner's calendar or mail waits until they are there alone, for up to an hour (`service_read::WAIT`), and tells nothing meanwhile.
READS, READ_WAITS_S = {"tomorrows-plan", "morning-agenda", "morning-mail"}, 3600
FAIR_S = 60  # So long before the record ends an ask may still be under way.
OF = re.compile(r'"of":\s*"([^"]+)"')
OWED_S = 300  # Something due or a job's word that nobody has told for this long is looked at.


def moment(at):
    return datetime.datetime.fromtimestamp(at, ZONE)


DAYS = set()


def clock(at):
    return moment(at).strftime("%dT%H:%M:%S" if len(DAYS) > 1 else "%H:%M:%S")


def when(said, first):
    """`HH:MM`, or `DDTHH:MM`, as a time: on or after the day of `first`."""
    day, _, hhmm = said.rpartition("T")
    hour, minute = map(int, hhmm.split(":"))
    at = moment(first).replace(hour=hour, minute=minute, second=0, microsecond=0)
    while day and at.day != int(day):
        at += datetime.timedelta(days=1)
    return at.timestamp()


def code(value):
    """A name or a code as a program gives it; anything else may be somebody's words."""
    return "" if value is None else value if re.fullmatch(r"[A-Za-z0-9_.:-]{1,40}", str(value)) else "(words)"


def taken(line):
    """A line's time, topic and body, and by whom it was with its number, where the recording has kept that."""
    one = json.loads(line)
    if "header" not in one:
        return one["at"] / 1000, one["t"], one["b"], None
    head = one["header"]
    return head["at_unix_ms"] / 1000, head["topic"], json.loads(base64.b64decode(one["payload_b64"])), ((head["topic"], head["source"], head["boot"]), head["seq"])


def opened(name):
    return gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")


def wanted(topic):
    return topic in TOPICS or topic.endswith("/done")


def files_of(name):
    """The files of one recording: itself, the folder's bus.jsonl, or one file a topic, of which only those that are read here."""
    if not os.path.isdir(name):
        return [name]
    whole = [path for path in (os.path.join(name, "bus.jsonl"), os.path.join(name, "bus.jsonl.gz")) if os.path.exists(path)]
    if whole:
        return whole[:1]
    out = []
    for path in sorted(os.path.join(name, one) for one in os.listdir(name) if one.endswith((".jsonl", ".jsonl.gz"))):
        with opened(path) as file:
            for line in file:
                # A file begins with the topic's declaration, which is no message.
                try:
                    if wanted(taken(line)[1]):
                        out.append(path)
                    break
                except (ValueError, KeyError, TypeError):
                    continue
    return out


def lines_of(name):
    for path in files_of(name):
        with opened(path) as file:
            try:
                yield from file
            except EOFError:
                # Packed while it is written, and taken before its end: what is there counts.
                print(f"**{os.path.basename(path)} ends in the middle of its packing:** it is read up to there")


def first_of(names):
    """When the earliest of the records begins."""
    out = []
    for path in (path for name in names for path in files_of(name)):
        with opened(path) as file:
            for line in file:
                try:
                    out.append(taken(line)[0])
                    break
                except (ValueError, KeyError, TypeError):
                    continue
    return min(out) if out else None


def read(names, begins, ends):
    rows, spans, sounds, numbers = [], [], set(), collections.defaultdict(dict)
    for name in names:
        span = [None, None]
        for line in lines_of(name):
            head = line[:300]
            topic = next((topic for topic in (*TOPICS, "/done") if topic in head), None)
            if topic is None:
                continue
            # Said fifty times a second: the first of each ask and its end are enough.
            if topic == "speaker/played" and '"ended"' not in line and '"header"' not in head:
                of = OF.search(line)
                if of is None or of[1] in sounds:
                    continue
                sounds.add(of[1])
            try:
                at, topic, body, number = taken(line)
            except (ValueError, KeyError, TypeError):
                continue
            if not isinstance(body, dict) or not wanted(topic) or not begins <= at < ends:
                continue
            span = [min(span[0] or at, at), max(span[1] or at, at)]
            if number:
                numbers[number[0]][number[1]] = at
            rows.append((at, topic, body))
        if span[0]:
            spans.append(tuple(span))
    # The same message out of two recordings that overlap is one.
    seen, once = set(), []
    for at, topic, body in sorted(rows, key=lambda row: row[0]):
        key = (round(at, 3), topic, json.dumps(body, sort_keys=True)) if len(names) > 1 else None
        if key is None or key not in seen:
            seen.add(key)
            once.append((at, topic, body))
    return once, sorted(spans), numbers


def joined(spans):
    """The stretches that were recorded, those that touch made one."""
    out = []
    for a, b in sorted(spans):
        if out and a <= out[-1][1] + 5:
            out[-1][1] = max(out[-1][1], b)
        else:
            out.append([a, b])
    return out


class Day:
    def __init__(self, spans, switched):
        self.spans, self.switched = spans, switched

    def seen_to(self, at):
        """Until when the record goes on from `at` without a hole."""
        return next((b for a, b in self.spans if a <= at <= b), at)

    def no_fault(self, last_at):
        """Whether an ask that was last heard of at `last_at` may have its end where nobody recorded, or lost its program to a switch."""
        return last_at > self.seen_to(last_at) - FAIR_S or any(a - FAIR_S <= last_at <= b for a, b in self.switched)


class Table:
    def __init__(self, show):
        self.show, self.rows = show, []

    def add(self, what, bar, asked, without, apart=0, whose=lambda one: one[1]):
        """`without`: (when, whose, more) of each ask that has no end."""
        self.rows.append((what, bar, asked, sorted(without), apart, whose))

    def told(self):
        print("| an ask | its end is there, of 100 | bar | asked | **no end** | can't be told: a switch, the record's end, or the topic wasn't recorded then |\n|---|---:|---|---:|---:|---:|")
        for what, bar, asked, without, apart, _ in self.rows:
            looked = asked - apart
            share = "–" if looked <= 0 else f"{100 * (looked - len(without)) / looked:.1f}"
            print(f"| {what} | {share} | {bar} | {asked} | {f'**{len(without)}**' if without else 0} | {apart} |")
        for what, _, _, without, _, whose in self.rows:
            if not without:
                continue
            print(f"\n## {what}: {len(without)} without an end")
            of = collections.Counter(whose(one) for one in without)
            print("whose: " + ", ".join(f"{name} {n}" for name, n in of.most_common(10)))
            for at, who, more in sorted(without, key=lambda one: -one[2][0])[: self.show]:
                print(f"  {clock(at)}  {who} · {more[1]}")


def ends_alone(end):
    return end.get("from") is not None


def short(one):
    return code(str(one)[-30:])


def judged(rows, day, show):
    by = collections.defaultdict(list)
    for at, topic, body in rows:
        by[topic].append((at, body))
    left, plays = {}, None
    for at, one in by["body/now"]:
        if plays and one.get("ask") != plays:
            left.setdefault(plays, at)
        plays = one.get("ask")
    out, missed = Table(show), []

    def apart(asks, ended_at, name_of, told_on):
        """The asks without an end that are a fault, and how many can't be told. `name_of`: whose it is, what it is, and when it was
        last heard of, if that is later than the ask. `told_on`: the topic the end is told on, which may not have been recorded all day."""
        faults, others = [], 0
        there = [at for at, _ in by[told_on]]
        for ask, at in asks.items():
            if ask in ended_at:
                continue
            who, more, last_at = name_of(ask)
            if day.no_fault(last_at or at) or not there or (last_at or at) < there[0]:
                others += 1
            else:
                faults.append((at, who, (day.seen_to(at) - at, more)))
                missed.append((told_on, last_at or at, left.get(ask, (last_at or at) + FAIR_S)))
        return faults, others

    # 1. The acts.
    progress = collections.defaultdict(list)
    for at, one in by["act/progress"]:
        progress[one.get("id")].append((at, one))
    asked, of = {}, {}
    without_by_contract = collections.Counter()
    for at, one in by["act/request"]:
        action = one.get("action") or {}
        kind = action.get("kind")
        if kind in WITHOUT or one.get("cause") == "feeling":
            without_by_contract["a feeling's light" if one.get("cause") == "feeling" and kind == "light" else kind] += 1
            continue
        # A light that is owed is asked again under its own id; the first counts.
        asked.setdefault(one.get("id"), at)
        of.setdefault(one.get("id"), one)
    ended = {ask: [(at, one) for at, one in told if one.get("status") in ENDS] for ask, told in progress.items()}
    ended_at = {ask: ends[0][0] for ask, ends in ended.items() if ends}

    def moved_on(ask):
        """`pai-body` tells an end first, and only then says on `body/now` that something else plays."""
        return f", the body was on to something else at {clock(left[ask])}" if ask in left else ""

    def act(ask):
        one, told = of[ask], progress.get(ask) or []
        action = one["action"]
        named = action["kind"] + ("" if action["kind"] in WORDS else f" {code(action.get('what'))}")
        last = told[-1][1].get("status") if told else "nothing told of it"
        last_at = told[-1][0] if told else asked[ask]
        # One that was asked for so long isn't over before.
        lasts = (action.get("args") or {}).get("lasts_ms")
        due = max(last_at, asked[ask] + lasts / 1000) if isinstance(lasts, (int, float)) else last_at
        if action["kind"] == "skill" and action.get("what") in READS and not told:
            # Its end may lie in the first hole behind it as well.
            due = min(last_at + READ_WAITS_S, day.seen_to(last_at))
        return f"{one.get('from')}: {action['kind']}", f"{named} · {short(ask)} · last: {last}" + (f" at {clock(last_at)}" if told else "") + moved_on(ask), due

    for name, bar, fits in (
        ("an act that began (`started`)", "100", lambda ask: any(one.get("status") == "started" for _, one in progress.get(ask) or [])),
        ("an act that waited and never began", "99", lambda ask: not any(one.get("status") == "started" for _, one in progress.get(ask) or []) and any(one.get("status") == "waits" for _, one in progress.get(ask) or [])),
        ("an act with no start told", "99", lambda ask: not any(one.get("status") in ("started", "waits") for _, one in progress.get(ask) or [])),
    ):
        some = {ask: at for ask, at in asked.items() if fits(ask)}
        faults, others = apart(some, ended_at, act, "act/progress")
        out.add(name, bar, len(some), faults, others)
    # Begun by a part or by pai-act itself, and never asked on `act/request`.
    inner = {ask: told[0][0] for ask, told in progress.items() if ask not in asked and any(one.get("status") == "started" for _, one in told)}

    def part(ask):
        at, one = progress[ask][-1]
        return f"{one.get('kind')}", f"{code(one.get('what'))} · {short(ask)} · last: {one.get('status')} at {clock(at)}{moved_on(ask)}", at

    faults, others = apart(inner, ended_at, part, "act/progress")
    out.add("what a part began by itself", "100", len(inner), faults, others)
    twice = []
    for ask, ends in ended.items():
        if len({(one["status"], one.get("why")) for _, one in ends}) > 1:
            told = " then ".join(f"{one['status']} {code(one.get('why'))}".strip() for _, one in ends)
            twice.append((ends[0][0], ends[0][1].get("kind"), (ends[-1][0] - ends[0][0], f"{code(ends[0][1].get('what')) if ends[0][1].get('kind') != 'speech' else 'speech'} · {short(ask)} · {told}")))

    # 2. The lines: over, settled, answered.
    over = {}
    for at, one in by["hearing/turn"]:
        if one.get("state") == "ended":
            over.setdefault(one.get("line"), at)
    began = {}
    for at, one in by["hearing/turn"]:
        began.setdefault(one.get("line"), at)
    faults, others = apart(began, over, lambda line: ("pai-hear", f"line {short(line)}", None), "hearing/turn")
    out.add("a line that began (`hearing/turn`)", "99", len(began), faults, others)
    settled = {}
    for at, one in by["call/verdict"]:
        if one.get("settled") and one.get("line"):
            settled[one["line"]] = (at, one)
    faults, others = apart(over, settled, lambda line: ("pai-mind's judge", f"line {short(line)}", None), "call/verdict")
    out.add("a line that is over, for whom it was", "99", len(over), faults, others)
    calls = {line: at for line, (at, one) in settled.items() if (one.get("called") or {}).get("open") and one.get("kind") not in ("stop", "pause")}
    decided, told_over = {}, {}
    for at, one in by["mind/decision"]:
        for line in [one.get("cause_id"), *(one.get("also") or [])] if one.get("cause") == "line" else []:
            decided.setdefault(line, at)
    # `call/verdict` is kept: whoever begins to record is told the last one again, of a line that was over before.
    kept = {next((one.get("line") for at, one in by["call/verdict"] if a <= at <= b), None) for a, b in day.spans} - set(began)
    older = [line for line in calls if line in kept and line not in decided]
    faults, others = apart({line: at for line, at in calls.items() if line not in older}, decided, lambda line: ("pai-mind", f"line {short(line)}", None), "mind/decision")
    out.add("a line that calls, a decision", "99", len(calls), faults, others + len(older))
    said, unheard = {}, []
    for at, one in by["mind/decision"]:
        if one.get("said"):
            said.setdefault(one["id"], at)
        if one.get("over"):
            told_over.setdefault(one["id"], at)
        elif one["id"] in said and not one.get("said"):
            # Told again as not said: nobody heard a word of it. That is its end too.
            told_over.setdefault(one["id"], at)
            unheard.append(at)
    of_line = {one["id"] for _, one in by["mind/decision"] if one.get("cause") == "line"}
    answers = {name: at for name, at in said.items() if name in of_line}
    faults, others = apart(answers, told_over, lambda name: ("pai-mind", f"answer {short(name)}", None), "mind/decision")
    out.add("an answer that was said, that it is over", "99", len(answers), faults, others)

    # 3. What was given to the speaker.
    first, done = {}, {}
    for at, one in by["speaker/played"]:
        if one.get("of"):
            first.setdefault(one["of"], at)
            if one.get("ended"):
                done.setdefault(one["of"], at)
    faults, others = apart(first, done, lambda ask: ("pai-sound", short(ask), None), "speaker/played")
    if done or not first:
        out.add("a talk at the speaker (`speaker/played`)", "100", len(first), faults, others)
    out.told()
    if first and not done:
        print(f"\nThe speaker: {len(first)} asks, and no end of any is told in this record, as on the virtual lamp. No row.")

    how_ended(of, ended, show)
    print(f"\nTwo ends that differ: **{len(twice)}**, bar 0")
    for at, kind, (after, what) in sorted(twice, key=lambda one: -one[2][0])[:show]:
        print(f"  {clock(at)}  {what}, {after:.1f} s apart")
    # What nobody asked for by an id, as the look on its name, is told by its end alone.
    whole = {ask: ends for ask, ends in ended.items() if ends and ends[0][1].get("kind") == "move" and not ends_alone(ends[0][1]) and ends[0][1]["status"] == "done" and (ends[0][1].get("took_ms") or 0) > 100}
    bare = [ask for ask in whole if not any(one.get("status") == "started" for _, one in progress[ask])]
    moves = [ask for ask, told in progress.items() if told[0][1].get("kind") == "move" and any(one.get("status") == "started" for _, one in told)]
    endless = [ask for ask in moves if ask not in ended_at]
    print(f"\nIs it the lamp or the recording? Moves begun with no end: {len(endless)} of {len(moves)}, of these the body was on to something else in "
          f"{sum(ask in left for ask in endless)}. Moves done with no start: {len(bare)} of {len(whole)}.")
    if bare:
        took = sorted(whole[ask][0][1]["took_ms"] for ask in bare)
        names = collections.Counter(code(whole[ask][0][1].get("what")) for ask in bare)
        print("  those with no start: " + ", ".join(f"{name} {n}" for name, n in names.most_common(6)) + f"; from the ask to the end, the middle {took[len(took) // 2]} ms, "
              f"the longest {took[-1]} ms; on `body/now` all the same: {sum(ask in left for ask in bare)}")
    print(f"\nAnswers first told as said, then that nobody heard them: {len(unheard)}" + "".join(f", {clock(at)}" for at in unheard[:show]))
    print("\nNo end by contract: " + (", ".join(f"{kind} {n}" for kind, n in without_by_contract.most_common()) or "none asked"))
    receipts(by)
    owed(by, day, show)
    return missed


def holes_in(numbers):
    """(topic, program, the message before, the one after, how many are missing between them)"""
    out = []
    for (topic, source, _), seen in numbers.items():
        told = sorted(seen)
        out += [(topic, source, seen[a], seen[b], b - a - 1) for a, b in zip(told, told[1:]) if b - a > 1]
    return sorted(out, key=lambda hole: hole[2])


def lost(numbers, missed, pieces):
    """The bus numbers what each program sends on a topic. A hole in the numbers is a message this recording hasn't got."""
    print("\n## What the recording itself lost, by the messages' own numbers\n")
    if not numbers:
        return print("Can't be told: this record has left the numbers out. The original of `pai-bus record` has them.")
    holes = holes_in(numbers)
    had, gone = collections.Counter(), collections.Counter()
    for (topic, _, _), seen in numbers.items():
        had[topic] += len(seen)
    for topic, _, _, _, many in holes:
        gone[topic] += many
    for topic in sorted(had):
        print(f"- `{topic}`: {gone[topic]} of {had[topic] + gone[topic]}")

    # Is each end that is missing in such a hole? The same stretches at another time say how often that is chance.
    def in_a_hole(shift):
        return collections.Counter(topic for topic, a, b in missed if any(hole[0] == topic and hole[2] <= b + shift and hole[3] >= a + shift for hole in holes))

    print("\n**Of the ends that are missing, how many have a hole in their topic's numbers just there** (from the last word of it, until the body was on "
          f"to something else or for {FAIR_S} s), and by chance:\n\n| topic | no end | in a hole | ten minutes earlier | ten minutes later |\n|---|---:|---:|---:|---:|")
    outside = [(topic, a) for topic, a, b in missed if not any(hole[0] == topic and hole[2] <= b and hole[3] >= a for hole in holes)]
    here, before, after = in_a_hole(0), in_a_hole(-600), in_a_hole(600)
    for topic, many in collections.Counter(topic for topic, _, _ in missed).most_common():
        print(f"| `{topic}` | {many} | {here[topic]} | {before[topic]} | {after[topic]} |")

    print("\nIn no hole, so the lamp's own: " + (", ".join(f"`{topic}` {clock(at)}" for topic, at in outside) or "none"))

    # Do all topics lose at the same moments, and is that where one piece of the recording ends and the next begins?
    narrow, moments = [hole for hole in holes if hole[3] - hole[2] <= 10], []
    for topic, _, a, b, many in narrow:
        if moments and a <= moments[-1][1]:
            moments[-1][1] = min(moments[-1][1], b)
            moments[-1][2].add(topic)
            moments[-1][3] += many
        else:
            moments.append([a, b, {topic}, many])
    wide = [one for one in moments if len(one[2]) > 2]
    seams = [(a[1], b[0]) for a, b in zip(pieces, pieces[1:]) if a[1] <= b[0]]
    at_seam = [one for one in wide if any(a - 2 <= one[1] and b + 2 >= one[0] for a, b in seams)]
    print(f"\nMoments at which three topics or more lost something: {len(wide)}, with {sum(one[3] for one in wide)} of the {sum(gone.values())} lost messages.")
    print(f"Pieces of the recording: {len(pieces)}, with a break between two of them: {len(seams)}, the longest {max((b - a for a, b in seams), default=0):.1f} s. "
          f"Of those moments at such a break: {len(at_seam)} of {len(wide)}.")


def how_ended(of, ended, show):
    """Failed: its part had it, and couldn't. Stopped: something had the turn, or nobody was there to take it, and only the reason says which."""
    by = collections.defaultdict(collections.Counter)
    whys, at_ = collections.defaultdict(collections.Counter), collections.defaultdict(list)
    for ask, one in of.items():
        if not ended.get(ask):
            continue
        at, end = ended[ask][0]
        kind, status, why = one["action"]["kind"], end["status"], code(end.get("why")) or "no reason told"
        column = "nobody" if status == "stopped" and why in NOBODY else status
        by[one.get("from"), kind][column] += 1
        if status != "done":
            whys[column, kind, why][kind if kind in WORDS else f"{kind} {code(one['action'].get('what'))}"] += 1
            at_[column, kind, why].append(at)
    count = lambda column: sum(how[column] for how in by.values())
    asked = sum(sum(how.values()) for how in by.values())
    print(f"\n## How they ended: **{count('failed')} of {asked} failed**, bar 1 in 100; **{count('nobody')} stopped with nobody there to do it**, bar 0 outside a switch")
    print("\n| who asked, what | done | stopped, something had the turn | **stopped, nobody there** | **failed** |\n|---|---:|---:|---:|---:|")
    for (who, kind), how in sorted(by.items(), key=lambda one: (-one[1]["failed"] - one[1]["nobody"], -sum(one[1].values()))):
        print(f"| {who}: {kind} | {how['done']} | {how['stopped']} | {how['nobody']} | {how['failed']} |")
    for column, title in (("failed", "failed"), ("nobody", "stopped, nobody there"), ("stopped", "stopped, something had the turn")):
        some = [one for one in whys.items() if one[0][0] == column]
        if some:
            print(f"\n| {title}: why | times | which | first, last | most in one minute |\n|---|---:|---|---|---|")
        for (_, kind, why), which in sorted(some, key=lambda one: -sum(one[1].values())):
            times = at_[column, kind, why]
            minute, many = collections.Counter(int(at // 60) for at in times).most_common(1)[0]
            print(f"| {kind}: `{why}` | {len(times)} | {', '.join(f'{name} {n}' for name, n in which.most_common(show))} | {clock(min(times))}, {clock(max(times))} | {many}, {clock(minute * 60)} |")


def receipts(by):
    """What a private service answered, by its own receipt. An ask that never got there leaves none."""
    print("\n## Asked of a private service (`…/done`), the bar: 99 of 100 `ok`\n")
    topics = sorted(topic for topic in by if topic.endswith("/done"))
    if not topics:
        return print("None in this record.")
    print("| service | asked by | asked | ok | refused | error | the asker was gone | slowest, clock | not ok: first, last |\n|---|---|---:|---:|---:|---:|---:|---|---|")
    for topic in topics:
        for unit in sorted({str(one.get("unit")) for _, one in by[topic]}):
            some = [(at, one) for at, one in by[topic] if str(one.get("unit")) == unit]
            how = collections.Counter(one.get("status") for _, one in some)
            bad = [at for at, one in some if one.get("status") != "ok"]
            at, slow = max(some, key=lambda row: row[1].get("elapsed_us") or 0)
            print(f"| `{topic[:-5]}` | {code(unit.removesuffix('.service'))} | {len(some)} | {how['ok']} | {how['refused']} | {how['error']} | {how['dropped']} | "
                  f"{(slow.get('elapsed_us') or 0) / 1e6:.2f} s, {clock(at)} | {f'{clock(bad[0])}, {clock(bad[-1])}' if bad else ''} |")


def owed(by, day, show):
    """What waits to be told, and for how long: a job's last word, and a timer or reminder that is due."""
    print(f"\n## Owed for more than {OWED_S // 60} minutes, bar 0 with somebody there (whether somebody was isn't looked at here)\n")
    since, long_ = {}, []

    def looked(at, kind, now):
        for key in now:
            since.setdefault((kind, key), [at, at])[1] = at
        for full in [full for full in since if full[0] == kind and full[1] not in now]:
            a, b = since.pop(full)
            long_.append((b - a, a, full, "until then"))

    for at, one in by["tasks/progress"]:
        looked(at, "job", {(work.get("id"), work["untold"]) for work in one.get("tasks") or [] if work.get("untold") is not None})
    for at, one in by["schedule/due"]:
        some = [one.get("oldest"), one.get("skill"), *(one.get("yours") or [])]
        looked(at, "due", {(due.get("id"), due.get("delivery")) for due in some if isinstance(due, dict)})
    long_ += [(b - a, a, full, "and still") for full, (a, b) in since.items()]
    long_ = sorted((one for one in long_ if one[0] > OWED_S), reverse=True)
    print(f"{len(long_)}" + (":" if long_ else ""))
    for for_s, a, (kind, (number, word)), how in long_[:show]:
        print(f"  {clock(a)}  {kind} {number}, word {word}: {for_s / 60:.0f} minutes, {how}")


def main(args):
    names, begins, ends, switched, show = [], None, None, [], 5
    while args:
        arg = args.pop(0)
        if arg == "--from":
            begins = args.pop(0)
        elif arg == "--to":
            ends = args.pop(0)
        elif arg == "--switched":
            switched.append(args.pop(0).split("-"))
        elif arg == "--show":
            show = int(args.pop(0))
        else:
            names.append(arg)
    if not names:
        sys.exit(__doc__)
    first = first_of(names)
    if first is None:
        sys.exit("nothing in this record")
    begins = when(begins, first) if begins else first
    ends = when(ends, first) + 60 if ends else float("inf")
    rows, spans, numbers = read(names, begins, ends)
    if not rows:
        sys.exit("nothing in this record at that time")
    date = moment(rows[0][0]).strftime("%Y-%m-%d")
    DAYS.clear()
    DAYS.update(moment(at).date() for at in (rows[0][0], rows[-1][0]))
    switched = sorted((when(a, first), when(b, first) + 60) for a, b in switched)
    print(f"{date}, recorded: " + ", ".join(f"{clock(a)} to {clock(b)}" for a, b in joined(spans)))
    there = collections.Counter(topic for _, topic, _ in rows)
    print("messages: " + ", ".join(f"{topic} {there[topic]}" for topic in TOPICS))
    missing = [topic for topic in TOPICS if not there[topic]]
    if missing:
        print("**Not in this record, so its row says nothing:** " + ", ".join(missing))
    print()
    faults = judged(rows, Day(joined(spans), switched), show)
    lost(numbers, faults, spans)


if __name__ == "__main__":
    main(sys.argv[1:])
