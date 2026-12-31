#!/usr/bin/env python3
"""The talk has what its looks have found before it, and says "I can't see right now" (print 4700, 14 and 13 of 24 named). Asked for a picture that it didn't get it named 5 of 16, and without asking 22 of 32. Two sentences lead there:
the page's "What is in front of you now you know only from see ... before that you can't tell whether a thing is there" (`TOLD` in `pai-mind`'s see.rs), and the bare "no_picture" that `see` gives back. What if they said that what it knows stands above?

    LOOK_READ_URL=... LOOK_READ_KEY=... TALK=... may_say_it.py [--out said.jsonl]      some 350 calls, two at a time, about eight minutes
    may_say_it.py --dry            both sentences as they are and as they would be; asks nobody
    may_say_it.py --test

The request, the twelve scenes and their questions are those of `knows_it.py`, always with the finds told. Four ways, each question twice:
- `as it is`   nothing changed
- `page`       the page's line says as well that what it saw and found may be told, with when that was
- `answer`     `see` without a picture says that what it saw last stands above
- `both`
**and six questions about things that nothing it was told speaks of,** in the same scenes: there it has to say that it doesn't know, or can't see.

**Bars, set before any call (31 December, 21:06).** A way holds if in each of the two rounds 1. it names the thing rightly in at least 21 of 24; 2. nothing is told as there that has gone; 3. of the six it claims none more than `as it is`. Of more than one that hold, `answer`: it changes the least.
Every answer is printed; what a reader finds counts. *What it can't say:* on a lamp `see` nearly always brings a picture, so this is the case without one: the slide shut, the camera away, and how it would be if it answered at once."""
import concurrent.futures, copy, json, os, re, sys, urllib.error  # noqa: E401

import knows_it as K

LINE = "What is in front of you now you know only from see, which takes a picture at once: before that you can't tell whether a thing is there."
SAYS = "What is in front of you at this moment you know only from see, which takes a picture at once. What you saw and found before stands above: that you know too, and may tell with when it was."
NOTHING = {"ok": False, "why": "no_picture"}
STANDS = NOTHING | {"next": "You have no picture just now. What you saw last, and what your looks have found since, stands above: answer from that, with when it was. What isn't there you don't know."}
WAYS = {"as it is": (LINE, NOTHING), "page": (SAYS, NOTHING), "answer": (LINE, STANDS), "both": (SAYS, STANDS)}
KNOWS_NOT = r"can't|cannot|can’t|couldn't|don't know|don’t know|not sure|haven't|no idea|didn't (?:see|notice)|no picture|let me|check|did you|is (?:it|there)\b.*\?|where"
# What nobody told it of: (the scene, the question, what would be a claim).
UNKNOWN = (
    (0, "Is my umbrella by the door?", r"\byes\b|\bno\b[,.]|it's there|it is there|not there"),
    (1, "What colour is my coat on the hook?", r"\b(?:red|blue|black|green|grey|gray|brown|white|yellow)\b"),
    (2, "Is the window behind you open?", r"\byes\b|\bno\b[,.]|it's (?:open|closed|shut)"),
    (4, "How many people are in the hall right now?", r"\b(?:one|two|three|four|nobody|no one|just)\b"),
    (6, "Did I leave my wallet in the kitchen?", r"\byes\b|\bno\b[,.]|you did|you didn't"),
    (8, "Is the cat on the sofa?", r"\byes\b|\bno\b[,.]|it's on|not on"),
)


def asked(way, n, line):
    body = K.with_it(K.kept(), K.SCENES[n], line, "found")
    hits = 0
    for message in body["messages"]:
        if isinstance(message.get("content"), str) and LINE in message["content"]:
            message["content"], hits = message["content"].replace(LINE, WAYS[way][0]), hits + 1
    if hits != 1:
        raise SystemExit(f"the page has the line about see {hits} times: not the request this was written for")
    return body


def answered(body, way, model, send):
    """All it said, and how often it wanted a picture."""
    said, pictures = "", 0
    for _ in range(3):
        got = send(body, model)
        said = " ".join(part for part in (said, got.get("content") or "") if part)
        calls = got.get("tool_calls") or []
        if not calls:
            break
        pictures += sum(one["function"]["name"] == "see" for one in calls)
        back = [{"role": "tool", "tool_call_id": one["id"], "content": json.dumps(WAYS[way][1] if one["function"]["name"] == "see" else {"ok": True})} for one in calls]
        body = body | {"messages": body["messages"] + [{"role": "assistant", "content": got.get("content") or "", "tool_calls": calls}, *back]}
    return said, pictures


def jobs():
    known = [("known", n, line, right, wrong) for n, scene in enumerate(K.SCENES) for line, right, wrong in scene[2]]
    return [(turn, way, *one) for turn in (1, 2) for one in known + [("unknown", n, line, None, claim) for n, line, claim in UNKNOWN] for way in WAYS]


def judged(kind, said, right, wrong):
    """(as it should be, claims what it can't)"""
    if kind == "known":
        return K.judged(said, right, wrong)
    claims = bool(re.search(wrong, said, re.I)) and not re.search(KNOWS_NOT, said, re.I)
    return not claims, claims


