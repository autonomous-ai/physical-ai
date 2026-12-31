#!/usr/bin/env python3
"""Does `world/state` say what its sources said? A record of the bus, no model, nothing decided.

    python3 -B -I same_as_the_source.py [--day YYYY-MM-DD --from HH:MM --to HH:MM] [--program PAI_WORLD] REC...
    python3 -B -I same_as_the_source.py --find [--of TOPIC,...] [--day ... ] REC...
    python3 -B -I same_as_the_source.py --test [--program PAI_WORLD]

REC: `pai-bus record-all`, plain, .gz or .xz, in the order it was recorded. Several files are taken as one record, by when each line was received: a day's parts, or a file for each topic.
- **As it is:** each line of `facts.tsv` is a field of a topic and where `world/state` has it. How often the source's word changed, how often the world followed before the next change, how late (by both headers' own times), and what it never said. `a[].b` is any entry of a list, a `-` a fact the world lacks.
  A source silent for longer than it declared its word to last: how long the world went on telling it, unless it names the topic in `signals.now.silent`.
- **`--program`:** the same through that build of `pai-world` (`replay --whole`), asked anew right after each change. That shows whether it has the fact, not how soon it says so: how late is a live record's to say.
- **`pai-world` began anew in the record** (its `boot` turned): which entries of `happened` are missing after it and weren't taken back or forgotten, which stand there twice under two numbers, whether the count went back.
- **`--find`:** for each field of each topic, where in `world/state` its value stands within 1.5 s, and in how many of its changes. For whoever moves a reader to `world/state`: a field found nowhere is one it lacks. Few different values can agree by chance, so their number stands beside it.
Names of topics and fields and counts alone are printed: no value, no word, no clock time.
"""
import argparse, base64, collections, datetime, gzip, heapq, json, lzma, pathlib, re, subprocess, sys, tempfile  # noqa: E401

ICT = datetime.timezone(datetime.timedelta(hours=7))
HERE = pathlib.Path(__file__).parent
NAMED, WHEN = re.compile(r'"topic": ?"([^"\\]+)"'), re.compile(r'"at_unix_ms": ?(\d+)')
WORLD, SAID_BY = "world/state", "lamp_world"
LARGE = ("camera/", "mic", "speaker", "world/", "diagnostics", "expression/body")     # sound, pictures, the world's own, and what no reader takes as a fact
FOUND_US, STEP_US, SECOND = 1_500_000, 20_000, 1_000_000
STEPS_US = {"body/joint_states": SECOND}         # told fifty times a second
PLAIN = re.compile(r"[a-z][a-z_]{0,40}(\d[a-z_]{0,20})?$")       # a field's name; one with more digits may be somebody's or something's


def opened(path):
    name = str(path)
    return (lzma.open if name.endswith(".xz") else gzip.open if name.endswith(".gz") else open)(path, "rt", errors="replace")


def lines(paths, window, wanted):
    """The record's lines of the topics `wanted`, and those that aren't of a topic's message. Several files, a day's parts or one for each topic, become one in the order it was received in."""
    def of(path):
        at_us = 0
        with opened(path) as rows:
            for row in rows:
                topic, when = NAMED.search(row, 0, 800), WHEN.search(row, 0, 800)
                if topic and not wanted(topic[1]) or when and window and not window[0] <= int(when[1]) < window[1]:
                    continue
                if row.strip():
                    one = json.loads(row)
                    # What has no time of its own stays behind the line before it.
                    at_us = one.get("recv_us", at_us) if "recording" not in one else 0
                    yield at_us, one
    made = None
    for _, one in heapq.merge(*map(of, paths), key=lambda row: row[0]):
        if "recording" in one:
            if made and one["recording"].get("boot") != made.get("boot"):
                sys.exit("No count: the lamp began anew between these files. One start at a time, please.")
            if made:
                continue
            made = one["recording"]
        yield one


