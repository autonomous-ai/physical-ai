#!/usr/bin/env python3
"""A person touched the lamp by a sheet: did it feel each hand for what it was, and do what that hand asks?
For `pai-controls` (what the hand was) and `pai-gate` (what came of it). No model is asked, nothing is written down.

    python3 -B -I touches.py SHEET.jsonl FILE_OR_FOLDER... [--day YYYY-MM-DD --from HH:MM --to HH:MM]
    python3 -B -I touches.py --lines A=07:10:05,B=07:11:40,...,end=07:22:00 --day YYYY-MM-DD FILE_OR_FOLDER...
    python3 -B -I touches.py --test

FILE: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record`/`record-all` ({"header", "payload_b64"}), packed or not (gzip, xz).
SHEET, one line a touch, in the order they were made: {"n": 1, "at_s": 20, "hand": "tap", "while": "quiet"}. `at_s` is what the sheet asks for, from its first touch
on: nobody has to be on time, the hands are taken in their order and by the time between them. A touch that wasn't made after all: "made": false.
- hand: tap, pat (several taps), pet (a hand that moves on the head), rest (1 to 2 s), hold (over 3 s), press, press_long (2 to 4 s, never 5: that turns it off), slide_shut, slide_open
- while: quiet, talking (the lamp speaks), asleep
LINES: the sheet somebody is given on paper (#13270, 8237655847), ten rounds a line, and when each line was begun: A a tap · B a hand that stays on and rubs left and right · C a slow stroke · D a hand
for four seconds, which puts it to sleep, and one for two, which wakes it · F a hand while it speaks · G the button while it speaks. Whatever hand comes while a line lasts is a round
of it; are there fewer than ten, those that lack weren't felt; are there more, all count. **Each line has a row of its own**, D one for each of its two hands.
**What was so is the recording's word, not the sheet's:** was the lamp not speaking as it was to be stopped, the touch says nothing about the gate and isn't counted there.

**Right, for the controls:** the hand told as what it was and as nothing else, each word once, and its end once. For the slide there is no such word.
**Right, for the gate:** quiet: nothing stopped, nobody put to sleep, but for a hold and a long press, which put it to sleep · talking: stopped once, silent within a second *of the hand's coming, or of the button's
letting go*, what it was saying not taken up again before the next hand, and awake still · asleep: woken by a rest, a pet, a hold or a press; by a tap or a pat its ears open and it sleeps on · the slide: shut, or open, within a second, and no sound while shut.
**A hole in the recording is no fault of the lamp's:** the gate says its word each second, so where nothing at all is written for three, a touch isn't counted.
Says it something else before the next hand, that is printed with its seconds and not judged: it may be the answer to whoever asked for the next story.
A hand the lamp felt that is on no line of the sheet is a row of its own, `felt, not on the sheet`: it may be the lamp's fault or the toucher's, and is read by eye.
**Bar, before any run:** 9 in 10 of a kind right, and a kind with fewer than ten occasions has no verdict. It prints kinds, counts and times: no word, name or id."""
import argparse, base64, collections, datetime, glob, gzip, json, lzma, os, re, statistics, sys, zlib  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("controls/touch", "controls/touch_ended", "controls/pet", "gate/muted", "gate/senses", "act/request", "speaker/played")
HANDS = ("tap", "pat", "pet", "in_turn", "stroke", "rest", "hold", "press", "press_long", "slide_shut", "slide_open")
WHILES = ("quiet", "talking", "asleep")
SOURCE = {**dict.fromkeys(("tap", "pat", "pet", "in_turn", "stroke", "rest", "hold"), "head"), "press": "primary", "press_long": "primary", "slide_shut": "slide", "slide_open": "slide"}
ONE_HAND_S = 1.5      # taps closer than this are one pat; the sheet leaves 3 s between two touches
SOON_S = 1.0          # the stop's own bar: silent within a second
COMES_S = 1.5         # and what else a hand asks for is there by then
HOLE_S = 3.0
AFAR_S = 25           # a hand that comes this much sooner or later behind the one before than the sheet has it is another one
LEFT_OUT = 6          # so many in a row may be left out, on the sheet or of the hands
ROUNDS = 10
LINES = {"A": ("tap", "quiet"), "B": ("in_turn", "quiet"), "C": ("stroke", "quiet"), "D": None, "F": ("rest", "talking"), "G": ("press", "talking")}
HOLDS_S = 3.0         # `HEAD_SLEEP_US`: of D's two hands the one that stays this long is the one that is to put it to sleep
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')


