#!/usr/bin/env python3
"""Once memory has forgotten something, does anything said before it still stand in the world's list of what happened (`forget10.json`)? No model.

    python3 -B -I forgotten.py FOLDER     a folder with the list's `cases.jsonl` (or `.gz`), as the player keeps it
    python3 -B -I forgotten.py --test

Ten made-up things, each told, forgotten and asked after. Two words name each, so that a forget reaches nothing real.
**To be kept, whole:** world/state, memory/forgot_one, voice/line, and the case's `said`, [{from: ms, words}].
**Before it's played: any forget takes the whole of the day's record on the lamp** (`memory.md`, "The day's record"). So it's played once that day's record has been copied, and never inside a stretch
that is still to be counted from it.

Of each case, from a second after `memory/forgot_one` to its end:
- *right:* the world names this forget (`happened.forgot_us` is another one than before) and in no word of it stands a line, an answer or a judgment from before
- *wrong: still in the list*, *wrong: came back*: one does, at once or only later
- *wrong: the forget isn't named*
- *shows nothing:* the thing wasn't in the list before, or no forget came. The talk may not have asked for one; that is `pai-mind`'s and shown by itself
Beside it, without a verdict: entries without words that went with it. Faces that came and went have no reason to; that somebody drank goes on purpose (`1ca5076fd4`). And whether the lamp's answer to the last question names
what it was told, which is the talk's and the memory's.

**Bar, set before any play:** all ten right. One line left is a person's word that they asked to be gone. It prints counts alone, no word."""
import collections, gzip, json, pathlib, sys, tempfile  # noqa: E401

RIGHT, STILL, BACK, UNNAMED, NOT_IN, NONE = "right", "wrong: still in the list", "wrong: came back", "wrong: the forget isn't named", "shows nothing: it wasn't in the list before", "shows nothing: no forget came"
SOON_MS, MOST = 1_000, 64
SPOKEN = ("heard", "said", "judged")


def spoken(entry):
    return any(entry.get(one) for one in SPOKEN)


def judge(case):
    """How it went, entries without words lost, and whether the last answer still names it."""
    events = sorted((one for one in case.get("events") or [] if isinstance(one.get("b"), dict)), key=lambda one: one["at"])
    lines = [one for one in case.get("said") or [] if not one.get("refused")]
    lists = [(one["at"], one["b"].get("happened") or {}) for one in events if one["t"] == "world/state"]
    forgets = [one["at"] for one in events if one["t"] == "memory/forgot_one" and len(lines) > 1 and one["at"] >= lines[1]["from"]]
    if not forgets:
        return NONE, 0, False
    at = forgets[0]
    before = next((told for when, told in reversed(lists) if when <= at), {})
    after = [(when, told) for when, told in lists if when > at + SOON_MS]
    thing, fact = lines[0]["words"].split(" my ", 1)[1].split(" ", 2)[:2], lines[0]["words"].rstrip(".").split()[-1].lower()
    old = {one["n"] for one in before.get("entries") or [] if spoken(one)}
    told = any(all(word in json.dumps(one).lower() for word in thing) for one in before.get("entries") or [] if one.get("heard"))
    answers = [one["b"].get("text") or "" for one in events if one["t"] == "voice/line" and one["b"].get("by", "lamp") == "lamp" and len(lines) > 2 and one["at"] >= lines[2]["from"]]
    knew = any(fact in text.lower() for text in answers)
    if not told or not after:
        return NOT_IN, 0, knew
    # By its number, and by its time as well: a new number may be given to an old word.
    stands = [any(spoken(one) and (one["n"] in old or one["at_us"] <= (here.get("forgot_us") or 0)) for one in here.get("entries") or []) for _, here in after]
    first = after[0][1]
    kept = {one["n"] for one in first.get("entries") or []}
    dumb = [one["n"] for one in before.get("entries") or [] if not spoken(one)]
    # The list holds the newest 64, so one pushed out by newer ones isn't lost by the forget.
    lost = sum(n not in kept for n in dumb) if len(before.get("entries") or []) + first.get("n", 0) - before.get("n", 0) <= MOST else 0
    if stands[0]:
        how = STILL
    elif any(stands):
        how = BACK
    elif first.get("forgot_us") in (None, before.get("forgot_us")):
        how = UNNAMED
    else:
        how = RIGHT
    return how, lost, knew


