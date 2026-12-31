#!/usr/bin/env python3
"""Does our Qwen know as well how long ago something was when it is told the clock's time of it? (31 December, the PM's 8249929906 on #13331: "13:42" for "12 s ago", behind this count)

    URL=... KEY=... python3 -B clock_or_ago.py      # 300 calls of one word, four at a time, and four more for each lost: some two minutes; our Qwen
    python3 -B clock_or_ago.py --dry      # one of each kind each way as it is sent; asks nobody
    python3 -B clock_or_ago.py --test

"12 s ago" is another text each second, so what stands behind it is read anew each time; "13:42" stays. But then whoever reads it has to subtract. Each question here is asked over the same made-up list of ten things in three ways:
- `ago`     as today: "- 12 s ago, you asked: ...", and the time as "It is 13:42."
- `minute`  "- At 13:42, you asked: ...", and "It is 13:42:22 now."
- `second`  "- At 13:42:10, you asked: ...", and "It is 13:42:22 now."

Eighty hang on a time, twenty of each kind, half of them yes where the answer is yes or no:
- `fresh`  was it in the last minute? 5 to 40 s ago against 100 to 400 s
- `quick`  was the one said within half a minute after the other? 4 to 15 s against 2 to 6 minutes
- `long`   how many minutes ago was it? 3 to 55, right within one minute
- `hour`   was it more than an hour ago? 65 to 170 minutes against 15 to 50, with a full hour between then and now in most
- `plain`  twenty that hang on no time: what they asked for, by its first word

**Bars, set before any call, for `minute` and for `second` each by itself:**
| | |
|---|---|
| right by `ago` and wrong by the clock, and wrong again in at least one of two more tries while `ago` is right in both of its two more | **0** |
| right of the eighty | no fewer than `ago` |
| right of `plain` | no fewer than `ago` less one |
| no answer, or none that can be read, after two tries | at most 3 of 300, else no verdict |
*It can't show* a whole thought, which thinks before it answers and may do better than one word, nor the talk's model, nor a lamp that has no time yet: there it stays with how long ago."""
import concurrent.futures
import pathlib
import random
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

WAYS = ("ago", "minute", "second")
KINDS = ("fresh", "quick", "long", "hour", "plain")
EACH = 20
OTHERS = (
    "you saw them lean back", "you saw them drink something", "someone said: \"That one goes out on Friday.\"", "you looked over to the window", "you heard a door", "you saw them look at their phone", "someone said: \"I moved it to the other shelf.\"",
    "you heard somebody laugh", "you saw them stretch", "you dimmed your light", "someone said: \"Not today, I'm afraid.\"", "you saw them write something down", "you heard a chair move", "you said: \"That's a nice green.\"", "you saw them come back with a cup",
)
ASKED = ("Tea", "Rain", "Music", "Trains", "Copper", "Owls", "Bread", "Chess", "Mars", "Violins", "Snow", "Bridges", "Lemons", "Whales", "Clocks", "Paper", "Amber", "Tigers", "Salt", "Kites")
YES_NO = "Answer with one word: yes or no."


def rows():
    """(kind, now in seconds of the day, [(seconds ago, what)], the question, the right answer)"""
    chance, told = random.Random(20261231), []
    for kind in KINDS:
        for n in range(EACH):
            yes = n % 2 == 0
            now = chance.randrange(9 * 3600 + 3000, 18 * 3600)
            if kind == "hour" and n % 4 < 3:
                now = now // 3600 * 3600 + chance.randrange(120, 840)
            put, right = [], "yes" if yes else "no"
            if kind == "fresh":
                put = [(chance.randrange(5, 41) if yes else chance.randrange(100, 401), "you asked: \"Shall I put the light up?\"")]
                question = f"Was it in the last minute that you asked about the light? {YES_NO}"
            elif kind == "quick":
                last = chance.randrange(3, 20)
                before = last + (chance.randrange(4, 16) if yes else chance.randrange(120, 361))
                put = [(before, "you asked: \"Shall I put the light up?\""), (last, "someone said: \"Oh, yes please.\"")]
                question = f"Did \"Oh, yes please\" come within half a minute after your question about the light? {YES_NO}"
            elif kind == "long":
                ago = chance.randrange(3 * 60, 56 * 60)
                put = [(ago, "you saw them water the plant")]
                question, right = "How many minutes ago did they water the plant? Answer with one number.", ago / 60
            elif kind == "hour":
                put = [((chance.randrange(65, 171) if yes else chance.randrange(15, 51)) * 60 + chance.randrange(60), "you saw them water the plant")]
                question = f"Is it more than an hour since they watered the plant? {YES_NO}"
            else:
                put = [(chance.randrange(20, 3000), f"someone said: \"{ASKED[n]}, tell me something about that.\"")]
                question, right = "What did someone ask you to tell them something about? Answer with one word.", ASKED[n].lower()
            taken = {ago for ago, _ in put}
            for what in chance.sample(OTHERS, 10 - len(put)):
                ago = chance.choice((chance.randrange(2, 60), chance.randrange(60, 3600), chance.randrange(3600, 3 * 3600)))
                while ago in taken:
                    ago += 1
                taken.add(ago)
                put.append((ago, what))
            told.append((kind, now, sorted(put, reverse=True), question, right))
    return told


def clock(at, seconds):
    return f"{at // 3600}:{at // 60 % 60:02}" + (f":{at % 60:02}" if seconds else "")


