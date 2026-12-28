"""What was untrue on the bus: what one program told, held against what another told of the same thing (#13038).
usage: python3 -B -I true_on_the_bus.py RUN [--from HH:MM] [--to HH:MM] [--show 6]
RUN: a folder with bus.jsonl(.gz), a line {"t": topic, "at": unix ms, "b": body}, or a file of `pai-bus record`. Times are the lamp's zone
(Asia/Ho_Chi_Minh). It prints ids, codes, counts and times, and never a word that anybody said, a name or a picture.

Each row is one sentence that has to be true: how often it could be looked at, how often it wasn't so, and the first few by time and id."""
import base64, collections, datetime, gzip, json, os, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WANTED = {"act/progress", "act/now", "voice/state", "voice/saying", "hearing/turn", "hearing/line", "call/verdict", "gate/stop", "gate/senses",
          "gate/hold", "mind/decision", "world/state", "world/events", "chat/said", "voice/said", "speaker/played", "act/request"}
ENDS = ("done", "stopped", "failed")


def lines(name):
    if os.path.isdir(name):
        name = next(p for p in (os.path.join(name, "bus.jsonl"), os.path.join(name, "bus.jsonl.gz")) if os.path.exists(p))
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        for line in file:
            head = line[:400]
            if not any(topic in head for topic in WANTED) and '"payload_b64"' not in line:
                continue
            try:
                one = json.loads(line)
                if "header" in one:
                    if one["header"]["topic"] not in WANTED:
                        continue
                    yield one["header"]["topic"], one["header"]["at_unix_ms"] / 1000, json.loads(base64.b64decode(one["payload_b64"]))
                elif one["t"] in WANTED:
                    yield one["t"], one["at"] / 1000, one["b"]
            except (ValueError, KeyError, TypeError):
                continue


def clock(at):
    return datetime.datetime.fromtimestamp(at, ZONE).strftime("%H:%M:%S")


def read(name, begins, ends):
    rows = [row for row in lines(name) if isinstance(row[2], dict) and begins <= clock(row[1])[:5] <= ends]
    return sorted(rows, key=lambda row: row[1])


class Rows:
    def __init__(self, show):
        self.show, self.rows = show, []

    def add(self, who, says, looked, wrong):
        self.rows.append((who, says, looked, sorted(wrong)))

    def told(self):
        print("| who tells it | what has to be true | looked at | not so |\n|---|---|---:|---:|")
        for who, says, looked, wrong in self.rows:
            print(f"| {who} | {says} | {looked} | {'**%d**' % len(wrong) if wrong else 0} |")
        for who, says, _, wrong in self.rows:
            if wrong:
                print(f"\n{who}: {says}. {len(wrong)}, " + "the first:" * (len(wrong) > self.show))
                for at, what in wrong[: self.show]:
                    print(f"  {clock(at)}  {what}")
                kinds = collections.Counter(what.split(" · ")[1] for _, what in wrong if " · " in what)
                if len(wrong) > self.show and kinds:
                    print("  in all: " + ", ".join(f"{kind} {n}" for kind, n in kinds.most_common(12)))


def short(one):
    return str(one)[-26:]


