#!/usr/bin/env python3
"""It wants to know who they are: how often it wishes to ask for a name, whether that is heard, answered, kept, and kept on the right face. From the bus's record; no model is asked, nothing is written down.

    who_are_you.py --from 10:00 [--to 18:20] [--at 12:04 ...] [--day YYYY-MM-DD] BUS...     # counts and clocks: no word, name or id
    who_are_you.py --read ... BUS...     # on the screen, for the one who holds the record: each wish, what was said and what came back, to mark what this sorts wrongly
    who_are_you.py --test

BUS: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record` ({"header", "payload_b64"}), packed or not, or a folder with such. `--at`, as often as builds changed.
It reads `act/request`, `mind/decision`, `voice/saying`, `act/progress`, `hearing/line`, `call/verdict` and `world/state`, and says which of them the record hasn't.

**One ask** is a wish of the thinking's own to talk (`act/request`, from `thought`) that is about a name or about who somebody is, by plain words in it; and, beside those, any other line of the
lamp's that was heard and asks for a name. *Answered:* a line judged to be for the lamp within 20 s of its last word, before the lamp's next. *Gives a name:* by its form ("I'm …", "my name is …", "tôi là …", one or two
words alone that aren't yes, no or the like), so it is a guess; `--read` shows it. *Kept:* the talk called `remember_face` for that line, and how that ended.
*Whom it was asked of:* the near faces in the picture as its first word was heard, and whether the world had a person for them.

**Bars, before any run,** each with at least five to go by, else no verdict:
- *to nobody:* of those heard, asked with no face in view and nobody there, at most 1 in 10 · *of one it knows:* never, with that one alone in view
- *again:* of those heard, at most 1 in 10 asks somebody whom it had asked before in the same visit
- *not lost:* a line that gives a name within those 20 s and is judged to be for somebody else, at most 1 in 5 of all that give one
- *kept:* of the names given to it, 9 in 10 are kept, or the lamp says why not (`remember_face` was called and answered)
- *the right face:* each one kept is on the face that said the line, always
What was wished and never said has no bar: the reasons are what is wanted there."""
import argparse, base64, bisect, collections, datetime, gzip, json, os, re, sys, tempfile  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
STATE = "world/state"
TOPICS = ("act/request", "mind/decision", "voice/saying", "act/progress", "hearing/line", "call/verdict", STATE)
ANSWER_S, KEPT_S, FEWEST = 20, 600, 5
ENDS = ("done", "stopped", "failed")
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
# What a recording says of itself: no message.
OTHER = re.compile(r'"(?:notice|declaration|recording)"\s*:')
AT = re.compile(r'"at"\s*:\s*(\d{12,})')
DECODE = json.JSONDecoder().raw_decode
PEOPLE, HERE, SEEN = re.compile(r'"people"\s*:\s*(?=\[)'), re.compile(r'"here"\s*:\s*(?=\{)'), re.compile(r'"people_in_view"\s*:\s*(\d+)')
# A wish in the lamp's own words for itself: "ask her name", "find out who the new person is".
WISH = re.compile(r"\bnames?\b|\bwho(?:'s| is| are| was| were)\b|\bwho (?:he|she|they|you|it|this|that|these|those|the|everyone|everybody|both|else)\b|\bintroduc|\b(?:to|should i|can i) call (?:him|her|them|you)\b", re.I)
ALOUD = re.compile(r"\b(?:your|his|her|their) names?\b|\bwho(?:'s| is| are|'re) (?:you|this|that|these|those|your|the|with|there|here)\b|\bwhat (?:should|can|do|may) i call\b|\bnames? is\b.*\?|\btên (?:là )?gì\b|\bai (?:đấy|đó|vậy|thế)\b", re.I)
GIVES = re.compile(r"\b(?:i'm|i am|my name(?:'s| is)|name's|call me|this is|(?:he|she)(?:'s| is)|(?:his|her) name(?:'s| is)|they(?:'re| are)|we(?:'re| are)|tôi là|mình là|em là|anh là|chị là|tên (?:tôi |em |anh |chị |mình )?là)\s+(\w+)", re.I)
NO_NAME = set("a an the so not no yes yeah yep nope okay ok just here fine good great busy sorry sure working going trying nobody none what why who hello hi hey thanks thank you stop lamp and but it is in on at with from "
              "very really too also tired happy done back right wrong well maybe later never nothing không có ừ vâng dạ thôi".split())


