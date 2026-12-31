"""Did each message of these topics get to whom it is for, in order and in time, by what a real lamp wrote down itself (the PM, 29 December 2026, #13122)?
usage: python3 -B delivered.py RECORD... [--from WHEN] [--to WHEN] [--drops FILE] [--without WHEN-WHEN ...] [--thinned TOPIC ...]
RECORD: a folder with one file a topic, or such files, as `pai-bus record` writes them: only there each message still has its writer's own number. WHEN as in every_ask.py.
One lamp a call: two lamps' records of one time are refused, as each lamp's programs number by themselves.
FILE: what `pai-bus drops` printed on that lamp: for each reader how many messages the bus could not hand it since its writer began. It needs no lamp to be read here.
--without: while somebody laid a build or began programs anew by hand.
--thinned: the recorder itself kept this topic only now and then, so its numbers say nothing here.

Several records are read each by itself: what was said between two of them is no hole. What stands in two of them counts once.

What a record can say, and what it can't:
- **sent**: a writer numbers what it sends on a topic, from its start on. A number that is missing here never reached the recorder, one more reader of the topic. In order: the numbers only rise.
  The bus moves that number on only once it has taken a message, so one it refused leaves no hole there. `schedule/due` has a count of its own in the message, moved on
  before it is sent: a hole in that alone is one that was never sent.
- **taken**, by the one it is for, only where that one says so: `pai-act` tells on `act/turns`, or on `act/progress`, what became of an ask, and `pai-world` tells `touch` on `world/events`.
  Of a stop it tells nothing: each program ends its own at `pai-gate`'s word. An ask nobody told of is the record's fault where the numbers of
  `act/turns` have a hole just there, or where the record had not begun or was over: whether it was told can't be said then.
- `world/state` and `schedule/due` are kept: each says all there is, the newest counts, and it is said again each second. So the longest time without one is told. Who reads them says nothing of it; of them only FILE knows.

By what went on (Results on #13165: six kinds for each topic, one with fewer than ten occasions counts nothing, by the PM: ten messages
of one talk are one talk. An occasion of talking or of dancing is a new one where nobody has talked or danced for a minute, however seldom this topic said something meanwhile; in the quiet it is a stretch of ten minutes; so is
beginning anew: all that begins anew within a minute is one switch). What the share is of is a message: while the lamp danced
(an act or a skill with "dance" or "music" in its name), else while somebody talked (a line open, or the lamp's own words), else in the quiet. It is right if it is
there, and, of an ask, if `pai-act` told of it within 0.2 s or the record has a hole there. A missing one counts where the one before it was. A writer begun anew is
a case, right if its number 1 is there. A reader begun anew shows only for `act/request`, as `pai-act` tells on `act/turns` of each it has read, and says each second on `act/now`
that it is there. A case is a beginning with an ask to take up: one the new one was the first to tell of, said since the last sign of the one before or just before it, and any that nobody ever told of, whenever the one before
was there: it may have hung long before it was begun anew. It is right if none was lost so, by the lamp's own clock. Where the record of `act/turns` has a hole just there, whether an ask nobody told of was lost can't be said: such a beginning is no case either, and is counted apart. A beginning with nothing to take up shows nothing and is no case; how many there were stands below the table. Eight hours on end (the PM, 30 December 2026): eight full hours or more in one run, from the record's begin on, in which nobody who says the topic was begun
anew. Each of them in which it says something is an occasion, and a wrong one if anything of it is missing there; ten hours make the kind.

It prints topics, programs, kinds, counts and times, never a word. Bars, set before the first run: none missing, none out of order, 99 of 100 taken within 0.2 s, a kept one never older than its 3 s."""
import base64, bisect, collections, json, sys

import every_ask
from every_ask import clock, code, lines_of, moment, when

