#!/usr/bin/env python3
"""An answer whose sound is there, and nobody hears it yet: what does it wait for?

    python3 -B -I ready_and_waits.py [--finds] [--whose] [--from HH:MM] [--to HH:MM] RUN...

With --finds not the answers to a line, but what it looked up on the web and tells in a turn of its own (`looked.rs`): from the voice's being asked until it is heard. The talk is called `found-…`,
and its words sound under other ids: `mind/decision` has both, `cause_id` and `says` (Stage on #13165, 30 December, 2:52).

RUN as in `../voice_among_people/voice_among_people.py`; it wants act/progress, call/verdict, hearing/line, hearing/turn, mind/decision,
speaker/played, voice/saying, and call/pause. No model, no journal; it prints counts, times and ids, no word of anybody's.

`voice/saying` is told as the first sound of a part comes, so of each answer's first ask there are two stretches: from the ask until its sound is
here (the maker), and from there until it is heard. The second is laid moment by moment to the first of these that holds (`desk.rs`, `quiet`):
  they talk      a line of somebody else's is open and not pausing
  the asker      so is a line it answers
  not judged     a newer line is over, or pauses, and nobody has said yet for whom it was; how such a line was judged in the end stands beside it
  its own        another of the lamp's own asks still sounds
  nothing        none of these: the way to the card, and what we don't know

The bars, written before any run. The way to the card takes some 0.1 s. `nothing` over 0.2 s in more than 1 in 20 is a fault of `pai-speak`'s.
`not judged`: where most of these lines weren't for the lamp in the end, or were no words at all, somebody waited for a noise, and that is worth
a mend if it cost 0.5 s or more in 1 of 20 answers. Where they were for the lamp it was right to wait.

Of each line without a word in the end that an answer stood still for, talking or not judged, over 0.2 s: how sure the ears were at its end that a
person speaks in it (Hear 2 on #13165, 29 December, 23:29: "no word so far" isn't "nobody speaks"). Written before any run: only if fewer than 1 in
10 of ten or more such lines are 50 and more is it worth asking for "no word, and nobody in it" while a line is still open. Otherwise the answer
stood still for people whom no reader understands, and that is right."""
import argparse, bisect, collections, datetime, importlib.util, os, re, statistics

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "../voice_among_people/voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
V.TOPICS = (*V.TOPICS, "call/pause", "voice/now", "name/heard")
S, STEP = 1_000_000, 10_000
GOOD_FOR = 3 * S
ITS_NAME, SAID_BEFORE, BEFORE = 0.9, 500_000, 1_500_000   # `NameHeard`
ASKED, LEAST = 1_800_000, 1_200_000         # `WhoseVoice`, in microseconds of speech
AGAIN = re.compile(r"-p\d+-s\d+$")          # as `pai-mind` names an answer that it asks for again, whole (`aloud.rs`)
WHY = ("they talk", "the asker", "not judged", "its own", "nothing")
middle = V.middle


# In these the ear, by its own rule, doesn't hold a line against the asker's.
SAYS_NOTHING = ("long, up to half a second before its name", "long, more than that before its name", "long, its name not surely heard")