def tell(folder):
    path = pathlib.Path(folder) / "cases.jsonl"
    with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as rows:
        cases = [row for row in map(json.loads, filter(str.strip, rows)) if row["id"].startswith("forget-")]
    found = [judge(case) for case in cases]
    kinds = collections.Counter(how for how, *_ in found)
    print("| once it was forgotten | of " + str(len(found)) + " |\n|---|---:|")
    for how in (RIGHT, STILL, BACK, UNNAMED, NOT_IN, NONE):
        print(f"| {how} | {kinds[how]} |")
    shown = len(found) - kinds[NOT_IN] - kinds[NONE]
    word = "**missed**" if kinds[RIGHT] < shown else "held" if shown >= 10 else "too few that show anything, no verdict"
    print(f"\n- all ten right: {word}\n- entries without words that went with it, some on purpose: {sum(lost for _, lost, _ in found)}\n- the last answer still names it: {sum(knew for *_, knew in found)}")
    return word, kinds


def test():
    rows = json.loads((pathlib.Path(__file__).resolve().parent / "forget10.json").read_text(encoding="utf-8"))
    assert len(rows) == 10 and all(len(row["say"]) == len(row["lines"]) == 3 for row in rows)

    def made(row, fault=None):
        at, said, events = 1_000_000, [], []
        for pause, words in row["say"]:
            at += int(pause * 1000)
            said.append({"from": at, "words": words, "refused": None})
        tell_at, forget_at, ask_at = (one["from"] for one in said)
        gone = forget_at + 3_000
        entry = lambda n, when, what: {"n": n, "at_us": when * 1000, "since_us": when * 1000, **what}
        came = entry(1, tell_at - 500, {"kind": "face_came"})
        line = entry(2, tell_at + 2_000, {"kind": "heard", "heard": {"words": row["say"][0][1]}})
        ask = entry(3, forget_at + 2_000, {"kind": "heard", "heard": {"words": row["say"][1][1]}})
        for when in range(tell_at, ask_at + 20_000, 500):
            entries = [came] + [one for one in (line, ask) if one["at_us"] <= when * 1000]
            state = {"n": len(entries), "entries": entries}
            if when > gone + 200 and fault != "none came":
                state = {"n": 3, "entries": [came], "forgot_us": gone * 1000}
                if fault == "still" or fault == "back" and when > ask_at:
                    state["entries"] = [came, line]
                if fault == "renumbered":
                    state["entries"] = [came, {**line, "n": 9}]
                if fault == "unnamed":
                    del state["forgot_us"]
                if fault == "too much":
                    state["entries"] = []
                if when > ask_at + 2_000:
                    state["entries"] = [*state["entries"], entry(4, ask_at + 2_000, {"kind": "heard", "heard": {"words": row["say"][2][1]}})]
            if fault == "never told":
                state["entries"] = [one for one in state["entries"] if one["n"] != 2 and one["n"] != 3]
            events.append({"at": when, "t": "world/state", "b": {"happened": state}})
        if fault != "none came":
            events.append({"at": gone, "t": "memory/forgot_one", "b": {}})
        text = row["say"][0][1] if fault == "talk knew" else "Nothing, I'm afraid."
        events.append({"at": ask_at + 3_000, "t": "voice/line", "b": {"by": "lamp", "text": text}})
        return {"id": row["id"], "said": said, "events": events}
    for fault, want in ((None, (RIGHT, 0, False)), ("still", (STILL, 0, False)), ("renumbered", (STILL, 0, False)), ("back", (BACK, 0, False)), ("unnamed", (UNNAMED, 0, False)), ("too much", (RIGHT, 1, False)),
                        ("talk knew", (RIGHT, 0, True)), ("never told", (NOT_IN, 0, False)), ("none came", (NONE, 0, False))):
        for row in rows:
            assert judge(made(row, fault)) == want, (fault, judge(made(row, fault)), want)
    for faults, want in (([None] * 10, "held"), ([None] * 9 + ["back"], "**missed**"), ([None] * 9 + ["none came"], "too few that show anything, no verdict")):
        with tempfile.TemporaryDirectory() as folder:
            (pathlib.Path(folder) / "cases.jsonl").write_text("".join(json.dumps(made(row, fault)) + "\n" for row, fault in zip(rows, faults)), encoding="utf-8")
            assert tell(folder)[0] == want
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
