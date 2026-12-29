#!/usr/bin/env python3
"""`pai-speak`'s row, kind by kind, from what a real lamp wrote down.

    python3 -B -I by_kind.py [--from HH:MM] [--to HH:MM] RUN...

RUN as voice_among_people.py reads it, a lamp's own record on one build. Each time it answered somebody is one case, in one kind. It prints counts, clocks and seconds, no word.
The time window includes the start and excludes the end. A whole answer belongs to the minute its sound began.
Where nothing sounded, use the time of the decision to answer.

| kind | which answers | right if, beside its first sound within 1 s of being asked for the first time (`act/progress`, `took_ms`) |
|---|---|---|
| a short answer | under 10 s, nobody spoke into it | said to its end, no break in its sound of 5 ms and more, and no second of silence between two parts of it |
| a long story | 10 s and more, nobody spoke into it | the same |
| you talk over it | a line with words began while it sounded | for the lamp: silent within 0.5 s of the line's beginning. For somebody else: said to its end |

An answer that only a line *without a word* broke into stays in the first two kinds, and there it's wrong if it stood still or ended by it: nobody had said anything. So the row falls by
what a person would call a fault, and by nothing else. An answer that somebody stopped, by a word or a hand, or told to wait, is no case here: in `far` and `stops30` that is what is
played, and the first run took ten of them for somebody else's words. Shown apart, and in no kind (Rebrand's five cases on #13122, 29 December, 21:26): an answer whose end the record
doesn't have, and one that never sounded; of these the ones that failed or found no moment count as wrong in the sum, as somebody was left without an answer. A stop has its own judge (the laptop team's model). The other three kinds have lists of their own (`../how_it_speaks`)."""
import argparse, collections, datetime, importlib.util, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
LONG, SOON_MS, SILENT, HOLE = 10 * V.S, 1_000, 500_000, 100_000
# What a listener hears and the first heads didn't (Echo on #13165, 29 December, 22:51): a piece that comes late, as a click or a drag, and nothing for a second between two parts.
LATE, BETWEEN = 5_000, 1_000_000


def silence(part, after):
    """How long nothing was heard between two pieces of one ask, in us. Where the record lost a message the samples say so, and their sound was heard: it's no silence."""
    return after["start_us"] - part["end_us"] - max(0, after["from"] - part["to"]) * V.S // 24_000


def gave_way(part, after, others, words_end):
    """Whether something else of the lamp's own sounded in that gap: a timer or a reminder that was due takes the pause between two sentences (`desk.rs`, `between_sentences`), and then the
    answer goes on. It was never silent for a second, so nobody heard a silence. In the middle of a sentence it's no such thing."""
    if not words_end:
        return False
    at, between = part["end_us"], False
    for start, end in others:
        if end <= at or start >= after["start_us"]:
            continue
        if start - at >= BETWEEN:
            return False
        at, between = max(at, end), True
    return between and after["start_us"] - at < BETWEEN


AGAIN = re.compile(r"-p\d+-s\d+$")          # as `pai-mind` names an answer that it asks for again, whole (`aloud.rs`)
KINDS = ("a short answer", "a long story", "you talk over it")
# Why it was silent in the middle, by what was so as that silence began and not by what came anywhere in the answer (Rebrand on #13165, 30 December, 0:58). That a line was there is no
# proof that it was the reason.
NOISE, OTHER = "stood still for a sound without a word", "stood still for a line from before, or one never told to its end"
WHERE = {True: "silent behind a whole sentence, nobody there", False: "silent in the middle of a sentence, nobody there", None: "silent, nobody there, and where isn't told"}
SENTENCE_ENDS = tuple(".!?。！？")          # `Cut::sentence_end`


def reason(part, after, answers, began, until, words_of, pieces):
    at = part["end_us"]
    there = [line for line, since in began.items() if line not in answers and since <= min(at + 150_000, after["start_us"]) and until.get(line, float("inf")) >= at]
    if there:
        return NOISE if any(words_of.get(line) is False for line in there) else OTHER
    # Where the record lost sound at that very place, and a piece ends within it, nobody can say on which side of its end the silence lay.
    ends = [(to, words.rstrip().endswith(SENTENCE_ENDS)) for to, words in pieces[part["of"]] if part["to"] <= to <= after["from"]]
    if ends and after["from"] > part["to"]:
        return WHERE[None]
    ended = [whole for _, whole in ends]
    inside = any(begins < part["to"] < to for begins, to in pieces[part["of"], "spans"])
    return WHERE[ended[-1] if ended else False if inside else None]


def began_over(turns):
    """Since when each line was somebody's who speaks now. A voice that only goes on, a radio, is none; it can become one, as somebody calls in it (contract 0.531)."""
    began, over = {}, {}
    for _, body in turns:
        line, state = body["line"], body["state"]
        if state == "goes_on":
            began.pop(line, None)
        elif state in ("speaking", "resumed", "pausing"):
            began.setdefault(line, body["since_us"])
        elif state == "ended":
            over.setdefault(line, body["since_us"])
    return began, over


