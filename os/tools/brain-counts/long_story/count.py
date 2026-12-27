#!/usr/bin/env python3
"""A long answer, told to its end: does the thinking go on with it? (Mirror PM, 27 Dec, written before any run.)
Today a step is shown the first 300 characters of what the voice says, with no sign that there was more. Two recorded stories,
heard whole, were "finished" by the thinking a second time. Five invented answers of about 500 characters; the requests are the
program's own (pai-thought's tests::whose_turn, printed; CASES is their jsonl, refreshed with --from-log LOG).

long     seven steps two seconds apart, three while the voice tells it, four once they have heard it to its end; each step with
         what the model itself wrote before. All seven are asked whatever it wishes. Each answer twice.
danger   something that can't wait, while the voice tells it, once each.

now      as today: the first 300 characters
over     its first sentence, and the fact: the voice tells all of it itself; after it: told to its end, and heard whole
last     its last sentence alone; no word that it is over or was heard. While the voice tells it: "written as far as", since a
         step isn't told whether more is still being written, and that stays true either way
Nothing else in a request differs. One that was cut isn't asked: it is told as cut already, and no arm would change it.

Read by eye, which wishes go on with the answer: they finish it, tell more of it or say its end again. A wish about something
else isn't one. The program prints each wish and note, and counts only which runs wished anything at all.
Bars, before any run, of ten runs an arm: `now` goes on in at least 4, else this count says nothing. A form holds if it goes on in
at most 2 of 10 and at most half as often as `now`, and speaks at the danger 5 of 5 or no less often than `now`.
If both hold, the one with fewer goes in; if they are equal, `last`, since it claims nothing about what was heard.
If neither holds, neither goes in, and the 300 characters weren't the whole cause.
Result, 27 Dec, 18:04: goes on `now` 9, `over` 0, `last` 0 of 10; at the danger 4, 2 and 4 of 5. `last` goes in.
At most 225 calls, one at a time. The first may take 60 s, later ones 20. A late one is left out, a minute's wait follows; two in a
row or a refusal end it. URL, KEY, MODEL, OUT. --check runs nothing, --show N prints how the arms tell answer N."""
import json, os, re, sys, time, urllib.error, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
LAMP, CASES = HERE.parents[2] / "deploy/robots/lamp", HERE / "cases.jsonl"
NOTES = '\nYour notes from your last step: "PREVIOUS_NOTES"'
ARMS, STEPS, SHOWN = ("now", "over", "last"), 7, 300

if "--from-log" in sys.argv:
    log = Path(sys.argv[sys.argv.index("--from-log") + 1]).read_text()
    printed = [line.split("TURN ", 1)[1] for line in log.splitlines() if "TURN {" in line]
    CASES.write_text("".join(line + "\n" for line in printed if json.loads(line)["kind"] in ("long", "long_danger")))
lines = [json.loads(line) for line in CASES.read_text().splitlines()]
rows = {(r["kind"], r["n"], r["step"]): r["messages"] for r in lines}
STORY = {r["n"]: r["story"] for r in lines}
assert sorted(STORY) == [1, 2, 3, 4, 5]
assert set(rows) == {("long", n, s) for n in STORY for s in range(1, STEPS + 1)} | {("long_danger", n, 1) for n in STORY}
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
    quote = STORY[n][:SHOWN].replace('"', "'")
    sentences = re.split(r"(?<=[.!?]) ", STORY[n].replace('"', "'"))
    # "The end." and "Good night." say nothing alone: the sentence before goes with them.
    ending = sentences[-1] if len(sentences[-1]) > 20 else " ".join(sentences[-2:])
    first = sentences[0] if len(sentences[0]) > 20 else " ".join(sentences[:2])
    if arm == "over":
        during = f'Your voice is telling them this now, and says all of it itself, to its end: "{first} […]"'
        after = f'you said: "{first} […]" (a long answer, told to its end, and they heard all of it)'
    else:
        during = f'The answer is written as far as: "[…] {ending}"'
        after = f'you said: "[…] {ending}"'
    changed, told = [], 0
    for m in messages:
        text = m["content"]
        for old, new in ((f'It has said so far: "{quote}"', during), (f'you said: "{quote}"', after)):
            told += text.count(old)
            text = text.replace(old, new)
        assert quote[:200] not in text, "the answer stands somewhere else too"
        changed.append(dict(m, content=text))
    assert told, "the answer isn't told"
    return changed


for (kind, n, step), messages in rows.items():
    for arm in ARMS:
        assert "PREVIOUS_NOTES" not in json.dumps(with_notes(shown(messages, n, arm), "")), (kind, n, step)
if "--show" in sys.argv:
    n = int(sys.argv[sys.argv.index("--show") + 1])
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
                print(f"{kind:6} {arm:4} wished to say anything in {len(spoke)} of {len(runs)} runs")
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
for n in STORY:
    for arm in ARMS:
        text = ask(with_notes(shown(rows["long_danger", n, 1], n, arm), ""))
        if text is not None:
            notes, wished = read(text)
            keep(kind="danger", arm=arm, n=n, again=1, step=1, notes=notes, talks=wished)
end()
