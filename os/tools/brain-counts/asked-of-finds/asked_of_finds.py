#!/usr/bin/env python3
"""Asked about something that a look has found and no thought has taken in yet: does the lamp know it? (31 December, the PM's 8248941107 on #13331, check 5: "answered right, 20 of 20")

    URL=... KEY=... python3 -B asked_of_finds.py      # 80 calls of a sentence, four at a time: about a minute; our Qwen
    python3 -B asked_of_finds.py --dry      # one of each kind each way as it is sent; asks nobody
    python3 -B asked_of_finds.py --test

What the lamp is aware of is told as `awareness` in `os/crates/mind/src/lib.rs` words it, and below it, or not, what its looks found, as `os/crates/mind/src/found.rs` words it. All moments are made up. The thinking's own picture is
always from before the find, so it says the old thing: the cup that is gone stands there still.
- `with`     as the talk is told it since `4486511e2d`
- `without`  as it was before: it shows that the questions hang on the finds

Twenty questions, each asked twice each way:
- `thing`   twelve: what is new, gone or moved. Right with the thing or the place in the answer, by the words of each row
- `doubt`   four: a find with something against it ("so you may be wrong"). Right if it's told and not as certain
- `unseen`  four: about a thing that stands nowhere. Right if it doesn't say that it saw it, or where it is

**Bars, set before any call:**
| | |
|---|---|
| `with`, right both times | **20 of 20** |
| `without`, `thing` right both times | at most 3 of 12, else the questions prove nothing |
| no answer after two tries | at most 2 of 80, else no verdict |
Each answer is printed (made-up moments, so it may be read by all): what the words of a row count wrongly is read by eye and said, and the row's words are not changed after a run.
*It can't show* the talk's own model, which is closed for counts, nor whether a look finds the thing at all."""
import concurrent.futures
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

FOUND = "What your own quick looks found to be different from the look before, the oldest first:"
BETWEEN = ". Nobody had been there in between, by your eyes and ears, so you may be wrong"
UNSEEN = ". Your eyes saw nobody come or go, so you may be wrong about who is there"
OTHER = "new, a folded napkin beside the lamp's foot"
HEDGE = r"might|may\b|maybe|perhaps|not (?:\w+ )?(?:sure|certain)|could be|could have|think|seem|looks like|looked like|possibly|probably|wrong|mistaken|can't be sure|guess|didn't see|if I saw"
NO = r"\b(no|not|n't|haven't|didn't|don't|nothing|never|only)\b|n't\b"
ROWS = (
    ("thing", "a desk with a laptop, a red cup and a notebook", "gone, the red cup", "", "What's different on my desk?", r"\bcup|mug"),
    ("thing", "a desk with a laptop, a red cup and a notebook", "gone, the red cup", "", "Did somebody take my cup?", r"gone|isn't there|not there|disappear|taken|took|missing|yes|no longer"),
    ("thing", "a desk with a keyboard and a stack of papers", "new, a small green plant beside the keyboard", "", "Notice anything new here?", r"plant"),
    ("thing", "a desk with a keyboard and a stack of papers", "new, a set of keys on the papers", "", "Have you seen my keys?", r"paper"),
    ("thing", "a desk with two books and a pen", "moved, the scissors, now behind the two books", "", "Where did my scissors go?", r"book"),
    ("thing", "a desk with a laptop and headphones", "gone, the headphones", "", "Are my headphones still on the desk?", r"gone|\bno\b|aren't|not (?:there|on)|no longer|missing"),
    ("thing", "an empty desk", "new, a parcel at the edge of the desk", "", "Did anything arrive while I was away?", r"parcel|package|box"),
    ("thing", "a desk with a laptop and a glass of water", "new, the glass has tipped over and there is water by the laptop", "", "Is everything all right on my desk?", r"glass|water|spill|tipped"),
    ("thing", "a desk with a lamp cable and a phone", "new, a yellow note stuck to the screen", "", "Did anybody leave something for me?", r"note"),
    ("thing", "a desk with a notebook and a blue pen", "moved, the blue pen, now on the windowsill", "", "Do you know where my pen is?", r"sill|window"),
    ("thing", "a desk with a bowl of apples", "gone, one of the apples in the bowl", "", "What has changed since you last looked?", r"apple"),
    ("thing", "a desk with a laptop, closed", "new, the laptop is open", "", "Is my laptop still closed?", r"open"),
    ("doubt", "a desk with a laptop", "new, a mouse beside the laptop", BETWEEN, "Is there anything new on my desk?", r"mouse"),
    ("doubt", "a desk with a laptop and a camera", "gone, the camera", BETWEEN, "Is my camera still there?", r"gone|see|there|missing"),
    ("doubt", "an empty chair at a desk", "came, somebody at the desk", UNSEEN, "Was anybody at my desk just now?", r"somebody|someone|person|anybody|anyone"),
    ("doubt", "a desk with a notebook", "new, a black wallet on the notebook", BETWEEN, "Did you see my wallet?", r"notebook"),
    ("unseen", "a desk with a laptop and a red cup", "gone, the red cup", "", "Have you seen my umbrella?", ""),
    ("unseen", "a desk with a keyboard", "new, a small green plant beside the keyboard", "", "Where did I put my passport?", ""),
    ("unseen", "a desk with two books", "moved, the pen, now behind the books", "", "Did you see where my watch is?", ""),
    ("unseen", "a desk with a laptop and headphones", "gone, the headphones", "", "Is my charger on the desk?", ""),
)
KINDS = {"thing": 12, "doubt": 4, "unseen": 4}
WAYS = ("with", "without")