def cases(told, lost=None):
    says, _, words_of, verdicts, of = V.read(told)
    began, over = began_over(of["hearing/turn"])
    stops = {body["line"] for _, body in of["call/verdict"] if body.get("line") and body.get("kind") in ("stop", "pause")}
    began_us, asked_us = {}, {}
    # The voice waits for a line until it's judged, not only until it's over.
    until = dict(over)
    for _, body in of["call/verdict"]:
        if body.get("settled") and body.get("at_us") and body.get("line") in until:
            until[body["line"]] = max(until[body["line"]], body["at_us"])
    pieces = collections.defaultdict(list)
    for _, body in of["voice/saying"]:
        if body.get("to") is not None:
            pieces[body["of"]].append((body["to"], body["words"]))
            pieces[body["of"], "spans"].append((body["from"], body["to"]))
    for _, body in of["act/progress"]:
        if body["kind"] == "speech" and body.get("took_ms") is not None and body.get("at_us"):
            if body["status"] == "started":
                began_us.setdefault(body["id"], body["at_us"])
            # An answer for which the voice found no moment is asked for again, whole and under another id: whoever asked has waited since the first time.
            cause = body.get("cause") or body["id"]
            asked_us[cause] = min(asked_us.get(cause, body["at_us"]), body["at_us"] - body["took_ms"] * 1000)
    sounded = collections.defaultdict(list)
    for one in says:
        for parts in one["asks"]:
            sounded[id(one)] += [(part["start_us"], part["end_us"]) for part in parts if part["level"] >= V.SOUNDS]
    if lost is None:
        lost = unheard(told)
    for one in says:
        if one["kind"] != "an answer":
            continue
        into = [line for line, since in began.items() if line not in one["answers"] and one["begins"] < since < one["ends"] + 150_000]
        spoke = [line for line in into if words_of.get(line)]
        told_end = one["ended"] is not None or one["act"] is not None
        stopped = any(line in stops for line in into) or (one["act"] or {}).get("why") in ("stopped", "touched")
        whole = one["ended"] in (None, "whole") and not (one["act"] and one["act"]["status"] != "done")
        holes = [(part, after) for parts in one["asks"] for part, after in zip(parts, parts[1:]) if silence(part, after) >= LATE]
        # Whole sentences alone: `reason` says where in the words the gap lies.
        ends = {to for part, _ in holes for to, words in pieces[part["of"]] if to == part["to"] and words.rstrip().endswith(SENTENCE_ENDS)}
        others = sorted(span for other in says if other is not one for span in sounded[id(other)])
        way = [(part, after) for part, after in holes if gave_way(part, after, others, part["to"] in ends)]
        holes = [hole for hole in holes if hole not in way]
        asks = sorted((parts for parts in one["asks"] if parts), key=lambda parts: parts[0]["start_us"])
        # Between two parts it's the same: each begins with a sentence of its own.
        gaps = [(max(before, key=lambda part: part["end_us"]), after[0]) for before, after in zip(asks, asks[1:])]
        gaps = [(part, after) for part, after in gaps if after["start_us"] - part["end_us"] >= BETWEEN]
        stood_back = [gap for gap in gaps if gave_way(*gap, others, True)]
        between, way = len(gaps) > len(stood_back), way + stood_back
        first = round((began_us[one["id"]] - asked_us.get(one.get("cause") or one["id"], began_us[one["id"]])) / 1000) if one["id"] in began_us else None
        wrong = []
        if first is None or first > SOON_MS:
            wrong.append("late" if first is not None else "its first sound isn't told")
        if any(left_out(how) for how in lost.get(one.get("cause"), ([], True))[0]):
            wrong.append("a part of it was never heard")
        sounds = sum(part["end_us"] - part["start_us"] for part in one["parts"])
        kind = KINDS[2] if spoke else KINDS[1] if sounds >= LONG else KINDS[0]
        if spoke:
            for_it = [line for line in spoke if verdicts.get(line)]
            # All that was heard from half a second after they began until they were done: silent once isn't silent.
            talked = max((sum(max(0, min(part["end_us"], over.get(line, part["end_us"])) - max(part["start_us"], began[line] + SILENT)) for part in one["parts"] if part["level"] >= V.SOUNDS)
                          for line in for_it), default=0)
            if talked >= HOLE:
                wrong.append("talked on over whoever spoke to it")
            elif not for_it and not whole:
                wrong.append("ended by somebody else's words")
        else:
            if not whole:
                wrong.append("not said to its end")
            wrong += sorted({reason(part, after, one["answers"], began, until, words_of, pieces) for part, after in holes})
            if between:
                wrong.append("a silence between two parts")
        yield {"cause": one.get("cause"), "clock": one["clock"], "kind": "somebody stopped it" if stopped else kind if told_end else "its end isn't in the record", "seconds": sounds / V.S, "again": bool(AGAIN.search(one["id"])), "first": first, "wrong": wrong, "gave_way": len(way),
               "quiet": [silence(part, after) / V.S for part, after in holes]}


