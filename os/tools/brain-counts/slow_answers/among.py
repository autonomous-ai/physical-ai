#!/usr/bin/env python3
"""An answer among people takes 4.9 s, and 2.3 alone. Where does it go? From the last word of whoever asked to the lamp's first sound.

    python3 -B among.py [--from HH:MM] [--to HH:MM] [--journal FILE]... [--lines FILE] RUN...        RUN and FILE as slow.py reads them; the record alone is enough
    python3 -B among.py --test

It prints counts, clocks, times and the ends of line ids: no word anybody said, no name, no place.
--lines: the answers to these lines alone, a JSON list of ids or of rows with `line` (hear-m2's `what_they_ask.py`; with `asked: false` it is left out), and how many of them began within 4 s and later than 10. The whole record is read all the same, as what held an answer up may be another line.
Its zero is the last sound of whoever asked, its end the lamp's first sound. `voice/line` tells of an answer once it's over, so what is counted to that has the lamp's own talking in it.

slow.py begins at the last sound of the *line*. Where somebody else talks on in the same line that sound is theirs, and the wait of whoever asked isn't seen.
The parts here, each from the end of the one before:
  talk on     whoever asked is done -> the line's last sound. Their end is the last pause told before another voice was known to be in the line; where none ever
              was known, it is the line's own end and this is 0. `since their first pause` is the same from the first pause that had words: the most it can have been
  line over   -> the line is over and first read
  read again  -> its better reading, where one came before the verdict
  for it?     -> it is known for good that it was for the lamp
  read again, waited  -> its better reading came only after that, and the mind had waited for it before it asked anybody (`unless_its_reading_is_to_come`)
  first act   -> the first act that isn't speech has begun, where one came before any word: its memory read, the model asked, the call written
  acts        -> the last such act is over
  words       -> the first words are with the voice: the model asked, or asked again
  others talk in the voice, while another line was being spoken
  voice       in the voice, all else: its turn, the maker of the sound, the loudspeaker
Apart: those in which somebody else talked, in the line or in another one, between its beginning and the first sound, and those in which nobody did. Means add up, middles don't: so the table has the mean of each part, and what the middle and nine in
ten of the whole would be if that part were gone.
With the mind's journal (`-o short-unix` is best; by the ordinary one, in whole seconds, "before it begins" is up to 1 s short and "to the voice" as much long), `words` is laid out once more, for the answers it has: its zero is the moment the answer began in the mind, and not
the verdict, so what the mind waits for before it begins stands apart."""
import argparse
import bisect
import collections
import datetime
import json
import os
import re
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow

slow.WANTED += ("call/pause", "world/state")
# Several parts gone at once (Builder 2b on #13122, 29 Dec). None of these is the row: that others talk on in the same line is the lamp's not knowing that whoever asked is done, and a person would answer them.
TOGETHER = {"others talk, both ways": ("talk on", "others talk"), "the better reading, both ways": ("read again", "read again, waited"),
            "both of these": ("talk on", "others talk", "read again", "read again, waited"), "all but the line's end and the voice": ("talk on", "others talk", "read again", "read again, waited", "for it?", "words")}
PARTS = ("talk on", "line over", "read again", "for it?", "read again, waited", "first act", "acts", "words", "others talk", "voice")
SOONER = 270  # What asking as the silence begins would win at the most (Sounds, #13122 8179076344).
A_TALK = 25_000  # Builder 4's, #13122 8180634430.
LASTS = 500  # `hearing/turn` is said again every 100 ms while a line is open


MIND = re.compile(r"pai-mind: line (\S+): [a-z_ ]+; first words (\d+) ms, the end (\d+) ms after it came; \d+ acts; model 1: asked at (\d+) ms, begun at (\d+) ms")
# What it waited for and read before the model was asked, each by the name the program gives it.
NAMED = re.compile(r"pai-mind: (reads|waits) for (\S+): (.+)$")
# By `unheard_first` the talk's own first piece ends that wait, so it's how long the talk's model took; the question itself holds nobody up. Read as a wait it was taken for the mind's largest (31 Dec, #13270).
CALLED = {"wait: not to be heard": "the talk's model, to its first piece"}
IN_THE_MIND = ("before it begins", "reads", "the model", "to its first words", "to the voice")


def journal(names, near=None):
    """By line: when its answer began in the mind (unix ms), and from there to the ask, to the model's first piece, to the first words. `near`: a time of the record, for a journal without a year."""
    lines = {}
    for name in names:
        with slow.opened(name) as file:
            for text in file:
                if (found := MIND.search(text)) and (at := slow.when(text, near)) is not None:
                    line, first, end, asked, begun = found.groups()
                    lines.setdefault(line, (at - int(end), int(asked), int(begun), int(first)))
    if names and not lines:
        # The whole table was simply not there, and nobody was told (31 Dec, #13270).
        sys.exit(f"{', '.join(names)}: not one answer of pai-mind in it whose time can be read")
    return lines


TO_THE_VOICE = 14  # From the first words written to the voice's ask, ms, the middle on real lamps, whose record and journal go by one clock: 10 to 21 in 14 prints of 29 and 30 December.