def opened(path):
    """`path`'s lines, however it is packed, told by what is in it and not by its name. One packed in a way that isn't known here is said: read as plain
    text it would be an empty hour, and an empty hour looks like a lamp that did nothing."""
    with open(path, "rb") as plain:
        first = plain.read(6)
    way = gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\x00" else open
    if way is open and first and first[:1] not in b"{[ \t\r\n":
        raise ValueError(f"{path}: packed in a way this doesn't know; unpack it first")
    return way(path, "rt", encoding="utf-8", errors="replace")


CUT = set()      # said once a file


def as_far(file, lines):
    """`lines` of `file` as far as they go: one still being written, or copied while it was, ends in the middle. That's said, as what came after isn't there to
    be counted, and a record that only ends early looks like a lamp that did nothing."""
    try:
        yield from lines
    except (EOFError, zlib.error, lzma.LZMAError, gzip.BadGzipFile) as why:
        if file not in CUT:
            CUT.add(file)
            print(f"CUT OFF, read as far as it goes: {os.path.basename(file)} ({why})")


def rows_of(paths):
    """[(wall s, topic, body)] of the wanted topics, in order, and how many lines couldn't be read."""
    files = [f for p in paths for f in (sorted(glob.glob(os.path.join(p, "**"), recursive=True)) if os.path.isdir(p) else [p]) if os.path.isfile(f)]
    # While a day is being packed anew it lies there both ways: read twice, each hand would be told twice. The older way is the whole one, plain, then gzip,
    # then xz: the newest may still be half written.
    way = {".xz": 0, ".gz": 1}
    oldest_last = sorted(files, key=lambda file: way.get(os.path.splitext(file)[1], 2))
    files = sorted({re.sub(r"\.(gz|xz)$", "", os.path.abspath(file)): file for file in oldest_last}.values())
    out, bad = [], 0
    for file in files:
        try:
            lines = opened(file)
        except ValueError as why:
            if file in paths:
                sys.exit(str(why))
            print(f"NOT READ: {why}")
            continue
        with lines:
            for text in as_far(file, lines):
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in TOPICS or '"payload_b64"' not in text and '"b"' not in text:
                    continue
                try:
                    one = json.loads(text)
                    if "payload_b64" in one:
                        out.append((one["header"]["at_unix_ms"] / 1e3, one["header"]["topic"], json.loads(base64.b64decode(one["payload_b64"]))))
                    else:
                        out.append((one["at"] / 1e3, one["t"], one["b"]))
                except (ValueError, KeyError, TypeError):
                    bad += 1
    return sorted(out, key=lambda row: row[0]), bad


