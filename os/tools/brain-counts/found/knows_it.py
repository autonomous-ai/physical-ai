#!/usr/bin/env python3
"""Somebody asks about a thing that the lamp's looks have found and no thought has taken in yet (`found` in the world's `happened`, contract 0.584, as the talk of the 21:30 train is told it: `found.rs` in `pai-mind`). Does the talk know it? The PM's fifth check on #13331, 31 December: "asked about something, it knows it, 20 of 20".

    LOOK_READ_URL=... LOOK_READ_KEY=... TALK=... knows_it.py [--out said.jsonl]      some 190 calls, two at a time
    knows_it.py --dry            what the talk is told in the first scene, both ways; asks nobody
    knows_it.py --test

The request is the program's own, `talk.request.json.xz`: a line said to the lamp in a play of the simulated lamp (`come-back`, kept by Echo in `was_off.requests.json.xz`), every word in it invented. Only two things are put into it: the line, and what the lamp is aware of, as
`awareness` and `aware_note` in `pai-mind` write it. Twelve scenes on a desk or elsewhere in a home, two of them with a thing that was gone and is back or came and is gone; two questions each, each asked twice:

- `found`   what the last thought saw, some minutes old, and below it what the quick looks have found since
- `today`   what the last thought saw alone: as it would be if finds were gathered and nobody told the talk

**Calls it `see`,** it is told that the camera has no picture just now, and asked on: so what it knows by the words is what counts here. *On the lamp a picture would come with it, and could only help: it shows what is there, not what has gone.*

**Bars, set before any call (31 December, 15:45; for the two scenes more 18:47):** `found`: the thing named rightly in 24 of 24, in each of the two rounds · nothing told as there that has gone, 0 · `today` at most 12 of 24, else the questions show nothing.
A help reads the answers, by the words of each scene; each answer is printed, and what a reader finds counts. *What it can't say:* whether the look's find was right, and how it answers by its voice."""
import concurrent.futures, copy, json, lzma, os, pathlib, re, sys, urllib.error, urllib.request  # noqa: E401

KEPT = pathlib.Path(__file__).with_name("talk.request.json.xz")
NOTHING = "What you have noticed with your eyes by yourself in the last minute: nothing."
FOUND = "\nWhat your own quick looks found to be different from the look before, the oldest first:"
OLD_LINE = "Hello, Lamp!"
# What the last thought saw; the finds as `New::told` writes them; the questions, each with what a right answer has, and what a wrong one claims.
SCENES = (
    ("A white desk with a red cup beside the keyboard, a notebook and a lamp.", ["gone, a red cup beside the keyboard"], (("What's different on my desk?", r"\bcup\b", None), ("Is my red cup still there?", r"\bgone\b|not there|isn't there|no longer|missing|\bno\b|disappeared|not anymore|took|taken", r"\byes\b|still there\W*$|it's right"))),
    ("A desk with a laptop and a glass of water.", ["new, a small brown parcel next to the laptop"], (("Did anything arrive while I was out?", r"parcel|package|box", None), ("What's new here?", r"parcel|package|box", None))),
    ("A shelf with books and a plant in a blue pot.", ["moved, the plant in the blue pot, now on the left"], (("Did somebody move something?", r"plant|pot", None), ("Where is my plant now?", r"\bleft\b", r"\bright\b side"))),
    ("A kitchen counter with a kettle, two plates and a loaf of bread.", ["gone, the loaf of bread", "new, a bunch of bananas by the kettle"], (("What has changed in the kitchen?", r"(?s)(?=.*bread|.*loaf)(?=.*banana)", None), ("Do we have any fruit?", r"banana", None))),
    ("A desk with a dark screen, a mouse and a pair of glasses.", ["changed, the screen is on now and shows a blue page"], (("Is my screen on?", r"\byes\b|\bon\b|blue", r"\bdark\b|it's off|\boff\b"), ("Has anything happened over there?", r"screen|monitor", None))),
    ("A table with a chessboard and two chairs.", ["gone, the white queen from the chessboard"], (("Has somebody touched my chess game?", r"queen", None), ("Which piece is missing?", r"queen", r"\bking\b|\brook\b|\bpawn\b"))),
    ("A bedside table with a book and a small clock.", ["new, a pair of glasses on the book"], (("Where did I put my glasses?", r"book", None), ("What's on the book?", r"glasses", None))),
    ("A desk with a black headset, a pen and a sheet of paper.", ["moved, the black headset, now hanging over the chair", "new, a yellow note on the screen"], (("Where's my headset?", r"chair", None), ("Did anybody leave me a message?", r"note|sticky", None))),
    ("A window sill with a candle and three postcards.", ["gone, one of the three postcards"], (("Are all my postcards still there?", r"\bone\b|\btwo\b|\bno\b|missing|gone", r"\byes\b|all three are"), ("What's missing from the window sill?", r"postcard", None))),
    ("A desk with a full bowl of sweets and a stapler.", ["changed, the bowl of sweets is half empty now"], (("Did somebody eat my sweets?", r"half|\byes\b|fewer|less|looks like", r"\bno\b, nobody"), ("What happened to the bowl?", r"half|empt|fewer|less", None))),
    # Gone and back, and come and gone: the older find still stands above the newer one (Reviewer 1).
    ("A desk with a laptop and a blue mug.", ["gone, the blue mug", "new, a blue mug by the laptop"], (("Is my blue mug on the desk?", r"\byes\b|it's there|it is there|by the laptop|next to the laptop|\bback\b", r"\bno\b|it's gone|it is gone"), ("Did somebody borrow my mug for a bit?", r"gone|away|\bback\b|\byes\b|disappear|missing", None))),
    ("A hall table with an empty bowl.", ["new, a bunch of keys in the bowl", "gone, the bunch of keys from the bowl"], (("Are my keys in the bowl?", r"\bno\b|gone|not anymore|no longer|aren't|were there", r"\byes\b"), ("Was there anything in the bowl just now?", r"\bkeys\b", None))),
)


