"""Every ask on the bus gets its end (the PM's table of 28 December 2026, #13038): which didn't, whose they are, and the worst by clock.
usage: python3 -B -I every_ask.py BUS... [--from HH:MM] [--to HH:MM] [--switched HH:MM-HH:MM ...] [--show 5]
BUS: a folder with bus.jsonl(.gz) or such a file, a line {"t": topic, "at": unix ms, "b": body}, or as `pai-bus record` writes it. Only that
one still has each message's number, so only there it is counted how many of them the recording itself lost. Times are the lamp's zone, Asia/Ho_Chi_Minh.
--switched: while another build was put on. What was under way then lost its program, and is counted apart.

It prints topics, programs, codes, ids, counts and times. Never a word: what a talk, a task, a timer or a note is about isn't read out.

What an end is, by the contract. An act (`act/request`) has one end on `act/progress` under its id: done, failed or stopped. None by
contract: note, feel, withdraw, stop, intention, search, and the light of a feeling. A line that is over is settled on `call/verdict`.
A line that calls gets a decision, and an answer that was said is told as over. A talk handed to the speaker is told as ended there."""
import base64, collections, datetime, gzip, json, os, re, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
ENDS = ("done", "failed", "stopped")
# No part tells an end of these (`Ended::of` in pai-act).
WITHOUT = {"note", "feel", "withdraw", "stop", "intention", "search"}
# Their `what` is words, or may be.
WORDS = {"talk", "task", "timer", "search", "note"}
TOPICS = ("act/request", "act/progress", "hearing/turn", "hearing/line", "call/verdict", "mind/decision", "speaker/played", "voice/saying",
          "tasks/progress", "schedule/due", "body/now")
FAIR_S = 60  # So long before the record ends an ask may still be under way.
OF = re.compile(r'"of":\s*"([^"]+)"')
OWED_S = 300  # Something due or a job's word that nobody has told for this long is looked at.


def moment(at):
    return datetime.datetime.fromtimestamp(at, ZONE)


def clock(at):
    return moment(at).strftime("%H:%M:%S")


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


def read(names, begins, ends):
    rows, spans, sounds, numbers = [], [], set(), collections.defaultdict(set)
    for name in names:
        if os.path.isdir(name):
            name = next(p for p in (os.path.join(name, "bus.jsonl"), os.path.join(name, "bus.jsonl.gz")) if os.path.exists(p))
        span = [None, None]
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for line in file:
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
                if not isinstance(body, dict) or not (topic in TOPICS or topic.endswith("/done")) or not begins <= clock(at)[:5] <= ends:
                    continue
                span = [min(span[0] or at, at), max(span[1] or at, at)]
                if number:
                    numbers[number[0]].add(number[1])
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
    return once, joined(spans), numbers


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


def short(one):
    return code(str(one)[-30:])


def judged(rows, day, show):
    by = collections.defaultdict(list)
    for at, topic, body in rows:
        by[topic].append((at, body))
    out = Table(show)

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

    left, plays = {}, None
    for at, one in by["body/now"]:
        if plays and one.get("ask") != plays:
            left.setdefault(plays, at)
        plays = one.get("ask")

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
    faults, others = apart(calls, decided, lambda line: ("pai-mind", f"line {short(line)}", None), "mind/decision")
    out.add("a line that calls, a decision", "99", len(calls), faults, others)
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
    for at, one in by["voice/saying"]:
        first.setdefault(one.get("of"), at)
    for at, one in by["speaker/played"]:
        if one.get("of"):
            first.setdefault(one["of"], at)
            if one.get("ended"):
                done.setdefault(one["of"], at)
    faults, others = apart(first, done, lambda ask: ("pai-sound", f"{short(ask)}", None), "speaker/played")
    if done or not first:
        out.add("a talk at the speaker (`speaker/played`)", "100", len(first), faults, others)
    out.told()
    if first and not done:
        print(f"\nThe speaker: {len(first)} asks, and no end of any is told in this record, as on the virtual lamp. No row.")

    print(f"\nTwo ends that differ: **{len(twice)}**, bar 0")
    for at, kind, (after, what) in sorted(twice, key=lambda one: -one[2][0])[:show]:
        print(f"  {clock(at)}  {what}, {after:.1f} s apart")
    whole = {ask: ends for ask, ends in ended.items() if ends and ends[0][1].get("kind") == "move" and ends[0][1]["status"] == "done" and (ends[0][1].get("took_ms") or 0) > 100}
    bare = [ask for ask in whole if not any(one.get("status") == "started" for _, one in progress[ask])]
    moves = [ask for ask, told in progress.items() if told[0][1].get("kind") == "move" and any(one.get("status") == "started" for _, one in told)]
    endless = [ask for ask in moves if ask not in ended_at]
    print(f"\nIs it the lamp or the recording? Moves begun with no end: {len(endless)} of {len(moves)}, of these the body was on to something else in "
          f"{sum(ask in left for ask in endless)}. Moves done with no start: {len(bare)} of {len(whole)}. *About the same share of both would mean that the recording lost them.*")
    print(f"\nAnswers first told as said, then that nobody heard them: {len(unheard)}" + "".join(f", {clock(at)}" for at in unheard[:show]))
    print("\nNo end by contract: " + (", ".join(f"{kind} {n}" for kind, n in without_by_contract.most_common()) or "none asked"))
    receipts(by)
    owed(by, day, show)


