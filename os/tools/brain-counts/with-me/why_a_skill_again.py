#!/usr/bin/env python3
"""Why is "whether a skill fits" asked again, and what would be lost if it weren't? 995 an hour while lists play, 221 on the morning of 30 December (#13196).
No model is asked, no word is printed, nothing is written.

    python3 -B why_a_skill_again.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`
    python3 -B why_a_skill_again.py --test

Each question is held against the one before it, as the lamp worded both: which skills stood on offer, what is told as happened that the one before hadn't, and which facts read otherwise once all
numbers and times are taken off. The day's history isn't looked at. Then what came of it: a skill, "none", or let go before it had an answer.
**The ways** ask only where one of the reasons left is there. A pick is lost where its own question would not have been asked; it might have come with a later one, so that is the most that can be lost.
**One at a time** is reckoned by a replay of the same questions: a soft reason (a turned head and the like, a line for somebody else) that comes while a question is out doesn't end it and goes along with the next,
asked as that one is answered; every other reason ends it, as today. A question takes as long as the whole ones of that stretch did, each in turn. No news is left unasked, so no pick is lost by it, but one can come
later: by how much is said.
**The bar for the next run** (Reviewer 5 and Quiet 2, 30 December, 13:01): of the picks with something new behind them at most 1 in 20 lost, those by the dice shown apart and not counted.
**The same moment again:** a pick is by chance where a whole answer in the minute before had said "none" and only soft reasons had come since.
It goes by the words: a verdict that came later on the same line is a new entry here as it is there. "Nothing told" has no difference in the words: a pick just before, a line let go, or a fact under its own number."""
import argparse, collections, datetime, json, re, sys  # noqa: E401

from with_me import ZONE, told, of, rows

SLIGHT = set("outcome said sign task_began face_came face_gone facing facing_away near moved_back faced_line talking talking_over paused heard judged".split())
EVENTS = set("""arrived left known touch hand_on hand_off called conversation conversation_over laughed hand_raised room_quiet room_busy sudden_sound air muted unmuted slide_shut slide_open quiet_hours
quiet_hours_over health task_ended petted""".split())
FOR_IT = ("they said to you", "said to you, to stop or to wait", "nobody could tell whom it was said to")
UNTOLD = ("heard in the room", "they said")
NOT_FOR_IT = ("said to somebody else", "said on the phone", "said to a pet", "heard from a radio", "your own voice", "nobody spoke")
FACTS = [("Nobody else is in view", "alone in view or not"), ("Someone is here with you", "somebody here"), ("Someone has been here", "somebody here"), ("Someone has been sitting", "sitting at the desk"),
         ("Someone has sat", "sitting at the desk"), ("Whoever sat at the desk", "stood up"), ("Someone has just stood up", "stood up"), ("Stuffiness", "the air"), ("CO₂", "a reading of the air"), ("PM2.5", "a reading of the air"),
         ("The air is dusty", "the air"), ("Fine dust", "the air"), ("What you saw before", "what it saw"), ("The picture", "what it saw"), ("Your body", "its own body"), ("A hand is pushing", "a hand on it"),
         ("Somebody is patting", "a hand on it"), ("A hand is on your head", "a hand on it"), ("No hand is on your head", "a hand on it"), ("The hand on your head", "a hand on it"), ("What you are doing now", "its own doing"),
         ("Asked for and still waiting", "its own doing"), ("Work of yours", "work under way"), ("They have", "how they sit"), ("Music", "music"), ("Of how they sat", "how they sit"), ("In the last", "how they sit"),
         ("You last saw them", "eating or drinking"), ("You have not seen them", "eating or drinking"), ("You saw them", "their work"), ("Before your eyes", "dark or light"), ("The most recent of these", "what it did last"),
         ("A routine due", "a routine due"), ("You are waiting for", "waiting for somebody"), ("Someone told you to wait", "told to wait"), ("It is the quiet night", "a quiet night"), ("You have sat the same way", "its own body")]