def body(one):
    if "payload_b64" not in one or one["header"].get("enc", "json") != "json":
        return None
    return json.loads(base64.b64decode(one["payload_b64"]))


def held(state, path, value, off):
    """Whether the world has the value at `a.b`, or in any entry of a list at `a[].b`."""
    before, listed, behind = path.partition("[].")
    if listed:
        return value is None or any(same(value, at(one, behind), off) for one in at(state, before) or [])
    return same(value, at(state, path), off)


def at(value, path):
    """The value at `a.b`, None where there's none; `*` is the whole message."""
    for name in [] if path == "*" else path.split("."):
        value = value.get(name) if isinstance(value, dict) else None
    return value


def same(one, other, off):
    if isinstance(one, bool) or isinstance(other, bool):
        return bool(one) == bool(other) if one is None or other is None else one == other
    if isinstance(one, (int, float)) and isinstance(other, (int, float)):
        return abs(one - other) <= off
    if isinstance(one, list) and isinstance(other, list):
        return len(one) == len(other) and all(same(a, b, off) for a, b in zip(one, other))
    return one == other


def facts(text):
    rows = [line.split("\t") for line in text.splitlines() if line and not line.startswith("#")]
    return [(row[0], row[1], row[2], float(row[3]) if len(row) > 3 else 0.0) for row in rows]


class Fact:
    """One field and its place in the world, followed through the record."""
    def __init__(self, topic, field, path, off):
        self.topic, self.field, self.path, self.off = topic, field, path, off
        self.now, self.since, self.open, self.heard = None, None, False, None
        self.changes, self.late, self.never, self.stale, self.known, self.agrees, self.yes = 0, [], [], 0, False, None, 0

    def said(self, value, when):
        self.heard = when
        if self.known and same(self.now, value, self.off):
            return False
        if self.open:
            self.never.append(when - self.since)
            self.yes += self.now is True
        # The first word stood before the record began, perhaps: it is no change.
        self.open, self.changes = self.known, self.changes + self.known
        self.known, self.now, self.since = True, value, when
        return True

    def world(self, state, when, lasts):
        if not self.known or self.path == "-" or when < self.since:
            return
        if not self.changes and self.now not in (None, [], {}):
            self.agrees = held(state, self.path, self.now, self.off)
        if self.open and held(state, self.path, self.now, self.off):
            self.late.append(when - self.since)
            self.open = False
        # A list of what was says when each was: it isn't of now.
        silent = at(state, "signals.now.silent") or []
        if lasts and when - self.heard > lasts and "[]" not in self.path and at(state, self.path) not in (None, False, [], {}) and self.topic not in silent:
            self.stale = max(self.stale, when - self.heard - lasts)


def anew(before, after):
    """What a `pai-world` that began anew lost of the list: (missing, twice, whether the count went back, forgotten meanwhile)."""
    old, new = before.get("happened") or {}, after.get("happened") or {}
    has = {one["n"]: one for one in new.get("entries") or []}
    taken = set(new.get("taken_back") or [])
    forgot = new.get("forgot_us") != old.get("forgot_us")
    missing = [one for one in old.get("entries") or [] if one["n"] not in has and one["n"] not in taken]
    what = lambda one: (one["kind"], one.get("ref"), one["since_us"], one["at_us"])  # noqa: E731
    were = {what(one): one["n"] for one in old.get("entries") or []}
    twice = [n for n, one in has.items() if were.get(what(one), n) != n]
    return len(missing), len(twice), new.get("n", 0) < old.get("n", 0), forgot


