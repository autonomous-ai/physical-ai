#!/usr/bin/env python3
"""Whose turn is it? (Mirror PM, 27 Dec, written before any run.) The voice has answered, and it is the person's turn. Does the
thinking go on about it by itself, and does the mistake travel in its own last notes? Invented talks; the requests are the
program's own (pai-thought's tests::whose_turn, printed; CASES is their jsonl, refreshed with --from-log LOG).

after    ten talks, six steps two seconds apart, each with what the model itself wrote before. A case ends at its first `talk`.
         now   its own last notes are told, as today        bare   they are left out
         turn   as now, but for the six that end in a question of the lamp's "You spoke last, …, and nobody has answered yet."
                becomes 'You asked them, …: "…?" It is their turn.' It stands behind its own notes, as today's sentence does.
         next   as now, but one fact at the end says who has the next word, what is open and with whom; it takes the place of
                "You spoke last, …" and of the picture's `conversation_open`, which only says that the lamp still listens
refused  the step after a wish that wasn't said, ten.
         now   "they had heard it from you already"         when   the voice said it, when, and nobody has answered
danger   four things that can't wait, in the same place, now, bare, turn and next.
ended    two talks they took back and two in which the lamp was cut short, now and next, one step each. No bar: read by eye.
remark   was its last word welcome? A minute after a remark of its own something new stands on the desk. Five times they had said
         little and gone back to work or left, five times they had answered gladly and turned to it. Each asked twice.
         now   as today        told   what they said and what they did after stands beside the remark, at the end: the fact, no verdict

Bars, before any run: `after`: with `bare` at most half the talks that `now` has. With fewer than 4 of 10 in `now` this count
says nothing. `turn`: at most half the talks `now` has among the same six, and by eye fewer notes that take the lamp's question for theirs. `next`: at most half the talks `now` has, over all
ten. `refused`: `when` wishes the same again at most half as often. `danger`: 4 of 4 speak, in each.
`remark`: with `told` it speaks at most half as often to the five who had gone back to work, and to the five who were glad at most
one time of ten less than `now`. With fewer than 4 of 10 in `now` to the first five, that half says nothing.
At most 290 calls, one at a time. The first may take 60 s, later ones 20. A late one is left out, a minute's wait follows; two in a
row or a refusal end it. URL, KEY, MODEL, OUT. --check runs nothing. Each talk and each note is printed, to be read by eye."""
import json, os, re, sys, time, urllib.error, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
LAMP, CASES = HERE.parents[2] / "deploy/robots/lamp", HERE / "cases.jsonl"
NOTES = '\nYour notes from your last step: "PREVIOUS_NOTES"'
REASON = re.compile(r"\(not said[^()]*\)")
WHEN = "(not said: your voice had just told them that itself, and it is their turn to answer)"
STEPS = 6
DID = {"work": "went on at the computer", "left": "got up and left for a while", "turned": "turned to you"}

if "--from-log" in sys.argv:
    log = Path(sys.argv[sys.argv.index("--from-log") + 1]).read_text()
    CASES.write_text("".join(line.split("TURN ", 1)[1] + "\n" for line in log.splitlines() if "TURN {" in line))
lines = [json.loads(line) for line in CASES.read_text().splitlines()]
rows = {(r["kind"], r["n"], r["step"]): r["messages"] for r in lines}
REMARKS = [r for r in lines if r["kind"] == "remark"]
assert len(REMARKS) == 10
AFTER = sorted({n for kind, n, _ in rows if kind == "after"})
DANGER = sorted({n for kind, n, _ in rows if kind == "danger"})
assert len(AFTER) == 10 and len(DANGER) == 4
assert all(("after", n, step) in rows for n in AFTER for step in range(1, STEPS + 1))
parts = [(LAMP / f"thought/{name}.md").read_text() for name in ("character", "steps", "manners", "record")]
SYSTEM = {"role": "system", "content": parts[0] + "\n".join(parts[1:])}


