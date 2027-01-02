"""E23 on #13317: Finn's own skill questions of a stretch, asked again as they were sent. Run ON the lamp, as root; no word leaves it.

    sudo KEY=... URL=... python3 -I replay_finn.py --day 2026-12-31 --from 14:00 --to 14:55 [--repeat 10] [--arm exact|no-parts|both]
    sudo KEY=... URL=... python3 -I replay_finn.py --day 2026-12-31 --at 14:09:14 [--at ...] [--before 2] [--repeat 5] [--arm both]
    sudo KEY=... URL=... python3 -I replay_finn.py --day 2026-12-31 --at ... --before 2 --fitting unwell --fitting late --arm greedy:5,live:2
    sudo KEY=... URL=... python3 -I replay_finn.py --day 2027-01-02 --at ... --heat shoulder:57:69 --arm heat-old:5,heat-new:5

With `--at` (the time of a journal line "the skill NAME fits this moment"; more than one may be given) it takes, for each, the question
whose answer came at that second or just before it, and the BEFORE questions asked before that one. FROM and TO, HH:MM or HH:MM:SS,
narrow either way.

It reads the day's record (`/var/lib/pai-memory/Record/day.*.jsonl`, gzip, `docs/memory.md` "The day's record"). It takes each
question whether a skill fits (an `asked` row of cause `skills`, round 1) written by the wall clock between FROM and TO, rebuilds its
messages as sent (each named part from its `part` row), and asks the model REPEAT times with `reasoning_effort: low`, as
`route::thinking_first` does. The model is the row's own (`facts.model`), or MODEL. KEY and URL are the lamp's relay key and the
`pai-thought` base: neither is printed.

Arms: `exact` as sent. `no-parts` is the same question, with every "Last run ..., PARTS." told as "Last run ...." and every
" Of its last run: ...." left out: whether its own run's parts are what bring a skill back. Neither sends a temperature, so the
relay's own is used. `live` is the question as sent with the product's temperature until #13317 (0.3) and the answer's bound
(`max_tokens` 5,000, `Ask::of`); `greedy` the same at temperature 0 (a trial, not the product), and `seed` at 0 with a fixed `seed`.
`--arm` takes one, `both` (exact and no-parts), or a list with each arm's own count: `greedy:5,live:2`.

`--fitting unwell` adds, from the whole record, questions where a skill does fit: a part of the lamp told as "Not working in you
now" with `not-feeling-well` offered and never done in its list. `--fitting late` adds questions asked from LATE_FROM (21:00) to
04:00 with somebody here and `wind-down` offered and never done in its list. At most FITTING_MAX (3) of each, 10 minutes apart at
least, newest first. Their lines say `fit=unwell` or `fit=late`; the rest say `fit=-`. A question of another day than DAY is
told with its day. `--most N` asks only the first N questions chosen. Rows without an id, a time, or messages (unless withheld) are
left out.

`--dump --asked HH:MM:SS` (more than once) asks nothing and needs no KEY: for each question asked in that second it prints the
codes of what it was told (`codes`), then what changed from the question before it in the list (`+` new, `-` gone). Words that
may be a person's (the day's page, what was said, the skills' own sentences, any line it doesn't know) are shown only as the first
8 hex of their sha256.

`after` is `live` asked with the question as the code after #13317 words it (`fits::parts_told`): "No part of you is told as not
working now." (with each part that works but not as it should named beside it, with the first clause of its own words) before "Just now", where the world it was worded from (its `facts` row) knows the health and no part is down. Its row says
`after=told`, `after=same` (the new code would add nothing), or skips it (`after=unknown`: no world, or no place for the line).
`words` is `after` with each change of health among what happened ("health (warn:seen)", the world's code) told as
`fits::health_told` tells it after #13317 ("health: working in you, but not as it should: seen"). Its row says `health=worded`, or
`health=none` where the question had none.
Without `--dump`, `--asked` takes the questions asked in those seconds as well.

`heat-old` and `heat-new` (E23's third cause, Alex 2 Jan) are `words` with the body's warm joint told in the moment, as the
body words it (`body/src/bus_out.rs` `health`): the moment's own warm line, or, with `--heat JOINT:READING:STOP`
(`shoulder:57:69`), one added as "Working in you, but not as it should: body, for 4 min: ...". `heat-old` tells it as
before ("shoulder is warm: it reads 57, and the body stops at 69") with every change of health among what happened kept.
`heat-new` tells it as the code after the fix does ("..., it still moves, and it only stops moving at 69"), and leaves out
each change of health at the same level `warn` as the one before it (`world/changes.rs` `health_news`). Their rows say
`heat=real`, `heat=added` or `heat=none` (not asked).

Each arm's last line gives how many questions got one answer every time (`same`), how many answers the bound cut (`cut`) and the
seconds an answer took (`s p50`, `s max`).

It prints, for each question, only codes and counts: its time, the skill its first answer named (a name of the list it was offered,
`none` or `other`), whether its list told how a run's parts went (`parts`), and how often each name came back in each arm. No words of
the record, of the question or of an answer are printed or written."""
import argparse, collections, datetime, difflib, glob, gzip, hashlib, http.client, json, os, re, statistics, sys, time, urllib.error, urllib.request, zlib