TOPICS = ("act/request", "world/state", "schedule/due", "controls/touch")
ANSWERS = ("act/turns", "act/progress", "world/events", "hearing/turn", "act/now")
KEPT = {"world/state": 3.0, "schedule/due": 3.0}
IN_TIME_S = 0.2
HEAD = json.JSONDecoder()
FAIR_S = 2.0  # What was sent so shortly before the end may have been taken behind it.
UNTOLD = {"stop"}  # `pai-act` passes over it on purpose.
LINE_S = 0.3  # `hearing/turn` is said every 0.1 s while a line is open.
ENOUGH, APART_S, QUIET_S, HOUR_S, HOURS = 10, 60, 600, 3600, 8
OWN_COUNT = ("schedule/due",)  # Its writer counts these in the message as well.
UNSAID = -1  # Nobody told of it here, and the record has a hole just there.
SIGNS = "act/now"  # Where the reader of `act/request` says each second that it is there.
HOLES_SHOWN = 20
TOUCH_S = 1.0  # `world/events` names no contact: a `touch` this long behind one is its.


def head_of(line):
    """A message's header alone: a picture of the world is long, and there are many. `pai-bus record` begins a line with it, `record-all` with the line's number."""
    at = line.find('"payload_b64"')
    begins = line.find('"header"', 0, 100)
    if at < 0 or begins < 0:
        return None, None
    try:
        return HEAD.raw_decode(line, line.index("{", begins))[0], at
    except ValueError:
        return None, None


def body_of(line, at):
    try:
        return json.loads(base64.b64decode(json.loads("{" + line[at:])["payload_b64"]))
    except (ValueError, KeyError, TypeError):
        return None


class Topic:
    def __init__(self):
        self.numbers = collections.defaultdict(list)  # {(which record, source, boot): [seq, ...]} as they came
        self.when = collections.defaultdict(list)  # as `numbers`: when each was said
        self.own = collections.defaultdict(dict)  # as `numbers`: {the writer's own count in the message: when}
        self.times = collections.defaultdict(list)  # {which record: [when, ...]}: between two of them nobody recorded


def read(names, begins, ends, without):
    topics, asks, told, touches, felt = collections.defaultdict(Topic), {}, {}, [], []
    going = Going()
    turns = collections.defaultdict(list)  # {(which record, boot): [(when, number)]} of `act/turns`
    for name in names:
        for line in lines_of(name):
            head, at = head_of(line)
            if head is None or head.get("topic") not in TOPICS + ANSWERS:
                continue
            topic, seen = head["topic"], head["at_unix_ms"] / 1000
            if not begins <= seen < ends:
                continue
            apart = any(a <= seen < b for a, b in without)
            if topic in TOPICS:
                # The numbers go on while programs are begun anew by hand, and a hole there is one as well.
                topics[topic].numbers[name, head["source"], head["boot"]].append(head["seq"])
                topics[topic].when[name, head["source"], head["boot"]].append(seen)
                if not apart:
                    topics[topic].times[name].append(seen)
            if topic in OWN_COUNT:
                body = body_of(line, at)
                number = ((body if isinstance(body, dict) else {}).get("stamp") or {}).get("sequence")
                if isinstance(number, int):
                    topics[topic].own[name, head["source"], head["boot"]][number] = seen
            if topic in KEPT or apart:
                continue
            if topic == SIGNS:
                going.signs[head["boot"]].append((head["at_us"], seen))
                continue
            if topic == "act/turns":
                turns[name, head["boot"]].append((head["at_us"], head["seq"]))
            body = body_of(line, at)
            if not isinstance(body, dict):
                continue
            if topic in ("hearing/turn", "act/progress"):
                going.hears(topic, body, seen)
            if topic == "hearing/turn":
                continue
            if topic == "act/request":
                asks.setdefault(body.get("id"), (seen, head["at_us"], str((body.get("action") or {}).get("kind")), name, head["source"]))
            elif topic == "controls/touch":
                if body.get("enabled"):
                    touches.append((head["at_us"], code(body.get("gesture"))))
            elif topic == "world/events":
                if body.get("kind") == "touch":
                    felt.append(head["at_us"])
            else:
                was = told.setdefault(body.get("id"), {})
                was[topic] = min(was.get(topic, head["at_us"]), head["at_us"])
    return topics, asks, told, touches, sorted(felt), turns, going.settled()