class Lamp:
    """What the recording says: the hands felt, and what the lamp was and did, all on the wall's clock."""

    def __init__(self, rows):
        # The hands' times are the lamp's own clock; the shortest way from it to the wall's is that of a message said at once.
        ways = [at - body["stamp"]["at_us"] / 1e6 for at, topic, body in rows if topic == "controls/touch"]
        self.way = min(ways) if ways else None
        wall = lambda us: us / 1e6 + (self.way or 0)
        self.heard = [row[0] for row in rows]
        contacts, self.muted, self.senses, self.stops, self.sounds = {}, [], [], [], []
        for at, topic, body in rows:
            if topic in ("controls/touch", "controls/touch_ended", "controls/pet"):
                if topic == "controls/touch" and not body.get("enabled", True):
                    continue
                key = body["session_id"], body.get("source", "head"), body["contact_id"]
                one = contacts.setdefault(key, {"source": key[1], "began": wall(body["began_us"]), "words": [], "told": [], "ends": [], "pets": 0})
                if topic == "controls/touch":
                    one["words"].append(body["gesture"])
                    one["told"].append(at)
                elif topic == "controls/pet":
                    one["pets"] += 1
                else:
                    one["ends"].append((body["gesture"], wall(body["ended_us"]), bool(body.get("lost"))))
            elif topic == "gate/muted":
                said = "asleep" if body.get("reason") == "sleep" else "muted" if body["muted"] else "awake"
                if not self.muted or self.muted[-1][1] != said:
                    self.muted.append((at, said))
            elif topic == "gate/senses":
                said = body["open"], body.get("why")
                if not self.senses or self.senses[-1][1] != said:
                    self.senses.append((at, said))
            elif topic == "act/request" and (body.get("action") or {}).get("kind") == "stop":
                self.stops.append((at, body["action"].get("what")))
            elif topic == "speaker/played" and body.get("to", 0) > body.get("from", 0):
                self.sounds.append((wall(body["start_us"]), wall(body["end_us"]), body.get("of")))
        self.sounds.sort()
        self.hands = self.gather(sorted(contacts.values(), key=lambda one: one["began"]))

    def gather(self, contacts):
        """Contacts close behind one another are one hand; the slide is one, too, each time it moved."""
        hands = []
        for one in contacts:
            last = max([hands[-1]["to"], hands[-1]["at"]]) if hands else None
            one["to"] = max([end[1] for end in one["ends"]] + one["told"] + [one["began"]])
            if hands and hands[-1]["source"] == one["source"] == "head" and one["began"] - last < ONE_HAND_S:
                hands[-1]["parts"].append(one)
                hands[-1]["to"] = one["to"]
            else:
                hands.append({"at": one["began"], "to": one["to"], "source": one["source"], "parts": [one]})
        shut = None
        for at, (_, why) in self.senses:
            now = why == "slide"
            if shut is not None and now != shut:
                hands.append({"at": at, "to": at, "source": "slide", "parts": [], "shut": now})
            shut = now
        return sorted(hands, key=lambda hand: hand["at"])

    def hole(self, since, until):
        """Whether nothing was written for a while between the two: before the first word and behind the last there is nothing, either."""
        times = [since - HOLE_S] + [at for at in self.heard if since - HOLE_S < at < until + HOLE_S] + [until + HOLE_S]
        return any(b - a > HOLE_S for a, b in zip(times, times[1:]))

    @staticmethod
    def as_of(said, at):
        return next((one for when, one in reversed(said) if when <= at), None)

    def sounded(self, since, until):
        return [(a, b, of) for a, b, of in self.sounds if b > since and a < until]

    def next_hand(self, hand):
        return min((one["at"] for one in self.hands if one["at"] > hand["to"]), default=self.heard[-1])


def places(sheet, hands):
    """{line of the sheet: hand}, both in their order: the way that leaves the fewest over, and where the time since the hand before is the likest to the sheet's. So
    whoever falls behind the sheet, a little more with each touch, is still followed. What a hand was told as plays no part in it: it would find the lamp right too often."""
    made = [k for k, row in enumerate(sheet) if row.get("made", True)]
    n, m = len(made), len(hands)
    best = {}       # (line, hand) as the last pair: what that way costs, and the pair before
    for i in range(n):
        row = sheet[made[i]]
        for j in range(m):
            hand = hands[j]
            if hand["source"] != SOURCE[row["hand"]] or hand["source"] == "slide" and hand["shut"] != (row["hand"] == "slide_shut"):
                continue
            ways = [(i + j, None)]
            for a in range(max(0, i - LEFT_OUT), i):
                for b in range(max(0, j - LEFT_OUT), j):
                    if (a, b) in best:
                        off = abs((hand["at"] - hands[b]["at"]) - (row["at_s"] - sheet[made[a]]["at_s"]))
                        if off <= AFAR_S:
                            ways.append((best[a, b][0] + i - a - 1 + j - b - 1 + off / (2 * AFAR_S), (a, b)))
            best[i, j] = min(ways, key=lambda one: one[0])
    if not best:
        return {}
    at = min(best, key=lambda pair: best[pair][0] + n - 1 - pair[0] + m - 1 - pair[1])
    pairs = {}
    while at:
        pairs[made[at[0]]] = at[1]
        at = best[at][1]
    return pairs