RECORD = "/var/lib/pai-memory/Record"
# The base's words for how a run's parts went (`thought/src/fits.rs` `opening`).
LAST_RUN = re.compile(r"(Last run [^,.\n]+), [^.\n]*\.")
OF_LAST = re.compile(r" Of its last run: [^.\n]*\.")
OFFERED = re.compile(r"(?m)^- ([a-z0-9][a-z0-9_-]*): ")
# The body's fields of each arm besides the model, the messages and `stream`. `live` is the product's; `greedy` and `seed` are trials.
ARMS = {
    "exact": {"reasoning_effort": "low"},
    "no-parts": {"reasoning_effort": "low"},
    "live": {"reasoning_effort": "low", "temperature": 0.3, "max_tokens": 5000},
    "greedy": {"reasoning_effort": "low", "temperature": 0, "max_tokens": 5000},
    "seed": {"reasoning_effort": "low", "temperature": 0, "seed": 13317, "max_tokens": 5000},
    "after": {"reasoning_effort": "low", "temperature": 0.3, "max_tokens": 5000},
    "words": {"reasoning_effort": "low", "temperature": 0.3, "max_tokens": 5000},
    "heat-old": {"reasoning_effort": "low", "temperature": 0.3, "max_tokens": 5000},
    "heat-new": {"reasoning_effort": "low", "temperature": 0.3, "max_tokens": 5000},
}
# What `fits::parts_told` adds, before "Just now" (`Stream::fits`).
NONE_DOWN = "No part of you is told as not working now"
JUST_NOW = "\nJust now, oldest first:\n"


def own_words(says):
    """A part's first clause as it says it, as `fits::own_words` reads it; None where empty or over 64 bytes."""
    clause = re.split(r"[:;]", says or "", maxsplit=1)[0].split(". ", 1)[0].strip()
    return clause if clause and len(clause.encode()) <= 64 else None


def told(one):
    """A part beside the line, as `fits::parts_told` tells it."""
    said = own_words(one.get("says"))
    return f"{one.get('part')}: {said}" if said else f"{one.get('part')}"


def patched(messages, world):
    """The question as the code after #13317 words it, from the world it was worded from; None where that can't be told."""
    if not isinstance(world, dict):
        return None
    lamp = world.get("self") or {}
    health = lamp.get("health")
    well = isinstance(health, str) and (health == "ok" or health.startswith("warn"))
    if not well or any((one or {}).get("level") != "warn" for one in lamp.get("unwell") or []):
        return messages
    moment = messages[-1]["content"]
    if isinstance(moment, str) and NONE_DOWN in moment:
        return messages
    at = moment.find(JUST_NOW) if isinstance(moment, str) else -1
    if at < 0:
        return None
    slow = [told(one or {}) for one in lamp.get("unwell") or []]
    line = f"{NONE_DOWN} ({'; '.join(slow)}).\n" if slow else f"{NONE_DOWN}.\n"
    return [*messages[:-1], dict(messages[-1], content=moment[: at + 1] + line + moment[at + 1 :])]