class Going:
    """What went on at a time: spans of dancing and of talking."""

    def __init__(self):
        self.spans, self.open = {"dancing": [], "talking": []}, {}
        self.signs = collections.defaultdict(list)  # {boot of the reader's: [(the lamp's clock, when), ...]} as it said that it is there

    def hears(self, topic, body, seen):
        if topic == "hearing/turn":
            if body.get("state") != "ended":
                self.spans["talking"].append((seen, seen + LINE_S))
            return
        what, ident = str(body.get("what")), body.get("id")
        kind = "talking" if body.get("kind") == "speech" else "dancing" if "dance" in what or "music" in what else None
        if kind and body.get("status") == "started":
            self.open.setdefault(ident, (kind, seen))
        elif body.get("status") in every_ask.ENDS and ident in self.open:
            kind, since = self.open.pop(ident)
            self.spans[kind].append((since, seen))

    def settled(self):
        self.whole = {}
        for kind, spans in self.spans.items():
            out = []
            for a, b in sorted(spans):
                if out and a <= out[-1][1]:
                    out[-1][1] = max(out[-1][1], b)
                else:
                    out.append([a, b])
            self.whole[kind] = ([a for a, _ in out], out)
        return self

    def at(self, seen):
        for kind in ("dancing", "talking"):
            starts, spans = self.whole[kind]
            n = bisect.bisect_right(starts, seen) - 1
            if n >= 0 and seen <= spans[n][1]:
                return kind
        return "quiet"

    def occasions(self, kind, times):
        """On how many occasions of `kind` these came. They are parted by what went on, and not by the gaps between these."""
        starts, spans = self.whole[kind]
        nth = [0]
        for (_, end), (start, _) in zip(spans, spans[1:]):
            nth.append(nth[-1] + (start - end > APART_S))
        return len({nth[bisect.bisect_right(starts, at) - 1] for at in times})


def occasions(times):
    """How many there were, where what is less than a minute apart is one."""
    times = sorted(times)
    return sum(b - a > APART_S for a, b in zip(times, times[1:])) + bool(times)


