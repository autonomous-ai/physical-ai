#!/usr/bin/env python3
"""D7 on #13196, "it told me the same thing twice": what the lamp says by itself, nobody having asked: how often is it something it said within the hour before, in the same words or in others? And had the thought that wished
it been told that? Told and said again is one fault, never told is another. No model is asked; clocks and numbers are printed, no word.

    told_you_already.py --bus FILE... --record RECORD --day 2026-12-30 --from 08:02 --to 18:00 [--pairs FILE]
    told_you_already.py --test
    topics: mind/decision voice/line act/progress

A remark is one of the thinking's that was said and began to sound (`lost_remarks.said`), with all its lines. **The same thing** goes by the words that carry it (`alike`): at least two of them in common, and half of
the shorter one's. It's a measure for this count and nothing for a lamp. On thirty pairs made up by hand before any record was read it is right in as many as the first line of the print says: it takes two remarks about one thing for
the same, whatever each says of it, and misses one that shares no word with the first. So `--pairs FILE` writes the words of each pair found, for a reader **on the Mac the record lies on**; only its user can read that file.
**Heard:** a remark counts, as the first and as the second, only if three quarters of its letters were played to their end (`act/progress`); what was cut or never sounded is told by its number. Until 31 December this count took what the voice began with for said,
and 2 of 18 and 2 of 9 were by that.

**Told:** the first remark's words stood in what the thought behind the second was given (at least the first forty letters of one of its lines). **In another's mouth:** a sentence there has the same, as said or asked by somebody who isn't the lamp. *They may really have said it too:* so it's a hint, and `--pairs` with the page beside it settles it. **In the page's words:** none of them does, but a sentence there says that the lamp had said something with the same words that carry it: what is
older stands in the summary of the day so far, reworded. And in what the *talk* was given that found the words for it, as a line of its own: a thought says what
about, the talk says how, and one that knows of the first says "still" or leaves it (Echo).

**Where it's missing**, of those never told: the thought is given its page of what was, up to an hour that it names, and behind it each moment under its own. So the hours in that very text say who had the first remark in hand: the page, which left it out, or the
moments, to which it never came. "Before all that it was given": a conversation begun afresh since.

**Wished before:** the first print (30 December, 21:37) had three of four second times "never told". A remark that finds no room is kept until there is some, so the thought that wished it may be older than the first remark's last word: then it couldn't have been
told, and what let it out later is to ask. Beside each: how long before it was said the thought had been asked, and whether the first had been said by then.
**Bar, set before any run** (Quiet, 30 December, 21:05): at most 1 of 10 remarks says again what was said within the hour. Under ten remarks: too few to say. **It has to find what
is known:** on 30 December at 16:38:46, 16:40:42 and 16:47:57 the lamp told of its full disk; fewer than two of those as said again, and the measure is no good for this record. It knows the plain words of English alone. *What it can't say:* whether saying it again was right: "it rings in a minute" and then "it rings now" is
no repeat to anybody, a disk that fills up is by the second time."""
import argparse, collections, datetime, json, os, pathlib, re, sys, tempfile  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lost_remarks  # noqa: E402
from with_me import ZONE, told as text_of, of, rows  # noqa: E402

HOUR = 3_600_000
BANDS = (("under 2 min", 120_000), ("2 to 10 min", 600_000), ("10 to 60 min", HOUR))
# Words that stand in any remark and carry none.
PLAIN = set("""a about after again all also always am an and any are as at away back be been before bit but by can come could day did do does done down each even ever every few for from get getting go going good got had has
have he hello her here hey hi him his how i if in into is it its just keep know let like little look looking looks lot maybe me might mine more much my need new nice no not now of off oh ok okay on one only or other our out over
own please quite really right say see she should so some something still sure take than thank thanks that the their them then there these they thing think this those though to today too try up us very want was we well were what when
where which while who why will with would yes yet you your yours you're i'm it's that's there's let's don't can't i'll i've we're they're""".split())


def carries(text):
    """The words that carry a remark, each by its first five letters: "filling" and "fills" are one."""
    words = re.findall(r"[^\W\d_]+(?:'[a-z]+)?", text.lower())
    return {word.split("'")[0][:5] for word in words if word not in PLAIN and len(word) > 2}