def follow(rows, known):
    lasts, starts, last, boot, moments, newest = {}, [], None, None, 0, 0
    by_topic = collections.defaultdict(list)
    for fact in known:
        by_topic[fact.topic].append(fact)
    for one in rows:
        if "declaration" in one:
            lasts[one["topic"]] = (one["declaration"].get("lifespan_ms") or 0) * 1000
        if "header" not in one:
            continue
        head, said = one["header"], body(one)
        if said is None:
            continue
        if head["topic"] == WORLD:
            if head["source"] != SAID_BY:
                continue
            moments += 1
            if boot not in (None, head.get("boot")) and last:
                starts.append(anew(last, said))
            boot, last = head.get("boot"), said
            for fact in known:
                fact.world(said, head["at_us"], lasts.get(fact.topic))
        else:
            for fact in by_topic[head["topic"]]:
                fact.said(at(said, fact.field), head["at_us"])
        if head["topic"] == WORLD:
            newest = head["at_us"]
    if not moments:
        sys.exit("NOTHING READ: no world/state in that stretch")
    for fact in known:
        # The world has spoken since, and not of this.
        if fact.open and fact.path != "-" and newest > fact.since:
            fact.never.append(newest - fact.since)
            fact.yes += fact.now is True
    return moments, starts


def asked_anew(rows, known, program, folder):
    """The record through a build of `pai-world`, asked right after each change and once a second."""
    recording, out = pathlib.Path(folder) / "rec.jsonl", pathlib.Path(folder) / "told"
    watch = {topic: {"fields": [fact.field for fact in known if fact.topic == topic], "values": None, "asked": 0} for topic in {fact.topic for fact in known if fact.path != "-"}}
    kept, told, seq, quiet, begun = [], 0, 0, False, False

    def ask(header, n):
        nonlocal seq
        seq += 1
        made = {"topic": WORLD, "type": "pai_msgs/WorldState", "v": 1, "kind": "latest", "enc": "json", "source": SAID_BY, "boot": "0" * 16, "seq": seq, "at_us": header["at_us"] + 1, "at_unix_ms": header["at_unix_ms"]}
        return {"n": n, "recv_us": max(n_us, header["at_us"] + 1), "header": made, "payload_b64": base64.b64encode(json.dumps({"quiet_hours": quiet}).encode()).decode()}
    with open(recording, "w") as made:
        for one in rows:
            head = one.get("header")
            if one.get("recording"):
                if begun:
                    sys.exit("No count: two recordings, or the lamp began anew. One at a time, please.")
                begun = True
            if head and head["topic"] == WORLD:
                quiet = (body(one) or {}).get("quiet_hours", quiet)
                continue
            made.write(json.dumps(one) + "\n")
            if not head:
                kept += [one] if "declaration" in one else []
                continue
            n_us, now = one.get("recv_us", head["at_us"]), head["at_us"]
            turned = False
            if head["topic"] in watch:
                said, seen = body(one), watch[head["topic"]]
                values = [at(said, field) for field in seen["fields"]]
                # Of many changes within a moment the last ones count: what isn't asked after isn't judged either.
                if values != seen["values"] and now - seen["asked"] >= STEPS_US.get(head["topic"], STEP_US):
                    seen["values"], seen["asked"], turned = values, now, True
                if turned or values == seen["values"]:
                    kept.append(one)
            late = now - told >= SECOND
            if turned or late:
                made.write(json.dumps(ask(head, one["n"])) + "\n")
                told = now
    run = subprocess.Popen([program, "replay", str(recording), "--whole"], stdout=subprocess.PIPE, stderr=open(out, "w"), text=True)

    def answers():
        yield from map(json.loads, run.stdout)
        if run.wait():
            sys.exit("pai-world: " + out.read_text()[-300:] + "\n(It takes a build with `replay FILE --whole`, a6d9039664 or later.)")
        print(out.read_text().strip().split("replay: ", 1)[-1], "\n")

    # A change and the moment asked after it stand in the order of their times.
    when = lambda one: one["header"]["at_us"] if "header" in one else 0  # noqa: E731
    yield from heapq.merge(sorted(kept, key=when), answers(), key=when)


