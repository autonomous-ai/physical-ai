#!/usr/bin/env python3
"""It was asked to dance and to say something with it. Were both there at once, and did both come to their end?

    python3 -B -I dance_and_words.py RUN
    python3 -B -I dance_and_words.py --rehearse RUN

RUN is the played `dance10`, with cases.jsonl and act/progress, call/verdict, hearing/line, hearing/turn, mind/decision, speaker/played, voice/saying. It prints ids, names of acts and seconds, no word.

A case is right if all of these hold, set before the list was ever played (`README.md`, and the second written down here for the first time):
  the words    as `by_kind.py` judges an answer: its first sound within 1 s, to its end, no silence with nobody speaking
  together     a dance (an act called dance or wiggle, or `music_…`: the library calls each of those eight a dance, `music_waltz` "a slow dance") that it began for this answer, and at least a second of its sound while the dance went on
  the dance    came to its own end (`done`)
A dance is this answer's if its cause, or who asked for it, is the line that is answered: so `pai-mind` asks for both a mark in its words and a call (`answer.cause_id`), and never by the answer's own id. One that a thought
began, or another line, is none. Where no dance is this answer's, the other moves that are stand beside it by name: it may have danced under another name (`sway`, or a move drawn by the model). Then it's `?`, for a hand to read.
A dance that somebody's next question ended is `?`: the list had no patience, and that is no fault of the lamp's. So is a case with two answers, or one whose end nobody told. `?` is no yes."""
import argparse, collections, importlib.util, json, math
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


R = load("tongue_read", HERE / "tongue_read.py")
K = load("by_kind", HERE.parent / "voice_among_people" / "by_kind.py")
V = K.V
IDS = [f"dance-{n:02}" for n in range(1, 11)]
TOGETHER = V.S
dances = lambda body: body["kind"] != "speech" and any(name in (body.get("what") or "") for name in ("dance", "wiggle", "music_"))


def judged(told, trials):
    says, *_, of = V.read(told)
    answers = {one["cause"]: one for one in says if one["kind"] == "an answer"}
    words = {one["cause"]: one for one in K.cases(told)}
    began = {}
    for at, body in of["act/progress"]:
        if body.get("cause") in answers and body["status"] == "started":
            began.setdefault(body["cause"], at)
    acts = collections.defaultdict(dict)
    for at, body in of["act/progress"]:
        if body["kind"] == "move" or dances(body):
            one = acts[body["id"]]
            if body["status"] == "started":
                one.update(at=at, start=body["at_us"], what=body["what"], of={body.get("cause"), body.get("asked_by")} - {None}, dance=dances(body))
            elif body["status"] != "waits":
                one.update(end=body["at_us"], ended=body["status"], why=body.get("why"))
    for n, trial in enumerate(trials):
        since, until = trial["said"][0]["from"], trials[n + 1]["said"][0]["from"] if n + 1 < len(trials) else math.inf
        here = [cause for cause, at in began.items() if since <= at < until]
        moved = [one for one in acts.values() if "start" in one and since <= one["at"] < until]
        its = [one for one in moved if len(here) == 1 and one["of"] & {here[0], *answers[here[0]]["answers"]}]
        danced = [one for one in its if one["dance"]]
        others = [one["what"] for one in moved if one["dance"] and one not in its]
        what = ", ".join(one["what"] for one in danced) or "no dance" + (f"; not this answer's: {', '.join(others)}" if others else "")
        if len(here) != 1:
            yield trial["id"], "?" if here else "no", what, "two answers" if here else "no answer"
            continue
        answer, wrong = answers[here[0]], list(words[here[0]]["wrong"])
        if words[here[0]]["kind"] not in K.KINDS:
            yield trial["id"], "?", what, words[here[0]]["kind"]
            continue
        sound = lambda one: sum(max(0, min(part["end_us"], one.get("end", math.inf)) - max(part["start_us"], one["start"])) for part in answer["parts"] if part["level"] >= V.SOUNDS)
        both = max(danced, key=sound, default=None)
        if not both and its and not wrong:
            yield trial["id"], "?", what, "it moved: " + ", ".join(one["what"] for one in its)
            continue
        if not both:
            wrong.append("no dance")
        elif sound(both) < TOGETHER:
            wrong.append(f"{sound(both) / V.S:.1f} s together")
        if both and "end" not in both:
            yield trial["id"], "no" if wrong else "?", what, "; ".join([*wrong, "the dance's end isn't told"])
            continue
        if both and both["ended"] != "done":
            # The next question can only come behind this case, and is said aloud: whoever asks may well end a dance.
            late = both["end"] - both["start"] + both["at"] * 1000 >= (until - 1_500) * 1000 if until < math.inf else False
            if late and not wrong:
                yield trial["id"], "?", what, "the next question ended the dance"
                continue
            wrong.append(f"the dance {both['ended']}, {both.get('why') or 'no reason told'}")
        yield trial["id"], "no" if wrong else "yes", what, "; ".join(wrong) or f"{sound(both) / V.S:.1f} s together"