THEIR_OWN = {"a reading of the air", "what it saw", "its own body", "its own doing", "how they sit", "what it did last"}      # told, and no change by `Stream::changed`
TIME = re.compile(r"\d+ (s|min|h)\b( \d+ min)?|\d+(\.\d+)?")
AGO = re.compile(r"^  - (?:(\d+) (s|min|h)(?: (\d+) min)? ago|just now), (.*)$")
NOTHING, OFFER, MINUTE = "nothing told", "other skills on offer", "only a time that went on"
SOFT = {"a slight event", "a line not for it"}
REST_MS = 10_000        # `OTHERS_REST_US` in `stream.rs`: how long others are silent before what they said is thought about, once
FEW, LET_GO, NONE, PICK = 30, "let go", "none", "a skill"
WAYS = {"as today": lambda why: True,
        "a turned head and the like ask nothing": lambda why: why - {"a slight event"},
        "nor does a line that wasn't for it": lambda why: why - {"a slight event", "a line not for it"},
        "nor where nothing told is new": lambda why: why - {"a slight event", "a line not for it", NOTHING},
        "nor by a time that went on": lambda why: why - {"a slight event", "a line not for it", NOTHING, MINUTE}}


# Before the names on offer, behind the moment, since 31 December (`fits.rs`). Until then they stood in the first text, each beside its sentence.
OFFER = "\nYou could use these now:\n"


def on_offer(each):
    """(the names that were on offer, the moment without them) of a question's texts, in either order."""
    moment, new, names = each[-1].partition(OFFER)
    return frozenset(re.findall(r"^- ([a-z0-9-]+)(?::|$)" if new else r"^- ([a-z0-9-]+): ", names if new else each[0], re.M)), moment


def kind_of(entry):
    words = entry.split(': "')[0]
    if ': "' in entry:
        return "a line for it" if words in FOR_IT else "a line to themselves" if words == "they spoke to themselves" else "a line, for whom isn't told" if words in UNTOLD else "a line not for it" if words in NOT_FOR_IT else "its own"
    name = re.match(r"[a-z_]+", entry)
    name = name[0] if name else ""
    return f"event {name}" if name in EVENTS else "a slight event" if name in SLIGHT else "its own"


def read(moment, at_ms):
    """(entries with their time in seconds and how near that is known, facts without their numbers) of the part from "Now:" on."""
    now = ("\n" + moment).split("\nNow:\n")[-1]
    entries, facts = [], set()
    for line in now.split("\n"):
        if hit := AGO.match(line):
            n, unit, more, what = hit.groups()
            ago = int(n or 0) * {"s": 1, "min": 60, "h": 3600, None: 1}[unit] + int(more or 0) * 60
            entries.append((at_ms / 1000 - ago, 3 if unit in ("s", None) else 60, what))
        elif label := next((label for begins, label in FACTS if line.startswith(begins)), None):
            facts.add((label, TIME.sub("#", line), line))
    return entries, facts


def why(before, after):
    (offered, entries, facts), (had, old, were) = after, before
    known = lambda at, near, what: any(what == words and abs(at - then) <= max(near, close) for then, close, words in old)
    reasons = {kind_of(what) for at, near, what in entries if not known(at, near, what)} - {"its own"}
    plain = lambda of: {(label, words) for label, words, _ in of if label not in THEIR_OWN}
    reasons |= {f"fact: {label}" for label, _ in plain(facts) ^ plain(were)}
    if offered != had:
        reasons.add(OFFER)
    went_on = any(label not in THEIR_OWN for label, *_ in facts ^ were)
    return reasons or {MINUTE if went_on else NOTHING}


def questions(folder, since, until):
    """(ms, reasons, what came of it, ms until then) of each question but the first."""
    parts, last, asked = {}, None, {}
    for row in rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
            continue
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("what") == "asked" and facts.get("cause") == "skills":
            each = [told(one.get("content"), parts) for one in of(row, "words", "messages") or []]
            if len(each) < 2 or None in each:
                last = None
                continue
            offered, moment = on_offer(each)
            this = (offered, *read(moment, row["at_ms"]))
            if last and since <= row["at_ms"] < until:
                asked[name] = (row["at_ms"], why(last, this))   # its time and reasons
            last = this
        elif row.get("what") == "answered" and name in asked:
            at, reasons = asked.pop(name)
            text = (of(row, "words", "text") or "").strip().lower()
            whole = facts.get("ended") == "whole"
            yield at, reasons, LET_GO if not whole else NONE if not text or text.startswith("none") else PICK, row["at_ms"] - at