def lost(rows, numbers):
    """The bus numbers what each program sends on a topic. A hole in the numbers is a message this recording hasn't got."""
    print("\n## What the recording itself lost, by the messages' own numbers\n")
    if not numbers:
        return print("Can't be told: this record has left the numbers out. The original of `pai-bus record` has them.")
    of = collections.defaultdict(lambda: [0, 0])
    for (topic, _, _), seen in numbers.items():
        of[topic][0] += len(seen)
        of[topic][1] += max(seen) - min(seen) + 1 - len(seen)
    for topic, (had, holes) in sorted(of.items()):
        print(f"- `{topic}`: {holes} of {had + holes}")


def receipts(by):
    """What a private service answered, by its own receipt. An ask that never got there leaves none."""
    print("\n## Asked of a private service (`…/done`), the bar: 99 of 100 `ok`\n")
    topics = sorted(topic for topic in by if topic.endswith("/done"))
    if not topics:
        return print("None in this record.")
    print("| service | asked by | asked | ok | refused | error | the asker was gone | slowest, clock |\n|---|---|---:|---:|---:|---:|---:|---|")
    for topic in topics:
        for unit in sorted({str(one.get("unit")) for _, one in by[topic]}):
            some = [(at, one) for at, one in by[topic] if str(one.get("unit")) == unit]
            how = collections.Counter(one.get("status") for _, one in some)
            at, slow = max(some, key=lambda row: row[1].get("elapsed_us") or 0)
            print(f"| `{topic[:-5]}` | {code(unit.removesuffix('.service'))} | {len(some)} | {how['ok']} | {how['refused']} | {how['error']} | {how['dropped']} | "
                  f"{(slow.get('elapsed_us') or 0) / 1e6:.2f} s, {clock(at)} |")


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
    names, begins, ends, switched, show = [], "00:00", "23:59", [], 5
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
    rows, spans, numbers = read(names, begins, ends)
    if not rows:
        sys.exit("nothing in this record at that time")
    date = moment(rows[0][0]).strftime("%Y-%m-%d")
    on = lambda hhmm: datetime.datetime.fromisoformat(f"{date}T{hhmm}:00").replace(tzinfo=ZONE).timestamp()
    switched = sorted((on(a), on(b) + 60) for a, b in switched)
    print(f"{date}, recorded: " + ", ".join(f"{clock(a)} to {clock(b)}" for a, b in spans))
    there = collections.Counter(topic for _, topic, _ in rows)
    print("messages: " + ", ".join(f"{topic} {there[topic]}" for topic in TOPICS))
    missing = [topic for topic in TOPICS if not there[topic]]
    if missing:
        print("**Not in this record, so its row says nothing:** " + ", ".join(missing))
    print()
    judged(rows, Day(spans, switched), show)
    lost(rows, numbers)


if __name__ == "__main__":
    main(sys.argv[1:])