def judge(rows, show):
    by = collections.defaultdict(list)
    for topic, at, body in rows:
        by[topic].append((at, body))
    # Since 0.151 `pai-gate` asks a stop on `act/request`; `gate/stop` is what it was before.
    for at, one in by["act/request"]:
        action = one.get("action") or {}
        if one.get("from") == "gate" and action.get("kind") == "stop":
            how = action.get("what")
            by["gate/stop"].append((at, {"id": one["id"], "by": how, "at_us": one["at_us"], "said_us": one.get("said_us")}))
    first, last = rows[0][1], rows[-1][1]
    out = Rows(show)

    # 1. The acts: one end each.
    acts = collections.OrderedDict()
    for at, one in by["act/progress"]:
        acts.setdefault(one.get("id"), []).append((at, one))
    begun = {ask: told for ask, told in acts.items() if any(one["status"] not in ENDS for _, one in told)}
    no_end, again, after = [], [], []
    ended_at, began_at = {}, {}
    for ask, told in acts.items():
        ends = [(at, one) for at, one in told if one["status"] in ENDS]
        name = f"{short(ask)} · {told[0][1]['kind']} {told[0][1]['what']}"
        if ends:
            ended_at[ask] = ends[0][0]
            if len({(one["status"], one.get("why")) for _, one in ends}) > 1:
                again.append((ends[1][0], name + " · " + " then ".join(one["status"] for _, one in ends)))
            if any(at > ends[0][0] + 0.05 for at, one in told if one["status"] not in ENDS):
                after.append((ends[0][0], name))
        elif told[-1][0] < last - 60:
            no_end.append((told[0][0], name + f", {last - told[-1][0]:.0f} s without a word of it"))
        starts = [at for at, one in told if one["status"] not in ENDS and one["status"] != "waiting"]
        if starts:
            began_at[ask] = starts[0]
    out.add("`act/progress`", "an act that began has its end", len(begun), no_end)
    out.add("`act/progress`", "one end, not two that differ", len(ended_at), again)
    out.add("`act/progress`", "nothing of an act after its end", len(ended_at), after)

    # 2. What the act layer and the world say is going on, against the ends.
    def goes_on(topic, asks_of, grace):
        looked, wrong, since = 0, [], {}
        for at, one in by[topic]:
            asks = {ask for ask in asks_of(one) if ask}
            looked += len(asks)
            for ask in asks:
                if ask in ended_at and at > ended_at[ask] + grace:
                    since.setdefault(ask, [at, at])[1] = at
            for ask, (a, b) in list(since.items()):
                if ask not in asks:
                    wrong.append((a, f"{short(ask)} · {acts[ask][0][1]['kind']}, for {b - ended_at[ask]:.1f} s after its end"))
                    del since[ask]
        wrong += [(a, f"{short(ask)} · {acts[ask][0][1]['kind']}, for {b - ended_at[ask]:.1f} s after its end, and still") for ask, (a, b) in since.items()]
        return looked, wrong

    def of_now(one):
        for queue in ("head", "voice", "skills"):
            held = (one.get(queue) or {}).get("now")
            if held:
                yield held.get("id")

    out.add("`act/now`", "what it is doing now hasn't ended a second ago", *goes_on("act/now", of_now, 1.0))

    # The world names an act by its name alone: one is false when no act of that name is going on, nor was a second ago.
    whens = collections.defaultdict(list)
    for ask, began in began_at.items():
        whens[acts[ask][0][1]["what"]].append((began, ended_at.get(ask, last)))
    looked, wrong, since = 0, [], {}
    for at, one in by["world/state"]:
        named = {doing["what"] for doing in ((one.get("self") or {}).get("doing")) or [] if isinstance(doing, dict) and doing.get("what") in whens}
        looked += len(named)
        for what in named:
            if not any(a - 1 <= at <= b + 1 for a, b in whens[what]):
                since.setdefault(what, [at, at])[1] = at
        for what in [what for what in since if what not in named]:
            wrong.append((since[what][0], f"{what} · for {since[what][1] - since[what][0]:.1f} s"))
            del since[what]
    wrong += [(a, f"{what} · for {b - a:.1f} s, and still") for what, (a, b) in since.items()]
    out.add("`world/state` self.doing", "an act it is doing hasn't ended a second ago", looked, wrong)

    # 3. The voice's state against the voice's own acts.
    # Speech tells no start there: it begins with its first part on `voice/saying`, or, a sound of its own, `took_ms` before its end.
    first_part = {}
    for at, one in by["voice/saying"]:
        first_part.setdefault(one.get("of"), at)
    for ask, told in acts.items():
        if told[0][1]["kind"] == "speech" and ask not in began_at:
            began_at[ask] = first_part.get(ask, told[0][0] - (told[-1][1].get("took_ms") or 0) / 1000)
    spoken = [(began_at[a], ended_at.get(a, last)) for a in began_at if acts[a][0][1]["kind"] == "speech"]
    spoken += [(at, last) for ask, at in first_part.items() if ask not in acts]
    heard_last = {}
    for at, one in by["speaker/played"]:
        if one.get("to", 0) > one.get("from", 0) and one.get("of"):
            heard_last[one["of"]] = at
    states, spans = by["voice/state"], []
    for at, one in states:
        if spans and spans[-1][2] == (one.get("state"), bool(one.get("holds"))) and at - spans[-1][1] < 5:
            spans[-1][1] = at
        else:
            if spans:
                spans[-1][1] = min(at, spans[-1][1] + 5)
            spans.append([at, at, (one.get("state"), bool(one.get("holds")))])
    talking = [span for span in spans if span[2][0] == "speaking"]
    alone = [(a, f"{b - a:.1f} s · no speech act") for a, b, _ in talking if b - a > 1 and not any(x < b + 1 and y > a - 1 for x, y in spoken)]
    out.add("`voice/state`", "it is `speaking` only with something to say", len(talking), alone)
    thinks = [span for span in spans if span[2][0] == "thinking"]
    out.add("`voice/state`", "it isn't `thinking` for more than 20 s in one go", len(thinks), [(a, f"{b - a:.1f} s · thinking") for a, b, _ in thinks if b - a > 20])
    holds = [span for span in spans if span[2][1]]
    out.add("`voice/state`", "it doesn't hold a begun talk for more than 10 s", len(holds), [(a, f"{b - a:.1f} s · {s[0]}, holds") for a, b, s in holds if b - a > 10])

    # 4. Open talks: the parts of a talk, and its end.
    said = {}
    for at, one in by["voice/saying"]:
        said.setdefault(one.get("of"), {})[one.get("at")] = (at, one.get("from", 0), one.get("to"))
    open_talks, no_to = [], []
    for ask, parts in said.items():
        final = parts[max(parts)]
        end = ended_at.get(ask)
        if any(to is None for _, _, to in parts.values()):
            no_to.append((final[0], f"{short(ask)} · {'cut' if end and acts[ask][-1][1]['status'] != 'done' else 'not cut'}"))
        elif end:
            starts = min(at for at, _, _ in parts.values())
            still = end - heard_last.get(ask, max(final[0], starts + final[2] / 24_000))
            if still > 5:
                open_talks.append((starts, f"{short(ask)} · ended {acts[ask][-1][1]['status']} {acts[ask][-1][1].get('why') or ''}, {still:.1f} s after its last word" + ("" if ask in heard_last else ", counted by its length")))
        elif final[0] < last - 60:
            open_talks.append((final[0], f"{short(ask)} · no end at all"))
    out.add("`voice/saying`", "a talk's last part has its end, but where it was cut", len(said), [w for w in no_to if "not cut" in w[1]])
    out.add("`voice/saying`, `act/progress`", "a talk ends within 5 s of its last word", len(said), open_talks)

    # 5. Lines: open turns, one settled verdict, one final reading.
    turns = collections.OrderedDict()
    for at, one in by["hearing/turn"]:
        turns.setdefault(one["line"], []).append((at, one["state"]))
    out.add("`hearing/turn`", "a line that began has ended", len(turns), [(told[0][0], f"{short(line)} · last {told[-1][1]}") for line, told in turns.items() if not any(state == "ended" for _, state in told) and told[-1][0] < last - 30])
    settled = collections.OrderedDict()
    for at, one in by["call/verdict"]:
        if one.get("settled") and one.get("line"):
            settled.setdefault(one["line"], []).append((at, one))
    ended = {line: told for line, told in turns.items() if any(state == "ended" for _, state in told)}
    out.add("`call/verdict`", "a line that ended is settled", len(ended), [(told[-1][0], short(line)) for line, told in ended.items() if line not in settled and told[-1][0] < last - 30])
    turned = [(told[-1][0], f"{short(line)} · " + " then ".join("yes" if one["called"]["open"] else (one.get("kind") or "no") for _, one in told)) for line, told in settled.items()
              if len({(one["called"]["open"], one.get("kind")) for _, one in told}) > 1]
    out.add("`call/verdict`", "a settled verdict stays", len(settled), turned)
    finals = collections.OrderedDict()
    for at, one in by["hearing/line"]:
        if one.get("final"):
            finals.setdefault(one["line"], []).append((at, one))
    out.add("`hearing/line`", "a line that ended has its reading", len(ended), [(told[-1][0], short(line)) for line, told in ended.items() if line not in finals and told[-1][0] < last - 30])

    # 6. Stops: whom the world says they were for, and what they ended.
    listed, spoken_of = {}, {}
    for at, one in by["world/state"]:
        for entry in ((one.get("happened") or {}).get("entries")) or []:
            if entry.get("kind") in ("heard", "judged") and entry.get("ref"):
                listed[entry["ref"]] = entry
            if entry.get("kind") in ("said", "outcome") and entry.get("ref"):
                spoken_of[entry["ref"]] = entry
    stops, not_for_it, not_listed, went_on = 0, [], [], []
    seen = set()
    for at, one in by["gate/stop"]:
        if one["id"] in seen:
            continue
        seen.add(one["id"])
        stops += 1
        line = one["id"].removeprefix("wait-")
        if one["by"] in ("said", "wait") and line in turns:
            entry = listed.get(line)
            if entry is None:
                not_listed.append((at, short(line)))
            else:
                heard = entry.get("heard") or {}
                called = entry.get("judged") or heard.get("called") or {}
                if entry.get("to_the_lamp") is not True and not called.get("open"):
                    not_for_it.append((at, f"{short(line)} · {one['by']}, the list says {'not known' if entry.get('to_the_lamp') is None else 'no'}"))
        asked = at - (one["at_us"] - (one.get("said_us") or one["at_us"])) / 1e6
        for ask, began in began_at.items():
            if began < asked and ended_at.get(ask, last) > at + 1 and acts[ask][0][1]["kind"] in ("speech", "move"):
                went_on.append((at, f"{short(ask)} · {acts[ask][0][1]['kind']} {acts[ask][0][1]['what']}, for {ended_at.get(ask, last) - at:.1f} s more"))
    out.add("`world/state` happened", "a stop said is told as said to the lamp", stops, not_for_it)
    out.add("`world/state` happened", "a stop said is in its list", stops, not_listed)
    out.add("the gate's stop, `act/progress`", "what it was at ends within a second of a stop", stops, went_on)
    stop_lines = [(told[-1][0], short(line)) for line, told in settled.items() if told[-1][1].get("kind") == "stop" and line not in {i.removeprefix("wait-") for i in seen}]
    out.add("`call/verdict`, the gate's stop", "a line settled as a stop has stopped it", sum(told[-1][1].get("kind") == "stop" for told in settled.values()), stop_lines)

    # 7. What was heard and said is in the world's list, and as it was.
    differs = []
    both = 0
    for line, told in settled.items():
        entry = listed.get(line)
        if entry:
            both += 1
            called = entry.get("judged") or (entry.get("heard") or {}).get("called") or {}
            if bool(called.get("open")) != bool(told[-1][1]["called"]["open"]):
                differs.append((told[-1][0], f"{short(line)} · settled {'yes' if told[-1][1]['called']['open'] else 'no'}, the list says {'yes' if called.get('open') else 'no'}"))
    out.add("`world/state` happened", "a line is for the lamp exactly if it was settled so", both, differs)
    sounded = [ask for ask in ended_at if acts[ask][0][1]["kind"] == "speech" and (acts[ask][-1][1].get("heard") or 0) > 0]
    out.add("`world/state` happened", "words that were heard are in its list", len(sounded), [(ended_at[a], short(a)) for a in sounded if a not in spoken_of and ended_at[a] < last - 30])

    # 8. The mind's decisions against what was heard.
    decided = collections.OrderedDict()
    for at, one in by["mind/decision"]:
        decided.setdefault(one["id"], []).append((at, one))
    whole = answers = 0
    unsaid, never_over = [], []
    for name, told in decided.items():
        at, one = told[-1]
        mine = [ask for ask in acts if str(ask).startswith(name + "-s")]
        heard = sum(acts[a][-1][1].get("heard") or 0 for a in mine)
        if one.get("over") == "whole":
            whole += 1
            if mine and not heard:
                unsaid.append((at, f"{short(name)} · over whole, and nothing was heard"))
        if one["cause"] == "line" and one.get("said"):
            answers += 1
            if not one.get("over") and at < last - 60:
                never_over.append((at, f"{short(name)} · acts {', '.join(str(a.get('what') or a.get('tool') or a.get('name')) for a in one.get('acts') or []) or 'none'}"))
    out.add("`mind/decision`", "an answer that is over `whole` was heard", whole, unsaid)
    out.add("`mind/decision`", "an answer that was said is told as over", answers, never_over)

    # 9. Shut senses hear nothing; a person's stop, call or line named elsewhere exists.
    shut, wrong, looked = None, [], 0
    for topic, at, one in rows:
        if topic == "gate/senses":
            shut = None if one.get("open") else (shut or at)
        elif topic == "hearing/turn" and shut:
            looked += 1
            if at > shut + 1.5 and one["state"] == "speaking":
                wrong.append((at, short(one["line"])))
    out.add("`gate/senses`, `hearing/turn`", "with the senses shut nobody is heard", looked, list({what: (at, what) for at, what in reversed(wrong)}.values()))
    known = set(turns) | set(settled) | set(finals)
    asked = [(told[0][0], told[0][1]) for told in acts.values() if str(told[0][1].get("asked_by") or "").startswith("line")]
    out.add("`act/progress` asked_by", "the line it names was heard", len(asked), [(at, f"{short(one['asked_by'])} · {one['what']}") for at, one in asked if one["asked_by"] not in known and at > first + 120])
    # A stop is an ask too: it has none of the acts' ends, and is known by its request.
    ids = set(acts) | {one.get("id") for _, one in by["act/request"]}
    refs = [(told[-1][0], told[-1][1]) for told in acts.values() if told[-1][1].get("by_ask")]
    out.add("`act/progress` by_ask", "the ask that took its turn exists", len(refs), [(at, f"{short(one['by_ask'])} · took {one['what']}") for at, one in refs if one["by_ask"] not in ids and at > first + 120])
    print(f"{clock(first)} to {clock(last)}, " + ", ".join(f"{topic} {len(told)}" for topic, told in sorted(by.items())) + "\n")
    missing = sorted(WANTED - {topic for topic, told in by.items() if told} - {"chat/said", "voice/said"} - ({"gate/stop"} if by["act/request"] else set()))
    if missing:
        print("not in this recording, so what hangs on it says nothing: " + ", ".join(missing) + "\n")
    out.told()
    return out


if __name__ == "__main__":
    given = sys.argv[1:]
    options = {given[i]: given[i + 1] for i in range(len(given) - 1) if given[i].startswith("--")}
    names = [x for i, x in enumerate(given) if not x.startswith("--") and (i == 0 or not given[i - 1].startswith("--"))]
    if not names:
        sys.exit(__doc__)
    rows = read(names[0], options.get("--from", "00:00"), options.get("--to", "23:59"))
    judge(rows, int(options.get("--show", 6))) if rows else sys.exit("nothing in that time")