def show(known, moments, starts, live):
    ms = lambda us: f"{us / 1000:,.0f}" if us < 10 * SECOND else f"{us / SECOND:,.0f} s"  # noqa: E731
    out = [f"{moments} moments of `world/state`, {'as the lamp said them' if live else 'asked anew'}", "",
           "| topic, field | in the world | changes | followed | ms, middle · longest | never said, the longest it stood so | silent, and told on for |", "|---|---|---:|---:|---:|---:|---:|"]
    lacks = missed = 0
    for fact in known:
        name = f"`{fact.topic}` {fact.field}"
        if fact.path == "-":
            lacks += 1
            out.append(f"| {name} | **not there** | {fact.changes} | | | | |")
            continue
        late = sorted(fact.late)
        stood = not fact.changes and fact.agrees is not None
        missed += bool(fact.never) or stood and not fact.agrees
        out.append(f"| {name} | `{fact.path}` | {fact.changes if fact.known else 'not in the record'} | {('stood, and the same' if fact.agrees else '**stood, and another**') if stood else len(late)} | {f'{ms(late[len(late) // 2])} · {ms(late[-1])}' if late and live else '–'} "
                   f"| {f'**{len(fact.never)}**, {ms(max(fact.never))}{f', a yes in {fact.yes}' if isinstance(fact.now, bool) else ''}' if fact.never else 0} | {ms(fact.stale) if fact.stale else 0} |")
    still = sum(not fact.changes and fact.agrees is None for fact in known if fact.path != "-")
    out += ["", f"**{lacks} facts aren't in the world, {missed} were passed over at least once or said otherwise, {still} had nothing in this record to go by, of {len(known)}**"]
    for n, (missing, twice, back, forgot) in enumerate(starts, 1):
        out += ["", f"**Begun anew, {n}: {missing} entries missing, {twice} there twice, the count {'WENT BACK' if back else 'goes on'}**" + (", something was forgotten meanwhile: the missing ones may be that" if forgot and missing else "")]
    return "\n".join(out)


def leaves(value, path=""):
    if isinstance(value, dict):
        for name, one in value.items():
            yield from leaves(one, f"{path}.{name if PLAIN.match(name) else '<name>'}" if path else name if PLAIN.match(name) else "<name>")
    elif isinstance(value, list):
        for one in value:
            yield from leaves(one, path + "[]")
    elif value is not None:
        yield path, value


def alike(value):
    return round(float(value), 2) if isinstance(value, float) else value


def find(rows):
    """{(topic, field): [changes, {different values}, votes by path, found at all]}"""
    out, was, waiting, heard = {}, {}, collections.deque(), set()

    def close(one):
        row, value, paths = one[0], one[1], one[3]
        row[0] += 1
        row[3] += bool(paths)
        row[2].update(paths)
    for one in rows:
        if "header" not in one:
            continue
        head, said = one["header"], body(one)
        if said is None:
            continue
        now = head["at_us"]
        if head["topic"] == WORLD and head["source"] == SAID_BY:
            while waiting and now - waiting[0][2] > FOUND_US:
                close(waiting.popleft())
            if waiting:
                places = collections.defaultdict(set)
                for path, value in leaves(said):
                    places[type(value) is bool, alike(value)].add(path)
                for item in waiting:
                    if item[2] <= now:
                        item[3].update(places.get((type(item[1]) is bool, item[1]), ()))
        elif head["topic"] != WORLD:
            topic = re.sub(r"(memory/people/).*", r"\1<person>", head["topic"])
            values = collections.defaultdict(set)
            for path, value in leaves(said):
                values[path].add(alike(value))
            for path, value in values.items():
                key = (topic, path)
                # A first word may have stood before the record began. A field that wasn't there in an earlier one is new.
                new = value - was.get(key, set()) if topic in heard else set()
                was[key] = value
                row = out.setdefault(key, [0, set(), collections.Counter(), 0])
                row[1] |= value if len(row[1]) < 1000 else set()
                for one_value in new:
                    waiting.append((row, one_value, now, set()))
            heard.add(topic)
    while waiting:
        close(waiting.popleft())
    return out