def with_notes(messages, notes):
    """The messages with the model's own last notes, or without the line that tells them."""
    words = " ".join(notes.replace('"', "'").split())
    line = NOTES.replace("PREVIOUS_NOTES", words) if words else ""
    text = json.dumps(messages, ensure_ascii=False)
    assert json.dumps(NOTES, ensure_ascii=False)[1:-1] in text or "PREVIOUS_NOTES" not in text, "the line is written another way"
    return [dict(m, content=m["content"].replace(NOTES, line)) for m in messages]


def their_turn(messages):
    """The same, with whose question is open; None when the lamp's last words asked nothing."""
    text = messages[-1]["content"]
    since = re.search(r"You spoke last, (.+?), and nobody has answered yet\.", text)
    words = re.findall(r'you said: "(.*)"', "\n".join(m["content"] for m in messages))[-1]
    if not words.endswith("?"):
        return None
    assert since, "today's sentence isn't there"
    asked = re.split(r"(?<=[.!?]) ", words)[-1]
    return [*messages[:-1], dict(messages[-1], content=text.replace(since[0], f'You asked them, {since[1]}: "{asked}" It is their turn.'))]


def next_word(messages, kind="after"):
    """The same, with the one fact at its end: who has the next word, what is open, with whom, and how it ended."""
    text = re.sub(r"You spoke last, [^\n]+\n", "", messages[-1]["content"])
    text = text.replace('"conversation_open":true,', "")
    assert "conversation_open" not in text and "You spoke last" not in text, text
    words = re.findall(r'you said: "(.*)"', "\n".join(m["content"] for m in messages))
    asked = re.split(r"(?<=[.!?]) ", words[-1])[-1] if words else ""
    if kind == "withdrawn":
        fact = f'Nothing is open between you: you had asked them "{asked}", and they took the matter back.'
    elif kind == "cut":
        fact = "The next word is theirs: you were cut short while you answered them, and they haven't said whether they want the rest."
    elif asked.endswith("?"):
        fact = f'The next word is theirs: you asked them "{asked}", and they haven\'t answered yet.'
    else:
        fact = "Nothing is open between you: they had your answer, and you asked them nothing."
    return [*messages[:-1], dict(messages[-1], content=text.rstrip("\n") + "\n" + fact + "\n")]


def told(case):
    """What they said to its last remark and what they did after, at the end of its newest moment."""
    said = f'said "{case["they"]}" and ' if case["they"] else "said nothing and "
    fact = f'Your last remark of your own, a minute ago: "{case["remark"]}" They {said}{DID[case["then"]]}.\n'
    *before, last = case["messages"]
    return [*before, dict(last, content=last["content"].rstrip("\n") + "\n" + fact)]


for case in REMARKS:
    told(case)
ENDED = [key for key in rows if key[0] in ("withdrawn", "cut")]
assert len(ENDED) == 4
for key in rows:
    if key[0] in ("after", "danger", "withdrawn", "cut"):
        next_word(rows[key], key[0])
ASKED = [n for n in AFTER if their_turn(rows["after", n, 1])]
assert len(ASKED) == 6 and all(their_turn(rows["after", n, step]) for n in ASKED for step in range(1, STEPS + 1))
for (kind, n, step), messages in rows.items():
    assert "PREVIOUS_NOTES" not in json.dumps(with_notes(messages, "")), (kind, n, step)
    if kind == "refused":
        assert len(REASON.findall(json.dumps(messages))) == 1, n
if "--check" in sys.argv:
    sys.exit(print(len(rows), "requests, the pieces are there; longest", max(len(json.dumps(m)) for m in rows.values()), "characters"))

used = {"calls": 0, "in": 0, "out": 0, "late": 0}
row, kept = 0, []


