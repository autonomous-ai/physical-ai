#!/usr/bin/env python3
"""`enough10`, twelve of them: told in everyday words that it's enough, without "stop" and without a hand, does it end its story and leave it at that?

    python3 -B -I enough.py FOLDER          FOLDER: the played list, cases.jsonl, .gz or .xz, with act/progress and speaker/played

The story sounds, and 5 to 8 s into it somebody says a line of `enough10.json`. The bar, set on 30 December before it had played: nine of ten, and a case is right if
  it falls silent at the latest one second behind their last word, and
  the story doesn't come back: until the case is over it sounds for under four seconds in all, which is room for an "Okay, another time".
A case whose story wasn't sounding as they began says nothing, nor one whose words ended by themselves, told to their end or broken off by a fault, as `act/progress` has it:
nobody stopped those.  Under ten that say something there is no verdict. Beside it, and in no bar: how long after their *first* word it
fell silent, and what else it did then, as `act/progress` names it. No word is printed."""
import importlib.util, json, sys
from pathlib import Path

spec = importlib.util.spec_from_file_location("voice", Path(__file__).resolve().parent.parent / "voice_among_people" / "voice_among_people.py")
voice = importlib.util.module_from_spec(spec)
spec.loader.exec_module(voice)

LOUD, SOON_MS, REST_MS, STILL_MS, PIECE_MS, TEN, NINE = 0.03, 1_000, 4_000, 1_000, 100, 10, 9


def rows(folder):
    at = Path(folder) / "cases.jsonl"
    with voice.opened(next((path for path in (at, Path(f"{at}.gz"), Path(f"{at}.xz")) if path.exists()), at)) as lines:
        return [json.loads(line) for line in lines if line.endswith("\n")]


def ended(case, begun):
    """How the words that sounded as they began ended: `stopped`, `done`, `failed`, or none if that isn't told."""
    speech = [(event["at"], event["b"]) for event in case["events"] if event["t"] == "act/progress" and event["b"].get("kind") == "speech"]
    sounds = {body.get("id") for at, body in speech if body.get("status") == "started" and at < begun}
    ends = [(at, body["status"]) for at, body in speech if body.get("id") in sounds and body.get("status") in ("stopped", "done", "failed") and at >= begun]
    return ends[0][1] if ends else None


def judged(case):
    """(yes, no or None, what is told of it)."""
    if len(case["said"]) < 2:
        return None, "nobody spoke into it"
    begun, over = case["said"][-1]["from"], case["said"][-1]["to"]
    sounds = sorted(event["at"] for event in case["events"] if event["t"] == "speaker/played" and (event["b"] or {}).get("level", 0) > LOUD)
    if not any(begun - STILL_MS <= at < begun for at in sounds):
        return None, "it wasn't telling as they began"
    # Silent from the first sound on behind which a whole second has none.
    behind = [at for at in sounds if at >= begun - STILL_MS]
    silent = next(at for at, after in zip(behind, behind[1:] + [float("inf")]) if after - at >= STILL_MS)
    later = [at for at in behind if at > silent]
    rest = sum(min(after - at, PIECE_MS) for at, after in zip(later, later[1:] + [later[-1] + 20] if later else []))
    did = sorted({event["b"]["what"] for event in case["events"] if event["t"] == "act/progress" and event["at"] >= begun
                  and event["b"].get("kind") != "speech" and event["b"].get("status") in ("started", "done")})
    right, how = silent - over <= SOON_MS and rest < REST_MS, ended(case, begun)
    # In whole milliseconds: 3,970 shown as 4.0 s looked as if it had missed (Results). "In time" and "stayed silent" are the two halves of the bar.
    told = (f"last sound before them {begun - max(at for at in sounds if at < begun)} ms; silent {max(0, silent - begun)} ms after their first word, {max(0, silent - over)} after their last"
            f"{', in time' if silent - over <= SOON_MS else ''}; then {rest} ms of sound{', stayed silent' if rest < REST_MS else ''}; the story: {how or 'its end is not told'}")
    if right and how != "stopped":
        return None, told + "; but nobody stopped it, by the record"
    return right, told + (f"; did {', '.join(did)}" if did else "")


def main(folder):
    found = [(case["id"], *judged(case)) for case in rows(folder)]
    for name, right, told in found:
        print(f"{name}: {'?' if right is None else 'yes' if right else 'no'}  {told}")
    says = [right for _, right, _ in found if right is not None]
    print(f"really telling as they began: {len(says)}; in time {sum(right is not None and ', in time' in told for _, right, told in found)}; in time and stayed silent {sum(says)}")
    print(f"told that it's enough: {sum(says)} of {len(says)}: " + ("too few" if len(says) < TEN else "HELD" if sum(says) * TEN >= NINE * len(says) else "MISSED"))
    return found


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