def once_they_stopped(found):
    """The same questions, where a line for somebody else asks once: as they've been silent for [`REST_MS`], or with whatever else asks before that."""
    out, waits = [], []
    def rest(until):
        nonlocal waits
        if waits and until - waits[-1][0] >= REST_MS:
            how = PICK if any(one[2] == PICK for one in waits) else next((one[2] for one in reversed(waits) if one[2] != LET_GO), NONE)
            first = next((one[0] for one in waits if one[2] == PICK), None)
            out.append((waits[-1][0] + REST_MS, {"a line not for it"}, how, waits[-1][3], first))
            waits = []
    for at, reasons, how, took in sorted(found, key=lambda one: one[0]):
        rest(at)
        if "a line not for it" in reasons and reasons <= SOFT:
            waits.append((at, reasons, how, took))
            continue
        first = next((one[0] for one in waits if one[2] == PICK), None)
        out.append((at, reasons, PICK if first else how, took, first))
        waits = []
    rest(float("inf"))
    return out


def one_at_a_time(found, soft, waited=lambda one: one[2] == PICK):
    """(questions, let go, how much later each pick's news is asked, ms) with the reasons in `soft` ending none; or of whichever are `waited` for."""
    takes = [took for *_, how, took in found if how != LET_GO] or [1_500]
    asks = gone = n = 0
    ends, waits, late = 0, [], []       # when the one that's out is answered, and the picks whose news waits for that
    pending = False
    for one in sorted(found, key=lambda one: one[0]):
        at, reasons = one[:2]
        while pending and at >= ends:
            late += [ends - since for since in waits]
            waits, pending, asks, n, ends = [], False, asks + 1, n + 1, ends + takes[n % len(takes)]
        if at < ends and reasons <= soft:
            pending = True
            waits += [at] * waited(one)
            continue
        gone += at < ends
        late += [at - since for since in waits] + [0] * waited(one)
        waits, pending, asks, n, ends = [], False, asks + 1, n + 1, at + takes[n % len(takes)]
    if pending:
        asks, late = asks + 1, late + [ends - since for since in waits]
    return asks, gone, sorted(late)


def by_chance(found):
    """The times of the picks that came though "none" had been said within a minute, and only soft reasons since."""
    none_at, dice = None, set()
    for at, reasons, how, took in sorted(found, key=lambda one: one[0]):
        if not reasons <= SOFT:
            none_at = None
        if how == PICK:
            dice |= {at} if none_at is not None and at - none_at <= 60_000 else set()
            none_at = None
        elif how == NONE:
            none_at = at + took
    return dice