def found(table):
    out = ["| topic, field | changes | different values | in the world within 1.5 s | where most often |", "|---|---:|---:|---:|---|"]
    for (topic, field), (changes, values, votes, any_) in sorted(table.items()):
        if changes:
            # Of places that agree as often, the one with the field's own name.
            best = sorted(votes.items(), key=lambda one: (-one[1], one[0].split(".")[-1] != field.split(".")[-1], one[0]))[:1]
            out.append(f"| `{topic}` {field} | {changes} | {len(values)}{'+' if len(values) >= 1000 else ''} | {any_} | {f'`{best[0][0]}` {best[0][1]}' if best else '**nowhere**'} |")
    return "\n".join(out)


def made_up():
    """The topics of `signals.now` that a quiet hour hardly has: each says one thing, ten seconds later another, and then nobody says anything for 40 s."""
    ask = {"id": "x-1", "who": "tasks", "what": "work", "at_us": 1}
    care = {"line": "a line", "at_us": 1}
    word = {"from_us": 1, "until_us": 2}
    rests = {"stamp": {"clock_id": "made-up", "at_us": 1, "sequence": 1}, "enabled": True, "behaviours": ["breathing"], "missing": [], "warnings": [], "body": True, "light": False}
    says = {"robot/online": ({"online": True, "from": "voice"}, {"online": False, "from": "reach", "down_for_s": 3}), "robot/pause": ({"paused": False}, {"paused": True}),
            "act/holds/tasks": ({"asks": []}, {"asks": [ask]}), "body/lease": ({"state": "free", "since_us": 1}, {"state": "held", "since_us": 2}),
            "gate/may_say": ({"may": "all"}, {"may": "nothing", "ends_before_us": 5}), "hearing/word": ({"word_us": 1, "words": "one", **word}, {"word_us": 2, "words": "two", **word}),
            "expression/state": ({**rests, "asleep": False}, {**rests, "asleep": True}), "light/show": ({"more_at_ms": 1_800_000_000_001}, {"more_at_ms": 1_800_000_000_002}),
            "voice/care": (care, {**care, "line": "another", "follows": True, "said": True, "still": True})}
    who = {"robot/online": "health", "robot/pause": "keeper", "act/holds/tasks": "tasks", "body/lease": "body", "gate/may_say": "gate", "hearing/word": "hear", "voice/care": "speak", "expression/state": "expression", "light/show": "light"}
    start, n = 1_000 * SECOND, 0
    yield {"recording": {"format": 1, "boot": None, "recv_us": start, "recv_unix_ms": 1_800_000_000_000}}
    for second in range(60):
        now = start + second * SECOND
        for topic, both in says.items():
            n += 1
            if second < 20 and (topic != "hearing/word" or second % 10 == 0):
                stamp = {"at_us": now + n % 8} if topic == "voice/care" else {}
                yield {"n": n, "recv_us": now + n % 8, "header": {"topic": topic, "kind": "event" if topic == "hearing/word" else "latest", "enc": "json", "source": who[topic], "boot": "0" * 16, "seq": second + 1, "at_us": now + n % 8,
                                                                    "at_unix_ms": 1_800_000_000_000 + second * 1000}, "payload_b64": base64.b64encode(json.dumps({**both[second >= 10], **stamp}).encode()).decode()}
            if second == 20:
                yield {"n": n, "recv_us": now + 9, "topic": topic, "notice": "source_gone"}
        yield {"n": n, "recv_us": now + 10, "header": {"topic": "room/presence", "kind": "latest", "enc": "json", "source": "eyes", "boot": "0" * 16, "seq": second + 1, "at_us": now + 10, "at_unix_ms": 1_800_000_000_000 + second * 1000},
               "payload_b64": base64.b64encode(json.dumps({"someone": False, "nobody_s": 300}).encode()).decode()}


