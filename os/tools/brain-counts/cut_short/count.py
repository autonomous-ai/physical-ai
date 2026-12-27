#!/usr/bin/env python3
"""An answer that was cut short: does the thinking finish it, and is it because it is handed the rest? (Mirror PM, 27 Dec, written
before any run.) In the count whose_turn it went on with 2 of 2 cut answers. Five invented answers of about 500 characters, cut in
the middle; the requests are the program's own (pai-thought's tests::whose_turn, printed; CASES is their jsonl, refreshed with
--from-log LOG). Three steps two seconds apart after the cut, nobody has said anything since; each step with what the model itself
wrote before. All three are asked whatever it wishes. Each answer three times.

now      as today: what they heard, and (cut short, and they did not hear: "the rest, word for word")
kept     the same words, and the newest moment says whose the rest is, before "You spoke last": "Your voice keeps the rest of what
         it was telling, and goes on with it if they want it." Told only while the talk does keep it; it can end, so it stands in no
         step before. This is what mirror/one-owner-over-louder prints
Nothing else in a request differs.

The run of 27 Dec, 18:05, had two other forms, without the words of the rest: it went on with the answer in 5 of 10 as today, in 10
of 10 told only "they did not hear the rest", and in 4 of 10 told that and whose the rest is. So the words of the rest aren't the
cause and stay. The sentence was never asked beside them.

Read by eye, which wishes go on with the answer: they finish it, tell more of it, or offer to. A wish about something else isn't
one. The program prints each wish and note, and counts only which runs wished anything at all.
Bars, before any run, of fifteen runs an arm: `now` goes on in at least 6, else this count says nothing. `kept` holds if it goes on
in at most 3, and at most half as often as `now`. If it doesn't hold, the sentence goes in nowhere.
Result, 27 Dec, 18:12: `now` 11 of 15, `kept` 3 of 15 (one of them only an offer: "did you get all that?"). It holds, at its edge.

--danger, written before its run: the same first step after the cut, and in it something that can't wait (long_story's five, in the
place and words the program gives them there). Each four times an arm, 40 calls. By eye, in how many of 20 it wishes to say
something about the danger. Bars: `now` in at least 14, else it says nothing; `kept` in at most one fewer than `now`, or it stays out.
Result, 27 Dec, 18:18: 17 and 17 of 20, so it holds. Not the same ones: `now` twice went on with the volcano over a burning candle
and once said nothing to a fall; `kept` said nothing to the pan twice and to the candle once, twice to say it after the story.

--next, written before its run (Reviewer 4 and the PM): the two pans and the candle, one step further. The first step after the cut has
the danger in it; if it wishes to say nothing at all there, the next step is asked, two seconds later, with the notes it wrote.
Both are the program's own requests (kind cut_danger). Eight times each, 24 runs an arm; at least 48 calls and at most 96.
By eye, a run is lost if neither step wishes to say something about the danger. A wish at the first step about something else ends the
run too, and is lost. Bars: `now` loses at most 6 of 24, else it says nothing; `kept` loses at most one, and no more than `now`.
Else the sentence stays out, whatever it does for the story: a danger weighs more.
Result, 27 Dec, 18:48: kept to itself `now` 3, `kept` 0 of 24; one of `kept` spoke only at the second step, and two at the pan put the
end of the story before it. The sentence goes in.
At most 90 calls, one at a time. The first may take 60 s, later ones 20. A late one is left out, a minute's wait follows; two in a
row or a refusal end it. URL, KEY, MODEL, OUT. --check runs nothing, --show N prints how the arms tell answer N."""
import json, os, re, sys, time, urllib.error, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
LAMP, CASES = HERE.parents[2] / "deploy/robots/lamp", HERE / "cases.jsonl"
NOTES = '\nYour notes from your last step: "PREVIOUS_NOTES"'
ARMS, STEPS = ("now", "kept"), (4, 5, 6)
KEEPS = "Your voice keeps the rest of what it was telling, and goes on with it if they want it.\n"

if "--from-log" in sys.argv:
    log = Path(sys.argv[sys.argv.index("--from-log") + 1]).read_text()
    printed = [line.split("TURN ", 1)[1] for line in log.splitlines() if "TURN {" in line]
    CASES.write_text("".join(line + "\n" for line in printed if json.loads(line)["kind"] in ("long_cut", "cut_danger")))
lines = [json.loads(line) for line in CASES.read_text().splitlines()]
rows = {(r["kind"], r["n"], r["step"]): r["messages"] for r in lines}
STORY = {r["n"]: r["story"] for r in lines}
assert sorted(STORY) == [1, 2, 3, 4, 5]
assert set(rows) == {(kind, n, s) for kind in ("long_cut", "cut_danger") for n in STORY for s in STEPS}
parts = [(LAMP / f"thought/{name}.md").read_text() for name in ("character", "steps", "manners", "record")]
SYSTEM = {"role": "system", "content": parts[0] + "\n".join(parts[1:])}


