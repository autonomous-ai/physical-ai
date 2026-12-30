#!/usr/bin/env python3
"""It stopped in the middle of an answer. By whom, and did the rest ever come?

    python3 -B -I and_the_rest.py [--from HH:MM] [--to HH:MM] RUN...

RUN as voice_among_people.py reads it, with act/progress, call/verdict, hearing/line, hearing/turn, mind/decision, speaker/played, voice/saying. Every answer to a line that began to sound and wasn't
said to its end is one case, whoever spoke into it. An answer may be asked of the voice in several parts; each that broke off has its line, and for the bar the answer counts once. It prints clocks, counts and seconds: no word, no name.

  by whom       a stop                    a stop or a wait, by a word or a hand
                a line for the lamp       somebody said something to it over the answer, or whoever had asked went on
                a line for somebody else  words that weren't for it
                a sound with no word      a line without a word in it
                a fault                   none of these, and its end says `failed`
                nobody                    none of these: what_broke_it.py shows what was told around it
  the rest      what the voice had been given of that answer and nobody heard (`voice/saying`, behind `heard`). Under three words there is none worth telling. The voice isn't given all that was
                written, so this is the least there was
  it came       a later saying within two minutes in which seven of ten of those words were *heard*, in all its parts together, and the seconds until then; one whose end isn't told is taken for as far as its record goes: none; `asked` where that saying answers a new line

The bars, set on 30 December before any run. Whoever says stop wants no rest, and to a line for the lamp the mind decides. So counted is only what nobody meant: a line for somebody else, a sound, a
fault, nobody. **Of all answers that began at most 1 in 50 break off like that and leave a rest that never comes.** A cause with three or more of them is worth a piece; with fewer it's a list of
single cases, and nothing is built. Under fifty answers no verdict."""
import argparse, collections, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("by_kind", os.path.join(HERE, "by_kind.py"))
K = importlib.util.module_from_spec(spec)
spec.loader.exec_module(K)
V = K.V
WITHIN, MOST, WORDS, ENOUGH, ONE_IN = 120 * V.S, 0.7, 3, 50, 50
STOP, TO_IT, TO_OTHERS, SOUND, FAULT, NOBODY = "a stop", "a line for the lamp", "a line for somebody else", "a sound with no word", "a fault", "nobody"
MEANT_BY_NOBODY = (TO_OTHERS, SOUND, FAULT, NOBODY)


def parted(pieces, heard):
    """The words of an ask that were heard whole, and those that begin behind the first `heard` letters."""
    before, behind, at = [], [], 0
    for _, words in sorted(pieces.items()):
        for word in words.split():
            if at >= heard:
                behind += V.bare(word)
            at += len(word)
            if at <= heard:
                before += V.bare(word)
    return before, behind