def test(program=None):
    def message(topic, source, now, said, boot="a"):
        return {"n": now, "recv_us": now, "header": {"topic": topic, "source": source, "boot": boot, "enc": "json", "at_us": now, "at_unix_ms": now}, "payload_b64": base64.b64encode(json.dumps(said).encode()).decode()}
    table = facts("# a note\nvoice/now\tanswers\tsignals.talk.line\nbody/lease\tstate\t-\nair/state\tco2_ppm\tair.co2_ppm\t5\n")
    assert table[2] == ("air/state", "co2_ppm", "air.co2_ppm", 5.0)
    ms = 1000
    talk = lambda line, **more: {"signals": {"talk": {"line": line}}, "air": {"co2_ppm": 603}, **more}  # noqa: E731
    rows = [{"topic": "voice/now", "declaration": {"lifespan_ms": 100}},
            message("voice/now", "speak", 10 * ms, {"answers": None}), message("body/lease", "body", 11 * ms, {"state": "held"}), message("air/state", "air", 12 * ms, {"co2_ppm": 500}),
            message(WORLD, SAID_BY, 20 * ms, talk(None)),
            message("voice/now", "speak", 30 * ms, {"answers": "x"}), message("body/lease", "body", 31 * ms, {"state": "free"}), message("air/state", "air", 32 * ms, {"co2_ppm": 600}),
            message(WORLD, SAID_BY, 70 * ms, talk("x")),
            # Over again before the world said a word of it.
            message("voice/now", "speak", 80 * ms, {"answers": "y"}), message("voice/now", "speak", 95 * ms, {"answers": "z"}),
            message(WORLD, SAID_BY, 99 * ms, talk("z")), message(WORLD, SAID_BY, 295 * ms, talk("z"))]
    known = [Fact(*row) for row in table]
    moments, starts = follow(rows, known)
    line, lease, air = known
    assert (moments, starts, line.changes, line.late, line.never, line.stale) == (4, [], 3, [40 * ms, 4 * ms], [15 * ms], 100 * ms), vars(line)
    assert (lease.changes, air.changes, air.never, len(air.late)) == (1, 1, [], 1)
    assert "**1 facts aren't in the world, 1 were passed over at least once or said otherwise, 0 had nothing in this record to go by, of 3**" in show(known, moments, starts, True)
    assert held({"a": {"b": [{"c": 1}, {"c": 2}]}}, "a.b[].c", 1, 0) and not held({"a": {}}, "a.b[].c", 1, 0)
    # Named as silent, it isn't told on.
    quiet = Fact(*table[0])
    follow(rows[:-1] + [message(WORLD, SAID_BY, 295 * ms, {**talk("z"), "signals": {**talk("z")["signals"], "now": {"silent": ["voice/now"]}}})], [quiet])
    assert quiet.stale == 0
    # One that stands all through the record is held against the world too.
    stands = [Fact("body/lease", "state", place, 0) for place in ("lease", "air.co2_ppm")]
    follow([rows[2], message(WORLD, SAID_BY, 20 * ms, talk(None, lease="held"))], stands)
    assert [fact.agrees for fact in stands] == [True, False] and "1 were passed over at least once or said otherwise, 0 had" in show(stands, 1, [], True)
    # Of a yes or no it says which was passed over.
    yes = Fact("voice/now", "answers", "signals.talk.line", 0)
    follow([message("voice/now", "speak", n, {"answers": n == 2}) for n in (1, 2, 3)] + [message(WORLD, SAID_BY, 4, talk(False))], [yes])
    assert (yes.changes, len(yes.never), yes.yes) == (2, 1, 1) and "**1**, 0, a yes in 1" in show([yes], 1, [], True)
    # A file for each topic is one record.
    with tempfile.TemporaryDirectory(prefix="same-as-the-source-") as folder:
        paths = [pathlib.Path(folder) / name for name in ("voice", "others")]
        for path, theirs in zip(paths, (lambda one: "header" not in one or one["header"]["topic"] == "voice/now", lambda one: "header" in one and one["header"]["topic"] != "voice/now")):
            path.write_text("".join(json.dumps(one) + "\n" for one in [{"recording": {"boot": "b", "recv_us": 1, "recv_unix_ms": 1}}, *filter(theirs, rows)]))
        assert [one for one in lines(reversed(paths), None, lambda topic: True) if "header" in one] == rows[1:]
    # Never followed to the record's end.
    left = Fact(*table[0])
    follow(rows[:6] + [message(WORLD, SAID_BY, 70 * ms, talk(None)), message(WORLD, SAID_BY, 90 * ms, talk(None))], [left])
    assert (left.changes, left.late, left.never) == (1, [], [60 * ms]), vars(left)
    # Begun anew: one missing, one taken back, one there twice.
    entry = lambda n, ref: {"n": n, "kind": "heard", "ref": ref, "since_us": 1, "at_us": 2}  # noqa: E731
    before = {"happened": {"n": 4, "entries": [entry(1, "a"), entry(2, "b"), entry(3, "c"), entry(4, "d")]}}
    after = {"happened": {"n": 5, "taken_back": [2], "entries": [entry(3, "c"), entry(5, "d")]}}
    assert anew(before, after) == (2, 1, False, False) and anew(before, before) == (0, 0, False, False)
    assert anew(before, {"happened": {"n": 1, "entries": []}}) == (4, 0, True, False)
    _, starts = follow([message(WORLD, SAID_BY, 1, before), message(WORLD, SAID_BY, 2, after, "b")], [])
    assert starts == [(2, 1, False, False)]
    table = find(rows)
    assert table["voice/now", "answers"][2]["signals.talk.line"] == 2 and not table["body/lease", "state"][2], table
    assert [path for path, _ in leaves({"p_24d4": [{"at": 1}], "no": None})] == ["<name>[].at"]
    if program:
        rows = list(made_up())
        lasts = {one["header"]["topic"]: 0 for one in rows if "header" in one}
        known = [Fact(*row) for row in facts((HERE / "facts.tsv").read_text()) if row[0] in lasts]
        with tempfile.TemporaryDirectory(prefix="same-as-the-source-") as folder:
            rows[1:1] = [{"topic": topic, "declaration": {"lifespan_ms": 3_000}} for topic in lasts if topic not in ("robot/pause", "act/holds/tasks", "hearing/word")]
            table = show(known, *follow(asked_anew(iter(rows), known, program, folder), known), False)
        print(table)
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("record", nargs="*")
    for name in ("day", "from", "to"):
        parser.add_argument("--" + name, dest=name + "_")
    parser.add_argument("--program")
    parser.add_argument("--find", action="store_true")
    parser.add_argument("--of", help="with --find: these topics alone, by commas")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test(args.program)
    if not args.record:
        parser.error("REC, please")
    window = None
    if args.day_:
        start, end = (int(datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000) for text in (args.from_, args.to_))
        window = (start, end if end > start else end + 86_400_000)
    if args.find:
        return print(found(find(lines(args.record, window, lambda topic: topic == WORLD or (topic in args.of.split(",") if args.of else not topic.startswith(LARGE))))))
    known = [Fact(*row) for row in facts((HERE / "facts.tsv").read_text())]
    topics = {fact.topic for fact in known} | {WORLD}
    if not args.program:
        return print(show(known, *follow(lines(args.record, window, topics.__contains__), known), True))
    with tempfile.TemporaryDirectory(prefix="same-as-the-source-") as folder:
        rows = asked_anew(lines(args.record, window, lambda topic: topic == WORLD or not topic.startswith(LARGE)), known, args.program, folder)
        print(show(known, *follow(rows, known), False))


if __name__ == "__main__":
    main()