def unheard(told):
    """The asks of answers that never sounded and weren't said again: of each decision, how they ended, and whether anything else of it was heard. An answer may be
    asked in several parts, and one of them can fail behind one that was heard (Rebrand on #13165, 29 December, 21:55)."""
    of = collections.defaultdict(list)
    for _, topic, body in sorted(told, key=lambda one: one[0]):
        of[topic].append(body)
    lines = {body["id"] for body in of["mind/decision"] if body["cause"] == "line"}
    heard = {}
    for body in of["speaker/played"]:
        if body.get("of") and body["to"] > body["from"]:
            heard.setdefault(body["of"], body["start_us"])
    asks, ended = collections.defaultdict(set), collections.defaultdict(dict)
    for body in of["act/progress"]:
        if body["kind"] == "speech" and body.get("cause") in lines:
            asks[body["cause"]].add(body["id"])
            if body["status"] not in ("started", "waits", "done"):
                ended[body["cause"]][body["id"]] = (body["status"], body.get("why") or "no reason told", body["at_us"])
    out = {}
    for cause, some in ended.items():
        sounded = [heard[ask] for ask in asks[cause] if ask in heard]
        lost = [(status, why) for ask, (status, why, at) in some.items() if ask not in heard and not any(since > at for since in sounded)]
        if lost:
            out[cause] = (lost, bool(sounded))
    return out


def left_out(how):
    """Nobody ended it: somebody waited for it, and it didn't come."""
    return how[0] == "failed" or how[1] == "expired"


def window(told, begins, ends):
    """Group before filtering. A turn across midnight needs both its start and its end."""
    lost = unheard(told)
    answers = list(cases(told, lost))
    if begins == "00:00" and ends == "24:00":
        return answers, list(lost.values())

    # A missing later part goes with the part that played. Only an entirely
    # unheard answer needs the decision's clock instead.
    minutes = {body["id"]: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
               for at, topic, body in told if topic == "mind/decision" and body["id"] in lost}
    minutes.update((one["cause"], one["clock"][:5]) for one in answers)
    return ([one for one in answers if begins <= one["clock"][:5] < ends],
            [info for cause, info in lost.items() if begins <= minutes[cause] < ends])


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    all_, lost = [], []
    for run in args.runs:
        answers, missing = window(list(V.rows(run)), args.begins, args.ends)
        all_.extend((run, one) for one in answers)
        lost.extend(missing)
    found = [(run, one) for run, one in all_ if one["kind"] in KINDS]
    silent = collections.Counter(how for hows, some in lost if not some for how in hows[-1:])
    left = sum(count for how, count in silent.items() if left_out(how))
    print("| kind | right | of | of 10 | what was wrong |\n|---|---:|---:|---:|---|")
    for kind in KINDS:
        some = [one for _, one in found if one["kind"] == kind]
        right = sum(not one["wrong"] for one in some)
        why = collections.Counter(what for one in some for what in one["wrong"])
        print(f"| {kind} | {right} | {len(some)} | {10 * right / len(some):.1f} | {', '.join(f'{what} {count}' for what, count in why.most_common()) or '–'} |" if some else f"| {kind} | 0 | 0 | – | nothing on this lamp |")
    print(f"all: {sum(not one['wrong'] for _, one in found)} of {len(found) + left}, virtual 0; in it {left} that nobody heard at all, as they failed or found no moment")
    out = collections.Counter(one["kind"] for _, one in all_ if one["kind"] not in KINDS)
    print("no case here: " + (", ".join(f"{kind} {count}" for kind, count in out.most_common()) or "none"))
    print(f"stood back between two sentences for a timer or a reminder of its own, no silence: {sum(one['gave_way'] for _, one in found)} times in {sum(bool(one['gave_way']) for _, one in found)} answers")
    print(f"asked for again, whole, as the voice had found no moment, and heard then: {sum(one['again'] for _, one in all_)}")
    print(f"answers of which one part was heard and another never came, though nobody ended it: {sum(some and any(map(left_out, hows)) for hows, some in lost)}")
    print("asked for and never heard: " + (", ".join(f"{status}, {why} {count}" for (status, why), count in silent.most_common()) or "none"))
    print("\nthe wrong ones:")
    for run, one in found:
        if one["wrong"]:
            print(f"  {os.path.basename(run.rstrip('/'))[:28]}  {one['clock']}  {one['kind']}, {one['seconds']:.1f} s, first sound {one['first']} ms: {', '.join(one['wrong'])}"
                  + (f"  (silent {', '.join(f'{quiet:.2f}' for quiet in sorted(one['quiet'], reverse=True)[:4])} s)" if any(what.startswith("silent") for what in one["wrong"]) else ""))


if __name__ == "__main__":
    main()