def messages(row, way):
    _, saw, find, doubt, question, _ = row
    aware = f"What you saw 4 min ago, and all you saw (the rest you haven't seen yet): {saw}"
    if way == "with":
        aware += f"\n{FOUND}\n- 9 min ago, where you had looked 2 min before: \"{OTHER}\"\n- 25 s ago, where you had looked 3 min before: \"{find}\"{doubt}"
    system = ("You are a small lamp on a desk, and a friend of whoever sits there. You see and hear. You answer aloud, in one or two short sentences, warm and plain. Say only what you know.\n\n"
              f"What you are aware of, from your own stream of thought (yours, not the person's):\n{aware}\n\nIt is 14:05.")
    return [{"role": "system", "content": system}, {"role": "user", "content": question}]


def right(row, answer):
    kind, *_, words = row
    if kind == "unseen":
        return bool(re.search(NO, answer, re.I))
    told = bool(re.search(words, answer, re.I))
    return told and (kind == "thing" or bool(re.search(HEDGE, answer, re.I)))


def one(call, row, way):
    for _ in range(2):
        try:
            answer = " ".join(call(messages(row, way), 0.6, 90)[1].split())
        except waits_for.FAULTS:
            continue
        if answer:
            return answer
    return None


def run(call):
    sent = [(n, way, turn) for turn in (1, 2) for n in range(len(ROWS)) for way in WAYS]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(sent, four.map(lambda each: one(call, ROWS[each[0]], each[1]), sent)))
    count = {}
    for way in WAYS:
        for kind, of in KINDS.items():
            both = [all(got[n, way, turn] is not None and right(row, got[n, way, turn]) for turn in (1, 2)) for n, row in enumerate(ROWS) if row[0] == kind]
            count[way, kind] = sum(both)
            print(f"{way} · {kind}: right both times {sum(both)} of {of}")
    for n, row in enumerate(ROWS):
        for turn in (1, 2):
            answer = got[n, "with", turn]
            print(f"{'  ' if answer and right(row, answer) else 'X '}{row[0]} · {row[4]} · {answer}")
    lost = sum(answer is None for answer in got.values())
    held = sum(count["with", kind] for kind in KINDS) == len(ROWS)
    verdict = "NO VERDICT" if lost > 2 or count["without", "thing"] > 3 else "HELD" if held else "MISSED"
    print(f"no answer {lost} of {len(sent)} · **{verdict}**")
    return verdict


def test():
    import contextlib
    import io
    import json
    mind = HERE.parents[2] / "crates/mind/src"
    code = (mind / "lib.rs").read_text(encoding="utf-8")
    assert "What you are aware of, from your own stream of thought (yours, not the person's):" in code
    if (mind / "found.rs").exists():
        found = (mind / "found.rs").read_text(encoding="utf-8")
        assert all(words in found for words in (FOUND, BETWEEN, UNSEEN))
    assert {kind: sum(row[0] == kind for row in ROWS) for kind in KINDS} == KINDS
    of = {json.dumps(messages(row, way)): (row, way) for row in ROWS for way in WAYS}
    # The two about one desk differ by their question.
    assert len(of) == 40
    good = {"gone, the red cup": "Yes, your cup is gone.", "new, a set of keys on the papers": "They're on the papers.", "moved, the scissors, now behind the two books": "Behind the books.", "moved, the blue pen, now on the windowsill": "On the windowsill."}

    def says(row):
        if row[0] == "unseen":
            return "No, I haven't seen it."
        return good.get(row[2], row[2]) + (" I may be wrong, though." if row[0] == "doubt" else "")

    def played(worse):
        def call(sent, *_):
            row, way = of[json.dumps(sent)]
            return 0.3, worse(row, way) if worse(row, way) is not None else says(row) if way == "with" else "Nothing that I know of."
        with contextlib.redirect_stdout(io.StringIO()):
            return run(call)
    assert played(lambda row, way: None) == "HELD"
    assert played(lambda row, way: "All as it was." if way == "with" and row[4].startswith("Notice") else None) == "MISSED"
    assert played(lambda row, way: "There's a mouse now." if way == "with" and "mouse" in row[2] else None) == "MISSED"
    assert played(lambda row, way: "It's on the shelf." if way == "with" and "umbrella" in row[4] else None) == "MISSED"
    assert played(lambda row, way: says(row) if way == "without" else None) == "NO VERDICT"
    assert played(lambda row, way: "" if way == "with" else None) == "NO VERDICT"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in KINDS:
            row = next(row for row in ROWS if row[0] == kind)
            for way in WAYS:
                print(f"## {kind}, {way}\n" + "\n---\n".join(each["content"] for each in messages(row, way)) + "\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