# A change of health as the base tells it (`thought/src/main.rs` `event_told`): the world's code in brackets.
HEALTH = re.compile(r"\bhealth \(((ok|warn|error|stale)(?::([a-z0-9_-]+))?)\)")


def health_told(found):
    """The change as `fits::health_told` tells it after #13317."""
    level, part = found[2], found[3]
    told = {"ok": NONE_DOWN[0].lower() + NONE_DOWN[1:]}.get(level) or (
        (f"working in you, but not as it should: {part}" if part else "a part of you is working, but not as it should")
        if level == "warn" else (f"not working in you now: {part}" if part else "a part of you is not working now"))
    return f"health: {told}"


def worded(messages):
    """MESSAGES with each change of health told in words, as the code after #13317 tells it."""
    return [dict(one, content=HEALTH.sub(health_told, one["content"])) if isinstance(one.get("content"), str) else one
            for one in messages]


# The body's warm joint, in its words before and after E23's fix (`body/src/bus_out.rs` `health`).
WARM_OLD = re.compile(r"([a-z_]+) is warm: it reads (\d+), and the body stops at (\d+)")
WARM_NEW = re.compile(r"([a-z_]+) is warm: it reads (\d+), it still moves, and it only stops moving at (\d+)")
OLD_WORDS = r"\1 is warm: it reads \2, and the body stops at \3"
NEW_WORDS = r"\1 is warm: it reads \2, it still moves, and it only stops moving at \3"
SLOW = "\nWorking in you, but not as it should: "
# A change of health among what happened, as `fits::health_told` tells it.
HEALTH_WORDS = re.compile(r"(?m)^(.*?)health: (working in you, but not as it should|a part of you is working, but not as it should"
                          r"|not working in you now|a part of you is not working now|no part of you is told as not working now)\b.*$")


def heated(messages, heat, new):
    """MESSAGES with the body's warm joint told in the moment in the old or the new words: its own line, else HEAT
    (joint, reading, stop) added; None where there is neither. NEW also leaves out each change of health at `warn` after
    one at `warn` (`health_news`). The second value says `real` or `added`."""
    moment = messages[-1]["content"]
    if not isinstance(moment, str):
        return None, "none"
    if WARM_OLD.search(moment) or WARM_NEW.search(moment):
        how = "real"
    elif heat:
        line = "body, for 4 min: {} is warm: it reads {}, and the body stops at {}".format(*heat)
        if SLOW in "\n" + moment:
            at = ("\n" + moment).index(SLOW) + len(SLOW) - 1
            end = moment.index(".\n", at) if ".\n" in moment[at:] else len(moment)
            moment = moment[:end] + "; " + line + moment[end:]
        elif JUST_NOW in moment:
            at = moment.find(JUST_NOW)
            moment = moment[: at + 1] + SLOW.lstrip("\n") + line + ".\n" + moment[at + 1:]
        else:
            return None, "none"
        how = "added"
    else:
        return None, "none"
    moment = WARM_NEW.sub(OLD_WORDS, moment)
    if new:
        moment = WARM_OLD.sub(NEW_WORDS, moment)
        kept, level = [], None
        for line in moment.split("\n"):
            found = HEALTH_WORDS.match(line)
            now = found and ("warn" if "working in you, but" in found[2] or "working, but" in found[2] else found[2])
            if found and now == "warn" and level == "warn":
                continue
            level = now or level
            kept.append(line)
        moment = "\n".join(kept)
    return [*messages[:-1], dict(messages[-1], content=moment)], how


# A part told as down (`pai_mind::now::Now::words`), and somebody here.
DOWN = "\nNot working in you now: "
HERE = re.compile(r"\nSomeone (is here with you now|has been here with you for)")
# Which skill fits such a moment.
FITTING = {"unwell": "not-feeling-well", "late": "wind-down"}


def never_done(system, name):
    """Whether the skill NAME is offered in SYSTEM with no run of it told."""
    line = re.search(rf"(?m)^- {re.escape(name)}: .*$", system)
    return bool(line) and not re.search(r"Last run |You last did it |You last asked to start it ", line[0])


def sha(text):
    return hashlib.sha256(str(text).encode()).hexdigest()[:8]