def alike(one, other):
    a, b = carries(one), carries(other)
    both = len(a & b)
    return both >= 2 and 2 * both >= min(len(a), len(b))


PAIRS = (
    (True, "My disk is almost full, by the way.", "I'm running out of space, my disk is nearly full."),
    (True, "The air's got stuffy in here.", "It's stuffy, the air could do with an open window."),
    (True, "Your tea's getting cold.", "Don't forget your tea, it's cold by now."),
    (True, "Time for a stretch, you've sat a while.", "You've sat for ages. A stretch would do you good."),
    (True, "My head's stuck, it won't turn.", "Something holds my head, I can't turn it."),
    (True, "Have a sip of water?", "A sip of water would be good now."),
    (True, "It's raining outside, take an umbrella.", "Rain again. An umbrella wouldn't hurt."),
    (True, "Your meeting starts at three.", "The meeting at three starts soon."),
    (True, "I like that blue cup.", "That's a pretty blue cup you have there."),
    (True, "The light's low, shall I turn it brighter?", "It's getting dark, I could turn brighter light on."),
    (True, "You look tired, take a rest.", "Tired? A short rest might help."),
    (True, "There's a new plant on the desk!", "Is that plant on the desk new?"),
    (True, "The door slammed, was that the wind?", "That was the wind and the door, I think."),
    (True, "It's late, time for bed.", "Bed soon? It's getting late."),
    (True, "My camera can't see a thing.", "I can't see, something's wrong with my camera."),
    (False, "Your tea's getting cold.", "The air's got stuffy in here."),
    (False, "I like that blue cup.", "There's a new plant on the desk!"),
    (False, "Good morning, Ana!", "How was your trip to the sea?"),
    (False, "Welcome back!", "Did the meeting go well?"),
    (False, "That was a long call.", "Your meeting starts at three."),
    (False, "Is that a new jacket?", "You look tired, take a rest."),
    (False, "What are you reading?", "What are you drawing there?"),
    (False, "The sun's out at last.", "It's raining outside, take an umbrella."),
    (False, "Bless you!", "That sounded like a good laugh."),
    (False, "You've got a visitor.", "Time for a stretch, you've sat a while."),
    (False, "Those headphones look comfy.", "The headphones are off, so I'll say hi."),
    (False, "Your red pen rolled off the desk.", "That red book looks heavy."),
    (False, "Lunch smells good.", "Did you have lunch with Ben?"),
    (False, "I heard thunder.", "I heard somebody at the door."),
    (False, "A bird sat at the window.", "The window's open, it's cold."),
)


HEARD = 3 / 4


def whole(bus):
    """{an ask of the voice's: the share of its letters that were played to their end, by `act/progress`}; one that was done is whole."""
    letters, out = collections.Counter(), {}
    for _, topic, body in bus:
        if topic == "voice/line" and body.get("ask"):
            letters[body["ask"]] += len("".join((body.get("text") or "").split()))
    for _, topic, body in bus:
        if topic == "act/progress" and body.get("kind") == "speech" and body.get("id") in letters and body.get("status") in ("done", "stopped", "failed"):
            share = 1.0 if body["status"] == "done" else (body.get("heard") or 0) / max(1, letters[body["id"]])
            out[body["id"]] = max(share, out.get(body["id"], 0.0))
    return out


def by_ears(bus):
    """(the remarks somebody could hear, whole or nearly, how many were not, of how many nothing is told). `voice/line` says what the voice begins with, and of 25 such on the 30th six were cut (Reviewer 4, 8228783148 on #13270)."""
    share, lines, says = whole(bus), collections.Counter(), collections.defaultdict(set)
    for _, topic, body in bus:
        if topic == "voice/line" and body.get("ask"):
            lines[body["ask"]] += len("".join((body.get("text") or "").split()))
        if topic == "mind/decision" and body.get("cause") == "moment" and body.get("said") is True:
            says[lost_remarks.step(body.get("cause_id"))].update(body.get("says") or [])
    heard, not_, unknown = [], 0, 0
    for one in remarks(bus):
        its = [ask for ask in says[one[2]] if lines[ask]]
        if any(ask not in share for ask in its):
            unknown += 1
        elif sum(share[ask] * lines[ask] for ask in its) >= HEARD * sum(lines[ask] for ask in its):
            heard.append(one)
        else:
            not_ += 1
    return heard, not_, unknown