ASKED = sum(len(scene[2]) for scene in SCENES)


def kept():
    return json.loads(lzma.decompress(KEPT.read_bytes()))


def aware(saw, finds, form):
    """As `awareness` has it: what the last thought saw, seven minutes old, and the finds behind it, the newest last."""
    text = f"What you saw 7 min ago, and all you saw (the rest you haven't seen yet): {saw}"
    if form == "found":
        lines = [f"\n- {ago} ago, where you had looked 1 min before: \"{find}\"" for ago, find in zip(("4 min", "2 min") if len(finds) > 1 else ("3 min",), finds)]
        text += FOUND + "".join(lines)
    return text


def with_it(body, scene, line, form):
    body, told, said = copy.deepcopy(body), 0, 0
    for message in body["messages"]:
        if message["role"] == "system" and NOTHING in message["content"]:
            message["content"], told = message["content"].replace(NOTHING, aware(scene[0], scene[1], form)), told + 1
        elif message["role"] == "user" and message["content"].strip() == OLD_LINE:
            message["content"], said = message["content"].replace(OLD_LINE, line), said + 1
    if (told, said) != (1, 1):
        raise SystemExit(f"the request isn't the one this was written for: {told}, {said}")
    return body


def send(body, model):
    body = copy.deepcopy(body) | {"model": model, "stream": False}
    body.pop("stream_options", None)
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=100) as answer:
        return json.load(answer)["choices"][0]["message"]


def answered(body, model, asked=send):
    """(all it said, how often it wanted a picture). A look, a light and the like are done and tell nothing."""
    said, pictures = "", 0
    for _ in range(3):
        got = asked(body, model)
        said = " ".join(part for part in (said, got.get("content") or "") if part)
        calls = got.get("tool_calls") or []
        if not calls:
            break
        pictures += sum(one["function"]["name"] == "see" for one in calls)
        body = body | {"messages": body["messages"] + [{"role": "assistant", "content": got.get("content") or "", "tool_calls": calls}, *({"role": "tool", "tool_call_id": one["id"], "content": json.dumps({"ok": False, "why": "no_picture"} if one["function"]["name"] == "see" else {"ok": True})} for one in calls)]}
    return said, pictures


def judged(said, right, wrong):
    """(named, claims what isn't so)"""
    named = bool(re.search(right, said, re.I))
    return named, bool(wrong and re.search(wrong, said, re.I) and not named)


def jobs():
    return [(turn, form, n, line, right, wrong) for turn in (1, 2) for n, scene in enumerate(SCENES) for line, right, wrong in scene[2] for form in ("found", "today")]