def by_lines(lines, hands):
    """The sheet and its pairs by when each line was begun: [(line, wall s)], the last one `end`."""
    sheet, pairs = [], {}
    for (line, since), (_, until) in zip(lines, lines[1:]):
        source = "primary" if line == "G" else "head"
        mine = [j for j, hand in enumerate(hands) if since <= hand["at"] < until and hand["source"] == source]
        kinds = [[("hold", "quiet"), ("stroke", "asleep")][hands[j]["to"] - hands[j]["at"] < HOLDS_S] if line == "D" else LINES[line] for j in mine]
        for wanted in [("hold", "quiet"), ("stroke", "asleep")] if line == "D" else [LINES[line]]:
            felt = [j for j, kind in zip(mine, kinds) if kind == wanted]
            for k, j in enumerate(felt + [None] * (ROUNDS - len(felt))):
                if j is not None:
                    pairs[len(sheet)] = j
                sheet.append({"n": f"{line}{k + 1}{'' if line != 'D' else ', to sleep' if wanted[0] == 'hold' else ', awake'}", "hand": wanted[0], "while": wanted[1], "line": (since, until)})
    return sheet, pairs


def felt_wrong(hand, row):
    """What is wrong with how the controls told this hand; None when it's right."""
    parts, want = hand["parts"], row["hand"]
    words = [word for one in parts for word in one["words"] if word != "touch"]
    pets = sum(1 for one in parts if one["pets"])
    for one in parts:
        if len(set(one["words"])) != len(one["words"]):
            return "a word told twice"
        if len(one["ends"]) != 1:
            return f"its end told {len(one['ends'])} times"
        if one["ends"][0][2]:
            return "the pads were lost in the middle"
    if want == "in_turn":      # it may leave the pads between front and back
        return None if pets and "hold" not in words else said(words, pets, len(parts))
    if want == "pat":
        return None if len(parts) > 1 and set(words) == {"tap"} and not pets else said(words, pets, len(parts))
    if len(parts) > 1:
        return f"one hand told as {len(parts)}"
    if want == "pet":
        return None if pets and "hold" not in words else said(words, pets, 1)
    if want == "stroke":       # one that goes over three pads is a pet as well
        return None if words == ["stroke"] else said(words, pets, 1) + f", {hand['to'] - hand['at']:.1f} s long"
    if row["while"] == "talking" and want == "rest":      # the hand that stopped it asks for no sleep, however long it stays
        return None if words and words[0] == "stroke" and not pets else said(words, pets, 1)
    right = {"tap": ["tap"], "rest": ["stroke"], "hold": ["stroke", "hold"], "press": ["tap"], "press_long": ["hold"]}[want]
    return None if words == right and not pets else said(words, pets, 1) + f", {hand['to'] - hand['at']:.1f} s long"


def said(words, pets, parts):
    return "told as " + (" + ".join(words) or "a touch and no more") + (" + a pet" if pets else "") + (f", {parts} contacts" if parts > 1 else "")


def was(lamp, at):
    """What the lamp was as the hand came; None where the recording doesn't say."""
    mute = lamp.as_of(lamp.muted, at)
    if mute is None:
        return None
    return mute if mute != "awake" else "talking" if lamp.sounded(at - 0.15, at + 0.05) else "quiet"


def done_wrong(lamp, hand, row):
    """What is wrong with what the gate did; None when it's right."""
    at, to, kind = hand["at"], hand["to"], row["hand"]
    if hand["source"] == "slide":
        if not hand["shut"]:
            return None
        opens = next((when for when, (_, why) in lamp.senses if when > at and why != "slide"), at + 3)
        return "it sounded while shut" if lamp.sounded(at + SOON_S, opens) else None
    stops = [when for when, by in lamp.stops if at <= when <= to + COMES_S and by == "touch"]
    now = lamp.as_of(lamp.muted, to + COMES_S)
    flips = [said for when, said in lamp.muted if at < when <= to + COMES_S]
    if row["while"] == "talking":
        if len(stops) != 1:
            return f"stopped {len(stops)} times"
        asked = to if hand["source"] == "primary" else at       # a press is one once it is let go
        was_at = {of for _, _, of in lamp.sounded(at - 0.15, at + 0.05)}
        late = [a for a, _, of in lamp.sounded(asked + SOON_S, lamp.next_hand(hand)) if of in was_at]
        if late:
            return "it still sounded a second later" if late[0] <= asked + SOON_S + 0.1 else f"it went on with it {late[0] - asked:.1f} s later"
        return None if now == "awake" else f"it was {now} afterwards"
    if row["while"] == "asleep":
        if kind in ("tap", "pat"):
            if now != "asleep":
                return "a short touch woke it"
            # They may be open still, from the touch before.
            return None if lamp.as_of(lamp.senses, to + COMES_S) == (True, "touched") else "its ears didn't open"
        return None if flips == ["awake"] else "it didn't wake" if not flips else "it went " + ", ".join(flips)
    wants = ["asleep"] if kind in ("hold", "press_long") else []
    if stops and kind != "press":      # a press asks a stop whether or not there is one to make
        return "it was stopped, with nothing to stop"
    return None if flips == wants else "it went " + ", ".join(flips) if flips else "it didn't fall asleep"


