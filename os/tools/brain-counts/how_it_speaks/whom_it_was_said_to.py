#!/usr/bin/env python3
"""`enough10`: "that's enough", said into its story, was settled as not for the lamp (`why_it_went_on.py`: 4 of the 7 wrong ones and 1 of the 5 right ones). To whom, then, and had it the words?

    python3 -B -I whom_it_was_said_to.py FOLDER        the played list, as why_it_went_on.py reads it
    python3 -B -I whom_it_was_said_to.py --test

For each line that was open from the first of their words to 2 s behind the last:
  judged    `said_to` of its settled no: person, phone, self, pet, radio, own (the lamp took it for its own voice), nobody, not_known; "for it" where it was the lamp's; "no reason" where the no gives none
  read      how many of the words we played stand in it, and how many others beside them
  voice     whether it has the number of the voice that had asked for the story: the same, another, or not known
  over      whether the verdict knew that the lamp was speaking (`over`)
  before    whether an earlier verdict had taken it for the lamp's: then a yes was taken back
The judge is told what the lamp was saying (`saying`, `so_far` in `for_me.rs`), so where those stand, `own` is the ear's or that question's, and person, self, phone and radio are the judge's reading.
Set before any run, over the lines settled as not for the lamp: half and more of the words missing in more than half of them, and it's the reader. Else one answer at more than half, at three and more, and that's where to look. Else no one place. Numbers and codes, no word."""
import collections, re, sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import why_it_went_on as Y

plain = lambda text: re.findall(r"[a-z0-9]+", (text or "").lower().replace("'", ""))


def lines_of(case, of):
    asked, begun, over = case["said"][0], case["said"][-1]["from"], case["said"][-1]["to"]
    played = plain(case["said"][-1]["words"])
    first, voices, finals, verdicts = {}, {}, {}, collections.defaultdict(list)
    for at, body in of["hearing/turn"]:
        first.setdefault(body["line"], at)
    for _, body in of["hearing/line"]:
        for known in body.get("voices") or []:
            voices[known["of"]] = known.get("voice")
        if body.get("final"):
            finals[body["line"]] = body.get("words")
            if (body.get("sound") or {}).get("voice") is not None:
                voices[body["line"]] = body["sound"]["voice"]
    for _, body in of["call/verdict"]:
        if body.get("line"):
            verdicts[body["line"]].append(body)
    who = {voices[line] for line, at in first.items() if asked["from"] <= at <= asked["to"] + Y.BEHIND_MS and voices.get(line) is not None}
    for line, at in first.items():
        if not begun <= at <= over + Y.BEHIND_MS:
            continue
        settled = next((one for one in verdicts[line] if one.get("settled")), None)
        read = collections.Counter(plain(finals.get(line)))
        mine = sum((read & collections.Counter(played)).values())
        yield {"judged": "not settled" if not settled else "for it" if settled["called"]["open"] else settled.get("said_to") or "no reason", "mine": mine, "of": len(played), "others": sum(read.values()) - mine,
               "voice": "not known" if voices.get(line) is None or not who else "the same" if voices[line] in who else "another", "over": "words" in ((settled or {}).get("over") or []),
               "before": any(one["called"]["open"] for one in verdicts[line] if not one.get("settled"))}


def verdict(lines, out=print):
    no = [one for one in lines if one["judged"] not in ("for it", "not settled")]
    unread = sum(one["mine"] * 2 <= one["of"] for one in no)
    by = collections.Counter(one["judged"] for one in no)
    first, most = (by.most_common(1) or [("", 0)])[0]
    says = "FEW, no place named" if len(no) < 3 else "THE READER" if unread * 2 > len(no) else f"LOOK AT: {first}" if most >= 3 and most * 2 > len(no) else "NO ONE PLACE"
    out(f"\n{len(no)} settled as not for the lamp: " + ", ".join(f"{name} {many}" for name, many in by.most_common()) + f"; half and more of the words missing in {unread}. {says}")
    return says


def main(folder):
    of = collections.defaultdict(list)
    for at, topic, body in Y.V.rows(str(folder)):
        of[topic].append((at, body))
    for rows in of.values():
        rows.sort(key=lambda one: one[0])
    every = []
    print("| case | right | judged | our words read | others beside them | voice | knew it was speaking | taken for its own before |\n|---|---|---|---:|---:|---|---|---|")
    for case in Y.E.rows(folder):
        right, _ = Y.E.judged(case)
        for one in lines_of(case, of):
            every.append(one)
            print(f"| {case['id']} | {'?' if right is None else 'yes' if right else 'no'} | {one['judged']} | {one['mine']} of {one['of']} | {one['others']} | {one['voice']} | {'yes' if one['over'] else 'no'} | {'yes' if one['before'] else 'no'} |")
    verdict(every)


def test():
    case = {"id": "enough-01", "said": [{"from": 1_000, "to": 5_000, "words": "Hey Lamp, a story."}, {"from": 20_000, "to": 21_500, "words": "That's enough, thanks."}]}
    turn = lambda at, line: (at, {"line": line, "state": "speaking", "since_us": 1})
    final = lambda line, words, voice: (22_000, {"line": line, "final": True, "words": words, "sound": {"voice": voice} if voice else {}})
    says = lambda line, open_, **more: (22_500, {"line": line, "settled": True, "called": {"open": open_}, **more})
    def looked(words, voice, *verdicts):
        return list(lines_of(case, {"hearing/turn": [turn(1_100, "a"), turn(20_200, "b"), turn(40_000, "c")], "hearing/line": [final("a", "a story", 7), final("b", words, voice)], "call/verdict": list(verdicts)}))
    got = looked("That's enough. Thanks, okay", 7, (21_000, {"line": "b", "settled": False, "called": {"open": True}}), says("b", False, said_to="person", over=["words"]))
    assert got == [{"judged": "person", "mine": 3, "of": 3, "others": 1, "voice": "the same", "over": True, "before": True}], got
    got = looked("Dad's rough", 8, says("b", False))
    assert (got[0]["judged"], got[0]["mine"], got[0]["others"], got[0]["voice"], got[0]["before"]) == ("no reason", 0, 2, "another", False), got
    assert looked("x", None)[0]["judged"] == "not settled" and looked("x", None, says("b", True))[0]["judged"] == "for it" and looked("x", None)[0]["voice"] == "not known"
    one = lambda judged, mine=3: {"judged": judged, "mine": mine, "of": 3}
    said = []
    assert verdict([one("own")] * 3 + [one("person")] * 2 + [one("for it")] * 9, said.append) == "LOOK AT: own"
    assert verdict([one("own", 1)] * 3 + [one("person")] * 2, said.append) == "THE READER"
    assert verdict([one("own")] * 2 + [one("person")] * 2, said.append) == "NO ONE PLACE" and verdict([one("own")] * 2, said.append).startswith("FEW")
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 2:
        main(sys.argv[1])
    else:
        raise SystemExit(__doc__)