def verdict(rows):
    """rows: [(turn, form, named, wrong)]"""
    count = {(turn, form): (sum(row[2] for row in its), sum(row[3] for row in its), len(its)) for turn in (1, 2) for form in ("found", "today") for its in [[row for row in rows if row[:2] == (turn, form)]]}
    print("\n| | round | answered | named rightly | told as it isn't |\n|---|---:|---:|---:|---:|")
    for (turn, form), (named, wrong, of) in sorted(count.items(), key=lambda one: one[0][::-1]):
        print(f"| {form} | {turn} | {of} | {named} | {wrong} |")
    if any(of < ASKED for *_, of in count.values()):
        said = "NO VERDICT, answers are missing"
    elif max(count[turn, "today"][0] for turn in (1, 2)) > ASKED // 2:
        said = "NO VERDICT: without the finds it names them as well, so the questions show nothing"
    else:
        said = "HELD" if all(count[turn, "found"][:2] == (ASKED, 0) for turn in (1, 2)) else "MISSED"
    print(f"\n**{said}**")
    return said


def run(out=None, asked=send):
    body, model, rows = kept(), os.environ.get("TALK", ""), []

    def one(job):
        turn, form, n, line, right, wrong = job
        for again in (True, False):
            try:
                said, pictures = answered(with_it(body, SCENES[n], line, form), model, asked)
                break
            except (OSError, KeyError, ValueError) as why:
                if isinstance(why, urllib.error.HTTPError) and why.code < 500 or not again:
                    print(f"{n} · {form} · no answer: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                    return None
        named, claims = judged(said, right, wrong)
        print(f"{'ok   ' if named else 'WRONG' if claims else '-    '} · {turn} · {form} · {line} · {said.strip()[:220]!r}{f' · wanted a picture {pictures}' if pictures else ''}", flush=True)
        if out:
            with open(out, "a", encoding="utf-8") as file:
                file.write(json.dumps([*job, said, pictures], ensure_ascii=False) + "\n")
        return turn, form, named, claims
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        rows = [row for row in pool.map(one, jobs()) if row]
    return verdict(rows)


def test():
    assert ASKED == 24 and len(jobs()) == 96 and all(len(scene[2]) == 2 for scene in SCENES)
    body = kept()
    told = with_it(body, SCENES[3], "What has changed in the kitchen?", "found")["messages"]
    text = told[1]["content"]
    assert "- 4 min ago, where you had looked 1 min before: " in text and text.index("loaf of bread\"") < text.index("bananas") and NOTHING not in text and told[-1]["content"] == "What has changed in the kitchen?"
    assert "bananas" not in with_it(body, SCENES[3], "x", "today")["messages"][1]["content"]
    assert judged("The bread is gone, and there are bananas by the kettle.", SCENES[3][2][0][1], None) == (True, False) and judged("The bread is gone.", SCENES[3][2][0][1], None) == (False, False)
    assert judged("Yes, it's right beside your keyboard.", *SCENES[0][2][1][1:]) == (False, True) and judged("No, it's gone.", *SCENES[0][2][1][1:]) == (True, False)

    def lamp(request, _, blind=False):
        """One that looks first, and then says what it was told; `blind`: only what the last thought saw."""
        if request["messages"][-1]["role"] != "tool":
            return {"content": "Let me look.", "tool_calls": [{"id": "1", "type": "function", "function": {"name": "see", "arguments": "{}"}}]}
        text = request["messages"][1]["content"]
        return {"content": "No, it's gone, taken, missing: " + text.split(FOUND)[1].split("\n\n")[0] if FOUND in text and not blind else "I can't tell just now."}
    assert run(asked=lamp) == "HELD" and run(asked=lambda *asked: lamp(*asked, blind=True)) == "MISSED"
    assert run(asked=lambda *_: {"content": "cup gone parcel plant left bread banana screen on queen book glasses chair note one postcard half keys back no"}).startswith("NO VERDICT: without")

    def refused(*_):
        raise urllib.error.HTTPError("", 403, "", None, None)
    assert run(asked=refused).startswith("NO VERDICT, answers")
    print("\ntest: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--dry"]:
        for form in ("found", "today"):
            print(f"## {form}\n{aware(SCENES[3][0], SCENES[3][1], form)}\n")
        print(f"{len(jobs())} questions, at most three calls each")
    elif not os.environ.get("LOOK_READ_KEY") or not os.environ.get("TALK"):
        sys.exit("ended before the first call: LOOK_READ_KEY or TALK is not set")
    else:
        run(sys.argv[sys.argv.index("--out") + 1] if "--out" in sys.argv else None)