def when_about(k, sheet, lamp, pairs):
    """When the k-th touch must have been, by the nearest that was felt; None with none, or on a sheet without times."""
    near = min(pairs, key=lambda one: abs(one - k), default=None)
    return None if near is None or "at_s" not in sheet[k] else lamp.hands[pairs[near]]["at"] + sheet[k]["at_s"] - sheet[near]["at_s"]


def judge(sheet, lamp, pairs=None):
    """[(row, for which program, right?, why not)], the hands nobody had on the sheet, and which hand is which row's."""
    pairs, out = places(sheet, lamp.hands) if pairs is None else pairs, []
    for k, row in enumerate(sheet):
        if not row.get("made", True):
            continue
        slide = SOURCE[row["hand"]] == "slide"
        if k not in pairs:
            at = when_about(k, sheet, lamp, pairs)
            hole = lamp.hole(at, at + 1) if at is not None else lamp.hole(*row["line"]) if "line" in row else False
            out.append((row, "gate" if slide else "controls", None if hole else False, "the recording has a hole there" if hole else "not felt at all"))
            continue
        hand = lamp.hands[pairs[k]]
        if lamp.hole(hand["at"], hand["to"] + COMES_S):
            out.append((row, "gate" if slide else "controls", None, "the recording has a hole there"))
            continue
        if not slide:
            wrong = felt_wrong(hand, row)
            out.append((row, "controls", wrong is None, wrong))
            is_now = was(lamp, hand["at"])
            if is_now != row["while"]:
                out.append((row, "gate", None, f"it was {is_now or 'nobody knows what'}, not {row['while']}"))
                continue
        wrong = done_wrong(lamp, hand, row)
        out.append((row, "gate", wrong is None, wrong))
    return out, [hand for j, hand in enumerate(lamp.hands) if j not in pairs.values()], pairs


def report(sheet, lamp, say=print, pairs=None):
    rows, more, pairs = judge(sheet, lamp, pairs)
    if lamp.way is None:
        say("no hand at all in this recording")
        return 1
    verdicts = []
    for part in ("controls", "gate"):
        say(f"\npai-{part}")
        kinds = collections.OrderedDict()
        for row, of, right, why in rows:
            if of == part:
                name = f"{row['n'][0]}: {row['hand']}, {row['while']}" if "line" in row else row["hand"] if part == "controls" or SOURCE[row["hand"]] == "slide" else f"{row['hand']}, {row['while']}"
                kinds.setdefault(name, []).append((row["n"], right, why))
        for name, all_of in kinds.items():
            counted = [one for one in all_of if one[1] is not None]
            good = sum(one[1] for one in counted)
            verdict = "too few" if len(counted) < 10 else "HELD" if good * 10 >= len(counted) * 9 else "MISSED"
            verdicts.append(verdict)
            say(f"  {name:<22} {good:>3} of {len(counted):<3} {verdict}" + (f"  ({len(all_of) - len(counted)} say nothing)" if len(counted) < len(all_of) else ""))
        for n, right, why in [one for all_of in kinds.values() for one in all_of]:
            if not right:
                say(f"    touch {n}: {'WRONG' if right is False else 'not counted'}: {why}")
    felt = [(one["told"][0] - one["began"]) * 1e3 for j in pairs.values() for one in lamp.hands[j]["parts"] if one["told"] and one["source"] == "head"]
    if felt:
        say(f"\na hand on the head is told {statistics.median(felt):.0f} ms after it came, half of them; the slowest {max(felt):.0f} ms, of {len(felt)}")
    for k, j in pairs.items():
        hand, row = lamp.hands[j], sheet[k]
        if row.get("while") != "talking" or not lamp.sounded(hand["at"] - 0.15, hand["at"] + 0.05):
            continue
        asked = hand["to"] if hand["source"] == "primary" else hand["at"]
        was_at = {of for _, _, of in lamp.sounded(hand["at"] - 0.15, hand["at"] + 0.05)}
        heard = lamp.sounded(asked, lamp.next_hand(hand))
        silent = max([b for a, b, of in heard if of in was_at and a < asked + SOON_S], default=asked) - asked
        other = next((a - asked for a, _, of in heard if of not in was_at), None)
        say(f"touch {row['n']}: silent {silent * 1e3:.0f} ms after {'the letting go' if hand['source'] == 'primary' else 'the hand came'}" + (f"; said something else {other:.1f} s after" if other is not None else ""))
    for hand in more:
        when = datetime.datetime.fromtimestamp(hand["at"], ZONE)
        say(f"felt, not on the sheet: {when:%H:%M:%S}, {hand['source']}, " + ("shut" if hand.get("shut") else "opened") if hand["source"] == "slide" else
            f"felt, not on the sheet: {when:%H:%M:%S}, {hand['source']}, " + said([w for one in hand["parts"] for w in one["words"] if w != "touch"], any(one["pets"] for one in hand["parts"]), len(hand["parts"])))
    say(f"{len(more)} felt that no line of the sheet has")
    return 0