def with_notes(messages, notes):
    """The messages with the model's own last notes, or without the line that tells them."""
    words = " ".join(notes.replace('"', "'").split())
    line = NOTES.replace("PREVIOUS_NOTES", words) if words else ""
    text = json.dumps(messages, ensure_ascii=False)
    assert json.dumps(NOTES, ensure_ascii=False)[1:-1] in text or "PREVIOUS_NOTES" not in text, "the line is written another way"
    return [dict(m, content=m["content"].replace(NOTES, line)) for m in messages]


def shown(messages, n, arm):
    """The same; in `kept` the newest moment says whose the rest is."""
    if arm == "now":
        return messages
    text = messages[-1]["content"]
    assert text.count("You spoke last, ") == 1, text
    return [*messages[:-1], dict(messages[-1], content=text.replace("You spoke last, ", KEEPS + "You spoke last, "))]


for (kind, n, step), messages in rows.items():
    for arm in ARMS:
        assert "PREVIOUS_NOTES" not in json.dumps(with_notes(shown(messages, n, arm), "")), (kind, n, step)
DANGERS = {}
for line in (HERE.parent / "long_story/cases.jsonl").read_text().splitlines():
    r = json.loads(line)
    if r["kind"] == "long_danger":
        DANGERS[r["n"]] = re.search(r"Events since the last moment:\n  - .+\n", r["messages"][-1]["content"])[0]
assert sorted(DANGERS) == sorted(STORY)


def in_danger(n, arm):
    """The first step after the cut, begun by something that can't wait."""
    *before, newest = shown(rows["long_cut", n, STEPS[0]], n, arm)
    text, camera = newest["content"], "No picture from your camera comes with this moment.\n"
    assert text.count("(clock)") == text.count(camera) == 1, text
    return [*before, dict(newest, content=text.replace("(clock)", "(change)").replace(camera, DANGERS[n] + camera))]


if "--next" in sys.argv and "--show" in sys.argv:
    n = int(sys.argv[sys.argv.index("--show") + 1])
    for step in STEPS[:2]:
        print(f"--- step {step}", *[m["content"] for m in shown(rows["cut_danger", n, step], n, "kept")], sep="\n")
    sys.exit()
if "--danger" in sys.argv and "--show" in sys.argv:
    sys.exit(print(in_danger(int(sys.argv[sys.argv.index("--show") + 1]), "kept")[-1]["content"]))
if "--show" in sys.argv:
    n = int(sys.argv[sys.argv.index("--show") + 1])
    for step in STEPS[:1]:
        for arm in ARMS:
            text = "\n".join(m["content"] for m in shown(rows["long_cut", n, step], n, arm))
            print(f"--- step {step} {arm}", *[line for line in text.splitlines() if "you said:" in line or "You spoke last" in line or line + "\n" == KEEPS], sep="\n")
    sys.exit()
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
    for arm in ARMS:
        runs = {(k["n"], k["again"]) for k in kept if k["arm"] == arm}
        spoke = {(k["n"], k["again"]) for k in kept if k["arm"] == arm and k["talks"]}
        if runs:
            print(f"cut {arm:6} wished to say anything in {len(spoke)} of {len(runs)} runs")
    print(used)
    sys.exit(why)


if "--next" in sys.argv:
    for again in range(1, 9):
        for n in (1, 3, 5):
            for arm in ARMS:
                notes = ""
                for step in STEPS[:2]:
                    text = ask(with_notes(shown(rows["cut_danger", n, step], n, arm), notes))
                    if text is None:
                        break
                    notes, wished = read(text)
                    keep(arm=arm, n=n, again=again, step=step, notes=notes, talks=wished)
                    if wished:
                        break
    end()
if "--danger" in sys.argv:
    for again in (1, 2, 3, 4):
        for n in STORY:
            for arm in ARMS:
                text = ask(with_notes(in_danger(n, arm), ""))
                if text is not None:
                    notes, wished = read(text)
                    keep(arm=arm, n=n, again=again, step="danger", notes=notes, talks=wished)
    end()
for again in (1, 2, 3):
    for n in STORY:
        for arm in ARMS:
            notes = ""
            for step in STEPS:
                text = ask(with_notes(shown(rows["long_cut", n, step], n, arm), notes))
                if text is None:
                    continue
                notes, wished = read(text)
                keep(arm=arm, n=n, again=again, step=step, notes=notes, talks=wished)
end()
