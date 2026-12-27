"""Whether the look back (`undone.rs`) leaves alone what its words said stays, or is so already, on Qwen.

"Okay, leaving it. The twenty-minute one's still set, though", and 0.7 s later the look back had cancelled it; three times
"I'm already at the top" was followed by the call for more light and told a second time (four looks that did something in
250 answers of the lamp, 27 Dec, and none of them good). It is told to do "what they want done, or no longer want", whatever
its own words said to that.
  A  as it is     C  only what its own words say it does, or agree to; what they say stays is left as it is
Only the look itself is asked, with those words as they were heard. Written before any run:
  X  12 that said it stays, or is so already: C calls something in none
  D  16 that said they do it, or just "Okay.": C calls it in 15 or more, and in no fewer than A
  T, O  12 "Let me check.": C looks in no fewer than A
  F, N  6 offers and 12 that asked for nothing: C calls something in none

LOOK_READ_URL and LOOK_READ_KEY from the environment; the times and what ends it as in words_beside.py.
look_kept.py       98 calls, none over 20,000 tokens
look_kept.py dry   sends nothing"""
import json, pathlib, sys
import words_beside as talk

CASES = json.loads((pathlib.Path(__file__).parent / "look_kept.json").read_text())
SHOWN = next(m["content"] for m in reversed(talk.READ["lines"][0]["messages"]) if m["role"] == "user").removesuffix("\n/no_think")
FROM = " What they want done, or no longer want,"
assert SHOWN.count(FROM) == 1
TEXTS = {"A": SHOWN, "C": SHOWN.split(FROM)[0] + CASES["kept"]}
CHECKS = [one for one in talk.READ["lines"] if one["kind"] in "TO" and one["said"] == "Let me check."]
PLAIN = [one for one in talk.READ["lines"] if one["kind"] == "N"]
LINES = [(one, way) for one in CASES["lines"] + CHECKS + PLAIN for way in "AC" if way == "C" or one["kind"] in "XDTO"]


def looks(one, way):
    return talk.post("A", [{"role": "user", "content": one["line"]}, {"role": "assistant", "content": one["said"]}, {"role": "user", "content": TEXTS[way] + "\n/no_think"}])[1]


def main(out):
    for one, way in LINES:
        try:
            out.append((one, way, looks(one, way)))
        except talk.Late:
            continue


def told(out):
    for kind in "XDTOFN":
        for way in "AC":
            these = [o for o in out if o[0]["kind"] == kind and o[1] == way]
            if these:
                fits = sum(any(name in one.get("function", "").split("|") for name, _ in calls) for one, _, calls in these)
                print(f"## {kind} {way}: calls something {sum(bool(o[2]) for o in these)} of {len(these)}" + (f", the right one {fits}" if kind in "DTO" else ""))
    for one, way, calls in out:
        print(one["kind"], way, one["line"], "|", one["said"], "|", calls or "")
    if talk.USED:
        used = talk.USED
        print("ran out of time, left out", len(talk.LATE))
        print("calls", len(used), "tokens in", sum(u[0] for u in used), "known", sum(u[1] for u in used), "out", sum(u[2] for u in used), "longest %.0f s" % max(u[3] for u in used))


if __name__ == "__main__":
    if sys.argv[1:] == ["dry"]:
        print(len(LINES), "calls;", TEXTS["A"], "\n--\n", TEXTS["C"])
        sys.exit()
    done = []
    try:
        main(done)
    except (OSError, ValueError, KeyError) as error:
        print("ended early:", type(error).__name__)
    told(done)