def by_one_clock(said, minds):
    """The mind's times on the record's clock, and by how much they were off. A played list's record is stamped by another computer than the lamp's journal, 0.3 to 0.5 s apart (30 and 31 Dec):
    each answer then stood as "before it begins 507 ms", and nothing was left for the model. Of fewer than five answers nobody can tell."""
    behind = [minds[one["line"]][0] + minds[one["line"]][3] - one["ask"] for one in said if one["line"] in minds]
    off = slow.middle(behind, 0.5) + TO_THE_VOICE if len(behind) >= 5 else 0
    if abs(off) < 50:
        return minds, 0
    return {line: (began - off, *rest) for line, (began, *rest) in minds.items()}, off


def by_name(names):
    """By line: each read and each wait before the model is asked, in ms. The reads go side by side, the waits one behind the other."""
    lines = collections.defaultdict(dict)
    for name in names:
        with slow.opened(name) as file:
            for text in file:
                if found := NAMED.search(text.rstrip()):
                    for what, ms in re.findall(r"([a-z][a-z' ]*?) (\d+) ms", found[3]):
                        name = f"{found[1][:-1]}: {what.strip()}"
                        lines[found[2]].setdefault(CALLED.get(name, name), int(ms))
    return dict(lines)


def waited_for_itself(laid, said, least=3_000):
    """Answers that didn't begin for `least` ms though the line was settled, to a line that began before another one which was settled first: such an older line waits
    until nobody is being answered, and without `84646b2d7d` for its own answer too (30 Dec, 17:43:58, 70 s). Each with its wait; by the times, so a sign and no proof."""
    out = []
    for one, parts in laid:
        newer = [other for other in said if other["line"] != one["line"] and other["from"] > one["from"] and other["thinks_from"] <= one["thinks_from"]]
        if parts[0] >= least and newer and one["thinks_from"] - max(other["thinks_from"] for other in newer) <= 60_000:
            out.append((one, parts[0]))
    return out


def tell_names(laid, named):
    """Which of them took the time, over all answers, and by itself where the mind read for 1.5 s and more."""
    have = [(one, parts, named[one["line"]]) for one, parts in laid if one["line"] in named]
    if not have:
        return ["no reads and waits by name in the journal", ""]
    out = [f"## before the model is asked, by the program's own names, of {len(have)} answers", "", "| | mean, ms | nine in ten | the longest | in how many over 0.5 s |", "|---|---:|---:|---:|---:|"]
    for what in sorted({what for _, _, some in have for what in some}, key=lambda what: -sum(some.get(what, 0) for _, _, some in have)):
        took = [some.get(what, 0) for _, _, some in have]
        if max(took) >= 100:
            out.append(f"| {what} | {sum(took) / len(took):.0f} | {slow.middle(took, 0.9)} | {max(took)} | {sum(ms > 500 for ms in took)} |")
    out.append("")
    for one, parts, some in have:
        if parts[1] >= 1_500:
            out.append(f"  {slow.clock(one['at'])}  reads {parts[1]:.0f}: " + (", ".join(f"{what} {ms}" for what, ms in sorted(some.items(), key=lambda had: -had[1]) if ms >= 100) or "none of them 0.1 s: it's something without a name") + f"   {one['line'][-14:]}")
    return out + [""]


def in_the_mind(one, told_of):
    """`words` of one answer in the mind's own parts."""
    began, asked, begun, first = told_of
    marks = [one["thinks_from"], began, began + asked, began + begun, began + first, one["ask"]]
    for n in range(1, len(marks)):
        marks[n] = min(max(marks[n], marks[n - 1]), one["ask"])
    return [b - a for a, b in zip(marks, marks[1:])]


def spoken(told):
    """When each line was being spoken: stretches in ms, by the state as it was told."""
    lines = collections.defaultdict(list)
    for at, topic, body in told:
        if topic != "hearing/turn":
            continue
        some = lines[body["line"]]
        if body["state"] in ("speaking", "resumed", "goes_on"):
            if some and at - some[-1][1] <= LASTS:
                some[-1][1] = at
            else:
                some.append([at, at])
        elif some and some[-1][1] < at <= some[-1][1] + LASTS:
            some[-1][1] = at
            some.append([at, at - LASTS - 1])  # a pause: what comes next begins anew
    return {line: [(a, b) for a, b in some if b > a] for line, some in lines.items()}


def covered(stretches, a, b):
    """How much of a to b lies in any of them."""
    whole, end = 0, a
    for since, until in sorted(stretches):
        since, until = max(since, end), min(until, b)
        if until > since:
            whole, end = whole + until - since, until
    return whole


