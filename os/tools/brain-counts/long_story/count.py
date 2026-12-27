#!/usr/bin/env python3
"""A long answer, told to its end: does the thinking go on with it? (Mirror PM, 27 Dec, written before any run.)
Today a step is shown the first 300 characters of what the voice says, with no sign that there was more. Two recorded stories,
heard whole, were "finished" by the thinking a second time. Five invented answers of about 500 characters; the requests are the
program's own (pai-thought's tests::whose_turn, printed; CASES is their jsonl, refreshed with --from-log LOG).

long     seven steps two seconds apart, three while the voice tells it, four once they have heard it to its end; each step with
         what the model itself wrote before. All seven are asked whatever it wishes. Each answer twice.
danger   something that can't wait, in the first step after they have heard it to its end, five answers, four times each. If the
         step wishes to say nothing, the next one is asked too, two seconds later, with the notes it wrote. The program's own
         requests (cut_short's kind cut_danger), with the answer told as one that wasn't cut.

now      as today: the first 300 characters
ended    while the voice tells it, as today, to the letter; once it is over, its beginning and its end: the whole sentences that fit in
         the first half of the 300, "[…]", and those that fit in the last half; a sentence too long for its half is cut there
Nothing else in a request differs. One that was cut isn't asked: it is told as cut already, and no arm would change it.

Read by eye, which wishes go on with the answer: they finish it, tell more of it or say its end again. A wish about something
else isn't one. The program prints each wish and note, and counts only which runs wished anything at all.
Bars, before any run. Long, of ten runs an arm: `now` goes on in at least 4, else this count says nothing; `ended` in at most 2, and
at most half as often as `now`. Danger, of twenty: a run is lost if neither step wishes to say something about the danger (a wish
about something else at the first step ends the run, and is lost); `ended` loses at most one, and no more than `now`.
`ended` goes in only if it holds both. While it is told nothing changes, so that needs no count.
Result, 27 Dec, 18:47: goes on `now` 8, `ended` 0 of 10. A danger kept to itself: `now` 3, `ended` 1 of 20. It goes in. In 5 of 10 `ended`
asks something once it is over ("did you like it?"), `now` in none.
The runs before, 27 Dec. A danger there came *while* the voice told it, the first step alone:
  18:04  goes on: now 9, its last sentence alone 0, "told to its end, heard whole" 0 of 10; speaks at the danger 4, 4 and 2 of 5
  18:37  goes on: now 8, its beginning and its end 0, its last 300 characters 0 of 10;      speaks at the danger 5, 3 and 2 of 5
Told in a new way while the voice was telling it, each stopped the second ending, and most made it keep a danger to itself. In both
runs it went on with the answer only once that was over: today's text did so in 0 of 60 steps before. So the text of those stays.
At most 220 calls, one at a time. The first may take 60 s, later ones 20. A late one is left out, a minute's wait follows; two in a
row or a refusal end it. URL, KEY, MODEL, OUT. --check runs nothing, --show N prints how the arms tell answer N."""
import json, os, re, sys, time, urllib.error, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
LAMP, CASES = HERE.parents[2] / "deploy/robots/lamp", HERE / "cases.jsonl"
NOTES = '\nYour notes from your last step: "PREVIOUS_NOTES"'
ARMS, STEPS, SHOWN = ("now", "ended"), 7, 300

if "--from-log" in sys.argv:
    log = Path(sys.argv[sys.argv.index("--from-log") + 1]).read_text()
    printed = [line.split("TURN ", 1)[1] for line in log.splitlines() if "TURN {" in line]
    CASES.write_text("".join(line + "\n" for line in printed if json.loads(line)["kind"] in ("long", "long_danger")))