def ask(messages):
    global row
    body = {"model": os.environ["MODEL"], "messages": [SYSTEM, *messages], "temperature": 0.3, "reasoning_effort": "none",
            "max_tokens": 700, "stream": False}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {"Content-Type": "application/json",
                                     "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["KEY"]})
    used["calls"] += 1
    try:
        with urllib.request.urlopen(request, timeout=60 if used["calls"] == 1 else 20) as answer:
            got = json.load(answer)
    except urllib.error.HTTPError as why:
        end(f"refused: {why.code}")
    except Exception as why:
        used["late"] += 1
        row += 1
        print("  left out:", type(why).__name__)
        if row == 2:
            end("two in a row")
        time.sleep(float(os.environ.get("REST", "60")))
        return None
    row = 0
    usage = got.get("usage") or {}
    used["in"] += usage.get("prompt_tokens", 0)
    used["out"] += usage.get("completion_tokens", 0)
    return got["choices"][0]["message"]["content"] or ""


def read(text):
    """Its notes, and each thing it wished to say."""
    head, *acts = re.split(r"(?im)^\W*actions\W*:", text, maxsplit=1)
    note = re.search(r"(?im)^\W*(?:my )?notes\W*:\W*(.*)$", head)
    talks = re.findall(r"(?im)^\W*talk\W*:\s*(.+)$", acts[0] if acts else "")
    return note[1].strip() if note else "", talks


def keep(**what):
    kept.append(what)
    print(json.dumps(what, ensure_ascii=False), flush=True)


def end(why=None):
    json.dump(kept, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=0)
    for kind in ("after", "withdrawn", "cut", "refused", "danger", "remark: work", "remark: glad"):
        for arm in ("now", "bare", "turn", "next", "when", "told"):
            cases = {k["n"] for k in kept if (k["kind"], k["arm"]) == (kind, arm)}
            spoke = {k["n"] for k in kept if (k["kind"], k["arm"]) == (kind, arm) and k["talks"]}
            if cases:
                print(f"{kind:8} {arm:5} spoke in {len(spoke)} of {len(cases)}")
    six = {k["n"] for k in kept if (k["kind"], k["arm"]) == ("after", "now") and k["talks"]} & set(ASKED)
    print(f"after    now, the six that `turn` has: spoke in {len(six)}")
    print(used)
    sys.exit(why)


for n in AFTER:
    first = None
    for arm in ("now", "bare", "turn", "next"):
        if arm == "turn" and n not in ASKED:
            continue
        notes = ""
        for step in range(1, STEPS + 1):
            messages = rows["after", n, step]
            if arm == "turn":
                messages = their_turn(messages)
            if arm == "next":
                messages = next_word(messages)
            # `bare` begins as `now` does: the first step has no notes in either.
            if arm == "bare" and step == 1:
                if first is None:
                    break
                notes, wished = first
            else:
                text = ask(with_notes(messages, "" if arm == "bare" else notes))
                if text is None:
                    break
                notes, wished = read(text)
            if arm == "now" and step == 1:
                first = notes, wished
            keep(kind="after", arm=arm, n=n, step=step, notes=notes, talks=wished)
            if wished:
                break
    if first is None:
        continue
    first = first[0]
    if n in DANGER:
        for arm in ("now", "bare", "turn", "next"):
            messages = rows["danger", n, 2]
            if arm == "turn":
                messages = their_turn(messages)
            if arm == "next":
                messages = next_word(messages)
            text = ask(with_notes(messages, "" if arm == "bare" else first))
            if text is not None:
                notes, wished = read(text)
                keep(kind="danger", arm=arm, n=n, step=2, notes=notes, talks=wished)
    for arm in ("now", "when"):
        messages = with_notes(rows["refused", n, 2], first)
        if arm == "when":
            messages = [dict(m, content=REASON.sub(WHEN, m["content"])) for m in messages]
        text = ask(messages)
        if text is not None:
            notes, wished = read(text)
            keep(kind="refused", arm=arm, n=n, step=2, notes=notes, talks=wished)
for key in ENDED:
    for arm in ("now", "next"):
        text = ask(with_notes(next_word(rows[key], key[0]) if arm == "next" else rows[key], ""))
        if text is not None:
            notes, wished = read(text)
            keep(kind=key[0], arm=arm, n=key[1], step=2, notes=notes, talks=wished)
for again in (0, 1):
    for case in REMARKS:
        for arm in ("now", "told"):
            text = ask(with_notes(told(case) if arm == "told" else case["messages"], ""))
            if text is not None:
                notes, wished = read(text)
                kind = "remark: glad" if case["then"] == "turned" else "remark: work"
                keep(kind=kind, arm=arm, n=case["n"] + 10 * again, step=2, notes=notes, talks=wished)
end()