def rehearse(told):
    """Before the evening, over any record of a real lamp: the names and words this goes by, as the lamp really writes them; and each answer judged as if it had been asked to dance. No word."""
    acts, kinds = collections.defaultdict(collections.Counter), collections.Counter()
    ended, known = collections.Counter(), {"started", "waits", "done", "failed", "stopped"}
    whose = collections.Counter()
    says, *_, of = V.read(told)
    lines = {one["cause"] for one in says if one["kind"] == "an answer"} | {line for one in says if one["kind"] == "an answer" for line in one["answers"]}
    for _, body in of["act/progress"]:
        kinds[body["kind"]] += body["status"] == "started"
        ended[body["status"]] += 1
        if body["status"] == "started" and (body["kind"] == "move" or dances(body)):
            acts["a dance" if dances(body) else "another move"][body.get("what") or "?"] += 1
            whose["an answer's" if {body.get("cause"), body.get("asked_by")} & lines else "nobody's known" if not body.get("cause") else "another's"] += 1
    print("begun, by kind: " + ", ".join(f"{kind} {count}" for kind, count in kinds.most_common()))
    print("what became of them: " + ", ".join(f"{status} {count}" for status, count in ended.most_common()))
    for name in ("a dance", "another move"):
        print(f"{name}: " + (", ".join(f"{what} {count}" for what, count in acts[name].most_common(20)) or "none"))
    print("whose the moves were: " + (", ".join(f"{who} {count}" for who, count in whose.most_common()) or "none"))
    answers = {one["cause"] for one in says if one["kind"] == "an answer"}
    began = sorted({body["cause"]: at for at, body in reversed(of["act/progress"]) if body.get("cause") in answers and body["status"] == "started"}.values())
    marks = collections.Counter((mark, why if why in ("no answer", "two answers") else "") for _, mark, _, why in judged(told, [{"id": str(n), "said": [{"from": at}]} for n, at in enumerate(began)]))
    print(f"{len(began)} answers judged as if they had been asked to dance: " + ", ".join(f"{mark}{' (' + why + ')' if why else ''} {count}" for (mark, why), count in marks.most_common()))
    strange = sorted(set(ended) - known)
    print("a word for an end that this doesn't know: " + (", ".join(strange) or "none"))


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("run", type=Path)
    asks.add_argument("--rehearse", action="store_true", help="over any real record, before the list has played")
    args = asks.parse_args()
    run = args.run
    if args.rehearse:
        return rehearse(list(V.rows(str(run))))
    path = run / "cases.jsonl"
    trials = list(R.lines(path if path.exists() else run / "cases.jsonl.gz"))
    if [trial["id"] for trial in trials] != IDS:
        raise SystemExit("The list isn't the one that is asked for.")
    found = list(judged(list(V.rows(str(run))), trials))
    print("| case | right | what it danced | |\n|---|---|---|---|")
    for name, mark, what, why in found:
        print(f"| {name} | {mark} | {what} | {why} |")
    print(f"\nboth at once and both to their end: {sum(mark == 'yes' for _, mark, *_ in found)} of {len(found)}; not to be judged {sum(mark == '?' for _, mark, *_ in found)}")


if __name__ == "__main__":
    main()