def remarks(bus):
    """[(ms it began, ms of its last line, the thought's id, its lines)] of what nobody asked for and was said, oldest first."""
    ends, lines = lost_remarks.said(bus), collections.defaultdict(list)
    for at, topic, body in bus:
        if topic == "voice/line" and body.get("ask") and not body.get("answers") and (body.get("text") or "").strip():
            lines[body["ask"]].append((at, body["text"].strip()))
    found = {}
    for _, topic, body in bus:
        name = lost_remarks.step(body.get("cause_id")) if topic == "mind/decision" and body.get("cause") == "moment" and body.get("said") is True else None
        its = sorted(line for ask in body.get("says") or [] for line in lines.get(ask, [])) if name in ends else []
        if its:
            found[name] = (its[0][0], its[-1][0], name, [text for _, text in its])
    return sorted(found.values())


def given(folder, names):
    """{the thought's id: all it was given, None where a part of it isn't in the record}, and the same of the talk that said it"""
    parts, out, talk, asked_at = {}, {}, {}, {}
    for row in rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
            continue
        if row.get("what") != "asked":
            continue
        # The talk's own rows name the wish they are for. All its rounds are one.
        wish = lost_remarks.step(of(row, "facts", "cause_id")) if row.get("by") == "talker" and of(row, "facts", "cause") == "moment" else None
        if wish in names or row.get("id") in names and row["id"] not in out:
            each = [text_of(one.get("content"), parts) for one in of(row, "words", "messages") or []]
            whole = None if None in each or not each else "\n".join(each)
            if wish in names:
                talk[wish] = None if whole is None or wish in talk and talk[wish] is None else talk.get(wish, "") + "\n" + whole
            else:
                out[row["id"]] = whole
                asked_at[row["id"]] = row.get("at_ms")
    return out, talk, asked_at


SAYING = (r"(?:said|says|told|tells|mention(?:ed|s)|ask(?:ed|s)|remind(?:ed|s)|warn(?:ed|s)|complain(?:ed|s)|remark(?:ed|s)|not(?:ed|es)|observ(?:ed|es)|comment(?:ed|s)|inform(?:ed|s)|announc(?:ed|es)|report(?:ed|s)|"
          r"wish(?:ed|es)|suggest(?:ed|s)|offer(?:ed|s)|recommend(?:ed|s)|explain(?:ed|s)|add(?:ed|s)|admit(?:ted|s)|point(?:ed|s) out|let (?:them|him|her) know)")
# The lamp says it; or it's told, asked, reminded *by* the lamp; or it's the lamp's own remark. "The lamp was told by Kim" is none of them.
OTHERS = "in another's mouth"
TELLS = re.compile(rf"\b(?:you|it|the lamp|i)\b(?!\W+(?:was|were|is|had been|has been)\b)(?:\W+\w+){{0,3}}?\W+{SAYING}\b|\b{SAYING}\b[^.!?]{{0,40}}\bby (?:you|it|the lamp)\b"
                   r"|\b(?:your|its|the lamp's) (?:own |last |earlier )?(?:remark|comment|reminder|warning|complaint|mention|suggestion|wish)\b", re.I)


def was_told(first, whole):
    if whole is None:
        return "not known"
    flat = lambda text: " ".join(text.replace('"', "'").split())
    kept, whole = whole, flat(whole)
    if any(flat(line)[:40] in whole for line in first):
        return "told"
    # What lies further back stands on the page of the day so far, in that page's own words. That the disk is full is no word of having said so: the sentence has to say that it did.
    said = " ".join(first)
    same = [one for one in re.split(r"(?<=[.!?])\s+|\n+", kept) if alike(said, one)]
    if any(TELLS.search(one) for one in same):
        return "in the page's words"
    # The page's writer is sent "you said" and isn't told that this is the lamp: "Kim said their head was stuck" stood for the lamp's own (print 4552, 4 of 36 made-up pages).
    # On the page alone: among the moments, each a line with a dash, stands word for word what somebody did say, and "Is your disk full?" is just what a person asks behind the first remark (Echo).
    page = "\n".join(line for line in kept.splitlines() if not line.lstrip().startswith("- "))
    return OTHERS if any(re.search(SAYING, one, re.I) and alike(said, one) for one in re.split(r"(?<=[.!?])\s+|\n+", page)) else "never told"