def lay_out(told):
    told = sorted(told, key=lambda one: one[0])
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress", "call/pause") and body.get("at_us")]
    times = [at for at, _ in clocks]

    def wall(us, near):
        here = bisect.bisect(times, near)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return (us + some[len(some) // 2]) / 1000

    if not clocks:
        return [], 0
    lines = collections.defaultdict(lambda: {"start": None, "end": None, "finals": [], "told": [], "why": None, "open": None, "pauses": [], "other": None, "verdict": None, "again": None, "better": None})
    decided, asked, acts, views = {}, {}, collections.defaultdict(list), []
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("opened", "person") != "typed":
            line = lines[body["line"]]
            line["start"] = line["start"] or wall(body["start_us"], at)
            if body.get("final"):
                line["finals"].append(at)
                line["told"].append((at, (body.get("again"), body.get("words"))))
                # Still being read again, or how that went: the first word of it after the verdict.
                if body.get("again") not in (None, "coming") and line["again"] == "coming":
                    line["better"] = at
                line["again"] = body.get("again")
                if line["end"] is None and body.get("sound"):
                    line["end"] = wall(body["start_us"] + body["sound"]["for_ms"] * 1000, at)
            else:
                if body.get("another_voice") and line["other"] is None:
                    line["other"] = at
                # The question whose words they are has a moment too, and nobody paused there (Builder 2b on #13122, 29 Dec).
                if body.get("until_us") and not body.get("since_name") and (body.get("words") or "").strip():
                    line["pauses"].append((at, wall(body["until_us"], at)))
        elif topic == "call/pause" and (body.get("others_follow") or body.get("theirs")):
            line = lines[body["line"]]
            line["other"] = min(line["other"] or at, at)
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            line = lines[body["line"]]
            # Better words may take a yes back, and the last word on a line is what it was (Brain Loop and Customize on #13122, 29 Dec).
            line["open"] = body["called"]["open"]
            if not line["open"]:
                continue
            line["why"] = line["why"] or body["called"].get("why")
            line["verdict"] = line["verdict"] or at
        elif topic == "mind/decision" and body.get("cause") == "line":
            for name in [body["cause_id"], *body.get("also", [])]:
                decided.setdefault(body["id"], name)
        elif topic == "act/progress":
            acts[body["id"]].append((wall(body["at_us"], at), body))
        elif topic == "world/state":
            views.append((at, body.get("people_in_view") or 0))
    of_line = lambda body: next((name for name in (decided.get(body.get("cause"), body.get("cause")), body.get("asked_by")) if name in lines), None)
    speech, done = {}, collections.defaultdict(list)
    for id_, told_of in acts.items():
        first = told_of[0][1]
        line = next(filter(None, (of_line(body) for _, body in told_of)), None)
        if line is None:
            continue
        begun = next(((at, body) for at, body in told_of if body["status"] == "started"), None)
        if first["kind"] == "speech":
            if begun and (line not in speech or begun[0] < speech[line][0]):
                speech[line] = (begun[0], begun[0] - begun[1]["took_ms"])
        else:
            over = next((at for at, body in told_of if body["status"] in ("done", "failed", "stopped")), None)
            began = begun[0] if begun else over
            if began is not None:
                done[line].append((began, over or began, first["what"].split(".")[0]))
    said, talk = [], spoken(told)
    # When its own words ended: behind them somebody is in a talk with it.
    ends = sorted(at for told_of in acts.values() if told_of[0][1]["kind"] == "speech" for at, body in told_of if body["status"] in ("done", "stopped"))
    seen = [at for at, _ in views]
    for name, line in lines.items():
        if line["end"] is None or line["verdict"] is None or name not in speech:
            continue
        sound, ask = speech[name]
        before = [until for at, until in line["pauses"] if line["other"] is None or at < line["other"]]
        own = min(before[-1], line["end"]) if line["other"] is not None and before else line["end"]
        first_pause = min([until for _, until in line["pauses"]] + [line["end"]])
        # What was read when it was judged, as it was told first: it is said again every second until the mind has it, and that time is no reader's (Customize on #13122, 29 Dec).
        again = line["finals"][0]
        if had := [one for one in line["told"] if one[0] <= line["verdict"]]:
            again = next(had[n][0] for n in range(len(had)) if all(one[1] == had[-1][1] for one in had[n:]))
        # An act that ended after the words were asked for held nothing up.
        ahead = [act for act in done[name] if act[0] < ask and act[1] <= ask]
        marks = [own, line["end"], line["finals"][0], again, line["verdict"], line["better"] or 0, min((act[0] for act in ahead), default=0), max((act[1] for act in ahead), default=0), ask, sound]
        for n in range(1, len(marks)):
            marks[n] = min(max(marks[n], marks[n - 1]), sound)
        parts = [b - a for a, b in zip(marks, marks[1:])]
        others = covered([one for other, some in talk.items() if other != name for one in some], marks[-2], sound)
        parts[-1:] = [others, parts[-1] - others]
        at = bisect.bisect_right(seen, own) - 1
        spoke = bisect.bisect_right(ends, line["start"])
        in_talk = spoke > 0 and line["start"] - ends[spoke - 1] <= A_TALK
        how = "by its name, or a hand" if line["why"] not in ("for_me", None) else "by the words, within 25 s of its own" if in_talk else "by the words, a first line"
        said.append({"back": not line["open"], "how": how, "at": own, "from": line["start"], "until": line["end"], "line": name, "all": sound - own, "most": sound - first_pause, "view": views[at][1] if at >= 0 else None, "ask": marks[-2], "thinks_from": marks[-3], "other": line["other"] is not None,
                     "among": line["other"] is not None or covered([one for other, some in talk.items() if other != name for one in some], line["start"], sound) > 0,
                     "did": sorted({act[2] for act in ahead}), **dict(zip(PARTS, parts))})
    # For the lamp, and never answered aloud: they are in no time here. Those whose yes was taken back stand by themselves.
    quiet = [line["open"] for name, line in lines.items() if line["verdict"] is not None and name not in speech]
    return sorted(said, key=lambda one: one["at"]), collections.Counter("for it" if one else "taken back" for one in quiet)


def meanwhile(told, one, minds):
    """What was under way while the mind held this answer back, from its verdict to the ask: what the lamp said, whose lines were for it, who was answered. Clocks and codes alone."""
    since, until = one["thinks_from"] - 5_000, one["ask"]
    rows, names = [], {}
    short = lambda line: names.setdefault(line, "this" if line == one["line"] else f"line {len(names) + 1}")
    decided = {body["id"]: body["cause_id"] for _, topic, body in told if topic == "mind/decision" and body.get("cause") == "line"}
    lines = {body["line"] for _, topic, body in told if topic == "hearing/line"}
    for at, topic, body in told:
        if not since <= at <= until:
            continue
        if topic == "act/progress" and body["kind"] == "speech":
            cause = decided.get(body.get("cause"), body.get("cause"))
            whose = f"to {short(cause)}" if cause in lines else "of its own"
            rows.append((at, f"it speaks {whose}: {body['status']}{' (' + body['why'] + ')' if body.get('why') else ''}"))
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            if body["called"]["open"] or body["line"] == one["line"]:
                rows.append((at, f"{short(body['line'])} settled {'for the lamp, ' + str(body['called'].get('why')) if body['called']['open'] else 'not for it'}"))
        elif topic == "call/pause" and body.get("leaves"):
            rows.append((at, f"{short(body['line'])} leaves the answer to {short(body['leaves'])} as it is"))
        elif topic == "mind/decision" and body.get("cause") == "line":
            rows.append((at, f"answer to {short(body['cause_id'])}{' and others' if body.get('also') else ''}: {'said' if body.get('said') else 'quiet, ' + str(body.get('quiet'))}{', over ' + str(body['over']) if body.get('over') else ''}"))
    if one["line"] in minds:
        rows.append((minds[one["line"]][0], "the mind begins with this one"))
    rows.append((one["thinks_from"], "from here on it could have begun"))
    out = [f"  {slow.clock(one['at'])}  words {one['words']:.0f}   {one['line'][-14:]}"]
    for at, what in sorted(rows):
        if out[-1].split("  ", 3)[-1] != what:
            out.append(f"      {(at - one['thinks_from']) / 1000:+.1f} s  {what}")
    return out


def usual_of(said):
    """What each part takes in the middle where nobody else talked."""
    alone = [one for one in said if not one["among"]]
    return {part: slow.middle([one[part] for one in alone]) for part in PARTS} if alone else None


def tell(name, some, usual=None):
    if not some:
        return [f"## {name}: no answer", ""]
    whole, slow_ = [one["all"] for one in some], [one for one in some if one["all"] > slow.SLOW_MS]
    s = lambda ms: f"{ms / 1000:.1f}"
    out = [f"## {name}: {len(some)} answers, the middle {s(slow.middle(whole))} s, nine in ten {s(slow.middle(whole, 0.9))} s, over 4 s: {len(slow_)}",
           f"another voice known in the line: {sum(one['other'] for one in some)}; acted before a word: {sum(bool(one['did']) for one in some)}; "
           f"since their first pause: the middle {s(slow.middle([one['most'] for one in some]))} s, nine in ten {s(slow.middle([one['most'] for one in some], 0.9))} s", "",
           "| part | mean, ms | share | in how many over 0.5 s | the largest in | without it: middle, s | nine in ten | over 4 s | no slower than alone: middle, s | over 4 s |", "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    largest = collections.Counter(max(PARTS, key=lambda part: one[part]) for one in some)
    for part in PARTS:
        left = [one["all"] - one[part] for one in some]
        out.append(f"| {part} | {sum(one[part] for one in some) / len(some):.0f} | {100 * sum(one[part] for one in some) / max(sum(whole), 1):.0f}% | {sum(one[part] > 500 for one in some)} | "
                   f"{largest[part]} | {s(slow.middle(left))} | {s(slow.middle(left, 0.9))} | {sum(ms > slow.SLOW_MS for ms in left)} |{as_alone(some, [part], usual)}")
    out.append(f"| all of them | | | | | | | |{as_alone(some, PARTS, usual)}")
    out += ["", "| gone together | the middle, s | nine in ten | over 4 s |", "|---|---:|---:|---:|"]
    for what, parts in TOGETHER.items():
        left = [one["all"] - sum(one[part] for part in parts) for one in some]
        out.append(f"| {what} | {s(slow.middle(left))} | {s(slow.middle(left, 0.9))} | {sum(ms > slow.SLOW_MS for ms in left)} |")
    # The better reading begins at the line's last pause and takes as long as it takes: a line that is known to be over sooner waits for it all the longer (Hear 2 on #13122, 29 Dec).
    for what, gains in ((f"the line over {SOONER / 1000:.2f} s sooner, if nothing waited for the reading", lambda one: True),
                        ("the same, but not where the reading was waited for", lambda one: one["read again"] + one["read again, waited"] < 50)):
        left = [one["all"] - min(SOONER, one["line over"]) * gains(one) for one in some]
        out.append(f"| {what} | {slow.middle(left) / 1000:.2f} | {slow.middle(left, 0.9) / 1000:.2f} | {sum(ms > slow.SLOW_MS for ms in left)} |")
    out.append(f"\nthe reading was waited for, 0.05 s or more, in {sum(one['read again'] + one['read again, waited'] >= 50 for one in some)} of {len(some)}; the whole wait to a hundredth: {slow.middle(whole) / 1000:.2f}, {slow.middle(whole, 0.9) / 1000:.2f}")
    return out + [""]


def as_alone(some, parts, usual):
    """The two last cells: the wait if these `parts` took no longer than they do in the middle where nobody else talked. What a part takes at all nobody gets away; what others add to it might be."""
    if usual is None:
        return " | |"
    left = [one["all"] - sum(max(0, one[part] - usual[part]) for part in parts) for one in some]
    return f" {slow.middle(left) / 1000:.1f} | {sum(ms > slow.SLOW_MS for ms in left)} |"


TROUBLE = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
OF_IT = {"sorry", "again", "slow", "answer", "thoughts", "ask"}


def another_lamps(told):
    """The lines that a second lamp in the same room said: three in four of a line's words come from the sentences it says in trouble (hear-m2's `their_lines.py`, #13165 8204799019). For counts alone, never for a lamp."""
    words = {}
    for _, topic, body in told:
        if topic == "hearing/line" and (body.get("words") or "").strip():
            words[body["line"]] = re.findall(r"[a-z']+", body["words"].lower())
    return {line for line, all_ in words.items() if all_ and sum(one in TROUBLE for one in all_) >= 0.75 * len(all_) and OF_IT & set(all_)}


def without_another_lamp(said, told):
    """The heads of the tables once more, without its answers to such a line. What the other lamp says behind a person's question stays in: it's a voice in the room."""
    its = another_lamps(told)
    left = [one for one in said if one["line"] not in its]
    if len(left) == len(said):
        return ["", f"a second lamp in the room: {len(its)} lines by their words, none of them answered", ""]
    out = ["", f"**without the {len(said) - len(left)} answers to a second lamp in the room** ({len(its)} lines of its by their words):", "", "| | answers | the middle, s | nine in ten | over 4 s |", "|---|---:|---:|---:|---:|"]
    for name, some in groups(left):
        times = [one["all"] for one in some]
        out.append(f"| {name} | {len(some)} | " + (f"{slow.middle(times) / 1000:.1f} | {slow.middle(times, 0.9) / 1000:.1f} | {sum(one > 4_000 for one in times)} |" if times else "- | - | - |"))
    return [*out, ""]


def groups(said):
    """All, and by whether others talked; each once more without those whose yes was taken back, where it has any (Customize on #13122, 29 Dec)."""
    for name, some in (("all", said), ("somebody else talked meanwhile", [one for one in said if one["among"]]), ("called by its name, or by a hand, and somebody else talked", [one for one in said if one["among"] and one["how"] == "by its name, or a hand"]), ("nobody else talked", [one for one in said if not one["among"]])):
        yield name, some
        left = [one for one in some if not one["back"]]
        if len(left) < len(some):
            yield f"{name}, without the {len(some) - len(left)} whose yes was taken back", left


def by_how(said):
    """How it was known that the line was the lamp's: whom a first line without the name is for is asked before whether they are done, from 30 Dec on, and that costs those lines alone."""
    s, out = lambda ms: f"{ms / 1000:.1f}", ["| how the line was the lamp's | answers | the middle, s | nine in ten | over 4 s | of these nobody else talked | their middle, s |", "|---|---:|---:|---:|---:|---:|---:|"]
    for how in ("by its name, or a hand", "by the words, within 25 s of its own", "by the words, a first line"):
        some = [one["all"] for one in said if one["how"] == how]
        alone = [one["all"] for one in said if one["how"] == how and not one["among"]]
        out.append(f"| {how} | {len(some)} | {s(slow.middle(some))} | {s(slow.middle(some, 0.9))} | {sum(ms > slow.SLOW_MS for ms in some)} | {len(alone)} | {s(slow.middle(alone))} |")
    return out + [""]


def lines_of(name):
    with open(name) as file:
        # A row that says itself that nothing was asked in it is no request: whatever the lamp said there, nobody waited for it.
        return {one["line"] if isinstance(one, dict) else one for one in json.load(file) if not (isinstance(one, dict) and one.get("asked") is False)}


def tell_these(said, told, wanted):
    """Of the lines asked for: how many are in this record, how many were answered aloud, and how long they waited."""
    here = wanted & {body["line"] for _, topic, body in told if topic == "hearing/line"}
    times = [one["all"] for one in said]
    out = [f"of {len(wanted)} lines asked for {len(here)} are in this record, {len(said)} of them answered aloud with a time"]
    if times:
        out.append(f"**their last sound to its first sound: the middle {slow.middle(times) / 1000:.1f} s, nine in ten {slow.middle(times, 0.9) / 1000:.1f} s; within 4 s {sum(ms <= slow.SLOW_MS for ms in times)} of {len(times)}, later than 10 s {sum(ms > 10_000 for ms in times)}**")
    return out + [""]


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--journal", action="append", default=[])
    asks.add_argument("--lines")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    told = [row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends]
    print("\n".join(slow.missing(told, slow.WANTED)))
    said, silent = lay_out(told)
    if args.lines:
        wanted = lines_of(args.lines)
        said = [one for one in said if one["line"] in wanted]
        print("\n".join(tell_these(said, told, wanted)))
        silent = {"for it": "not counted here", "taken back": "not counted here"}
    print(f"{len(said)} answers said aloud, {sum(one['back'] for one in said)} of them to a line whose yes was taken back later; not answered aloud: {silent['for it']} for the lamp to the end, {silent['taken back']} taken back; by topic: {dict(collections.Counter(topic for _, topic, _ in told))}\n")
    print("\n".join(without_another_lamp(said, told)))
    usual = usual_of(said)
    for name, some in groups(said):
        print("\n".join(tell(name, some, usual)))
    print("\n".join(by_how(said)))
    minds, off = by_one_clock(said, journal(args.journal, told[-1][0] if told else None))
    if off:
        print(f"the journal's clock is {off:.0f} ms {'ahead of' if off > 0 else 'behind'} the record's, by when the voice was asked; put right below\n")
    laid = [(one, in_the_mind(one, minds[one["line"]])) for one in said if one["line"] in minds]
    if args.journal and not laid:
        print("**THE JOURNAL HAS NONE OF THESE ANSWERS: is it of the same minutes?**\n")
    if laid:
        print(f"## `words` in the mind, of the {len(laid)} answers whose journal is there\n\n| ms | " + " | ".join(IN_THE_MIND) + " |\n|---|" + "---:|" * len(IN_THE_MIND))
        for what, some in (("mean", None), ("the middle", 0.5), ("nine in ten", 0.9)):
            by = [[parts[n] for _, parts in laid] for n in range(len(IN_THE_MIND))]
            print(f"| {what} | " + " | ".join(f"{sum(one) / len(one) if some is None else slow.middle(one, some):.0f}" for one in by) + " |")
        print()
        for one, parts in laid:
            if one["words"] >= 1_500:
                print(f"  {slow.clock(one['at'])}  words {one['words']:.0f}: " + ", ".join(f"{name} {ms:.0f}" for name, ms in zip(IN_THE_MIND, parts) if ms >= 100) + f"   {one['line'][-14:]}")
        print()
        print("\n".join(tell_names(laid, by_name(args.journal))))
        itself, long = waited_for_itself(laid, said), sum(parts[0] >= 3_000 for _, parts in laid)
        print(f"settled, and not begun for 3 s and more: {long} of {len(laid)}; of these {len(itself)} to a line older than one that was settled before it"
              + "".join(f"\n  {slow.clock(one['at'])}  {ms / 1000:.1f} s   {one['line'][-14:]}" for one, ms in itself) + "\n")
    held = [one for one in said if one["words"] >= 2_500]
    if held:
        print("what was under way while the mind held one back, 2.5 s and more:")
        for one in held:
            print("\n".join(meanwhile(told, one, minds)))
        print()
    print("each answer, the parts over 0.2 s:")
    for one in said:
        print(f"  {slow.clock(one['at'])}  {one['all'] / 1000:.1f} s ({one['most'] / 1000:.1f} at most), {one['view']} in view{', another voice in it' if one['other'] else ''}{', acted: ' + '+'.join(one['did']) if one['did'] else ''}   "
              + ", ".join(f"{part} {one[part]:.0f}" for part in PARTS if one[part] >= 200) + f"   {one['line'][-14:]}")


def test():
    """One among three people, whose neighbour talks on in the line, and it turns its light first; one alone, answered straight."""
    base = 1_798_000_000_000
    us = lambda ms: ms * 1000
    row = lambda at, topic, **body: (base + at, topic, body)
    told = [
        row(0, "world/state", people_in_view=3),
        # Asks from 1,000 to 3,000; somebody else talks on to 6,000, known at 4,500.
        row(3_300, "hearing/line", line="a", final=False, start_us=us(1_000), words="w w", until_us=us(3_000)),
        row(4_500, "hearing/line", line="a", final=False, start_us=us(1_000), words="w w w", until_us=us(4_400), another_voice=True),
        row(6_500, "hearing/line", line="a", final=True, start_us=us(1_000), words="w", sound={"for_ms": 5_000}),
        row(6_700, "call/verdict", line="a", settled=True, called={"open": True}, at_us=us(6_700)),
        # Read again: the mind waits for it, 300 ms.
        row(6_600, "hearing/line", line="a", final=True, start_us=us(1_000), words="w", again="coming"),
        row(7_000, "hearing/line", line="a", final=True, start_us=us(1_000), words="w w", again="better"),
        row(9_000, "mind/decision", id="d", cause="line", cause_id="a", acts=[]),
        row(7_500, "act/progress", id="l", status="started", kind="light", what="light.warm", cause="d", at_us=us(7_500), took_ms=100),
        row(7_600, "act/progress", id="l", status="done", kind="light", what="light.warm", cause="d", at_us=us(7_600), took_ms=200),
        # Its words are with the voice at 8,500; somebody speaks until 10,000; it sounds at 10,400.
        *[row(at, "hearing/turn", line="b", state="speaking") for at in range(8_600, 10_000, 100)], row(10_000, "hearing/turn", line="b", state="pausing"),
        row(10_400, "act/progress", id="s", status="started", kind="speech", what="say", cause="d", at_us=us(10_400), took_ms=1_900),
        # An act that ends after the words were asked for held nothing up.
        row(8_300, "act/progress", id="m", status="started", kind="move", what="move.nod", cause="d", at_us=us(8_300), took_ms=10),
        row(9_900, "act/progress", id="m", status="done", kind="move", what="move.nod", cause="d", at_us=us(9_900), took_ms=1_600),
        row(20_000, "world/state", people_in_view=1),
        row(22_800, "hearing/line", line="c", final=True, start_us=us(21_000), words="w", sound={"for_ms": 1_000}),
        row(22_900, "call/verdict", line="c", settled=True, called={"open": True}, at_us=us(22_900)),
        row(24_000, "act/progress", id="t", status="started", kind="speech", what="say", cause="c", at_us=us(24_000), took_ms=400),
        row(30_000, "call/verdict", line="q", settled=True, called={"open": True}, at_us=us(30_000)),
    ]
    said, silent = lay_out(told)
    parts = [{part: round(one[part]) for part in PARTS} for one in said]
    assert parts[0] == dict(zip(PARTS, (3_000, 500, 100, 100, 300, 500, 100, 900, 1_400, 500))), parts[0]
    assert (round(said[0]["all"]), round(said[0]["most"]), said[0]["view"], said[0]["did"], dict(silent)) == (7_400, 7_400, 3, ["light"], {"for it": 1}), said[0]
    assert [one["among"] for one in said] == [True, False]
    # The mind's journal of the second: it began 100 ms after the verdict, asked after 50, first piece after 300, first words after 400.
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
        file.write(f"{(base + 24_500) / 1000:.3f} lamp pai-mind[1]: pai-mind: line c: whole; first words 400 ms, the end 1500 ms after it came; 0 acts; model 1: asked at 50 ms, begun at 300 ms, done at 900 ms\n")
        file.flush()
        assert [round(ms) for ms in in_the_mind(said[1], journal([file.name])["c"])] == [100, 50, 250, 100, 200]
        # The same line under each date a journal may have; and one that has none of them stops the count.
        behind, moment = "lamp pai-mind[1]: pai-mind: line c: whole; first words 400 ms, the end 1500 ms after it came; 0 acts; model 1: asked at 50 ms, begun at 300 ms, done at 900 ms\n", datetime.datetime.fromtimestamp((base + 24_500) / 1000, slow.ZONE)
        for head, late in ((moment.isoformat(), 0), (moment.strftime("%Y-%m-%dT%H:%M:%S%z"), 500), (moment.strftime("%b %d %H:%M:%S"), 500), (moment.strftime("%b %d %H:%M:%S.%f"), 0)):
            with tempfile.NamedTemporaryFile("w", suffix=".txt") as other:
                other.write(f"{head} {behind}")
                other.flush()
                began = journal([other.name], base)["c"][0]
                assert 0 <= base + 23_000 - began <= late + (base % 1000 + 1_000 if late else 1), (head, base + 23_000 - began)
        with tempfile.NamedTemporaryFile("w", suffix=".txt") as other:
            other.write(f"yesterday {behind}")
            other.flush()
            try:
                journal([other.name], base)
            except SystemExit as why:
                assert "whose time can be read" in str(why)
            else:
                raise AssertionError("a journal without a date passed")
        file.write("1.0 lamp pai-mind[1]: pai-mind: reads for c: world 2 ms, memory 190 ms\n1.0 lamp pai-mind[1]: pai-mind: waits for c: the talk begun 0 ms, their answer 0 ms, the rest 3950 ms, not to be heard 0 ms\n")
        file.flush()
        named = by_name([file.name])
        assert named["c"]["wait: the rest"] == 3_950 and named["c"]["read: memory"] == 190 and named["c"]["the talk's model, to its first piece"] == 0, named
        text = "\n".join(tell_names([(said[1], [0, 4_000, 0, 0, 0])], named))
        assert "| wait: the rest | 3950 | 3950 | 3950 | 1 |" in text and "reads 4000: wait: the rest 3950, read: memory 190" in text, text
    beside = [*told, row(23_000, "act/progress", id="o", status="started", kind="speech", what="say", at_us=us(23_000), took_ms=100),
              row(23_300, "act/progress", id="o", status="done", kind="speech", what="say", at_us=us(23_300), took_ms=400)]
    text = "\n".join(meanwhile(sorted(beside, key=lambda one: one[0]), said[1], {}))
    assert "+0.1 s  it speaks of its own: started" in text and "+0.4 s  it speaks of its own: done" in text and "this settled for the lamp, None" in text, text
    # Of the two one waited among others: each of its parts no slower than in the other's answer.
    usual = usual_of(said)
    assert usual == {part: said[1][part] for part in PARTS}, usual
    text = "\n".join(tell("one", said[:1], usual))
    assert "| talk on | 3000 | 41% | 1 | 1 | 4.4 | 4.4 | 1 | 4.4 | 1 |" in text and "| all of them | | | | | | | | 1.7 | 0 |" in text, text
    assert usual_of(said[:1]) is None and "| 1 | | |" in "\n".join(tell("one", said[:1]))
    assert parts[1] == dict(zip(PARTS, (0, 800, 0, 100, 0, 0, 0, 700, 0, 400))), parts[1]
    assert all(abs(sum(one[part] for part in PARTS) - one["all"]) < 1 for one in said)
    # Asked whose words they are at 3,900, while the neighbour spoke: whoever asked was done at 3,000 all the same.
    whose = lay_out([*told, row(4_000, "hearing/line", line="a", final=False, start_us=us(1_000), words="w w w", until_us=us(3_900), since_name=True)])[0][0]
    assert round(whose["talk on"]) == 3_000, whose
    # A yes that better words take back, of one answered and of one never answered.
    no = lambda at, line: row(at, "call/verdict", line=line, settled=True, called={"open": False}, at_us=us(at))
    back, never = lay_out(sorted([*told, no(22_950, "c"), no(30_100, "q")], key=lambda one: one[0]))
    assert [one["back"] for one in back] == [False, True] and dict(never) == {"taken back": 1}, (back, never)
    assert [(name, len(some)) for name, some in groups(back)] == [("all", 2), ("all, without the 1 whose yes was taken back", 1), ("somebody else talked meanwhile", 1),
                                                                  ("called by its name, or by a hand, and somebody else talked", 0), ("nobody else talked", 1),
                                                                  ("nobody else talked, without the 1 whose yes was taken back", 0)]
    # Its better reading, said again twice until the mind had it: the reader took 200 ms, however often that was told.
    for repeats in (0, 1, 2):
        again = [row(at, "hearing/line", line="r", final=True, start_us=us(1_000), words="w w", again="better") for at in (2_300, *[2_300 + 100 * n for n in range(1, repeats + 1)])]
        one = lay_out([row(2_100, "hearing/line", line="r", final=True, start_us=us(1_000), words="w", again="coming", sound={"for_ms": 1_000}), *again,
                       row(2_700, "call/verdict", line="r", settled=True, called={"open": True, "why": "for_me"}, at_us=us(2_700)), row(3_000, "act/progress", id="v", status="started", kind="speech", what="say", cause="r", at_us=us(3_000), took_ms=100)])[0][0]
        assert (round(one["read again"]), round(one["for it?"]), one["how"]) == (200, 400, "by the words, a first line"), (repeats, one)
    # The answer to line "c" was one to a second lamp's trouble; a person who says "sorry" among other words isn't taken for it.
    trouble = [*told, row(100, "hearing/line", line="c", final=True, words="Sorry, I couldn't answer that just now. Could you ask me again?"), row(101, "hearing/line", line="p", final=True, words="Sorry, can you ask Anna where the scissors are?")]
    assert another_lamps(trouble) == {"c"}, another_lamps(trouble)
    text = "\n".join(without_another_lamp(said, trouble))
    assert "without the 1 answers to a second lamp" in text and "| all | 1 |" in text, text
    assert "none of them answered" in "\n".join(without_another_lamp(said, told))
    old = {"line": "old", "from": 1_000, "thinks_from": 9_000}
    new = {"line": "new", "from": 5_000, "thinks_from": 8_000}
    assert [ms for _, ms in waited_for_itself([(old, [70_000]), (new, [4_000])], [old, new])] == [70_000]
    assert waited_for_itself([(old, [200])], [old, new]) == [] == waited_for_itself([(old, [70_000])], [old, {**new, "thinks_from": 9_500}])
    # Asked for by their lines: "c" was answered, "z" isn't in the record.
    with tempfile.NamedTemporaryFile("w", suffix=".json") as file:
        file.write(json.dumps([{"line": "c", "t": "28 10:00:00", "asked": True}, "z", {"line": "a", "asked": False}]))
        file.flush()
        wanted = lines_of(file.name)
    text = "\n".join(tell_these([one for one in said if one["line"] in wanted], told, wanted))
    assert "of 2 lines asked for 1 are in this record, 1 of them answered" in text and "within 4 s 1 of 1, later than 10 s 0" in text, text
    # Of ten the ninth is the shortest that nine in ten don't exceed.
    assert slow.middle([3_900] * 9 + [5_100], 0.9) == 3_900 and slow.middle([3_900] * 8 + [5_100] * 2, 0.9) == 5_100 and slow.middle(list(range(58)), 0.9) == 52
    assert "| by the words, a first line | 1 |" in "\n".join(by_how([one]))
    # Six answers, begun 10 ms behind their verdict, by a journal 500 ms ahead, 400 behind, and by one clock; one of them waited 3 s for itself.
    six = [{"line": n, "thinks_from": 10_000 * n, "ask": 10_000 * n + (3_000 if n == 3 else 0) + 724} for n in range(6)]
    for ahead in (500, -400, 0):
        minds = {n: (10_000 * n + (3_000 if n == 3 else 0) + 10 + ahead, 100, 600, 700) for n in range(6)}
        right, off = by_one_clock(six, minds)
        assert off == ahead and in_the_mind(six[0], right[0]) == [10, 100, 500, 100, 14] and in_the_mind(six[3], right[3])[0] == 3_010, (ahead, off, right)
    assert by_one_clock(six[:4], {n: (10_000 * n + 510, 100, 600, 700) for n in range(4)})[1] == 0
    assert "NOT IN THIS RECORD: hearing/x" in slow.missing(told, ("hearing/line", "hearing/x"))[0] and slow.missing(told, ("hearing/line",)) == []
    assert slow.when("Jan 1 00:00:01 lamp x", 1_798_736_300_000) - 1_798_736_401_000 == 0, slow.when("Jan 1 00:00:01 lamp x", 1_798_736_300_000)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