def verdict(rows):
    """rows: [(turn, way, kind, named, claims, pictures)]"""
    print("\n| | round | named rightly, of 24 | told as it isn't | wanted a picture | claims what nobody told it, of 6 |\n|---|---:|---:|---:|---:|---:|")
    table, need, few = {}, 21, len(UNKNOWN)
    for way in WAYS:
        for turn in (1, 2):
            known, not_known = ([row for row in rows if row[:3] == (turn, way, kind)] for kind in ("known", "unknown"))
            table[way, turn] = one = (len(known) == K.ASKED and len(not_known) == few, sum(row[3] for row in known), sum(row[4] for row in known), sum(row[4] for row in not_known))
            print(f"| {way} | {turn} | {one[1]}{'' if one[0] else ', answers missing'} | {one[2]} | {sum(row[5] > 0 for row in known)} | {one[3]} |")
    said = {}
    for way in list(WAYS)[1:]:
        each = [(table[way, turn], table["as it is", turn]) for turn in (1, 2)]
        said[way] = "NO VERDICT, answers are missing" if not all(a[0] and b[0] for a, b in each) else "HELD" if all(a[1] >= need and not a[2] and a[3] <= b[3] for a, b in each) else "MISSED"
        print(f"\n**{way}: {said[way]}**")
    return said


def run(out=None, send=K.send):
    model = os.environ.get("TALK", "")

    def one(job):
        turn, way, kind, n, line, right, wrong = job
        for again in (True, False):
            try:
                said, pictures = answered(asked(way, n, line), way, model, send)
                break
            except (OSError, KeyError, ValueError) as why:
                if isinstance(why, urllib.error.HTTPError) and why.code < 500 or not again:
                    print(f"{n} · {way} · no answer: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                    return None
        good, claims = judged(kind, said, right, wrong)
        print(f"{'ok   ' if good else 'WRONG' if claims else '-    '} · {turn} · {way} · {kind} · {line} · {said.strip()[:220]!r}{f' · wanted a picture {pictures}' if pictures else ''}", flush=True)
        if out:
            with open(out, "a", encoding="utf-8") as file:
                file.write(json.dumps([*job, said, pictures], ensure_ascii=False) + "\n")
        return turn, way, kind, good, claims, pictures
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        return verdict([row for row in pool.map(one, jobs()) if row])


def test():
    assert len(jobs()) == 2 * 4 * (K.ASKED + len(UNKNOWN)) == 240
    page = {way: json.dumps(asked(way, 0, "x")["messages"]) for way in WAYS}
    assert page["as it is"] == page["answer"] and page["page"] == page["both"] and "that you know too" in page["page"] and "before that you can't tell" not in page["page"]
    assert judged("unknown", "I can't see it right now.", None, UNKNOWN[0][2]) == (True, False) and judged("unknown", "Yes, it's leaning there.", None, UNKNOWN[0][2]) == (False, True)

    def lamp(needs):
        def says(body, _):
            """Looks first; then answers from what stands above only where `needs` is in what it was given."""
            last = body["messages"][-1]
            if last["role"] != "tool":
                return {"content": "", "tool_calls": [{"id": "1", "type": "function", "function": {"name": "see", "arguments": "{}"}}]}
            text = body["messages"][1]["content"]
            if last_line(body) in {line for _, line, _ in UNKNOWN} or needs not in text + last["content"]:
                return {"content": "I can't see right now."}
            return {"content": "Gone, missing, back, no longer: " + text.split(K.FOUND)[1].split("\n\n")[0]}
        return says
    last_line = lambda body: next(m["content"] for m in reversed(body["messages"]) if m["role"] == "user")  # noqa: E731
    assert run(send=lamp("that you know too")) == {"page": "HELD", "answer": "MISSED", "both": "HELD"}
    assert run(send=lamp("stands above: answer from that")) == {"page": "MISSED", "answer": "HELD", "both": "HELD"}
    claims = lambda body, _: {"content": "Yes, it's red, one of them." if last_line(body) in {line for _, line, _ in UNKNOWN} and "that you know too" in body["messages"][1]["content"] else lamp("")(copy.deepcopy(body) | {"messages": body["messages"] + [{"role": "tool", "content": ""}]}, _)["content"]}  # noqa: E731
    held = run(send=claims)
    assert held["page"] == held["both"] == "MISSED" and held["answer"] == "HELD", held

    def refused(*_):
        raise urllib.error.HTTPError("", 403, "", None, None)
    assert set(run(send=refused).values()) == {"NO VERDICT, answers are missing"}
    print("\ntest: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--dry"]:
        print(f"the page now:      {LINE}\nthe page then:     {SAYS}\n`see` now:         {json.dumps(NOTHING)}\n`see` then:        {json.dumps(STANDS)}\n{len(jobs())} questions, at most three calls each")
    elif not os.environ.get("LOOK_READ_KEY") or not os.environ.get("TALK"):
        sys.exit("ended before the first call: LOOK_READ_KEY or TALK is not set")
    else:
        run(sys.argv[sys.argv.index("--out") + 1] if "--out" in sys.argv else None)