def show(found, hours):
    replayed, replay = [], found
    for name, soft in (("a turned head and the like end none", {"a slight event"}), ("nor does a line for somebody else", SOFT), ("nothing ends one", set().union(*(one[1] for one in found)))):
        asks, gone, late = one_at_a_time(replay, soft)
        middle, ninth = (late[len(late) // 2], late[min(len(late) - 1, 9 * len(late) // 10)]) if late else (0, 0)
        touched = one_at_a_time(replay, soft, lambda one: any(why.startswith("event ") or why == "a line for it" for why in one[1]))[2]
        waits = touched[9 * len(touched) // 10] / 1000 if touched else 0
        replayed.append(f"| {name} | {asks / hours:.0f} | {100 - 100 * asks / len(found):.0f} of 100 | {gone / hours:.0f} | {middle / 1000:.1f} · {ninth / 1000:.1f} | {waits:.1f} |")
    stopped = once_they_stopped(replay)
    asks, gone, _ = one_at_a_time([one[:4] for one in stopped], SOFT)
    later = sorted(at - first if first else 0 for at, _, how, _, first in stopped if how == PICK)
    middle, ninth = (later[len(later) // 2], later[min(len(later) - 1, 9 * len(later) // 10)]) if later else (0, 0)
    replayed.append(f"| … and that line asks once, as they have stopped | {asks / hours:.0f} | {100 - 100 * asks / len(found):.0f} of 100 | {gone / hours:.0f} | {middle / 1000:.1f} · {ninth / 1000:.1f} | as in the second row |")
    into = len(later), sum(how == PICK for _, _, how, _ in replay)
    dice, found = by_chance(found), [one[:3] for one in found]
    print(f"{len(found)} questions in {60 * hours:.0f} min, {len(found) / hours:.0f} an hour: " + " · ".join(f"{how} {n}" for how, n in collections.Counter(how for *_, how in found).most_common()))
    single, among = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter)
    for _, reasons, how in found:
        for reason in reasons:
            among[reason][how] += 1
        if len(reasons) == 1:
            single[min(reasons)][how] += 1
    print("\n| what was new | questions | it alone | let go | none | a skill |\n|---|---:|---:|---:|---:|---:|")
    for reason, how in sorted(among.items(), key=lambda one: -sum(one[1].values())):
        print(f"| {reason} | {sum(how.values())} | {sum(single[reason].values())} | {how[LET_GO]} | {how[NONE]} | {how[PICK]} |")
    print("\n| asked where there is | an hour | fewer | picks | lost at most, with something new behind them | … and by the dice |\n|---|---:|---:|---:|---:|---:|")
    for name, way in WAYS.items():
        left = [how for _, reasons, how in found if way(reasons)]
        picks = sum(how == PICK for *_, how in found)
        gone = [at in dice for at, reasons, how in found if how == PICK and not way(reasons)]
        print(f"| {name} | {len(left) / hours:.0f} | {100 - 100 * len(left) / len(found):.0f} of 100 | {left.count(PICK)} | {gone.count(False)} of {picks - len(dice)} | {gone.count(True)} of {len(dice)} |")
    print("\n| one at a time, every news asked | an hour | fewer | let go, an hour | a pick later by, s, middle · nine in ten | what they said to it or did, later by, nine in ten |\n|---|---:|---:|---:|---:|---:|\n" + "\n".join(replayed))
    print(f"\nin the last way {into[1]} picks fall into {into[0]} questions, each with the news behind it. Whether one question then picks what one of many did, no replay can say")
    print(f"\nthe same moment again: {len(dice)} of {picks} picks came within a minute of a \"none\", with nothing since but a turned head or a line for somebody else")
    if picks - len(dice) < FEW:
        print(f"\nfewer than {FEW} picks with something new behind them: what is lost can't be told by it")


def test():
    old = on_offer(["these are your skills:\n- stand-up: a break\n- sip-of-water: a sip You last did it 5 min ago.\n\nMoments:\n- They type: none.", "Now:\nquiet\n"])
    new = on_offer(["these are your skills:\n- stand-up: a break\n- sip-of-water: a sip\n- light-out: x", "Now:\nquiet\n" + OFFER + "- stand-up\n- sip-of-water: You last did it 5 min ago.\nThe most recent of these was sip-of-water, 5 min ago.\n"])
    assert old == new == (frozenset({"stand-up", "sip-of-water"}), "Now:\nquiet\n"), (old, new)
    import pathlib, tempfile  # noqa: E401
    assert [kind_of(one) for one in ('they said to you: "x"', 'heard in the room: "x"', "facing (f)", "petted (head)", "you nodded", 'you said: "x"', 'said to somebody else: "they said to you"', 'they spoke to themselves: "x"')] == \
        ["a line for it", "a line, for whom isn't told", "a slight event", "event petted", "its own", "its own", "a line not for it", "a line to themselves"]
    moment = lambda *entries, sat="4 min", ppm=800: f"Your day so far, oldest first:\n- x\n\nNow:\nIt is 10:00.\nSomeone has been sitting at the desk for {sat}.\nCO₂: {ppm} ppm.\nJust now, oldest first:\n" + "".join(f"  - {ago} ago, {what}\n" for ago, what in entries)
    heard, turn, pat = 'said to somebody else: "secret words"', "facing (f)", "touch (head)"
    system = "these are your skills, each with what it is for:\n- sip-of-water: a hint\n- stand-up: a hint\n"
    asks = [(0, system, moment(), "none"), (10, system, moment(("2 s", heard), sat="5 min", ppm=810), "none"), (20, system, moment(("12 s", heard), ("1 s", turn)), None),
            (30, system, moment(("22 s", heard), ("11 s", turn), ("1 s", pat)), "sip-of-water: now"), (40, system.replace("- sip-of-water: a hint\n", ""), moment(("32 s", heard)), "none"),
            (50, system.replace("- sip-of-water: a hint\n", ""), moment(("42 s", heard)), "none"), (60, system.replace("- sip-of-water: a hint\n", ""), moment(("52 s", heard), sat="6 min"), "none"), (130, system.replace("- sip-of-water: a hint\n", ""), moment(("2 min", heard), ("3 s", heard)).replace("Someone has been sitting at the desk for 4 min.\n", ""), "none")]
    day = []
    for n, (at, page, words, answer) in enumerate(asks):
        row = {"by": "stream", "id": f"r1-{n}-fits"}
        day += [{"what": "part", "is": f"p{n}", "text": words}, {**row, "what": "asked", "at_ms": at * 1000, "facts": {"cause": "skills"}, "words": {"messages": [{"content": page}, {"content": {"part": f"p{n}"}}]}},
                {**row, "what": "answered", "at_ms": at * 1000 + 1, "facts": {"ended": "whole" if answer else "over_it_happened"}, "words": {"text": answer or ""}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found = list(questions(folder, 0, 1_000_000))
    assert [(reasons, how) for _, reasons, how, _ in found] == [({"a line not for it"}, NONE), ({"a slight event"}, LET_GO), ({"event touch"}, PICK), ({OFFER}, NONE), ({NOTHING}, NONE), ({MINUTE}, NONE),
                                                            ({"a line not for it", "fact: sitting at the desk"}, NONE)], found
    assert [sum(bool(way(reasons)) for _, reasons, *_ in found) for way in WAYS.values()] == [7, 6, 5, 4, 3]
    show(found, 1)
    head, line, pat = {"a slight event"}, {"a line not for it"}, {"event touch"}
    said = [(0, pat, NONE, 4_000), (1_000, head, LET_GO, 1_000), (2_000, line, LET_GO, 500), (2_500, head | line, PICK, 4_000), (20_000, pat, NONE, 4_000), (21_000, pat, LET_GO, 1)]
    assert one_at_a_time(said, set()) == (6, 4, [0])
    # The first goes on to its end at 4 s, and the three pieces of news go along with one more, asked then; a pat ends one as ever.
    assert one_at_a_time(said, SOFT) == (4, 1, [1_500])
    # What they did, the two pats, is asked at once in the first way and waits in the second.
    did = lambda one: "event touch" in one[1]
    assert (one_at_a_time(said, SOFT, did)[2], one_at_a_time(said, SOFT | pat, did)[2]) == ([0, 0, 0], [0, 0, 3_000])
    # A head alone ends none, the line still does.
    assert one_at_a_time(said, head)[:2] == (5, 3)
    assert by_chance([(0, pat, NONE, 1_000), (5_000, line, PICK, 1_000)]) == {5_000}
    # Three sentences and a rest are one question ten seconds behind the last, a pat takes along what waits, and each pick keeps its place.
    talk = [(0, line, NONE, 900), (4_000, line, PICK, 900), (9_000, line, LET_GO, 300), (40_000, line, PICK, 900), (45_000, pat, NONE, 900), (60_000, line, NONE, 900)]
    assert [(at, how, first) for at, _, how, _, first in once_they_stopped(talk)] == [(19_000, PICK, 4_000), (45_000, PICK, 40_000), (70_000, NONE, None)]
    assert by_chance([(0, pat, NONE, 1_000), (5_000, pat, PICK, 1_000)]) == by_chance([(0, pat, NONE, 1_000), (90_000, line, PICK, 1_000)]) == set()


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("OK")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = list(questions(given.record, ms(given.begin), ms(given.to)))
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    show(found, (found[-1][0] - found[0][0]) / 3_600_000 or 1)


if __name__ == "__main__":
    main()