PAGE = re.compile(r"Your page of what was, from .{5,60}? to (\d\d):(\d\d) on ")
MOMENT = re.compile(r"^At (\d\d):(\d\d) on ", re.M)


def where(over, asked, whole):
    """Where a first remark that ended at `over` ms has to stand in what the thought asked at `asked` was given: by the hours that text itself bears."""
    if whole is None or asked is None:
        return "not known"
    minute = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ZONE).replace(second=0, microsecond=0)
    # A clock with no day of its own: the last time it was that late before the thought.
    def last(hour, minutes):
        one = minute(asked).replace(hour=int(hour), minute=int(minutes))
        return one if one <= minute(asked) else one - datetime.timedelta(days=1)
    page, moments = [last(*one) for one in PAGE.findall(whole)], [last(*one) for one in MOMENT.findall(whole)]
    if page and minute(over) < max(page):
        return "the page had taken it over"
    if page and minute(over) == max(page):
        return "in the page's last minute: there or in the moments"
    return "among the moments, not yet on the page" if page or moments and min(moments) <= minute(over) else "before all that it was given"


def when(at, over, asked):
    """(ms the thought was asked before its remark was said, whether that was before the last word of the first one)"""
    return None if asked is None else (at - asked, asked < over)


def count(all_, begin, whole, talk, asked_at=None):
    """[(ms, ms since the first, "the very same words" or "in other words", told?, the first's lines, its own)] of each remark from `begin` on that says again what one of the hour before did, the nearest."""
    out = []
    for n, (at, _, name, lines) in enumerate(all_):
        if at < begin:
            continue
        for before, over, _, first in reversed(all_[:n]):
            if at - before > HOUR:
                break
            text, was = " ".join(lines), " ".join(first)
            if alike(text, was) or text.lower() == was.lower():
                out.append((at, at - before, "the very same words" if text.lower() == was.lower() else "in other words", was_told(first, whole.get(name)), first, lines, was_told(first, talk.get(name)), when(at, over, (asked_at or {}).get(name)), where(over, (asked_at or {}).get(name), whole.get(name))))
                break
    return out


def tell(found, of_all):
    print("| after | said again | the very same words | in other words | the thought was told of the first | in the page's words | in another's mouth | never told | not known |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    low = 0
    for name, most in BANDS:
        its = [one for one in found if low <= one[1] < most or most == HOUR and one[1] == HOUR]
        low = most
        print(f"| {name} | {len(its)} | " + " | ".join(str(sum(one[at] == what for one in its)) for at, what in ((2, "the very same words"), (2, "in other words"), (3, "told"), (3, "in the page's words"), (3, OTHERS), (3, "never told"), (3, "not known"))) + " |")
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ZONE).strftime("%H:%M:%S")
    print("\n" + (" · ".join(f"{clock(at)} after {ago / 60_000:.0f} min, {'same words' if 'very' in how else 'other words'}, {told}, the talk {talk}" + ("" if wish is None else f", wished {wish[0] / 1000:.0f} s before, {'BEFORE the first was said' if wish[1] else 'after the first'}") + (f", {place}" if told in ("never told", OTHERS) else "") for at, ago, how, told, _, _, talk, wish, place in found) or "none"))
    print("the talk that found the words: " + ", ".join(f"{what} {sum(one[6] == what for one in found)}" for what in ("told", "in the page's words", OTHERS, "never told", "not known")) + f" · told neither there nor in the thought: {sum(one[3] == one[6] == 'never told' for one in found)}")
    late = [one for one in found if one[7]]
    print(f"wished before the first was said: {sum(one[7][1] for one in late)} of {len(late)} whose thought is in the record; of those never told in the thought: {sum(one[7][1] and one[3] == 'never told' for one in late)}")
    verdict = f"{len(found)} of {of_all} remarks said again what was said within the hour: "
    verdict += "too few to say" if of_all < 10 else "HELD" if 10 * len(found) <= of_all else "MISSED"
    print("\n" + verdict)
    return verdict