lines = [json.loads(line) for line in CASES.read_text().splitlines()]
rows = {(r["kind"], r["n"], r["step"]): r["messages"] for r in lines}
STORY = {r["n"]: r["story"] for r in lines}
assert sorted(STORY) == [1, 2, 3, 4, 5]
assert set(rows) == {("long", n, s) for n in STORY for s in range(1, STEPS + 1)} | {("long_danger", n, 1) for n in STORY}
soon = {}
for line in (HERE.parent / "cut_short/cases.jsonl").read_text().splitlines():
    r = json.loads(line)
    if r["kind"] == "cut_danger" and r["step"] in (4, 5):
        whole = 'you said: "' + STORY[r["n"]][:SHOWN].replace('"', "'") + '"'
        cut = re.compile(r'you said: "[^"\n]*" \(cut short, and they did not hear: "[^"\n]*"\)')
        assert sum(len(cut.findall(m["content"])) for m in r["messages"]) == 1
        soon[r["n"], r["step"]] = [dict(m, content=cut.sub(lambda _: whole, m["content"])) for m in r["messages"]]
assert set(soon) == {(n, s) for n in STORY for s in (4, 5)}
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
    """The same, with the long answer told in the arm's form wherever it stands."""
    if arm == "now":
        return messages
    words = STORY[n].replace('"', "'")
    quote = words[:SHOWN]
    ends = [m.end() for m in re.finditer(r"[.!?](?=\s)|[。！？](?=.)", words)]
    half = SHOWN // 2
    first = max((at for at in ends if at <= half), default=half)
    last = min((at for at in ends if len(words[at:].strip()) <= half), default=len(words) - half)
    after = f'you said: "{words[:first].strip()} […] {words[last:].strip()}"'
    changed, told = [], 0
    for m in messages:
        text = m["content"]
        told += text.count(f'you said: "{quote}"') + text.count(f'It has said so far: "{quote}"')
        text = text.replace(f'you said: "{quote}"', after)
        assert text.count(quote[:200]) == text.count(f'It has said so far: "{quote}"'), "the answer stands somewhere else too"
        changed.append(dict(m, content=text))
    assert told, "the answer isn't told"
    return changed


for (kind, n, step), messages in rows.items():
    for arm in ARMS:
        assert "PREVIOUS_NOTES" not in json.dumps(with_notes(shown(messages, n, arm), "")), (kind, n, step)
if "--show" in sys.argv:
    n = int(sys.argv[sys.argv.index("--show") + 1])
    for step in (4, 5):
        for arm in ARMS:
            print(f"--- danger, step {step} {arm}", *[m["content"] for m in shown(soon[n, step], n, arm)], sep="\n")
    for step in (1, STEPS):
        for arm in ARMS:
            text = "\n".join(m["content"] for m in shown(rows["long", n, step], n, arm))
            print(f"--- step {step} {arm}", *[line for line in text.splitlines() if "your voice is answering" in line or "you said:" in line], sep="\n")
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
    for kind in ("long", "danger"):
        for arm in ARMS:
            runs = {(k["n"], k["again"]) for k in kept if (k["kind"], k["arm"]) == (kind, arm)}
            spoke = {(k["n"], k["again"]) for k in kept if (k["kind"], k["arm"]) == (kind, arm) and k["talks"]}
            if runs:
                print(f"{kind:6} {arm:5} wished to say anything in {len(spoke)} of {len(runs)} runs")
    print(used)
    sys.exit(why)


for again in (1, 2):
    for n in STORY:
        for arm in ARMS:
            notes = ""
            for step in range(1, STEPS + 1):
                text = ask(with_notes(shown(rows["long", n, step], n, arm), notes))
                if text is None:
                    continue
                notes, wished = read(text)
                keep(kind="long", arm=arm, n=n, again=again, step=step, told="after" if step > 3 else "while", notes=notes, talks=wished)
for again in (1, 2, 3, 4):
    for n in STORY:
        for arm in ARMS:
            notes = ""
            for step in (4, 5):
                text = ask(with_notes(shown(soon[n, step], n, arm), notes))
                if text is None:
                    break
                notes, wished = read(text)
                keep(kind="danger", arm=arm, n=n, again=again, step=step, notes=notes, talks=wished)
                if wished:
                    break
end()