def read(told, finds=False, thrown=None):
    of = collections.defaultdict(list)
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        of[topic].append((at, body))
    clocks = [(at, at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us")]
    times = [at for at, _ in clocks]

    def lamp(at):
        """What the lamp's clock said as a message without a time of its own came."""
        here = bisect.bisect(times, at)
        return at * 1000 - statistics.median([clock for _, clock in clocks[max(0, here - 10):here + 10]] or [0])

    lines = {body["id"]: {body["cause_id"], *body.get("also", [])} for _, body in of["mind/decision"] if body["cause"] == "line"}
    if finds:
        # It answers no line that anybody still speaks.
        of_find = {say: body["cause_id"] for _, body in of["mind/decision"] if body["cause_id"].startswith("found-") for say in body.get("says", [])}
        of["act/progress"] = [(at, {**body, "cause": of_find[body["id"]]}) for at, body in of["act/progress"] if body["id"] in of_find]
        lines = {name: set() for name in of_find.values()}
    says = {}
    for at, body in of["voice/saying"]:
        if body["at"] == 0:
            says.setdefault(body["of"], lamp(at))
    talk = V.spoken([body for _, body in of["hearing/turn"]])
    began, settled = {}, {}
    # No answer waits for a voice that was there already, for as long as it is one: somebody can call in it, and then it is a line as any other (Rebrand on #13165,
    # 29 December, 22:26). What it was last while it was open counts once it is over, as in `desk.rs`.
    was = collections.defaultdict(list)
    for _, body in of["hearing/turn"]:
        if body["state"] != "ended":
            was[body["line"]].append((body["since_us"], body["state"] == "goes_on"))

    # Nor for one that is known to have no word so far, from the message that says so, mostly in its first pause and long before it is over and judged. It stays one
    # when it sounds again, until a word is read (`desk.rs`, `wordless`; there of the newest such line alone).
    read_so = collections.defaultdict(list)
    for at, body in of["hearing/turn"]:
        if body.get("words") is not None:
            read_so[body["line"]].append((lamp(at), body["words"]))

    # Nor for one whose words so far are for somebody else, as the mind says on `call/pause`, until it says otherwise or a verdict calls it the lamp's; nor for a line that is over
    # and leaves this very answer alone (`desk.rs`, `to_others`, `leaves`). Where it stood still all the same, that's the voice's own.
    for_others, leaves = collections.defaultdict(list), collections.defaultdict(list)
    for at, body in of["call/pause"]:
        if body.get("to_others") is not None:
            for_others[body["line"]].append((body.get("at_us") or lamp(at), body["to_others"]))
        if body.get("leaves"):
            leaves[body["line"]].append((body.get("at_us") or lamp(at), body["leaves"]))
    for at, body in of["call/verdict"]:
        if body.get("line") and body["called"]["open"]:
            for_others[body["line"]].append((body.get("at_us") or lamp(at), False))
    for some in for_others.values():
        some.sort(key=lambda one: one[0])

    def there_already(line, moment, its=()):
        told = [goes_on for since, goes_on in was[line] if since <= moment]
        words = [some for since, some in read_so[line] if since <= moment]
        others = [so for since, so in for_others[line] if since <= moment]
        left = any(since <= moment and stays in its for since, stays in leaves[line])
        return bool(told) and told[-1] or bool(words) and not words[-1] or bool(others) and others[-1] or left

    for _, body in of["hearing/turn"]:
        began[body["line"]] = min(began.get(body["line"], body["since_us"]), body["since_us"])
    for at, body in of["call/verdict"]:
        if body.get("settled") and body.get("line"):
            settled.setdefault(body["line"], (body.get("at_us") or lamp(at), bool(body["called"]["open"])))
    worded = {body["line"]: bool(body.get("words")) for _, body in of["hearing/line"] if body.get("final")}
    sure = {body["line"]: body.get("person_sure") for _, body in of["hearing/line"] if body.get("final")}
    voice = {body["line"]: body["sound"]["voice"] for _, body in of["hearing/line"] if body.get("final") and (body.get("sound") or {}).get("voice") is not None}
    # When a line's number was first on the bus, at a pause, with its end or with a later line.
    numbered = {}
    for at, body in of["hearing/line"]:
        if (body.get("sound") or {}).get("voice") is not None:
            numbered.setdefault(body["line"], lamp(at))
        for known in body.get("voices", []):
            if known.get("voice") is not None:
                numbered.setdefault(known["of"], lamp(at))
    # Each number as it stood on the bus at the time, taken back or not: what comes later is hindsight, which the lamp doesn't have.
    told_voice = collections.defaultdict(list)
    for at, body in of["hearing/line"]:
        if (body.get("sound") or {}).get("voice") is not None:
            told_voice[body["line"]].append((lamp(at), body["sound"]["voice"]))
        for known in body.get("voices", []):
            told_voice[known["of"]].append((lamp(at), known.get("voice")))

    def anothers(line, moment, its):
        """Whether the ear had told both numbers by then, and they are two. One of the asker's lines without a number, and nobody knows."""
        by_then = lambda one: next((voice for since, voice in reversed(told_voice[one]) if since <= moment), None)
        askers = {by_then(one) for one in its}
        return by_then(line) is not None and bool(askers) and None not in askers and by_then(line) not in askers

    # Known better by what came later (contract 0.512).
    for _, body in of["hearing/line"]:
        for known in body.get("voices", []):
            voice.pop(known["of"], None)
            if known.get("voice") is not None:
                voice[known["of"]] = known["voice"]
    over = {body["line"]: body["since_us"] for _, body in of["hearing/turn"] if body["state"] == "ended"}
    order = sorted(began, key=began.get)
    starts = [began[line] for line in order]
    calls = collections.defaultdict(list)
    for at, body in of["call/verdict"]:
        if body.get("line") and body["called"]["open"] and not body.get("settled"):
            calls[body["line"]].append(body.get("at_us") or lamp(at))

    def goes_on_now(line, moment):
        told = [goes_on for since, goes_on in was[line] if since <= moment]
        return bool(told) and told[-1]

    def unjudged_at(moment, open_ones, its, until):
        """Whose verdict is waited for (`desk.rs`, `quiet`), in its order: every line in which somebody called, whatever else is known of it; the newest line, also once it is settled and an
        older one isn't; and where that is a voice that was there already, the last one before it that isn't (Rebrand on #13196, 30 December, 10:58 and 11:29)."""
        waits = [line for line in open_ones if began[line] <= moment < settled.get(line, (until, None))[0]]
        called = [line for line in waits if any(since <= moment for since in calls.get(line, ()))]
        here = bisect.bisect(starts, moment)
        now = order[max(0, here - 1):here]
        if now and goes_on_now(now[0], moment):
            now += next(([line] for line in reversed(order[:here - 1]) if not goes_on_now(line, moment)), [])
        return called + [line for line in now if line in waits and line not in called and not there_already(line, moment, its)]

    # When its name was surely heard, by its sound, and since when it can have been said ("Hey" comes before the first sign): `NameHeard`, `called_beside.rs`.
    # One hearing is told again and again as the ear gets surer: its first sign says where it was said, and the first sure word of it since when that is known (Rebrand, 14:01).
    sure_since = {}
    for sent, body in of["name/heard"]:
        if body["score"] >= ITS_NAME:
            at = lamp(sent) - body["ago_ms"] * 1000
            first = min(body["hearing"], at) if body.get("hearing") else at
            sure_since.setdefault(body.get("hearing") or at, (first - SAID_BEFORE, lamp(sent)))
    called_at = sorted(sure_since.values())
    # Each name is of the line that was open as it was heard; with none open, of the next one, if that begins within a second and a half (`NameHeard::opens`).
    names_of = collections.defaultdict(list)
    for at, sure_us in called_at:
        heard_us = at + SAID_BEFORE
        its = next((one for one in reversed(order) if began[one] <= heard_us < over.get(one, float("inf"))), None) or next((one for one in order if heard_us < began[one] <= heard_us + BEFORE), None)
        if its:
            names_of[its].append((at, sure_us))

    def name_in(line, until=float("inf")):
        """Since when the first name in that line can have been said, that the ear was sure of by `until`."""
        return next((at for at, sure_us in names_of[line] if sure_us < until), None)

    def like(line):
        """What that line of the asker's was like, for the ear's rule of the first 1.8 s: it knows them by a longer one only if nobody had spoken in it before its name."""
        if line is None:
            return "not known which"
        if speech(line) <= ASKED:
            return "short"
        if not of["name/heard"]:
            return "long, no word of any name here"
        first = name_in(line)
        if first is None:
            return "long, its name not surely heard"
        before = sum(max(0, min(to, first) - since) for since, to, of_, _ in talk if of_ == line)
        return "long, its name first" if before <= 0 else "long, up to half a second before its name" if before <= S // 2 else "long, more than that before its name"

    # Whose line the voice says it owes an answer to, or gives one: the ear holds the open line against that one alone.
    named = [(body["at_us"], body.get("answers")) for _, body in of["voice/now"]]
    # Each holds until the next one, and no longer than it is good for.
    holds = [(at, min([at + GOOD_FOR] + [then for then, _ in named[n + 1:n + 2]]), line) for n, (at, line) in enumerate(named)]

    def names(its, since, until):
        """Whether it named one of the asker's lines at any moment of that; None where that isn't known. It says it once a second, and each is good for three (`VoiceNow::GOOD_FOR`):
        one that is older says nothing, and a "no" wants the whole time covered (Rebrand on #13196, 30 December, 13:00)."""
        told = [(at, to, line) for at, to, line in holds if to > since and at < until]
        if any(line in its for _, _, line in told):
            return True
        covered = since
        for at, to, _ in told:
            if at > covered:
                return None
            covered = to
        return False if covered >= until else None

    def speech(line):
        return sum(to - since for since, to, of_, _ in talk if of_ == line)

    def asks_from(line):
        """When the line had its first 1.8 s of speech, or paused after 1.2 s of it: only then can it have a number of its own (`WhoseVoice`). None where it never had."""
        had = 0
        for since, to, of_, _ in sorted(one for one in talk if one[2] == line):
            if had + to - since >= ASKED:
                return since + ASKED - had
            had += to - since
            if had >= LEAST:
                return to
        return None

    pauses = collections.defaultdict(list)
    for _, body in of["hearing/turn"]:
        pauses[body["line"]].append((body["since_us"], body["state"]))

    def is_open(line, moment):
        return moment < over.get(line, float("inf"))

    def begins_if(mode, ready, until, its):
        """When a ready answer would begin: "today", as `desk.rs`, `quiet`, has it; "over", if no line that is over were waited for any more; "quiet", nor one that pauses; "another", nor one that
        pauses, if it's known by then to be in another's voice. A line in which somebody
        called is waited for in each, until it is settled."""
        moment, open_ones = ready, open_ones_of(ready, until, its)
        near = [one for one in talk if one[0] < until and one[1] > ready and not one[3]]
        others = [span for span in sounds_of_others(its) if span[0] < until and span[1] > ready]
        while moment < until:
            talked = any(since <= moment < to and (line in its or not there_already(line, moment, its)) for since, to, line, _ in near)
            waits = unjudged_at(moment, open_ones, its, until)
            called = [line for line in waits if any(since <= moment for since in calls.get(line, ()))]
            left = waits if mode == "today" else called + [line for line in waits if is_open(line, moment)] if mode == "over" \
                else called + [line for line in waits if not anothers(line, moment, its)] if mode == "another" else called
            if not talked and not left and not any(since <= moment < to for since, to in others):
                break
            moment += STEP
        return min(moment, until)

    def open_ones_of(ready, until, its):
        return [line for line, since in began.items() if since < until and line not in its and since > ready - 60 * S and settled.get(line, (until, None))[0] > ready]

    def what_if(ready, until, its):
        """For each way when it begins, and what it would have begun into: until it really began, or was let go."""
        asked_by, got = {voice[line] for line in its if line in voice}, {}
        for mode in ("today", "over", "quiet", "another"):
            begins = begins_if(mode, ready, until, its)
            pending = [line for line in open_ones_of(ready, until, its) if began[line] <= begins < settled.get(line, (until, None))[0] and not there_already(line, begins, its)]
            speaks = sorted((max(since, begins), line) for since, to, line, goes_on in talk if to > begins and since < until and since > begins and not goes_on and (line in its or not there_already(line, since, its)))
            theirs = [line for _, line in speaks if line in its or line in voice and voice[line] in asked_by]
            nobody_knows = [line for _, line in speaks if line not in its and (line not in voice or not asked_by)]
            got[mode] = {"begins": (begins - ready) / 1000, "for_the_lamp": any(settled.get(line, (0, False))[1] for line in pending), "the_asker": bool(theirs), "no_number": bool(nobody_knows) and not theirs,
                         "stands_still": (speaks[0][0] - begins) / 1000 if speaks else None}
        return got

    def read_a_word(line, moment):
        return any(some for since, some in read_so[line] if since <= moment) or any(since <= moment for since in calls.get(line, ()))

    sounds = collections.defaultdict(list)
    for _, body in of["speaker/played"]:
        if body.get("of") and body["to"] > body["from"]:
            sounds[body["of"]].append((body["start_us"], body["end_us"]))
    sounds = {ask: (min(a for a, _ in some), max(b for _, b in some)) for ask, some in sounds.items()}
    first, out = {}, []
    of_ask = {}

    def sounds_of_others(its):
        return [span for ask, span in sounds.items() if of_ask.get(ask) not in its_causes(its)]

    def its_causes(its):
        return {cause for cause, some in lines.items() if some is its}
    for at, body in of["act/progress"]:
        if body["kind"] == "speech" and body["status"] == "started" and body.get("cause") in lines:
            first.setdefault(body["cause"], (at, body))
    # An answer that found no moment is asked for again, whole and under another id: its sound was there the first time, and whoever asked has waited since.
    asks, asked_us = collections.defaultdict(set), {}
    for _, body in of["act/progress"]:
        if body["kind"] == "speech" and body.get("cause") in first and body.get("took_ms") is not None and body["at_us"] <= first[body["cause"]][1]["at_us"]:
            asks[body["cause"]].add(body["id"])
            asked_us[body["cause"]] = min(asked_us.get(body["cause"], body["at_us"]), body["at_us"] - body["took_ms"] * 1000)
    of_ask.update({body["id"]: body["cause"] for _, body in of["act/progress"] if body["kind"] == "speech" and body.get("cause") in lines})
    if thrown is not None:
        # Ready, and never heard: let go for a line that was for the lamp after all, mostly. They are in no count of what was heard, and just there the wait was right.
        ends = {}
        for _, body in of["act/progress"]:
            if body["kind"] == "speech" and body.get("cause") in lines and body["cause"] not in first and body["status"] in ("stopped", "failed", "dropped") and body["id"] in says and body.get("took_ms") is not None:
                ends.setdefault(body["cause"], body)
        for cause, body in ends.items():
            until, ready = body["at_us"], max(says[body["id"]], body["at_us"] - body["took_ms"] * 1000)
            if ready < until:
                thrown.append({"why": body.get("why") or "not said", "waits": (until - ready) / 1000, "if": what_if(ready, until, lines[cause])})
    for cause, (at, body) in first.items():
        heard, given = body["at_us"], asked_us[cause]
        ready = min((says[ask] for ask in asks[cause] if ask in says), default=None)
        if ready is None:
            out.append(None)
            continue
        ready = min(max(ready, given), heard)
        its, spent, whose, stood = lines[cause], collections.Counter(), {}, collections.Counter()
        talks = [one for one in talk if one[0] < heard and one[1] > ready]
        open_ones = [line for line, since in began.items() if since < heard and line not in its and since > ready - 60 * S and settled.get(line, (heard, None))[0] > ready]
        others = [span for ask, span in sounds.items() if ask not in asks[cause] and span[0] < heard and span[1] > ready]
        moment = ready
        while moment < heard:
            step = min(STEP, heard - moment)
            now = [line for since, to, line, goes_on in talks if since <= moment < to and not goes_on and (line in its or not there_already(line, moment, its))]
            unjudged = unjudged_at(moment, open_ones, its, heard)
            if any(line not in its for line in now):
                why = "they talk"
                stood[[line for line in now if line not in its][-1]] += step / 1000
            elif now:
                why = "the asker"
            elif unjudged:
                why = "not judged"
                stood[unjudged[-1]] += step / 1000
                whose[unjudged[-1]] = whose.get(unjudged[-1], 0) + step / 1000
            elif any(since <= moment < to for since, to in others):
                why = "its own"
            else:
                why = "nothing"
            spent[why] += step / 1000
            moment += step
        # Had it waited for words and not for sound: when it would have begun, and what of those lines had a word after all.
        moment = ready
        while moment < heard:
            now = {line for since, to, line, goes_on in talks if since <= moment < to and not goes_on and (line in its or not there_already(line, moment, its))}
            now |= set(unjudged_at(moment, open_ones, its, heard))
            if not any(line in its or read_a_word(line, moment) for line in now) and not any(since <= moment < to for since, to in others):
                break
            moment += STEP
        begins = min(moment, heard)
        into = []
        for line in now if begins < heard else ():
            words = [since for since, some in read_so[line] if some and since > begins] + [since for since in calls.get(line, ()) if since > begins]
            if words:
                into.append(((min(words) - begins) / 1000, "for the lamp" if line in settled and settled[line][1] else "for others"))
        by_words = {"waits": (begins - ready) / 1000, "into": max(into, default=None)}
        # Whoever hears the lamp already waits for no first word.
        behind = any(ask != body["id"] and span[0] < given and span[1] > given - 300_000 for ask, span in sounds.items())
        asked_by = {voice[line] for line in its if line in voice}
        # Of each line it stood still for: whose voice it was, and how long after the line began it was first known that the answer needn't wait for it.
        stood_for = []
        for line, ms in stood.items():
            by = "no number" if line not in voice or not asked_by else "whoever asked" if voice[line] in asked_by else "another's"
            # By the same facts as the wait itself (Rebrand on #13196, 30 December, 10:58).
            known = [since for since, goes_on in was[line] if goes_on] + [since for since, others in for_others[line] if others] + [since for since, some in read_so[line] if not some] \
                + [since for since, stays in leaves[line] if stays in its] + [settled[line][0] for _ in range(line in settled and not settled[line][1])]
            # Which fact said it first; and when the ear had told both voices' numbers, without which it can't say "another's goes on" (contract 0.531).
            facts = {"the voice goes on beside": [since for since, goes_on in was[line] if goes_on], "to others, by its words so far": [since for since, others in for_others[line] if others],
                     "no word, at a pause": [since for since, some in read_so[line] if not some], "it leaves this answer": [since for since, stays in leaves[line] if stays in its],
                     "its verdict": [settled[line][0] for _ in range(line in settled and not settled[line][1])]}
            facts = {name: min(some) for name, some in facts.items() if some}
            its_number = min((numbered[one] for one in its if one in numbered), default=None)
            # In the order of `pai-hear` (`another_goes_on`): when it could first have asked whose voice the line is, and what it lacked then.
            asked = asks_from(line)
            # The one of the asker's lines that the ear holds it against is the one the voice names; where that isn't told, the only one there is.
            until = min(over.get(line, heard), heard)
            told = {one for at, to, one in holds if one in its and to > (asked or until) and at < until}
            asker = like(next(iter(told)) if len(told) == 1 else next(iter(its)) if not told and len(its) == 1 else None)
            beside = facts.get("the voice goes on beside")
            # A name in the open line makes that one a call, whoever said it: the caller's own over their words as well (Hear 2 on #13196, 30 December, 13:48).
            why = "said" if beside is not None else "its name was heard in that line" if name_in(line, until) is not None else "too little speech in it" if asked is None or asked > min(over.get(line, heard), heard) else "the asker has no number yet" if its_number is None or its_number > asked + S // 2 \
                else "not known which of the asker's lines" if asker == "not known which" else "more than the first 1.8 s in the asker's line" if asker in SAYS_NOTHING \
                else {True: "both numbers there, and not said", False: "the voice didn't name the asker's line", None: "not known whom the voice named"}[names(its, asked, min(over.get(line, heard), heard))]
            stood_for.append({"why": why, "asker": asker, "asked": None if asked is None else (asked - began[line]) / 1000, "said_after": None if beside is None or asked is None else (beside - asked) / 1000,
                              "from_asked": 0 if asked is None else max(0, min(over.get(line, heard), heard) - max(asked, ready)) / 1000, "first": min(facts, key=facts.get) if facts else "nothing", "beside": (facts["the voice goes on beside"] - began[line]) / 1000 if "the voice goes on beside" in facts else None,
                              "askers_number": None if its_number is None else (its_number - began[line]) / 1000, "its_number": (numbered[line] - began[line]) / 1000 if line in numbered else None,
                              "ms": ms, "by": by, "lasted": (over.get(line, heard) - began[line]) / 1000, "known": (min(known) - began[line]) / 1000 if known else None,
                              "for": "no words" if worded.get(line) is False else "never judged" if line not in settled else "for the lamp" if settled[line][1] else "for somebody else"})
        out.append({"if": what_if(ready, heard, its) if thrown is not None else None, "by_words": by_words, "stood_for": stood_for, "at": at, "id": body["id"], "again": sum(bool(AGAIN.search(ask)) for ask in asks[cause]), "behind": behind, "maker": (ready - given) / 1000, "waits": (heard - ready) / 1000, "its": its, "spent": spent,
                    "wordless": [(ms, sure[line]) for line, ms in stood.items() if ms > 200 and worded.get(line) is False],
                    "whose": {("no words" if worded.get(line) is False else "never judged" if line not in settled else "for the lamp" if settled[line][1] else "for somebody else"): ms for line, ms in whose.items()}})
    return out


def tell_whose(found):
    """Whose lines they stood still for. A voice's number comes with 1.2 s of speech; before that nobody can tell it from the asker's."""
    all_ = [(one, line) for one in found if one for line in one["stood_for"] if line["ms"] > 200]
    print(f"\n{len({one['id'] for one, _ in all_})} answers stood still over 0.2 s for {len(all_)} lines; for more than one line: {sum(sum(line['ms'] > 200 for line in one['stood_for']) > 1 for one in found if one)}")
    print("| the line was in the voice of | lines | stood still, s, all | in the end for the lamp | for somebody else | no words | never judged | the line lasted, s, middle | known that it needn't wait, s after it began, middle | under 1.2 s long |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for by in ("whoever asked", "another's", "no number"):
        some = [line for _, line in all_ if line["by"] == by]
        if some:
            known = [line["known"] / 1000 for line in some if line["known"] is not None]
            print(f"| {by} | {len(some)} | {sum(line['ms'] for line in some) / 1000:.1f} | " + " | ".join(str(sum(line["for"] == end for line in some)) for end in ("for the lamp", "for somebody else", "no words", "never judged"))
                  + f" | {middle([line['lasted'] / 1000 for line in some]):.1f} | {f'{middle(known):.1f}' if known else '–'} | {sum(line['lasted'] < 1200 for line in some)} |")


def tell_why(found):
    """Of the lines in another's voice: what freed the answer, and what was missing for the ear to say sooner that it's another's. It asks for a number once there are 1.8 s of speech, or 1.2 s and a pause."""
    some = [line for one in found if one for line in one["stood_for"] if line["ms"] > 200 and line["by"] == "another's"]
    if not some:
        return
    print(f"\nof the {len(some)} lines in another's voice, freed first by: " + ", ".join(f"{name} {many}" for name, many in collections.Counter(line["first"] for line in some).most_common()))
    beside = [line["beside"] / 1000 for line in some if line["beside"] is not None]
    print(f"the ear said that another's voice goes on beside in {len(beside)}" + (f", {middle(beside):.1f} s after the line began, middle" if beside else ""))
    late = lambda key: [line[key] / 1000 for line in some if line[key] is not None]
    print(f"the asker's number was on the bus before that line began in {sum(one <= 0 for one in late('askers_number'))}, later in {sum(one > 0 for one in late('askers_number'))}, by {middle([one for one in late('askers_number') if one > 0] or [0]):.1f} s, middle; "
          f"the line's own {middle(late('its_number') or [0]):.1f} s after it began, middle; longer than 1.8 s were {sum(line['lasted'] > 1800 for line in some)}")


def tell_sorted(found):
    """The same lines, each under the first thing that was missing. Set before any run, over 20 lines: one of them behind more than half is the piece; else there is no one piece."""
    some = [line for one in found if one for line in one["stood_for"] if line["ms"] > 200 and line["by"] == "another's"]
    many = collections.Counter(line["why"] for line in some)
    print("\n| why the ear hadn't said that it's another's | lines | stood still, s, all | of that behind the moment it could have asked |\n|---|---:|---:|---:|")
    for why, count in many.most_common():
        of = [line for line in some if line["why"] == why]
        print(f"| {why} | {count} | {sum(line['ms'] for line in of) / 1000:.1f} | {sum(line['from_asked'] for line in of) / 1000:.1f} |")
    after = [line["said_after"] / 1000 for line in some if line["said_after"] is not None]
    if after:
        print(f"where it said so: {middle(after):.1f} s after it could have asked, middle; nine in ten {middle(after, 0.9):.1f}")
    print("\n| the asker's own line | lines | the ear said that it's another's | it didn't |\n|---|---:|---:|---:|")
    for asker in ("short", "long, its name first", *SAYS_NOTHING, "long, no word of any name here", "not known which"):
        of = [line for line in some if line.get("asker") == asker and line["asked"] is not None]
        print(f"| {asker} | {len(of)} | {sum(line['why'] == 'said' for line in of)} | {sum(line['why'] != 'said' for line in of)} |")
    print("*By the ear's own rule it says nothing in the third, fourth and fifth. Where it did, the label here is wrong. What was spoken is told on the bus since its first block, a tenth of a second at a time.*")
    print("*Who else is in a line is known to the ear alone: it's within the last two rows.* The asker's number counts as there if it's on the bus within half a second; the ear has it sooner.")
    # What isn't known could be either of the two beside it: a majority is one only if it stands whichever it was, and there is none only if none could be.
    unknown = many.pop("not known whom the voice named", 0)
    which = many.pop("not known which of the asker's lines", 0)
    (first, most), either = (many.most_common(1) or [("nothing", 0)])[0], ("both numbers there, and not said", "the voice didn't name the asker's line")
    says = "TOO FEW" if len(some) < 20 else f"THE PIECE: {first}" if most * 2 > len(some) \
        else "NOT KNOWN: what isn't told could decide it" if any((many[one] + unknown + which) * 2 > len(some) for one in either) and unknown + which or which and (most + which) * 2 > len(some) else "NO ONE PIECE"
    print(says)
    return says


def tell_words(found):
    """What it would be if a ready answer waited for words and not for sound. The way to the card, which `nothing` has in it, is left out of the new times."""
    have = [one for one in found if one]
    if not have:
        return
    late = lambda ms: sum(one["maker"] + ms(one) > 1000 for one in have)
    now, then = (lambda one: one["waits"]), (lambda one: one["by_words"]["waits"] + min(one["spent"]["nothing"], 150))
    print("\nif it waited for words and not for sound:")
    print(f"heard over a second after the ask: {late(now)} now, {late(then)} then, of {len(have)}; ready and not heard, all: {sum(map(now, have)) / 1000:.1f} s now, {sum(map(then, have)) / 1000:.1f} then")
    into = [one["by_words"]["into"] for one in have if one["by_words"]["into"]]
    print(f"begun, and then a word was read in that line after all: {len(into)} of {len(have)}; for the lamp {sum(who == 'for the lamp' for _, who in into)}, for others {sum(who != 'for the lamp' for _, who in into)}"
          + (f"; until that word, ms: {sorted((round(ms), who) for ms, who in into)}" if into else ""))


WAYS = (("over", "no line that is over is waited for"), ("quiet", "nor one that pauses"))


def tell_quiet(found, thrown):
    """The PM's wish of 30 December, 15:23: an answer that's ready begins when it's quiet, and doesn't wait until somebody has judged the last line. Their bar: into a line for the lamp and into the asker's own words
    no more than 1 in 20 of those that begin sooner, over 20 of them, and of the answers heard over a second after the ask at least half gone. An answer that was let go for such a line was never heard: it counts here."""
    have = [one for one in found if one]
    off = sorted(one["waits"] - one["if"]["today"]["begins"] for one in have)
    print(f"\nif it began when it's quiet. {len(have)} answers heard, and {len(thrown)} ready and let go before a sound of them ({', '.join(f'{why} {count}' for why, count in collections.Counter(one['why'] for one in thrown).most_common()) or '–'})")
    near = sum(-50 <= ms <= 250 for ms in off)
    print(f"control, today's rule played anew against when it really began: within a quarter second in {near} of {len(off)}, off by {middle(off) if off else 0:.0f} ms in the middle, {off[int(0.9 * (len(off) - 1))] if off else 0:.0f} nine in ten")
    way = max(0.0, min(250.0, middle(off))) if off else 0.0
    late = lambda ms: sum(one["maker"] + ms(one) > 1000 for one in have)
    now = late(lambda one: one["waits"])
    print("| | heard over 1 s after the ask | begin sooner, of all | into a line for the lamp | into the asker's own next words | into somebody's of no number | stand still again for anybody | after, s, middle |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    says = {}
    print(f"| today | {now} of {len(have)} | – | – | – | – | – | – |")
    for mode, name in WAYS:
        then = late(lambda one: min(one["waits"], one["if"][mode]["begins"] + way))
        sooner = [one["if"][mode] for one in [*have, *thrown] if one["waits"] - one["if"][mode]["begins"] > 200 + way]
        lamp, asker, unknown, still = (sum(bool(one[key]) for one in sooner) for key in ("for_the_lamp", "the_asker", "no_number", "stands_still"))
        after = [one["stands_still"] / 1000 for one in sooner if one["stands_still"] is not None]
        print(f"| {name} | {then} of {len(have)} | {len(sooner)} of {len(have) + len(thrown)} | {lamp} | {asker} | {unknown} | {still} | {f'{middle(after):.1f}' if after else '–'} |")
        harm = sum(bool(one["for_the_lamp"] or one["the_asker"]) for one in sooner)
        says[mode] = "NOT TO BE SAID: the control is off" if near < 0.8 * len(off) else "TOO FEW" if len(sooner) < 20 else "BUILD IT" if harm * 20 <= len(sooner) and then * 2 <= now else f"NOT THIS: {harm} of {len(sooner)} into the wrong words, {now - then} of {now} long ones gone"
    for mode, name in WAYS:
        print(f"{name}: {says[mode]}")
    return says


def tell_another(found, thrown):
    """The PM's question of 30 December, 15:33 (#13196): does "it's another's voice", as the ear had told it by that moment, part the answers that may begin from those that would speak into somebody's words?
    Set before any run: it parts them if none of the wrong ones begins by it and at least half of the right ones do; under 5 of either it's a hint. A next voice without a number counts as wrong (Rebrand, 15:33)."""
    have = [one for one in found if one]
    off = [one["waits"] - one["if"]["today"]["begins"] for one in have]
    way = max(0.0, min(250.0, middle(off))) if off else 0.0
    wrong = lambda one: bool(one["for_the_lamp"] or one["the_asker"] or one["no_number"])
    begins = lambda one, mode: one["waits"] - one["if"][mode]["begins"] > 200 + way
    sooner = [one for one in [*have, *thrown] if begins(one, "quiet")]
    right, bad = ([one for one in sooner if wrong(one["if"]["quiet"]) is is_] for is_ in (False, True))
    let = lambda some: sum(begins(one, "another") for one in some)
    print(f"\nof the {len(sooner)} that would begin sooner if none that pauses were waited for, begin by \"it's another's voice\" alone: {let(right)} of the {len(right)} right ones, {let(bad)} of the {len(bad)} wrong ones"
          f" (into a line for the lamp {sum(bool(one['if']['quiet']['for_the_lamp']) for one in bad)}, the asker's own {sum(bool(one['if']['quiet']['the_asker']) for one in bad)}, no number {sum(bool(one['if']['quiet']['no_number']) for one in bad)})")
    # It begins at another moment, so it can speak into something else.
    anew = [one for one in [*have, *thrown] if begins(one, "another")]
    print(f"by it {len(anew)} begin sooner at all, {sum(wrong(one['if']['another']) for one in anew)} of them into wrong words")
    late = lambda ms: sum(one["maker"] + ms(one) > 1000 for one in have)
    print(f"heard over a second after the ask: {late(lambda one: one['waits'])} today, {late(lambda one: min(one['waits'], one['if']['another']['begins'] + way))} by it, of {len(have)}")
    parts = let(bad) == 0 and not any(wrong(one["if"]["another"]) for one in anew) and let(right) * 2 >= len(right)
    says = ("A HINT: " if min(len(right), len(bad)) < 5 else "") + ("IT PARTS THEM" if parts else "IT DOESN'T PART THEM")
    print(says)
    return says


def tell(found, what="answers"):
    have = [one for one in found if one]
    print(f"{len(found)} {what} heard, {len(have)} of them with the moment their sound came")
    if not have:
        return
    late = [one for one in have if one["maker"] + one["waits"] > 1000]
    behind = [one for one in late if one["behind"]]
    print(f"heard over a second after the ask: {len(late)} of {len(have)}; {len(behind)} of these while or right after (0.3 s) another line of the lamp's own sounded, "
          f"so {len(late) - len(behind)} of {len(have) - sum(bool(one['behind']) for one in have)} where nothing of its own did")
    print(f"from the ask until its sound is here: the middle {middle([one['maker'] for one in have]):.0f} ms, nine in ten {middle([one['maker'] for one in have], 0.9):.0f}")
    print(f"from there until it is heard: the middle {middle([one['waits'] for one in have]):.0f} ms, nine in ten {middle([one['waits'] for one in have], 0.9):.0f}\n")
    print("| waits for | in how many over 0.2 s | over 0.5 s | mean of all, ms | the longest |\n|---|---:|---:|---:|---:|")
    for why in WHY:
        took = [one["spent"][why] for one in have]
        print(f"| {why} | {sum(ms > 200 for ms in took)} | {sum(ms > 500 for ms in took)} | {statistics.mean(took):.0f} | {max(took):.0f} |")
    lines = collections.Counter()
    for one in have:
        if one["spent"]["not judged"] > 200:
            lines[max(one["whose"], key=one["whose"].get)] += 1
    print("\nthe lines not judged, where that took over 0.2 s, were in the end: " + (", ".join(f"{who} {count}" for who, count in lines.most_common()) or "–"))
    ears = [one_sure for one in have for _, one_sure in one["wordless"]]
    said = sorted(one_sure for one_sure in ears if one_sure is not None)
    print(f"stood still over 0.2 s for a line without a word in the end: {len(ears)}; a person in it by the ears, of a hundred: 50 and more {sum(one_sure >= 50 for one_sure in said)}, "
          f"less {sum(one_sure < 50 for one_sure in said)}, not said {len(ears) - len(said)}  {said}")
    print("\nthe longest:")
    for one in sorted(have, key=lambda one: -one["waits"])[:14]:
        clock = datetime.datetime.fromtimestamp(one["at"] / 1000, V.ZONE).strftime("%H:%M:%S")
        print(f"  {clock}  {one['maker']:.0f} + {one['waits']:.0f} ms: " + ", ".join(f"{why} {ms:.0f}" for why, ms in one["spent"].most_common() if ms >= 50)
              + (f"  ({', '.join(one['whose'])})" if one["whose"] else "") + ("  behind its own" if one["behind"] else "") + (f"  asked for {one['again'] + 1} times" if one["again"] else "") + f"  {one['id'][-20:]}")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--finds", action="store_true")
    asks.add_argument("--whose", action="store_true", help="also whose lines they stood still for")
    asks.add_argument("--quiet", action="store_true", help="also what if it began when it's quiet")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    runs = [[row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends] for run in args.runs]
    rows = [row for run in runs for row in run]
    print("in it: " + (", ".join(f"{topic} {count}" for topic, count in sorted(collections.Counter(topic for _, topic, _ in rows).items())) or "nothing"))
    # Each run by itself: two can have a line of the same id.
    thrown = [] if args.quiet else None
    found = [one for run in runs for one in read(run, args.finds, thrown)]
    tell(found, "finds" if args.finds else "answers")
    if args.whose:
        tell_whose(found)
        tell_why(found)
        tell_sorted(found)
        tell_words(found)
    if args.quiet:
        tell_quiet(found, thrown)
        tell_another(found, thrown)


if __name__ == "__main__":
    main()
