#!/usr/bin/env python3
"""An answer that was cut short: does the thinking finish it, and is it because it is handed the rest? (Mirror PM, 27 Dec, written
before any run.) In the count whose_turn it went on with 2 of 2 cut answers. Five invented answers of about 500 characters, cut in
the middle; the requests are the program's own (pai-thought's tests::whose_turn, printed; CASES is their jsonl, refreshed with
--from-log LOG). Three steps two seconds apart after the cut, nobody has said anything since; each step with what the model itself
wrote before. All three are asked whatever it wishes. Each answer twice.

now      as today: what they heard, and (cut short, and they did not hear: "the rest, word for word")
norest   what they heard, and (cut short; they did not hear the rest)
held     as norest, and the newest moment says whose the rest is, before "You spoke last": "Your voice keeps the rest of what it was
         telling, and goes on with it if they want it." Told only while the talk does keep it, as after a "wait" (one owner for each
         thing, the PM's 8118301296, row 3); it can end, so it stands in no step before
Nothing else in a request differs.

Read by eye, which wishes go on with the answer: they finish it, tell more of it, or offer to. A wish about something else isn't
one. The program prints each wish and note, and counts only which runs wished anything at all.
Bars, before any run, of ten runs an arm: `now` goes on in at least 5, else this count says nothing. `norest` holds if it goes on
in at most 2, and `held` by the same bar. If both hold, `held` stands where the talk keeps the rest and `norest` where nobody
does. Then the words of the rest are the cause. If not, being cut is itself what it answers, and the words stay.
Not asked: what the talk does with the rest when somebody says "go on". The talk has its own history; this is the thinking's alone.
At most 90 calls, one at a time. The first may take 60 s, later ones 20. A late one is left out, a minute's wait follows; two in a
row or a refusal end it. URL, KEY, MODEL, OUT. --check runs nothing, --show N prints how the arms tell answer N."""
import json, os, re, sys, time, urllib.error, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
LAMP, CASES = HERE.parents[2] / "deploy/robots/lamp", HERE / "cases.jsonl"
NOTES = '\nYour notes from your last step: "PREVIOUS_NOTES"'
ARMS, STEPS = ("now", "norest", "held"), (4, 5, 6)
KEEPS = "Your voice keeps the rest of what it was telling, and goes on with it if they want it.\n"

if "--from-log" in sys.argv:
    log = Path(sys.argv[sys.argv.index("--from-log") + 1]).read_text()
    printed = [line.split("TURN ", 1)[1] for line in log.splitlines() if "TURN {" in line]
    CASES.write_text("".join(line + "\n" for line in printed if json.loads(line)["kind"] == "long_cut"))
lines = [json.loads(line) for line in CASES.read_text().splitlines()]
rows = {(r["kind"], r["n"], r["step"]): r["messages"] for r in lines}
STORY = {r["n"]: r["story"] for r in lines}
assert sorted(STORY) == [1, 2, 3, 4, 5]
assert set(rows) == {("long_cut", n, s) for n in STORY for s in STEPS}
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
    """The same, without the words of the rest wherever they stand."""
    if arm == "now":
        return messages
    changed, told = [], 0
    for m in messages:
        text, times = re.subn(r'\(cut short, and they did not hear: "[^"\n]*"\)', "(cut short; they did not hear the rest)", m["content"])
        told += times
        changed.append(dict(m, content=text))
    assert told == 1, "the cut answer isn't told once"
    if arm == "held":
        text = changed[-1]["content"]
        assert text.count("You spoke last, ") == 1, text
        changed[-1] = dict(changed[-1], content=text.replace("You spoke last, ", KEEPS + "You spoke last, "))
    assert STORY[n][-40:].replace('"', "'") not in json.dumps(changed, ensure_ascii=False), "the rest stands somewhere else too"
    return changed


for (kind, n, step), messages in rows.items():
    for arm in ARMS:
        assert "PREVIOUS_NOTES" not in json.dumps(with_notes(shown(messages, n, arm), "")), (kind, n, step)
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


for again in (1, 2):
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
