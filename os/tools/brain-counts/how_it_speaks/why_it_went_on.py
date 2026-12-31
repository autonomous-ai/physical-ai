#!/usr/bin/env python3
"""`enough10`: they said that it's enough, and it told on. Who let that pass?

    python3 -B -I why_it_went_on.py FOLDER          FOLDER: the played list, cases.jsonl, .gz or .xz, and the lamp's own topics beside it, as voice_among_people.py reads them:
                                                    hearing/turn, hearing/line, call/verdict, mind/decision, act/progress, speaker/played

Every line that the ear had open from the first of their words on until two seconds behind the last, in one case, and what became of it. The first of these that fits is the reason:

  no line           the ear had none in that time
  no words          it had one, and it ended without a word
  not for the lamp  settled as said to somebody else, or to nobody
  no stop           settled as for the lamp, and as neither a stop nor a pause (`kind`): it was answered, or not, and the story went on behind it
  told to stop      settled as a stop or a pause, and the story went on all the same: then it's the voice's, or whoever began the story anew
  not settled       no settled verdict on it is told

Beside it, for each: how the story's words ended by `act/progress`, and whether what sounded afterwards was the same ask, another of the same answer, or a new decision's. All cases are shown, the right
ones too, so that a reason that stands at both explains nothing. Set before the first run: a reason at three and more of the wrong ones, and at none of the right ones, is worth a piece. No word is printed."""
import importlib.util, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name, folder):
    spec = importlib.util.spec_from_file_location(name, folder / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


E, V = load("enough", HERE), load("voice_among_people", HERE.parent / "voice_among_people")
BEHIND_MS = 2_000


def reason(turns, finals, verdicts):
    """Of the lines open in that time: why the story wasn't ended by them."""
    if not turns:
        return "no line"
    told = [verdicts[line] for line in turns if line in verdicts]
    if any(one["called"]["open"] and one.get("kind") in ("stop", "pause") for one in told):
        return "told to stop"
    if any(one["called"]["open"] for one in told):
        return "no stop"
    if all(line in finals and not finals[line] for line in turns):
        return "no words"
    return "not for the lamp" if told else "not settled"


def looked(case, of):
    """One case by the lamp's own record: (reason, what is told of it)."""
    begun, over, ends = case["said"][-1]["from"], case["said"][-1]["to"], max([event["at"] for event in case["events"]] or [0])
    first = {}
    for at, body in of["hearing/turn"]:
        first.setdefault(body["line"], at)
    # Its first message comes a little behind the first of their words.
    turns = [line for line, at in first.items() if begun <= at <= over + BEHIND_MS]
    finals = {body["line"]: bool(body.get("words")) for _, body in of["hearing/line"] if body.get("final")}
    verdicts = {body["line"]: body for _, body in of["call/verdict"] if body.get("settled") and body.get("line")}
    speech = [(at, body) for at, body in of["act/progress"] if body.get("kind") == "speech"]
    story = {body["id"] for at, body in speech if body["status"] == "started" and at < begun and not any(ended["id"] == body["id"] and ended["status"] in ("stopped", "done", "failed") and when < begun for when, ended in speech)}
    causes = {body["id"]: body.get("cause") for _, body in speech if body.get("cause")}
    how = sorted({body["status"] + (f" ({body['why']})" if body.get("why") else "") for at, body in speech if body["id"] in story and at >= begun and body["status"] in ("stopped", "done", "failed")})
    later = {body["of"] for at, body in of["speaker/played"] if over + E.SOON_MS < at <= ends and body.get("of") and body["to"] > body["from"] and body.get("level", 0) > E.LOUD}
    by = sorted({"the same ask" if one in story else "the same answer" if causes.get(one) in {causes.get(ask) for ask in story} else "a new decision" for one in later})
    kinds = sorted({str(verdicts[line].get("kind") or "none") for line in turns if line in verdicts and verdicts[line]["called"]["open"]})
    return reason(turns, finals, verdicts), f"{len(turns)} line(s)" + (f", kind {', '.join(kinds)}" if kinds else "") + f"; the story: {', '.join(how) or 'no end told'}; sounded behind it: {', '.join(by) or 'nothing'}"


def main(folder):
    of = {}
    for at, topic, body in V.rows(str(folder)):
        of.setdefault(topic, []).append((at, body))
    for topic in V.TOPICS:
        of.setdefault(topic, [])
        of[topic].sort(key=lambda one: one[0])
    found = {True: {}, False: {}}
    for case in E.rows(folder):
        right, _ = E.judged(case)
        if right is None:
            print(f"{case['id']}: ?")
            continue
        why, told = looked(case, of)
        found[right][why] = found[right].get(why, 0) + 1
        print(f"{case['id']}: {'yes' if right else 'no '}  {why}; {told}")
    for why in sorted({*found[True], *found[False]}):
        wrong, fine = found[False].get(why, 0), found[True].get(why, 0)
        print(f"{why}: {wrong} of the wrong ones, {fine} of the right ones" + (": worth a piece" if wrong >= 3 and not fine else ""))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