def by_kind(topic, going, wrong):
    """{kind: [right, cases, occasions]} of one topic. `wrong`: when each ask was said that is there and yet wasn't taken as it should be."""
    out = collections.defaultdict(lambda: [0, 0, 0])
    seen_before, times = set(), collections.defaultdict(list)
    for (name, source, boot), came in topic.numbers.items():
        at = dict(zip(came, topic.when[name, source, boot]))
        numbers = sorted(at)
        for a, b in zip(numbers, numbers[1:] + [None]):
            if (source, boot, a) in seen_before:
                continue
            seen_before.add((source, boot, a))
            what = going.at(at[a])
            times[what].append(at[a])
            kind = out[what]
            kind[0] += 1
            kind[1] += b - a if b else 1
    for seen in wrong:
        out[going.at(seen)][0] -= 1
    for what, its in times.items():
        out[what][2] = len({at // QUIET_S for at in its}) if what == "quiet" else going.occasions(what, its)
    first = {}  # {source: {boot: (when, number)}}
    for (name, source, boot), came in topic.numbers.items():
        its = min(zip(topic.when[name, source, boot], came))
        boots = first.setdefault(source, {})
        boots[boot] = min(boots.get(boot, its), its)
    begun = [one for boots in first.values() for one in sorted(boots.values())[1:]]
    if begun:
        out["writer begun anew"] = [sum(number == 1 for _, number in begun), len(begun), occasions(at for at, _ in begun)]
    return out


def hours_of(topic, begins, wrong=()):
    """({hour from `begins` on in which it said something: whether anything of it was wrong}, {hours in which a writer was begun anew})."""
    hour = lambda at: int((at - begins) // HOUR_S)
    said, begun, first = {}, set(), collections.defaultdict(dict)
    for (name, source, boot), came in topic.numbers.items():
        its = sorted(zip(came, topic.when[name, source, boot]))
        said.update({hour(at): said.get(hour(at), False) for _, at in its})
        for (a, at), (b, until) in zip(its, its[1:]):
            if b > a + 1:
                said.update({one: True for one in range(hour(at), hour(until) + 1)})
        first[source][boot] = min([at for _, at in its] + [first[source].get(boot, float("inf"))])
    said.update({hour(at): True for at in wrong})
    for boots in first.values():
        begun |= {hour(at) for at in sorted(boots.values())[1:]}
    return said, begun


def on_end(said, begun, full):
    """[right, cases, occasions] of the full hours of runs of eight and more. `full`: the hours that were recorded from end to end."""
    runs = []
    for one in sorted(set(full) - begun):
        if runs and runs[-1][-1] == one - 1:
            runs[-1].append(one)
        else:
            runs.append([one])
    hours = [one for run in runs if len(run) >= HOURS for one in run if one in said]
    return [sum(not said[one] for one in hours), len(hours), len(hours)]


def anew(signs, sent):
    """([right, cases, occasions], beginnings, asks to take up, beginnings of which nothing can be said) of a reader. `signs`: {boot: [(clock, when), ...]},
    `sent`: [(clock, clock at which it was first told of, None: nobody ever did, or UNSAID)]."""
    spans = sorted((min(its), max(its)) for its in signs.values())
    right, at, beginnings, asks, unsaid = [], [], 0, 0, 0
    for ((begins, _), (last, _)), ((first, seen), _) in zip(spans, spans[1:]):
        if first <= last:
            continue  # Two at once, or a lamp whose clock began anew: neither shows a beginning.
        beginnings += 1
        # What the one before told of is not the new one's to take up.
        its = [told for said, told in sent if said < first and (said >= begins if told in (None, UNSAID) else said >= last - IN_TIME_S * 1e6 and told >= first)]
        if UNSAID in its and None not in its:
            unsaid += 1
        elif its:
            asks += len(its)
            right.append(None not in its)
            at.append(seen)
    return [sum(right), len(right), occasions(at)], beginnings, asks, unsaid


def in_a_hole(turns, name, at_us):
    """Whether `act/turns` lacks a number in that record just behind this moment, so that what became of an ask of then may only be missing here."""
    before = 0
    for its in sorted(sorted(its) for (record, _), its in turns.items() if record == name):
        if any(a[0] <= at_us <= b[0] and b[1] > a[1] + 1 for a, b in zip([(before, 0)] + its, its)):
            return True
        before = its[-1][0]
    return False


def record_is_whole(turns, name, at_us):
    """Whether the numbers of `act/turns` run on without a hole from before this ask to behind it. Each program picks a `boot` of its own as it starts, so
    `pai-act`'s says nothing of the asker's: any of its runs in that record that goes on over this moment will do."""
    return any(goes_on(its, at_us) for (record, _), its in turns.items() if record == name)


def goes_on(turns, at_us):
    before = max((one for one in turns if one[0] < at_us), default=None)
    behind = sorted(one for one in turns if one[0] >= at_us)[:2]
    if before is None or not behind:
        return False
    numbers = [before[1]] + [number for _, number in behind]
    return all(b == a + 1 for a, b in zip(numbers, numbers[1:]))


def numbers_of(topic):
    """(sent by the numbers, recorded, missing, out of order, {source})."""
    back, sent, there = 0, collections.defaultdict(set), collections.defaultdict(set)
    for (_, source, boot), came in topic.numbers.items():
        sent[source, boot].update(range(min(came), max(came) + 1))
        there[source, boot].update(came)
        back += sum(b <= a for a, b in zip(came, came[1:]))
    sent, recorded = (sum(map(len, one.values())) for one in (sent, there))
    return sent, recorded, sent - recorded, back, sorted({source for _, source, _ in topic.numbers})


def twice_at_once(topic):
    """The programs that say this topic by two rows of numbers at the same time. One alone may have opened it twice; are there several, these are two lamps."""
    spans = collections.defaultdict(dict)
    for (_, source, boot), its in topic.when.items():
        first, last = spans[source].get(boot, (its[0], its[0]))
        spans[source][boot] = min(first, *its), max(last, *its)
    # A clock put right may move the end of one start a little past the begin of the next.
    ordered = {source: sorted(starts.values()) for source, starts in spans.items()}
    return {source for source, its in ordered.items() if any(before[1] - after[0] > APART_S for before, after in zip(its, its[1:]))}


def refuse_two(sources):
    if len(sources) > 1:
        sys.exit(f"two lamps in one count: {', '.join(sorted(sources))} each run twice at the same time. Each lamp by itself, please, with its own folder")


def own_holes(topic):
    """(how many have a count of their own, [(how many are missing, when the one before was said, when the one behind)])."""
    holes = []
    for its in topic.own.values():
        numbers = sorted(its)
        holes += [(b - a - 1, its[a], its[b]) for a, b in zip(numbers, numbers[1:]) if b > a + 1]
    return sum(map(len, topic.own.values())), sorted(holes, key=lambda one: one[1])


def share(times, of):
    return f"{100 * sum(one <= IN_TIME_S for one in times) / of:.1f}" if of else "-"


KINDS = ("quiet", "talking", "dancing", "writer begun anew", "reader begun anew")


def recorded_spans(topics):
    """{which record: when anything of these topics is in it}"""
    out = collections.defaultdict(list)
    for topic in topics.values():
        for (name, *_), times in topic.when.items():
            out[name] += [min(times), max(times)]
    return out


def quantile(times, at):
    return f"{1000 * sorted(times)[min(len(times) - 1, int(at * len(times)))]:.0f}" if times else "-"


def main(args):
    names, begins, ends, drops, without, thinned = [], None, None, None, [], set()
    while args:
        arg = args.pop(0)
        if arg == "--from":
            begins = args.pop(0)
        elif arg == "--to":
            ends = args.pop(0)
        elif arg == "--drops":
            drops = args.pop(0)
        elif arg == "--without":
            without.append(args.pop(0).split("-"))
        elif arg == "--thinned":
            thinned.add(args.pop(0))
        else:
            names.append(arg)
    if not names:
        sys.exit(__doc__)
    first = every_ask.first_of(names)
    if first is None:
        sys.exit("nothing in this record")
    topics, asks, told, touches, felt, turns, going = read(names, when(begins, first) if begins else first, when(ends, first) + 60 if ends else float("inf"),
                                             [(when(a, first), when(b, first) + 60) for a, b in without])
    refuse_two(set().union(*map(twice_at_once, topics.values())))
    if not topics:
        sys.exit("none of these topics here as `pai-bus record` writes them, so no number can be told")
    every = [at for one in topics.values() for its in one.times.values() for at in its]
    if not every:
        sys.exit("nothing in this record outside of --without")
    began, last = min(every), max(every)
    print(f"{moment(began):%Y-%m-%d}, {clock(began)} to {clock(last)}, from the lamp's own record\n")
    print("| topic | said by | sent, by its writer's numbers | in the record | **missing** | **out of order** | longest without one |\n|---|---|---:|---:|---:|---:|---:|")
    for name in TOPICS:
        if name not in topics:
            print(f"| `{name}` | nobody here | 0 | 0 | - | - | - |")
            continue
        sent, recorded, missing, back, who = numbers_of(topics[name])
        if name in thinned:
            sent, missing, back = "thinned by the recorder", "-", "-"
        gaps = [(b - a, a) for its in map(sorted, topics[name].times.values()) for a, b in zip(its, its[1:]) if not any(a < y and b > x for x, y in ((when(p, first), when(q, first) + 60) for p, q in without))]
        longest = f"{max(gaps)[0]:.1f} s, {clock(max(gaps)[1])}" if name in KEPT and gaps else "-"
        print(f"| `{name}` | {', '.join(map(code, who))}, {len({one[1:] for one in topics[name].numbers})} starts | {sent} | {recorded} | {missing} | {back} | {longest} |")

    for name in OWN_COUNT:
        if name in topics and name not in thinned:
            counted, holes = own_holes(topics[name])
            print(f"\n`{name}` by its writer's own count in the message: {counted} have one, {sum(one[0] for one in holes)} missing"
                  + "".join(f"\n- {n} between {clock(a)} and {clock(b)}" for n, a, b in holes[:HOLES_SHOWN]))

    print(f"\n## `act/request`: did `pai-act` take it?\n\n| what was asked | asked | told on `act/turns` | on `act/progress` alone | on neither, by a hole in the record | **on neither, and the record is whole** | within {IN_TIME_S:g} s, of 100 of those on `act/turns` | middle, 99 in 100, longest, ms |\n|---|---:|---:|---:|---:|---:|---:|---|")
    turns_here = any("act/turns" in was for was in told.values())
    ends_at = [max(at for one in topics.values() for at in one.times.get(name, [0])) for name in names]
    fair = {ask: one for ask, one in asks.items() if not any(end - FAIR_S <= one[0] <= end for end in ends_at)}
    for kind in sorted({one[2] for one in fair.values()}):
        its = {ask: one[1] for ask, one in fair.items() if one[2] == kind}
        late = [max(0, told[ask]["act/turns"] - at_us) / 1e6 for ask, at_us in its.items() if "act/turns" in told.get(ask, {})]
        alone = sum("act/turns" not in told.get(ask, {}) and "act/progress" in told.get(ask, {}) for ask in its)
        nowhere = [ask for ask in its if ask not in told]
        whole = [ask for ask in nowhere if record_is_whole(turns, fair[ask][3], its[ask])]
        lost = "none is told, by contract" if kind in UNTOLD else len(whole)
        print(f"| {code(kind)} | {len(its)} | {len(late)} | {alone} | {'-' if kind in UNTOLD else len(nowhere) - len(whole)} | {lost} | {share(late, len(late))} | {quantile(late, .5)}, {quantile(late, .99)}, {quantile(late, 1)} |")
    if not turns_here:
        print("\n**`act/turns` isn't in this record,** so in time and in order can't be told, and an ask that waited long shows only by its end.")
    holes = sum(b - a - 1 for its in turns.values() for (_, a), (_, b) in zip(sorted(its), sorted(its)[1:]) if b > a)
    print(f"\n`act/turns` itself: {sum(map(len, turns.values()))} in the record, {holes} missing by its writer's numbers")
    order = collections.defaultdict(list)  # The bus keeps the order of each writer, and promises none between two.
    for ask, one in sorted(fair.items(), key=lambda one: one[1][1]):
        if "act/turns" in told.get(ask, {}):
            order[one[4]].append(told[ask]["act/turns"])
    if order:
        print(f"\nTaken in another order than the same program asked: {sum(b < a for its in order.values() for a, b in zip(its, its[1:]))} of {sum(map(len, order.values()))}")

    wrong = [fair[ask][0] for ask, one in fair.items() if one[2] not in UNTOLD
             and (told[ask]["act/turns"] - one[1] > IN_TIME_S * 1e6 if "act/turns" in told.get(ask, {}) else ask not in told and record_is_whole(turns, one[3], one[1]))]
    spans = every_ask.joined([[min(its), max(its)] for its in recorded_spans(topics).values()])
    longest = max((b - a for a, b in spans), default=0)
    start = max(began, when(begins, first)) if begins else began
    full = [n for n in range(int((last - start) // HOUR_S)) if any(a <= start + n * HOUR_S + 5 and start + (n + 1) * HOUR_S <= b + 5 for a, b in spans)]
    # None is told of a stop, by contract, so it shows nothing here.
    first_told = lambda ask, one: min(told[ask].values()) if told.get(ask) else UNSAID if in_a_hole(turns, one[3], one[1]) else None
    begun_anew, beginnings, to_take_up, unsaid = anew(going.signs, [(one[1], first_told(ask, one)) for ask, one in fair.items() if one[2] not in UNTOLD])
    heard = {"act/request": begun_anew} if going.signs else {}
    print("\n## By what went on: right of all, and the share where there are ten occasions and more\n\n| topic | " + " | ".join(KINDS) + " | eight hours on end | sum of the shares through six, times ten |\n|---|" + "---:|" * (len(KINDS) + 2))
    for name in TOPICS:
        if name not in topics or name in thinned:
            print(f"| `{name}` | " + " | ".join("-" for _ in KINDS) + " | - | not to be told from this record |")
            continue
        its, cells, total = by_kind(topics[name], going, wrong if name == "act/request" else []), [], 0
        if name in heard:
            its["reader begun anew"] = heard[name]
        for kind in KINDS:
            right, cases, occasions = its.get(kind, (0, 0, 0))
            enough = occasions >= ENOUGH
            total += right / cases if enough else 0
            cells.append("not in a record" if kind == "reader begun anew" and name not in heard else f"{right} of {cases}, {occasions} occasions" + (f", {right / cases:.4f}" if enough else ", counts 0"))
        right, cases, occasions = on_end(*hours_of(topics[name], start, wrong if name == "act/request" else []), full)
        total += right / cases if occasions >= ENOUGH else 0
        print(f"| `{name}` | " + " | ".join(cells) + f" | {right} of {cases} hours, the longest stretch {longest / 3600:.1f} h" + (f", {right / cases:.4f}" if occasions >= ENOUGH else ", counts 0") + f" | {10 * total / 6:.2f} |")

    if going.signs:
        print(f"\n`pai-act` began anew {beginnings} times, {begun_anew[1]} of them with an ask to take up, {to_take_up} asks in all; of {unsaid} more nothing can be said, by a hole in the record")
    elif "act/request" in topics:
        print(f"\n`{SIGNS}` isn't in this record, so nothing is told of `pai-act` begun anew")

    left, late = list(felt), []
    for at_us, _ in sorted(touches):
        its = next((one for one in left if 0 <= one - at_us <= TOUCH_S * 1e6), None)
        if its is not None:
            left.remove(its)
            late.append((its - at_us) / 1e6)
    print(f"\n## `controls/touch`: did `pai-world` take it?\n\n{len(touches)} with touch switched on ({', '.join(f'{gesture} {n}' for gesture, n in collections.Counter(g for _, g in touches).most_common()) or 'none'}), "
          f"{len(late)} told on `world/events`, within {IN_TIME_S:g} s {share(late, len(late))} of 100, the longest {quantile(late, 1)} ms; a `touch` with nothing before it: {len(left)}")

    print("\n## What the bus itself could not hand to a reader, by `pai-bus drops`\n")
    if drops is None:
        return print("not given: so of who reads `world/state` and `schedule/due` nothing is told here")
    print("| topic | reader | lost |\n|---|---|---:|")
    with open(drops, errors="replace") as file:
        for line in file:
            words = line.split()
            if len(words) == 3 and words[0] in TOPICS and words[2].startswith("dropped="):
                print(f"| `{words[0]}` | {code(words[1].split('.')[0])} | {code(words[2][8:])} |")


if __name__ == "__main__":
    # In a folder with one file a topic only these are opened.
    every_ask.wanted = lambda topic: topic in TOPICS + ANSWERS
    main(sys.argv[1:])