def gives_a_name(words):
    found = [one for one in GIVES.findall(words) if one.lower() not in NO_NAME and not one.lower().endswith("ing")]
    bare = re.findall(r"[^\W\d_]+", words)
    return bool(found) or 1 <= len(bare) <= 2 and not any(one.lower() in NO_NAME for one in bare) and bare[0][0].isupper()


def people_of(text, whole=False):
    """Of a `world/state`: whether somebody is there, and of each near face its track, all its ids, its number and its person. `people` stands before `here`, and one behind it is another's."""
    if not whole:
        here, people = HERE.search(text), PEOPLE.search(text)
        if here and people and people.start() < here.start():
            return shape(DECODE(text, here.end())[0], DECODE(text, people.end())[0])
        seen = SEEN.search(text)
        if here and seen and seen[1] == "0":
            return shape(DECODE(text, here.end())[0], [])
    body = json.loads(text)
    body = body.get("b", body)
    return shape(body.get("here"), body.get("people") or [])


def shape(here, people):
    near = [(one["track"], tuple(one.get("ids") or []), (one.get("face") or {}).get("n"), one.get("person")) for one in people if one.get("near")]
    return bool(here and here.get("someone")), len(people), tuple(near)


def files_of(names):
    for name in names:
        inside = sorted(one for one in os.listdir(name) if re.match(r"(bus|rec)\b.*\.jsonl(\.gz)?$", one)) if os.path.isdir(name) else None
        yield from [name] if inside is None else (os.path.join(name, one) for one in inside)