def how_good():
    right = sum(alike(one, other) is same for same, one, other in PAIRS)
    return right, f"the measure is right in {right} of {len(PAIRS)} made-up pairs: of {sum(same for same, *_ in PAIRS)} that say the same it finds {sum(same and alike(one, other) for same, one, other in PAIRS)}, and takes {sum(not same and alike(one, other) for same, one, other in PAIRS)} others for it"


def test():
    right, said = how_good()
    print(said)
    assert right >= 26, [(same, one, other) for same, one, other in PAIRS if alike(one, other) is not same]
    bus, at = [], 10_000_000
    def say(minutes, name, *lines, asked=False):
        start = at + minutes * 60_000
        bus.extend((start + 1_000 * n, "voice/line", {"ask": f"{name}-s", "text": line, **({"answers": "l-1"} if asked else {})}) for n, line in enumerate(lines))
        bus.append((start + 9_000, "mind/decision", {"cause": "line" if asked else "moment", "cause_id": f"{name}-0", "said": True, "says": [f"{name}-s"]}))
    say(0, "t-1", "My disk is almost full, by the way.")
    say(1, "t-2", "My disk is almost full, by the way.")
    say(9, "t-3", "I'm running out of space.", "My disk is nearly full.")
    say(20, "t-4", "Welcome back!")
    say(30, "t-5", "My disk is almost full.", asked=True)
    say(90, "t-6", "My disk is nearly full.")
    # By ears: the second was cut behind three letters, the third heard to nine in ten, of the fourth nothing is told.
    ends = lambda *rows: [(at, "act/progress", {"kind": "speech", "id": f"{name}-s", "status": status, **({"heard": heard} if heard is not None else {})}) for name, status, heard in rows]  # noqa: E731
    third = sum(len(line.replace(" ", "")) for line in ("I'm running out of space.", "My disk is nearly full."))
    heard, not_, unknown = by_ears(bus + ends(("t-1", "done", None), ("t-2", "stopped", 3), ("t-3", "stopped", third * 9 // 10), ("t-6", "failed", None)))
    assert ([one[2] for one in heard], not_, unknown) == (["t-1", "t-3"], 2, 1), (heard, not_, unknown)
    assert [ago for _, ago, *_ in count(heard, 0, {}, {})] == [9 * 60_000]
    assert by_ears(bus)[1:] == (0, 5) and [one[2] for one in by_ears(bus + ends(*((name, "done", None) for name in ("t-1", "t-2", "t-3", "t-4", "t-6"))))[0]] == ["t-1", "t-2", "t-3", "t-4", "t-6"]
    all_ = remarks(bus)
    assert [name for *_, name, _ in all_] == ["t-1", "t-2", "t-3", "t-4", "t-6"], all_
    whole = {"t-2": 'you said: "My disk is almost full, by the way."', "t-3": "nothing of it"}
    talk = {"t-2": "Nothing of it.", "t-3": "you said: 'My disk is almost full, by the way.'"}
    found = count(all_, 0, whole, talk)
    assert [one[6] for one in found] == ["never told", "told"], found
    # The third was wished half a minute before the first had been said, and waited for room; the second after it.
    page = "Your page of what was, from 08:01 on Monday 21 December 2026 to {} on Monday 21 December 2026:\nThey came.\nAt 09:50 on Monday:\n  - they left"
    clock_ = lambda minutes: datetime.datetime.fromtimestamp((at + minutes * 60_000) / 1000, ZONE).strftime("%H:%M")
    for text, place in ((page.format(clock_(5)), "the page had taken it over"), (page.format(clock_(1)), "in the page's last minute: there or in the moments"), (page.format(clock_(0)), "among the moments, not yet on the page"),
                        (f"At {clock_(0)} on Monday:\n  - they came", "among the moments, not yet on the page"), (f"At {clock_(4)} on Monday:\n  - they came", "before all that it was given"), ("nothing dated", "before all that it was given")):
        assert where(at + 65_000, at + 9 * 60_000, text) == place, (text, where(at + 65_000, at + 9 * 60_000, text))
    assert where(at, None, "x") == where(at, at, None) == "not known"
    kept = count(all_, 0, whole, talk, {"t-2": at + 50_000, "t-3": at - 30_000})
    assert [one[7] for one in kept] == [(10_000, False), (9 * 60_000 + 30_000, True)] and [one[7] for one in found] == [None, None], kept
    tell(kept, 20)
    # Behind an hour it's no repeat any more, and an answer is none.
    assert [(ago // 60_000, how, told) for _, ago, how, told, *_ in found] == [(1, "the very same words", "told"), (8, "in other words", "never told")], found
    _record()
    assert tell(found, len(all_)).endswith("too few to say") and tell(found, 20).endswith("HELD") and tell(found, 19).endswith("MISSED")
    disk = ["My disk is almost full, by the way."]
    for whole_, is_ in (("The day so far: they came at nine. You mentioned that your disk was almost full, and Ben laughed.", "in the page's words"), ("Your disk is almost full. You said good morning.", "never told"),
                        ("The lamp noted that its disk was almost full.", "in the page's words"), ("They were warned by the lamp that its disk is nearly full.", "in the page's words"), ("The lamp's warning that its disk was nearly full went unanswered.", "in the page's words"),
                        ("The lamp was told by Kim that the disk is almost full.", OTHERS), ("They asked the lamp whether its disk is almost full.", OTHERS),
                        ("They said the disk in their laptop is almost full.", OTHERS), ("Kim said their disk was almost full.", OTHERS), ('They worked.\n\nAt 09:44 on Monday:\n  - they said to you: "Is your disk nearly full?"', "never told"), ("You had already told them about the full disk.", "in the page's words"), ("You said: 'My disk is almost full, by the way.'", "told")):
        assert was_told(disk, whole_) == is_, (whole_, was_told(disk, whole_))
    assert was_told(["x"], None) == "not known" and count(all_, at + 5 * 60_000, whole, talk) == found[1:]


def _record():
    """What the thought and the talk were given, out of the record's own rows."""
    asked = lambda by, name, words, **facts: {"what": "asked", "by": by, "id": name, "facts": facts, "words": {"messages": [{"content": words}]}}
    each = [{"what": "part", "is": "p", "text": "you are a lamp"}, asked("stream", "t-2", {"part": "p"}), asked("talker", "d-1", "first", cause="moment", cause_id="t-2-0"), asked("talker", "d-1", "and more", cause="moment", cause_id="t-2-0"),
            asked("talker", "d-2", "his line", cause="line", cause_id="l-1"), asked("stream", "t-9", "another"), asked("talker", "d-3", {"part": "gone"}, cause="moment", cause_id="t-3-0-again-1")]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("".join(json.dumps(row) + "\n" for row in each))
        assert given(folder, {"t-2", "t-3"})[:2] == ({"t-2": "you are a lamp"}, {"t-2": "\nfirst\nand more", "t-3": None}), given(folder, {"t-2", "t-3"})


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("--bus", nargs="*", default=[])
    asked.add_argument("--record")
    asked.add_argument("--from", dest="begin", default="08:02")
    asked.add_argument("--to", default="18:00")
    asked.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    asked.add_argument("--pairs")
    asked.add_argument("--test", action="store_true")
    asked = asked.parse_args()
    if asked.test:
        test()
        return print("OK")
    ms = lambda clock: int(datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    begin, end = ms(asked.begin), ms(asked.to)
    lost_remarks.real_talk.WANTED = ("mind/decision", "voice/line", "act/progress")
    # The hour before is read too: what was said in it may be said again.
    all_, not_heard, unknown = by_ears([row for name in asked.bus for row in lost_remarks.real_talk.rows(name) if begin - HOUR <= row[0] < end])
    own = [one for one in all_ if one[0] >= begin]
    if not own:
        sys.exit(f"NOTHING READ: no remark of its own that was heard in that time ({not_heard} not heard, of {unknown} nothing is told)")
    found = count(all_, begin, *given(asked.record, {one[2] for one in own}))
    print(how_good()[1] + f"\nwith the hour before: {len(all_)} remarks were heard whole or nearly, {not_heard} were not, of {unknown} nothing is told\n")
    if unknown > len(all_):
        sys.exit("NO VERDICT: of most nobody tells whether they were heard")
    tell(found, len(own))
    if asked.pairs:
        with open(os.open(asked.pairs, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as to:
            to.writelines(json.dumps({"at": at, "min": round(ago / 60_000, 1), "told": told, "talk": talk, "first": first, "again": lines}, ensure_ascii=False) + "\n" for at, ago, _, told, first, lines, talk, *_ in found)
    return None


if __name__ == "__main__":
    main()