# Lines of the moment that are the lamp's own words about itself, the room and the time, by how they begin
# (`pai_mind::now::Now::words`, `thought::stream` `of_the_desk`, `fits`): shown as they are, but for what a part says.
OWN = ("It is ", "Someone is here with you now", "Someone has been here with you for", "Someone has been sitting at the desk for",
       "Someone has just stood up", "Nobody else is in view", "Without your body", "Your last move", "You have been set up",
       "An update is", "CO₂:", "PM2.5:", "The most recent of these was", "Someone has sat for", "Now:")
UNWELL = re.compile(r"^(Not working in you now|Working in you, but not as it should): (.*)\.$")
SAYS = re.compile(r"^[A-Za-z0-9 _.,;()/%+=:-]{0,120}$")
PIECES = (("last", r" You last did it ([^.]*)\."), ("last", r" You last asked to start it ([^.]*)\."),
          ("last", r" Last run ([^,.]*), ([^.]*)\."), ("oflast", r" Of its last run: ([^.]*)\."), ("now", r" Now: (.*?\(met\))\."))


def codes(messages):
    """What the question was told, as codes: no word that may be a person's is shown."""
    system, moment = messages[0]["content"] or "", messages[-1]["content"] or ""
    if not isinstance(system, str) or not isinstance(moment, str):
        return ["not text"]
    out = []
    lines = system.split("\n")
    skills = [n for n, line in enumerate(lines) if OFFERED.match(line)]
    if skills:
        out.append(f"opening {sha(chr(10).join(lines[:skills[0]]))} page {sha(chr(10).join(lines[skills[-1] + 1:]))}")
    for n in skills:
        name = OFFERED.match(lines[n])[1]
        rest, told = lines[n][OFFERED.match(lines[n]).end():], []
        for key, pattern in PIECES:
            for found in re.finditer(pattern, rest):
                told.append(f"{key}=" + " | ".join(found.groups()))
            rest = re.sub(pattern, "", rest)
        out.append(f"skill {name}: when {sha(rest)} " + " ".join(told))
    before, _, now = moment.rpartition("\nNow:\n") if "\nNow:\n" in moment else ("", "", moment)
    out.append(f"before now: {len(before.splitlines())} lines {sha(before)}; day so far: "
               f"{len(before.partition('Your day so far, oldest first:')[2].strip().splitlines())} lines")
    for line in now.splitlines():
        line = line.strip()
        if not line:
            continue
        unwell = UNWELL.match(line)
        if unwell:
            for one in unwell[2].split("; "):
                part, _, says = one.partition(": ")
                out.append(f"{unwell[1]}: {part}" + (f": {says if SAYS.match(says) else sha(says)}" if says else ""))
        elif line.startswith(OWN):
            out.append(line)
        else:
            out.append(f"? {sha(line)}")
    return out


def whole(one, parts):
    """The question's messages as sent, each named part in place; None where a part is missing."""
    messages = []
    for message in one["words"].get("messages", []):
        content = message.get("content")
        if isinstance(content, dict) and "part" in content:
            content = parts.get(content["part"])
            if content is None:
                return None
        messages.append({"role": message.get("role"), "content": content})
    return messages


def fits_as(kind, one, parts, late_from):
    """Whether the question ONE is a moment the skill of KIND fits."""
    messages = whole(one, parts) if not one.get("withheld") else None
    if not messages or len(messages) < 2:
        return False
    system, moment = messages[0]["content"] or "", messages[-1]["content"] or ""
    if not isinstance(system, str) or not isinstance(moment, str) or not never_done(system, FITTING[kind]):
        return False
    if kind == "unwell":
        return DOWN in "\n" + moment
    at = datetime.datetime.fromtimestamp(one["at_ms"] / 1000)
    late = (at.hour, at.minute) >= late_from or at.hour < 4
    return late and bool(HERE.search("\n" + moment))


def rows(path):
    """Each whole row of a file; one still being written, or cut, ends where it does."""
    raw = open(path, "rb").read()
    text = zlib.decompressobj(16 + zlib.MAX_WBITS).decompress(raw)
    for line in text.split(b"\n"):
        try:
            yield json.loads(line)
        except ValueError:
            continue