def texts(names, wanted):
    """(seconds, topic, the body's text or the whole line's, the body if it is read already) of each line of `wanted`."""
    for file in files_of(names):
        with open(file, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(file, "rt", errors="replace") as lines:
            while True:
                try:
                    text = lines.readline()
                except EOFError:        # one still being written
                    break
                if not text:
                    break
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in wanted or OTHER.search(text[:300]) or '"header"' in text[:300] and '"payload_b64"' not in text:
                    continue
                try:
                    if '"payload_b64"' in text:
                        one = json.loads(text)
                        yield one["header"]["at_unix_ms"] / 1000, one["header"]["topic"], base64.b64decode(one["payload_b64"]).decode(), None
                    elif found[1] == STATE and (at := AT.search(text[:200]) or AT.search(text[-200:])):
                        yield int(at[1]) / 1000, STATE, text, None
                    else:
                        one = json.loads(text)
                        yield one["at"] / 1000, one["t"], None, one["b"]
                except (ValueError, KeyError, TypeError):
                    yield 0, None, None, None


class Day:
    def __init__(self, names, since, until):
        self.many, self.bad = collections.Counter(), 0
        self.wishes, self.decisions, self.words, self.ends, self.began, self.lines, self.verdicts, self.states = {}, {}, collections.defaultdict(dict), {}, {}, {}, {}, []
        self.of_line, last = collections.defaultdict(list), None
        for at, topic, text, body in texts(names, TOPICS):
            if topic is None:
                self.bad += 1
                continue
            if not since <= at < until:
                continue
            self.many[topic] += 1
            if topic == STATE:
                now = people_of(text)
                if now != last:
                    self.states.append((at, now))
                    last = now
                continue
            self.take(at, topic, body if body is not None else json.loads(text))
        self.states.sort(key=lambda one: one[0])
        self.state_at = [at for at, _ in self.states]
        self.told_at = sorted(at for at, *_ in self.lines.values())
        self.said_at = sorted((self.began.get(name, at), name) for name, (at, end) in self.ends.items() if heard(end))
        self.asks = self.chains()
        self.faces(names, since, until)

    def take(self, at, topic, body):
        if topic == "act/request":
            action = body.get("action") or {}
            if body.get("from") == "thought" and action.get("kind") == "talk":
                self.wishes.setdefault(body["id"], (at, action.get("what") or ""))
        elif topic == "mind/decision":
            self.decisions[body["id"]] = at, body
            if body.get("cause") == "line":
                for line in [body.get("cause_id"), *(body.get("also") or [])]:
                    self.of_line[line].append(body["id"])
        elif topic == "voice/saying":
            self.words[body["of"]][body.get("at", 0)] = body.get("words") or ""
        elif topic == "act/progress":
            if body.get("status") == "started":
                self.began.setdefault(body["id"], at)
            if body.get("status") in ENDS:
                self.ends.setdefault(body["id"], (at, body))
        elif topic == "hearing/line":
            if body.get("final") and body.get("words"):
                self.lines[body["line"]] = at, body["words"], body.get("start_us")
        elif body.get("settled", True) and body.get("line"):
            halts = body.get("kind") in ("stop", "pause")
            self.verdicts.setdefault(body["line"], bool((body.get("called") or {}).get("open") or halts))

    def spoken(self, say):
        return " ".join(words for _, words in sorted(self.words.get(say, {}).items())).strip()

    def quiet_around(self, at):
        """Seconds since the last line with words was told, and to the next."""
        n = bisect.bisect_right(self.told_at, at)
        return at - self.told_at[n - 1] if n else 9e9, self.told_at[n] - at if n < len(self.told_at) else 9e9

    def with_it(self, at):
        n = bisect.bisect_right(self.state_at, at) - 1
        return self.states[n][1] if n >= 0 else None

    def chains(self):
        # Worded more than once, it is the time it was said that counts, else the last.
        moments = [(bool(body.get("said")), at, body["cause_id"], name) for name, (at, body) in self.decisions.items() if body.get("cause") == "moment"]
        by_cause = {cause: name for _, _, cause, name in sorted(moments)}
        asks, taken = [], set()
        for wish, (at, what) in self.wishes.items():
            if not WISH.search(what):
                continue
            decision = by_cause.get(wish)
            body = self.decisions[decision][1] if decision else {}
            says = body.get("says") or ([f"{decision}-s1"] if decision else [])
            say = next((one for one in says if one in self.ends and heard(self.ends[one][1])), None)
            one = {"at": at, "wish": what, "say": say, "own": True}
            if not say:
                last = next((self.ends[name][1] for name in [*says, wish] if name in self.ends), None)
                one["kept_back"] = body.get("quiet") or (last or {}).get("why") or ("no end in the record" if not last else last["status"])
                one["worded"] = any(self.spoken(name) for name in says)
                one["decided"] = self.decisions[decision][0] if decision else at
                one["held_there"] = self.with_it(one["decided"])
            asks.append(one)
            taken.update(says)
        for say, (at, end) in self.ends.items():
            if say not in taken and heard(end) and ALOUD.search(self.spoken(say)):
                asks.append({"at": self.began.get(say, at), "wish": None, "say": say, "own": False})
        for one in asks:
            if one["say"]:
                self.after(one)
        return sorted(asks, key=lambda one: one["at"])

    def said_already(self, one):
        """Of a wish left unsaid as said already: what the lamp had said since their last line to it, or in the minute before when that was nearer, as `pai-mind` asks it ("did the lamp's words already do it, for the same person?")."""
        by = one["decided"]
        last = max((at for name, (at, *_) in self.lines.items() if self.verdicts.get(name) and at < by), default=0)
        said = [(at, name) for at, name in self.said_at if min(last, by - 60) < at < by]
        if not said:
            return None
        for_a_name = [(at, name) for at, name in said if ALOUD.search(self.spoken(name)) or WISH.search(self.spoken(name))]
        at, name = (for_a_name or said)[-1]
        then, now = self.with_it(at), one["held_there"]
        names = lambda near: {name for track, ids, *_ in near for name in (track, *ids)}
        near_then, near_now = then[2] if then else (), now[2] if now else ()
        stayed = [one for one in near_now if names([one]) & names(near_then)]
        who = ("nobody near it now" if not near_now else "nobody was near it then" if not near_then else "the same alone" if len(stayed) == len(near_now) else "the same, and somebody else" if stayed else "somebody else alone")
        return len(said), bool(for_a_name), any("?" in self.spoken(name) for _, name in said), by - at, who

    def after(self, one):
        """What came of one that was heard."""
        end, progress = self.ends[one["say"]]
        one["heard_at"], one["over"], one["whole"] = self.began.get(one["say"], end), end, progress["status"] == "done"
        one["words"] = self.spoken(one["say"])
        one["asks"] = bool(ALOUD.search(one["words"]))
        one["there"] = self.with_it(one["heard_at"])
        next_at = next((at for at, name in self.said_at if at > end and name != one["say"]), end + ANSWER_S)
        # Whoever begins before the lamp's next word answers this one, though their words are told behind it.
        until = min(end + ANSWER_S, next_at + 2)
        near = [(at, name) for name, (at, _, _) in self.lines.items() if one["heard_at"] < at <= until]
        one["replies"] = [name for _, name in sorted(near) if self.verdicts.get(name)]
        one["others"] = [name for _, name in sorted(near) if name in self.verdicts and not self.verdicts[name]]
        one["named"] = [name for name in one["replies"] if gives_a_name(self.lines[name][1])]
        one["lost"] = [name for name in one["others"] if gives_a_name(self.lines[name][1])]
        one["kept"] = []
        for name in one["replies"]:
            for decision in self.of_line.get(name, []):
                verbs = [act.get("verb") for act in self.decisions[decision][1].get("acts") or []]
                ends = [(at, end) for ask, (at, end) in self.ends.items() if ask.startswith(decision + "-") and str(end.get("what", "")).endswith("remember_face")]
                if "remember_face" in verbs or ends:
                    one["kept"].append((name, *(ends[-1] if ends else (None, None))))
                if "remember" in verbs:
                    one["in_words"] = True

    def faces(self, names, since, until):
        """Whose face said the lines whose name was kept: a line's entry in `happened` has it, in the seconds after it."""
        wanted = {line: self.lines[line][0] for one in self.asks if one["say"] for line, *_ in one["kept"]}
        self.said_by = {}
        if not wanted:
            return
        any_of = re.compile("|".join(map(re.escape, wanted)))
        for at, _, text, _ in texts(names, (STATE,)):
            if not any(-1 <= at - told <= 8 for told in wanted.values()) or not any_of.search(text):
                continue
            body = json.loads(text)
            body = body.get("b", body)
            for entry in (body.get("happened") or {}).get("entries") or []:
                if entry.get("heard") is not None and entry.get("ref") in wanted and entry["heard"].get("face"):
                    self.said_by[entry["ref"]] = entry["heard"]["face"]

    def person_on(self, face, since):
        """The person the world has on the face with this passing id, some time after `since`, and on whom else that one stands."""
        mine, others = set(), set()
        for at, (_, _, near) in self.states[bisect.bisect_left(self.state_at, since):bisect.bisect_right(self.state_at, since + KEPT_S)]:
            for _, ids, _, person in near:
                if person:
                    (mine if face in ids else others).add(person)
        return mine, others


def heard(end):
    """Whether some of it was heard: an end from before the letters were counted says whole or not."""
    return end.get("kind") == "speech" and (end["status"] == "done" and end.get("heard", 1) > 0 or end["status"] != "done" and (end.get("heard") or 0) > 0)


def tally(items):
    return " · ".join(f"{name} {count}" for name, count in collections.Counter(items).most_common()) or "none"


def clock(at):
    return datetime.datetime.fromtimestamp(at, ZONE).strftime("%H:%M:%S")


def bar(name, wrong, of, allowed):
    return f"{name} {'nothing to go by' if of < FEWEST else 'met' if wrong * allowed[1] <= of * allowed[0] else 'MISSED'} ({wrong} of {of})"


def whom(there):
    if there is None:
        return "not known"
    someone, faces, near = there
    if not near:
        return "a face across the room" if faces else "nobody in view, somebody there" if someone else "nobody"
    known = sum(bool(person) for *_, person in near)
    return ("one" if len(near) == 1 else "several") + (" it knows" if known == len(near) else " it doesn't know" if not known else ", some known")


def show(name, day, since, until):
    asks = [one for one in day.asks if since <= one["at"] < until]
    own = [one for one in asks if one["own"]]
    said, kept_back = [one for one in asks if one["say"]], [one for one in own if not one["say"]]
    talks = sum(since <= at < until for at, _ in day.wishes.values())
    print(f"\n## {name}\n\nOf {talks} wishes to talk **{len(own)} ask for a name or who somebody is.** Heard {len(own) - len(kept_back)}, worded and not heard {sum(one['worded'] for one in kept_back)}, "
          f"not even worded {sum(not one['worded'] for one in kept_back)}. Other lines of the lamp's that ask for a name: {len(said) - (len(own) - len(kept_back))}.")
    print(f"- **Why not heard:** {tally(one['kept_back'] for one in kept_back)}")
    again = [one for one in kept_back if one["kept_back"] == "already_said"]
    if again:
        print("\n| wished at | it had said since their last line | one asks for a name | one asks anything | s before | who is near it, beside then |\n|---|---:|---|---|---:|---|")
        for one in again:
            told, word = day.said_already(one), {True: "yes", False: "no"}
            print(f"| {clock(one['at'])} | " + (f"{told[0]} | {word[told[1]]} | {word[told[2]]} | {told[3]:.0f} | {told[4]} |" if told else "nothing | – | – | – | – |"))
        print()
    for why in ("others_are_talking", "on_a_call"):
        held = [one for one in kept_back if one["kept_back"] == why]
        gaps = [day.quiet_around(one["at"]) for one in held]
        if held:
            print(f"- **Held for `{why}`,** {len(held)}: somebody's words told in the 10 s before it {sum(before < 10 for before, _ in gaps)}, in the 10 s after {sum(after < 10 for _, after in gaps)}, neither {sum(before >= 10 and after >= 10 for before, after in gaps)}. "
                  f"Of whom it would have asked: {tally(whom(one['held_there']) for one in held)}")
    if not said:
        print("- None was heard, so nothing can be told of answers.")
        return
    print("\n| heard at | by itself | asks for it aloud | whole | of whom | lines to it | give a name | lines to others | give one | kept |\n|---|---|---|---|---|---:|---:|---:|---:|---|")
    seen, again, known, nobody, right, wrong, unknown = {}, 0, 0, 0, 0, 0, 0
    for one in said:
        near = one["there"][2] if one["there"] else ()
        tracks = {track for track, *_ in near}
        one["again"] = bool(tracks & {track for track, at in seen.items() if one["heard_at"] - at < KEPT_S})
        seen.update({track: one["heard_at"] for track in tracks})
        again += one["again"]
        known += whom(one["there"]) == "one it knows"
        nobody += whom(one["there"]) == "nobody"
        ends = []
        for line, at, end in one["kept"]:
            how = "asked, no end in the record" if end is None else end["status"] + (f": {end['why']}" if end.get("why") else "")
            if end and end["status"] == "done":
                face = day.said_by.get(line)
                mine, others = day.person_on(face, at) if face else (set(), set())
                how += " (on the face that said it)" if mine else " (on another face)" if others and face else " (whose face, not known)"
                right, wrong, unknown = right + bool(mine), wrong + bool(face and others and not mine), unknown + (not mine and not (face and others))
            ends.append(how)
        print(f"| {clock(one['heard_at'])} | {'yes' if one['own'] else 'no'} | {'yes' if one['asks'] else 'no'} | {'yes' if one['whole'] else 'cut'} | {whom(one['there'])}{', again' if one['again'] else ''} | {len(one['replies'])} | "
              f"{len(one['named'])} | {len(one['others'])} | {len(one['lost'])} | {', '.join(ends) or ('in words alone' if one.get('in_words') else '–')} |")
    named, lost = [one for one in said if one["named"]], [one for one in said if one["lost"] and not one["named"]]
    tried = sum(bool(one["kept"]) for one in named)
    print(f"\n- **Of whom:** {tally(whom(one['there']) for one in said)}. Of somebody asked before, within ten minutes: {again}")
    print(f"- **Answered:** {sum(bool(one['replies']) for one in said)} of {len(said)}; only lines taken to be for others came: {sum(bool(one['others']) and not one['replies'] for one in said)}; nobody spoke: {sum(not one['others'] and not one['replies'] for one in said)}")
    print(f"- **Gave a name:** {len(named)}, and {len(lost)} more in a line taken to be for somebody else. Of the {len(named)} the talk called `remember_face` for {tried}, wrote it down in words alone for {sum(bool(one.get('in_words')) and not one['kept'] for one in named)}")
    print(f"- **How keeping ended:** {tally((end or {}).get('status', 'no end') + (': ' + end['why'] if end and end.get('why') else '') for one in said for *_, end in one['kept'])}")
    print("- **Bars:** " + " · ".join([bar("to nobody", nobody, len(said), (1, 10)), bar("of one it knows", known, len(said), (0, 1)), bar("again", again, len(said), (1, 10)),
          bar("not lost", len(lost), len(named) + len(lost), (1, 5)), bar("kept", len(named) - tried, len(named), (1, 10)), bar("the right face", wrong, right + wrong, (0, 1))])
          + (f" · {unknown} kept on a face nobody can tell" if unknown else ""))


def known_at_all(day):
    first, ever, near_s, known_s = {}, set(), 0, 0
    for (at, (_, _, near)), (then, _) in zip(day.states, day.states[1:]):
        span = min(then - at, 5)
        near_s, known_s = near_s + span * bool(near), known_s + span * any(person for *_, person in near)
        for track, _, _, person in near:
            ever.add(track)
            if person:
                first.setdefault(person, at)
    print(f"\n## Does it know a name now?\n\nNear faces under {len(ever)} numbers in all. **People it knew at some time: {len(first)}**" + (", first at " + ", ".join(clock(at) for at in sorted(first.values())) if first else "")
          + f". Of {near_s:.0f} s with somebody near, somebody was known in {known_s:.0f}.")
    ends = [end for _, end in day.ends.values() if str(end.get("what", "")).endswith("remember_face")]
    print(f"`remember_face` in the whole time, asked for or not: {tally(end['status'] + (': ' + end['why'] if end.get('why') else '') for end in ends)}.")


def read_them(day):
    for one in day.asks:
        print(f"\n{clock(one['at'])} {'wish: ' + one['wish'] if one['own'] else 'beside its wishes'}")
        if not one["say"]:
            print(f"    not heard: {one['kept_back']}")
            continue
        print(f"    said to {whom(one['there'])}: {one['words']}")
        for kind in ("replies", "others"):
            for line in one[kind]:
                print(f"    {'to it' if kind == 'replies' else 'to others'}{', a name' if line in one['named'] + one['lost'] else ''}: {day.lines[line][1]}")


def test():
    t0, rows, seq = datetime.datetime(2026, 12, 28, 10, 0, tzinfo=ZONE).timestamp(), [], [0]
    put = lambda s, topic, body: rows.append(json.dumps({"t": topic, "at": round((t0 + s) * 1000), "b": body}))

    def world(s, *near, someone=True, entries=()):
        people = [{"track": track, "ids": [face], "near": True, "face": {"n": n}, **({"person": person} if person else {})} for n, (track, face, person) in enumerate(near)]
        put(s, STATE, {"people_in_view": len(near), **({"people": people} if people else {}), "here": {"someone": someone, "since_us": 1}, "happened": {"entries": list(entries)}, "signals": {"mind": {"people": [{"track": "x", "near": True}]}}})

    def ask(s, n, what, words=None, quiet=None, status="done", letters=20):
        put(s, "act/request", {"id": f"w-{n}", "from": "thought", "action": {"kind": "talk", "what": what}})
        if words:
            put(s + 1.5, "mind/decision", {"id": f"x-{n}", "cause": "moment", "cause_id": f"w-{n}", "said": False, "quiet": "others_are_talking"})
        put(s + 1, "mind/decision", {"id": f"d-{n}", "cause": "moment", "cause_id": f"w-{n}", "said": not quiet, **({"quiet": quiet} if quiet else {"says": [f"d-{n}-s1"]})})
        if words:
            put(s + 1, "voice/saying", {"of": f"d-{n}-s1", "at": 0, "words": words})
            put(s + 2, "act/progress", {"id": f"d-{n}-s1", "status": "started", "kind": "speech"})
            put(s + 4, "act/progress", {"id": f"d-{n}-s1", "status": status, "kind": "speech", "what": "say", "heard": letters, **({} if status == "done" else {"why": "user_interrupted"})})

    def line(s, name, words, to_it, face=None, acts=(), end=None):
        put(s, "hearing/line", {"line": name, "final": True, "words": words, "start_us": 1})
        put(s + 0.3, "call/verdict", {"line": name, "settled": True, "called": {"open": to_it}})
        world(s + 0.5, ("a", "f1", None), entries=[{"ref": name, "heard": {"face": face} if face else {}}])
        if to_it:
            put(s + 1, "mind/decision", {"id": f"d-{name}", "cause": "line", "cause_id": name, "said": True, "acts": [{"actor": "actions", "verb": verb} for verb in acts]})
        if end:
            put(s + 3, "act/progress", {"id": f"d-{name}-a1", "status": end[0], "kind": "call", "what": "remember_face", **({"why": end[1]} if end[1] else {})})
    # One asked, who says it, and is kept on the right face.
    world(0, ("a", "f1", None))
    ask(10, 1, "ask what their name is", "What's your name?")
    line(17, "l-1", "I'm Zyx.", True, "f1", ["remember_face"], ("done", None))
    world(25, ("a", "f1", "p-1"))
    # The same one once more, whom it knows by now, and the answer goes to somebody else, by the judge.
    ask(100, 2, "find out who this is", "So who are you?")
    line(108, "l-2", "My name is Zyx.", False)
    # Nobody there; one not worded; one that is about something else; an answer that gives no name; a face that couldn't be kept.
    world(300, someone=False)
    ask(301, 3, "ask who is there", "Who's there?")
    ask(330, 4, "ask her name", quiet="others_are_talking")
    ask(340, 5, "say that the tea is ready", "The tea is ready.")
    world(1000, ("b", "f7", None))
    ask(1001, 6, "ask his name", "And your name?", status="stopped", letters=8)
    line(1008, "l-6", "Not now, sorry.", True)
    world(1700, ("b", "f7", None))
    ask(1701, 7, "ask his name again", "What should I call you?")
    line(1708, "l-7", "Qwe", True, "f7", ["remember_face"], ("failed", "not_them"))
    # Somebody new beside the one it asked, then alone: held back both times, as the question to the first.
    world(1720, ("b", "f7", None), ("c", "f8", None))
    ask(1721, 8, "ask the new one's name", quiet="already_said")
    world(1730, ("c", "f9", None))
    ask(1731, 9, "ask the new one's name", quiet="already_said")
    with tempfile.TemporaryDirectory() as folder:
        whole = lambda text: (lambda one: json.dumps({"header": {"topic": one["t"], "at_unix_ms": one["at"]}, "payload_b64": base64.b64encode(json.dumps(one["b"]).encode()).decode()}))(json.loads(text))
        for how in (str, whole, lambda text: json.dumps(json.loads(text), sort_keys=True)):
            with open(os.path.join(folder, "bus.jsonl"), "w") as out:
                out.write("\n".join(map(how, rows)) + "\n{\"t\": \"act/request\", ")
            day = Day([folder], t0, t0 + 3600)
            assert day.bad == 1, day.bad
            by = {one["wish"]: one for one in day.asks}
            twice = day.asks[6:]
            assert [day.said_already(one) for one in twice] == [(1, True, True, 19, "the same, and somebody else"), (1, True, True, 29, "somebody else alone")], [day.said_already(one) for one in twice]
            day.asks = day.asks[:6]
            assert "say that the tea is ready" not in by, list(by)
            first, again, nobody, held, cut, last = day.asks
            assert (first["named"], first["replies"], whom(first["there"])) == (["l-1"], ["l-1"], "one it doesn't know"), first
            assert day.said_by == {"l-1": "f1", "l-7": "f7"} and day.person_on("f1", first["kept"][0][1]) == ({"p-1"}, set())
            assert (again["lost"], again["replies"], whom(again["there"])) == (["l-2"], [], "one it knows"), again
            assert (whom(nobody["there"]), nobody["replies"]) == ("nobody", []) and held["kept_back"] == "others_are_talking"
            assert (cut["whole"], cut["replies"], cut["named"]) == (False, ["l-6"], []), cut
            assert last["named"] == ["l-7"] and last["kept"][0][2]["why"] == "not_them", last
    day.asks += twice
    assert day.quiet_around(t0 + 20) == (3, 88)
    assert gives_a_name("Tôi là Zyx") and gives_a_name("Zyx.") and not gives_a_name("Yes.") and not gives_a_name("I'm working on it") and not gives_a_name("I am not sure")
    show("a test", day, t0, t0 + 3600)
    known_at_all(day)
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from", dest="since", default="00:00")
    p.add_argument("--to", default="23:59")
    p.add_argument("--at", action="append", default=[])
    p.add_argument("--day", default=None)
    p.add_argument("--read", action="store_true")
    p.add_argument("--test", action="store_true")
    p.add_argument("names", nargs="*")
    args = p.parse_args()
    if args.test:
        return test()
    if not args.names:
        sys.exit(__doc__)
    date = datetime.date.fromisoformat(args.day) if args.day else datetime.datetime.now(ZONE).date()
    edge = lambda told: datetime.datetime.combine(date, datetime.time.fromisoformat(told), ZONE).timestamp()
    since, until = edge(args.since), edge(args.to)
    day = Day(args.names, since, until)
    print(f"{date}, {args.since} to {args.to}. Messages: " + ", ".join(f"{topic} {day.many[topic]}" for topic in TOPICS) + f". Lines that couldn't be read: {day.bad}.")
    missing = [topic for topic in TOPICS if not day.many[topic]]
    if missing:
        print(f"**Not in this record: {', '.join(missing)}.** What goes by them below is not known, and not nothing.")
    if args.read:
        return read_them(day)
    edges = [since, *sorted(map(edge, args.at)), until]
    for begin, over in zip(edges, edges[1:]):
        show(f"{clock(begin)[:5]} to {clock(over)[:5]}", day, begin, over)
    if len(edges) > 2:
        show("the whole time", day, since, until)
    known_at_all(day)
    return None


if __name__ == "__main__":
    main()