def read_sheet(path):
    sheet = [json.loads(line) for line in open(path) if line.strip()]
    for row in sheet:
        if row["hand"] not in HANDS or SOURCE[row["hand"]] != "slide" and row.get("while") not in WHILES or not isinstance(row["at_s"], (int, float)):
            sys.exit(f"touch {row.get('n')}: hand is one of {', '.join(HANDS)}, while one of {', '.join(WHILES)}, and at_s a number")
    if [row["at_s"] for row in sheet] != sorted(row["at_s"] for row in sheet):
        sys.exit("the sheet's touches stand in the order they are made")
    return sheet


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("files", nargs="+", help="the sheet first, unless --lines says when each line was begun")
    parser.add_argument("--lines")
    parser.add_argument("--day")
    parser.add_argument("--from", dest="since", default="00:00")
    parser.add_argument("--to", dest="until", default="23:59")
    asked = parser.parse_args()
    clock = lambda day, time: datetime.datetime.strptime(f"{day} {time}", "%Y-%m-%d %H:%M" + ":%S" * (time.count(":") - 1)).replace(tzinfo=ZONE).timestamp()
    if asked.lines:
        if not asked.day:
            sys.exit("--lines wants --day")
        lines = [(line, clock(asked.day, time)) for line, _, time in (one.partition("=") for one in asked.lines.split(","))]
        if any(line not in LINES for line, _ in lines[:-1]) or lines[-1][0] != "end" or [at for _, at in lines] != sorted(at for _, at in lines):
            sys.exit(f"--lines: some of {', '.join(LINES)}, in the order they were begun, and end")
        since, until = lines[0][1], lines[-1][1] + 5
    else:
        sheet = read_sheet(asked.files.pop(0))
        since, until = (clock(asked.day, asked.since), clock(asked.day, asked.until)) if asked.day else (0, float("inf"))
    rows, bad = rows_of(asked.files)
    # What the lamp was before the first hand is said each second; a minute before is enough.
    rows = [row for row in rows if since - 60 <= row[0] <= until]
    lacks = [topic for topic in TOPICS if not any(row[1] == topic for row in rows)]
    print(f"{len(rows)} messages read, {bad} not to be read" + (f"; NONE of {', '.join(lacks)}: what hangs on those can't be right here" if lacks else ""))
    lamp, pairs = Lamp(rows), None
    if asked.lines:
        lamp.hands = [hand for hand in lamp.hands if since <= hand["at"] <= until]
        sheet, pairs = by_lines(lines, lamp.hands)
    return report(sheet, lamp, pairs=pairs)


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        import touches_test
        sys.exit(touches_test.main())
    sys.exit(main())