def named(answer, names):
    """The skill an answer names, as `fits.rs` `named` reads it: its first word; `none`, or `other` for a name it wasn't offered."""
    word = re.match(r"[^A-Za-z0-9]*([A-Za-z0-9_-]*)", answer or "")[1]
    if word.lower() == "none":
        return "none"
    return word if word in names else "other"


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--day", required=True, help="the lamp's local day, YYYY-MM-DD")
    p.add_argument("--from", dest="since", help="HH:MM or HH:MM:SS, local")
    p.add_argument("--to", dest="until", help="HH:MM or HH:MM:SS, local")
    p.add_argument("--at", action="append", default=[], help="HH:MM:SS, local: a pick's journal time; may be given more than once")
    p.add_argument("--before", type=int, default=0, help="with --at: this many questions before each one taken")
    p.add_argument("--repeat", type=int, default=10)
    p.add_argument("--arm", default="both", help="exact, no-parts, both, live, greedy, seed, or a list with counts: greedy:5,live:2")
    p.add_argument("--fitting", action="append", default=[], choices=sorted(FITTING), help="add moments where a skill fits; may be given twice")
    p.add_argument("--fitting-max", type=int, default=3)
    p.add_argument("--late-from", default="21:00", help="HH:MM, local, 12:00 or later: where --fitting late begins")
    p.add_argument("--most", type=int, help="ask only the first N questions chosen (0 or more)")
    p.add_argument("--dump", action="store_true", help="ask nothing: print the codes of each --asked question")
    p.add_argument("--asked", action="append", default=[], help="HH:MM:SS, local: a question asked in that second; may be given more than once")
    p.add_argument("--heat", help="JOINT:READING:STOP (shoulder:57:69): for heat-old and heat-new, a warm joint added where the moment has none")
    p.add_argument("--record", default=RECORD)
    args = p.parse_args()
    key, url = os.environ.get("KEY"), os.environ.get("URL")
    if args.dump:
        args.at, args.fitting, args.since, args.until = [], [], None, None
        if not args.asked:
            sys.exit("--dump takes --asked")
    elif not key or not url:
        sys.exit("KEY and URL must be set (the lamp's relay key and the pai-thought base); neither is printed")
    def at(hhmm):
        for form in ("%H:%M:%S", "%H:%M"):
            try:
                return int(datetime.datetime.strptime(f"{args.day} {hhmm}", f"%Y-%m-%d {form}").timestamp() * 1000)
            except ValueError:
                pass
        sys.exit(f"not a time, HH:MM or HH:MM:SS: {hhmm}")

    if not (args.at or (args.since and args.until) or args.fitting or args.dump or args.asked):
        sys.exit("give --at, --fitting, or --from and --to")
    arms = {}
    for one in (("exact", "no-parts") if args.arm == "both" else args.arm.split(",")):
        name, _, n = one.partition(":")
        if name not in ARMS or name in arms or (n and not n.isdigit()):
            sys.exit(f"not an arm: {one}")
        arms[name] = int(n) if n else args.repeat
    if args.most is not None and args.most < 0:
        sys.exit("--most is 0 or more")
    heat = tuple(args.heat.split(":")) if args.heat else None
    if heat and (len(heat) != 3 or not re.fullmatch(r"[a-z_]+", heat[0]) or not all(n.isdigit() for n in heat[1:])):
        sys.exit("--heat is JOINT:READING:STOP, shoulder:57:69")
    late_from = (tuple(int(n) for n in args.late_from.split(":")) + (0,))[:2]
    if late_from < (12, 0):
        sys.exit("--late-from is 12:00 or later")
    since = at(args.since) if args.since else 0
    until = at(args.until) + (999 if args.until.count(":") == 2 else 59_999) if args.until else 1 << 62

    parts, asks, every, worlds = {}, [], [], {}
    for path in sorted(glob.glob(os.path.join(args.record, "day.*.jsonl"))):
        for row in rows(path):
            if row.get("what") == "part":
                parts[row.get("is")] = row.get("text")
            elif (row.get("what") == "facts" and {"after", "words", "heat-old", "heat-new"} & {one.partition(":")[0] for one in args.arm.split(",")} and str(row.get("id", "")).endswith("-fits")
                  and row["id"] not in worlds):
                # Only what the new line goes by: a world a step, kept whole for each, is too much for the lamp.
                world = (row.get("words") or {}).get("world")
                lamp = (world.get("self") or {}) if isinstance(world, dict) else {}
                worlds[row["id"]] = {"self": {k: lamp.get(k) for k in ("health", "unwell")}} if isinstance(world, dict) else None
            elif (row.get("what") == "asked" and row.get("facts", {}).get("cause") == "skills"
                  and row.get("facts", {}).get("round") == 1 and row.get("id") and isinstance(row.get("at_ms"), int)
                  and (row.get("withheld") or (row.get("words") or {}).get("messages"))):
                every.append(row)
                if (since <= row.get("at_ms", 0) <= until and (args.at or not args.fitting or args.since)
                        and not args.dump and not args.asked):
                    asks.append(row)
    answers, answered_ms = {}, {}
    ids = {a["id"] for a in every}
    for path in sorted(glob.glob(os.path.join(args.record, "day.*.jsonl"))):
        for row in rows(path):
            if row.get("what") == "answered" and row.get("id") in ids and row["id"] not in answered_ms:
                answered_ms[row["id"]] = row.get("at_ms", 0)
                answers[row["id"]] = (row.get("words") or {}).get("text")
    asks.sort(key=lambda row: row.get("at_ms", 0))
    if args.dump:
        told = []
        for when in args.asked:
            of = [one for one in every if at(when) <= one["at_ms"] <= at(when) + 999]
            if not of:
                print(f"{when}: no question asked in that second", flush=True)
            for one in sorted(of, key=lambda row: row["at_ms"]):
                messages = whole(one, parts) if not one.get("withheld") else None
                said = codes(messages) if messages else [f"not asked ({one.get('withheld') or 'a part is missing'})"]
                system = (messages or [{}])[0].get("content") or ""
                first = named(answers.get(one["id"]), set(OFFERED.findall(system))) if one["id"] in answers else "unknown"
                facts = {k: v for k, v in (one.get("facts") or {}).items() if isinstance(v, (int, float, bool))}
                head = f"== {when} first={first} facts={json.dumps(facts, sort_keys=True)}"
                print(head, *("  " + line for line in said), sep="\n", flush=True)
                if told:
                    print(f"   changed from {told[-1][0]}:")
                    for line in difflib.unified_diff(told[-1][1], said, lineterm="", n=0):
                        if line[:1] in "+-" and not line.startswith(("+++", "---")):
                            print("   " + line)
                told.append((when, said))
        return
    for when in args.asked:
        of = [one for one in every if at(when) <= one["at_ms"] <= at(when) + 999]
        if not of:
            print(f"{when}: no question asked in that second", flush=True)
        asks.extend(sorted(of, key=lambda row: row["at_ms"]))
    if args.at:
        chosen = set()
        for when in args.at:
            # The journal's line comes as the answer is taken: the answer's own time is at that second or a little before.
            by = at(when) + 999
            came = [n for n, one in enumerate(asks) if answered_ms.get(one["id"], 1 << 62) <= by]
            if not came:
                print(f"{when}: no question answered by then", flush=True)
                continue
            last = max(came, key=lambda n: answered_ms[asks[n]["id"]])
            chosen.update(range(max(0, last - args.before), last + 1))
        asks = [asks[n] for n in sorted(chosen)]
    fit = {}
    taken = {one["id"] for one in asks}
    for kind in args.fitting:
        last_ms = None
        for one in sorted(every, key=lambda row: row["at_ms"], reverse=True):
            if sum(1 for k in fit.values() if k == kind) >= args.fitting_max:
                break
            if one["id"] in taken or (last_ms is not None and last_ms - one["at_ms"] < 600_000):
                continue
            if fits_as(kind, one, parts, late_from):
                fit[one["id"]] = kind
                taken.add(one["id"])
                last_ms = one["at_ms"]
                asks.append(one)
        print(f"{sum(1 for k in fit.values() if k == kind)} questions where {FITTING[kind]} fits ({kind}) chosen", flush=True)
    asks = asks[: args.most]
    print(f"{len(asks)} questions whether a skill fits chosen", flush=True)

    failed = []

    def ask(messages, model, arm):
        body = {"model": os.environ.get("MODEL", model), "stream": False, **ARMS[arm], "messages": messages}
        request = urllib.request.Request(url.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + key, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        began = time.monotonic()
        try:
            with urllib.request.urlopen(request, timeout=300) as response:
                choice = json.load(response)["choices"][0]
            said = (choice["message"].get("content") or "").strip()
            seconds[arm].append(time.monotonic() - began)
            cut[arm] += choice.get("finish_reason") == "length"
            return said
        # A dropped connection (`http.client.RemoteDisconnected`), a refusal, a timeout or an answer of another shape is one
        # failed call: two end the run (Fifth, 1 Jan 08:35: one raised past this and ended it at its first call).
        except (OSError, http.client.HTTPException, ValueError, KeyError, IndexError, TypeError, AttributeError) as why:
            failed.append(type(why).__name__)
            print(f"call failed: {type(why).__name__}", flush=True)
            if len(failed) > 1:
                sys.exit("ended: two calls failed")
            return None

    totals = {arm: collections.Counter() for arm in arms}
    same, ran = collections.Counter(), collections.Counter()
    seconds = {arm: [] for arm in arms}
    cut = collections.Counter()
    for one in asks:
        when = datetime.datetime.fromtimestamp(one["at_ms"] / 1000)
        when = f"{when:%H:%M:%S}" if f"{when:%Y-%m-%d}" == args.day else f"{when:%m-%d %H:%M:%S}"
        if one.get("withheld"):
            print(f"{when} withheld ({one['withheld']}): not asked", flush=True)
            continue
        messages = whole(one, parts)
        if messages is None:
            print(f"{when} a part is missing: not asked", flush=True)
            continue
        system = messages[0]["content"] if messages else ""
        names = set(OFFERED.findall(system))
        told_parts = bool(LAST_RUN.search(system) or OF_LAST.search(system))
        first = named(answers.get(one["id"]), names) if one["id"] in answers else "unknown"
        line = [when, f"fit={fit.get(one['id'], '-')}", f"first={first}", f"parts={'yes' if told_parts else 'no'}", f"offered={len(names)}"]
        both = bool({"after", "words", "heat-old", "heat-new"} & set(arms))
        after = patched(messages, worlds.get(one["id"])) if both else messages
        if both:
            line.append("after=" + ("unknown" if after is None else "same" if after is messages else "told"))
        if "words" in arms and after is not None:
            line.append("health=" + ("worded" if worded(after) != after else "none"))
        hot = {}
        for arm in ("heat-old", "heat-new"):
            if arm in arms and after is not None:
                hot[arm], how = heated(worded(after), heat, arm == "heat-new")
        if hot:
            line.append(f"heat={how}")
        for arm, repeat in arms.items():
            sent = messages
            if arm in ("after", "words"):
                if after is None:
                    continue
                sent = after if arm == "after" else worded(after)
            if arm in ("heat-old", "heat-new"):
                sent = hot.get(arm)
                if sent is None:
                    continue
            if arm == "no-parts":
                sent = [dict(messages[0], content=OF_LAST.sub("", LAST_RUN.sub(r"\1.", system))), *messages[1:]]
            came = collections.Counter()
            for _ in range(repeat):
                said = ask(sent, one.get("facts", {}).get("model", ""), arm)
                if said is not None:
                    came[named(said, names)] += 1
            totals[arm].update(came)
            same[arm] += len(came) == 1 and sum(came.values()) == repeat
            ran[arm] += 1
            line.append(f"{arm}: " + ", ".join(f"{name} {n}" for name, n in came.most_common()))
        print(" | ".join(line), flush=True)
    for arm in arms:
        took = seconds[arm] or [0]
        print(f"all, {arm}: " + ", ".join(f"{name} {n}" for name, n in totals[arm].most_common())
              + f" | same {same[arm]} of {ran[arm]} | cut {cut[arm]} | s p50 {statistics.median(took):.1f} s max {max(took):.1f}")


if __name__ == "__main__":
    main()
