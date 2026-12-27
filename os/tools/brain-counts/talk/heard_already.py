"""Whether the ask after a deed says again what they have just heard, on Qwen, without and with undone.rs's heard_note.

"I'm already as bright as I go" was said twice in one breath: beside the call, and again once the light answered that
it was so already, in 2 of 16 answers of two people's list (27 Dec). Only the second ask is made here: the line, the words that went
with the call, the call and what came of it stand as written in heard_already.json.
  S  12 whose words said it all   W  8 whose words were wrong (already so, or refused)   O  4 with something left open
B told only what they have just heard, and was silent after "There, a bit brighter." where it was so already, and where a
question was open. C is told what they asked too, and that those words went before the deed.
Written before any run, for B and for C:
  S  it says something again in 1 of 12 or fewer
  W  it puts it right in 8 of 8, and in no fewer than A (printed, to be read)
  O  it tells what was open in 4 of 4

LOOK_READ_URL and LOOK_READ_KEY from the environment. One call at a time, at most 200 tokens an answer, no second
try; the times and what ends it as in words_beside.py. 24 calls, none over 20,000 tokens. heard_already.py dry sends nothing"""
import json, pathlib, sys
import words_beside as talk

CASES = json.loads((pathlib.Path(__file__).parent / "heard_already.json").read_text())


# A as today and B with the first note were counted at 13:00: S 12 and 0 said again, W 6 and 6 right, O 2 and 2 told.
WAYS = "C"


def asked(case, way):
    one = {"id": "r0_0", "type": "function", "function": {"name": case["call"][0], "arguments": json.dumps(case["call"][1], ensure_ascii=False)}}
    # As the mind has it, without the marks.
    said = talk.words(case["said"])
    made = [{"role": "user", "content": case["line"] + ("\n/no_think" if way == "A" else "")},
            {"role": "assistant", "content": said, "tool_calls": [one]},
            {"role": "tool", "tool_call_id": "r0_0", "content": json.dumps(case["result"], ensure_ascii=False)}]
    if way != "A":
        note = CASES["note" if way == "B" else "asked"].replace("{line}", json.dumps(case["line"], ensure_ascii=False))
        made.append({"role": "user", "content": note.replace("{said}", json.dumps(said, ensure_ascii=False)) + "\n/no_think"})
    return made


def main(out):
    for case in CASES["cases"]:
        for way in WAYS:
            # Today's text in both: only the note differs.
            try:
                said, calls = talk.post("A", asked(case, way))
            except talk.Late:
                continue
            out.append((case, way, said, calls))


if __name__ == "__main__":
    if sys.argv[1:] == ["dry"]:
        print(len(CASES["cases"]) * len(WAYS), "calls;", asked(CASES["cases"][0], WAYS[-1])[1:])
        sys.exit()
    done = []
    try:
        main(done)
    except (OSError, ValueError, KeyError) as error:
        print("ended early:", type(error).__name__)
    for kind in "SWO":
        for way in WAYS:
            these = [one for one in done if one[0]["kind"] == kind and one[1] == way]
            print(f"## {kind} {way}: says something {sum(bool(talk.words(one[2])) for one in these)} of {len(these)}, calls something {sum(bool(one[3]) for one in these)}")
    for case, way, said, calls in done:
        print(case["kind"], way, case["said"], "|", case["result"].get("effect") or case["result"].get("why") or "", "|", " ".join(said.split()), "|", calls or "")
    if talk.USED:
        print("ran out of time, left out", len(talk.LATE))
        print("calls", len(talk.USED), "tokens in", sum(u[0] for u in talk.USED), "known", sum(u[1] for u in talk.USED), "out", sum(u[2] for u in talk.USED), "longest %.0f s" % max(u[3] for u in talk.USED))