def broken(told):
    says, _, words_of, verdicts, of = V.read(told)
    began, over = K.began_over(of["hearing/turn"])
    stops = {body["line"] for _, body in of["call/verdict"] if body.get("line") and body.get("kind") in ("stop", "pause")}
    pieces, ends, begins, cause_of = collections.defaultdict(dict), {}, {}, {}
    for _, body in of["voice/saying"]:
        pieces[body["of"]][body["at"]] = body["words"]
    for _, body in of["act/progress"]:
        if body["kind"] == "speech":
            cause_of.setdefault(body["id"], body.get("cause"))
            if body["status"] not in ("started", "waits"):
                ends[body["id"]] = body
    for one in says:
        for parts in one["asks"]:
            begins[parts[0]["of"]] = parts[0]["start_us"]
    to_a_line = {body["id"] for _, body in of["mind/decision"] if body["cause"] == "line"}
    all_, found = 0, []
    for one in says:
        if one["kind"] != "an answer":
            continue
        all_ += 1
        for parts in one["asks"]:
            ask = parts[0]["of"]
            end = ends.get(ask)
            if end is None or end["status"] == "done":
                continue
            broke = max(part["end_us"] for part in parts)
            into = [line for line, since in began.items() if line not in one["answers"] and begins[ask] < since < broke + 150_000 and over.get(line, broke) >= begins[ask]]
            again = any(body["line"] in one["answers"] and body["state"] in ("speaking", "resumed") and begins[ask] < body["since_us"] <= broke for _, body in of["hearing/turn"])
            whose = [V.for_whom(line, words_of, verdicts) for line in into]
            by = (STOP if end.get("why") in ("stopped", "touched") or any(line in stops for line in into) else TO_IT if again or "for the lamp" in whose else
                  TO_OTHERS if any(words_of.get(line) for line in into) else SOUND if into else FAULT if end["status"] == "failed" else NOBODY)
            _, rest = parted(pieces[ask], end.get("heard") or 0)
            came, said = None, collections.defaultdict(lambda: [None, collections.Counter()])
            if len(rest) >= WORDS:
                for other, since in sorted(begins.items(), key=lambda one: one[1]):
                    if other == ask or not broke - 100_000 <= since <= broke + WITHIN:
                        continue
                    told_end = ends.get(other)
                    heard = 0 if told_end is None else float("inf") if told_end["status"] == "done" else told_end.get("heard") or 0
                    # A saying may have several parts: what was heard in all of them, from the first on.
                    whole = said[cause_of.get(other) or other]
                    whole[0] = since if whole[0] is None else whole[0]
                    whole[1].update(parted(pieces[other], heard)[0])
                    if sum((whole[1] & collections.Counter(rest)).values()) >= MOST * len(rest):
                        came = (whole[0] - broke) / V.S, cause_of.get(other) != one.get("cause") and cause_of.get(other) in to_a_line
                        break
            found.append({"answer": one.get("cause") or one["id"], "clock": one["clock"], "by": by, "rest": len(rest), "came": came, "sounded": (broke - begins[ask]) / V.S, "why": end.get("why") or end["status"]})
    return all_, found


def report(all_, found):
    print(f"answers that began: {all_}; not said to their end: {len({one['answer'] for _, one in found})}, in {len(found)} parts\n")
    print("| by whom | broke off | nothing left worth telling | the rest came by itself | came as they asked | never came |\n|---|---:|---:|---:|---:|---:|")
    lost = collections.Counter()
    for by in (STOP, TO_IT, *MEANT_BY_NOBODY):
        here = [one for _, one in found if one["by"] == by]
        none = sum(one["rest"] < WORDS for one in here)
        itself, asked = (sum(one["came"] is not None and one["came"][1] == how for one in here) for how in (False, True))
        lost[by] = len(here) - none - itself - asked
        print(f"| {by} | {len(here)} | {none} | {itself} | {asked} | {lost[by]} |")
    gone = lambda one: one["rest"] >= WORDS and one["came"] is None
    meant = len({one["answer"] for _, one in found if one["by"] in MEANT_BY_NOBODY and gone(one)})
    verdict = "too few" if all_ < ENOUGH else "HELD" if meant * ONE_IN <= all_ else "MISSED"
    print(f"\nbroke off with nobody meaning it, and the rest never came: {meant} of {all_}: {verdict}")
    for by in MEANT_BY_NOBODY:
        answers = len({one["answer"] for _, one in found if one["by"] == by and gone(one)})
        if answers >= 3:
            print(f"  {by}: {answers}, worth a piece")
    for run, one in found:
        if one["by"] in MEANT_BY_NOBODY:
            came = "nothing left" if one["rest"] < WORDS else "never came" if one["came"] is None else f"came {one['came'][0]:.1f} s later" + (", as they asked" if one["came"][1] else "")
            print(f"{run}  {one['clock']}  after {one['sounded']:.1f} s, by {one['by']} ({one['why']}); {one['rest']} words left: {came}")
    return verdict


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    all_, found = 0, []
    # Each run by itself: two lists may use the same ids, and have the same name.
    for number, run in enumerate(args.runs):
        many, some = broken([row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends])
        all_ += many
        found += [(os.path.basename(run.rstrip("/"))[:28], dict(one, answer=(number, one["answer"]))) for one in some]
    report(all_, found)


if __name__ == "__main__":
    main()