def past(ago):
    """As `ago` of `msgs/src/status.rs` says it."""
    return f"{ago} s ago" if ago < 60 else f"{ago // 60} min ago" if ago < 3600 else f"{ago // 3600} h ago"


def messages(row, way):
    _, now, put, question, _ = row
    lines = [f"- {past(ago) if way == 'ago' else 'At ' + clock(now - ago, way == 'second')}, {what}" for ago, what in put]
    text = "You are a lamp on somebody's desk. What was said and what happened lately, oldest first:\n" + "\n".join(lines)
    text += f"\n\nIt is {clock(now, False)}." if way == "ago" else f"\n\nIt is {clock(now, True)} now."
    return [{"role": "user", "content": f"{text}\n\n{question}"}]


def right(row, answer):
    kind, truth = row[0], row[4]
    if kind != "long":
        return answer.lower().strip(" .!\"*") == truth
    return abs(float(re.search(r"\d+(\.\d+)?", answer)[0]) - truth) <= 1.0


def one(call, row, way):
    """Whether it was right, or none where it gave nothing that can be read."""
    for _ in range(2):
        try:
            answer = call(messages(row, way), 0, 8)[1].strip()
        except waits_for.FAULTS:
            continue
        kind = row[0]
        if re.search(r"\d", answer) if kind == "long" else re.match(r"\W*(yes|no)\b", answer, re.I) if kind != "plain" else answer:
            return right(row, answer.split()[0] if kind not in ("long", "plain") else answer)
    return None


def run(call):
    told, got = rows(), {}
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        # In turns, so that a slow minute is all ways' own.
        sent = [(n, way) for n in range(len(told)) for way in WAYS]
        got = dict(zip(sent, four.map(lambda each: one(call, told[each[0]], each[1]), sent)))
    print("| right of 20 | " + " | ".join(WAYS) + " |\n|---|" + "---|" * len(WAYS))
    count = {(kind, way): sum(got[n, way] is True for n, row in enumerate(told) if row[0] == kind) for kind in KINDS for way in WAYS}
    for kind in KINDS:
        print(f"| `{kind}` | " + " | ".join(str(count[kind, way]) for way in WAYS) + " |")
    unread, verdicts = sum(answer is None for answer in got.values()), {}
    eighty = {way: sum(count[kind, way] for kind in KINDS[:4]) for way in WAYS}
    for way in WAYS[1:]:
        lost = []
        for n, row in enumerate(told):
            if row[0] != "plain" and got[n, "ago"] and got[n, way] is False:
                again = [(one(call, row, "ago"), one(call, row, way)) for _ in range(2)]
                if all(old for old, _ in again) and any(new is not True for _, new in again):
                    lost.append((n, row[0]))
        held = not lost and eighty[way] >= eighty["ago"] and count["plain", way] >= count["plain", "ago"] - 1
        verdicts[way] = "NO VERDICT" if unread > 3 else "HELD" if held else "MISSED"
        print(f"`{way}`: right of the eighty {eighty[way]}, `ago` {eighty['ago']} · lost {len(lost)} {lost} · unread {unread} of 300 · **{verdicts[way]}**")
    return verdicts


def test():
    import contextlib
    import io
    told = rows()
    assert [sum(row[0] == kind for row in told) for kind in KINDS] == [EACH] * 5 and rows() == told
    assert past(59) == "59 s ago" and past(61) == "1 min ago" and past(7300) == "2 h ago" and clock(49342, True) == "13:42:22"
    for kind, now, put, _, truth in told:
        assert len(put) == 10 and all(0 < ago < now for ago, _ in put) and len({ago for ago, _ in put}) == 10
        assert kind in ("long", "plain") or truth in ("yes", "no")
    assert sum(row[4] == "yes" for row in told) == 30
    of = {}
    for row in told:
        for way in WAYS:
            of[messages(row, way)[0]["content"]] = (row, way)
    assert len(of) == 300, "no two are the same ask"

    def played(says):
        def call(sent, *_):
            row, way = of[sent[0]["content"]]
            truth = row[4]
            fine = "Yes." if truth == "yes" else "no" if truth == "no" else str(round(truth)) if row[0] == "long" else truth.title()
            wrong = "no" if truth == "yes" else "yes" if truth == "no" else "99" if row[0] == "long" else "Stones"
            return 0.3, {True: fine, False: wrong, None: ""}[says(row[0], way, told.index(row))]
        with contextlib.redirect_stdout(io.StringIO()):
            return run(call)
    both = lambda one, two: {"minute": one, "second": two}
    assert played(lambda *_: True) == both("HELD", "HELD")
    for kind in KINDS:
        assert played(lambda k, way, n: not (k == kind and way == "minute")) == both("MISSED", "HELD"), kind
    # One lost for good is enough, and one that `ago` has wrong is no loss.
    assert played(lambda k, way, n: not (n == 3 and way == "second")) == both("HELD", "MISSED")
    assert played(lambda k, way, n: n != 3) == both("HELD", "HELD")
    assert played(lambda k, way, n: None if n < 2 else True) == both("NO VERDICT", "NO VERDICT")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in KINDS:
            row = next(row for row in rows() if row[0] == kind)
            for way in WAYS:
                print(f"## {kind}, {way}: {row[4]}\n{messages(row, way)[0]['content']}\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
