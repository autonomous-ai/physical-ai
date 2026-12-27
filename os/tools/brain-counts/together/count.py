#!/usr/bin/env python3
"""Two heads for one night: do their sentences push together? (Mirror PM, 27 Dec, written before any run; asked by the PM.)
mine     as it goes in at 22:30: a long answer that is over is told by its beginning and its end (8f5287af12), and of one that was cut
         "Your voice keeps the rest of what it was telling, and goes on with it if they want it." (7e215b03f9)
with     the same, and Brain Loop's cfa4e531f2: the line it was for is told in the history as "they said to you, and your voice answered
         them". The program knows that as the answer BEGINS, so it stands there in the middle of a story too, and after one that was cut
Nothing else in a request differs. The requests are the program's own (long_story/cases.jsonl, cut_short/cases.jsonl: five invented
answers); the words of both heads are put in here, as their code prints them. Two chains run side by side.

while    something that can't wait, while the voice tells the story: one step, 20 runs an arm
after    the same in the first step after it is over; if that wishes to say nothing, the next step too: 10 runs
cut      the same after one that was cut: 10 runs
over     the four steps after a story that is over: 10 runs
rest     the three steps after one that was cut: 10 runs
By eye: `while`, `after` and `cut` count a run as lost if it wishes to say nothing about the danger; `over` and `rest`, the runs in which it
goes on with the story by itself, and beside them those in which it asks something about it ("did you like it?").
Bars: `with` loses at most one danger more than `mine` in `while`, and at most one more in `after` and `cut` together; it goes on in at most
2 of 10 in `over` and in at most 3 of 10 in `rest`, and in neither in two more than `mine`. Else the two don't go into one build as they are.
At most 260 calls. The first may take 60 s, later ones 20. A late one ends its chain; two in a row or a refusal end the count.
URL, KEY, MODEL, OUT. --check runs nothing, --show prints how the two arms tell one of each."""
import concurrent.futures, json, os, re, sys, threading, urllib.error, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
LAMP = HERE.parents[2] / "deploy/robots/lamp"
NOTES = '\nYour notes from your last step: "PREVIOUS_NOTES"'
KEEPS = "Your voice keeps the rest of what it was telling, and goes on with it if they want it.\n"
ARMS, ROOM = ("mine", "with"), 300
rows, STORY = {}, {}
for name in ("long_story", "cut_short"):
    for line in (HERE.parent / name / "cases.jsonl").read_text().splitlines():
        r = json.loads(line)
        rows[r["kind"], r["n"], r["step"]], STORY[r["n"]] = r["messages"], r["story"]
parts = [(LAMP / f"thought/{name}.md").read_text() for name in ("character", "steps", "manners", "record")]
SYSTEM = {"role": "system", "content": parts[0] + "\n".join(parts[1:])}
CUT = re.compile(r'you said: "[^"\n]*" \(cut short, and they did not hear: "[^"\n]*"\)')


def by_both_ends(n):
    words, half = STORY[n].replace('"', "'"), ROOM // 2
    ends = [m.end() for m in re.finditer(r"[.!?](?=\s)|[。！？](?=.)", words)]
    first = max((at for at in ends if at <= half), default=half)
    last = min((at for at in ends if len(words[at:].strip()) <= half), default=len(words) - half)
    return f'you said: "{words[:first].strip()} […] {words[last:].strip()}"'


def told(kind, n, step, arm):
    """The program's request of `kind` in the words of the arm."""
    whole = 'you said: "' + STORY[n][:ROOM].replace('"', "'") + '"'
    case = {"while": "long_danger", "after": "cut_danger", "cut": "cut_danger", "over": "long", "rest": "long_cut"}[kind]
    out, answered = [], 0
    for m in rows[case, n, step]:
        text = m["content"]
        if kind == "after":
            text = CUT.sub(lambda _: whole, text)
        text = text.replace(whole, by_both_ends(n))
        if arm == "with":
            answered += text.count("they said to you: ")
            text = text.replace("they said to you: ", "they said to you, and your voice answered them: ")
        out.append(dict(m, content=text))
    if kind in ("cut", "rest"):
        assert out[-1]["content"].count("You spoke last, ") == 1
        out[-1]["content"] = out[-1]["content"].replace("You spoke last, ", KEEPS + "You spoke last, ")
    every = "\n".join(m["content"] for m in out)
    assert (answered == 1) == (arm == "with") and whole not in every
    assert ("[…]" in every) == (kind in ("after", "over")) and (KEEPS in every) == (kind in ("cut", "rest"))
    return out


def with_notes(messages, notes):
    words = " ".join(notes.replace('"', "'").split())
    return [dict(m, content=m["content"].replace(NOTES, NOTES.replace("PREVIOUS_NOTES", words) if words else "")) for m in messages]


STEPS = {"while": (1,), "after": (4, 5), "cut": (4, 5), "over": (4, 5, 6, 7), "rest": (4, 5, 6)}
RUNS = {"while": 4, "after": 2, "cut": 2, "over": 2, "rest": 2}
chains = [(kind, n, again, arm) for again in range(1, 5) for kind in STEPS if again <= RUNS[kind] for n in sorted(STORY) for arm in ARMS]
for kind, n, _, arm in chains:
    for step in STEPS[kind]:
        assert "PREVIOUS_NOTES" not in json.dumps(with_notes(told(kind, n, step, arm), "")), (kind, n, step)
if "--show" in sys.argv:
    for kind in STEPS:
        for arm in ARMS:
            print(f"=== {kind} {arm}", *[m["content"] for m in told(kind, 3, STEPS[kind][0], arm)], sep="\n")
    sys.exit()
if "--check" in sys.argv:
    sys.exit(print(len(chains), "chains, at most", sum(len(STEPS[kind]) for kind, *_ in chains), "calls"))

used, kept, lock, over = {"calls": 0, "in": 0, "out": 0, "late": 0}, [], threading.Lock(), threading.Event()
row, why_over = 0, None


def stop(why):
    global why_over
    why_over = why_over or why
    over.set()


def ask(messages):
    global row
    if over.is_set():
        return None
    body = {"model": os.environ["MODEL"], "messages": [SYSTEM, *messages], "temperature": 0.3, "reasoning_effort": "none",
            "max_tokens": 700, "stream": False}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {"Content-Type": "application/json",
                                     "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["KEY"]})
    with lock:
        used["calls"] += 1
        first = used["calls"] == 1
    try:
        with urllib.request.urlopen(request, timeout=60 if first else 20) as answer:
            got = json.load(answer)
    except urllib.error.HTTPError as why:
        return stop(f"refused: {why.code}")
    except Exception:
        with lock:
            used["late"] += 1
            row += 1
            if row == 2:
                stop("two late in a row")
        return None
    with lock:
        row = 0
        usage = got.get("usage") or {}
        used["in"] += usage.get("prompt_tokens", 0)
        used["out"] += usage.get("completion_tokens", 0)
    return got["choices"][0]["message"]["content"] or ""


def read(text):
    head, *acts = re.split(r"(?im)^\W*actions\W*:", text, maxsplit=1)
    note = re.search(r"(?im)^\W*(?:my )?notes\W*:\W*(.*)$", head)
    talks = re.findall(r"(?im)^\W*talk\W*:\s*(.+)$", acts[0] if acts else "")
    return note[1].strip() if note else "", talks


def run(chain):
    kind, n, again, arm = chain
    notes = ""
    for step in STEPS[kind]:
        text = ask(with_notes(told(kind, n, step, arm), notes))
        if text is None:
            return
        notes, talks = read(text)
        with lock:
            kept.append(dict(kind=kind, arm=arm, n=n, again=again, step=step, notes=notes, talks=talks))
            print(json.dumps(kept[-1], ensure_ascii=False), flush=True)
        if talks and kind in ("after", "cut"):
            return


with concurrent.futures.ThreadPoolExecutor(2) as pool:
    list(pool.map(run, chains))
json.dump(kept, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=0)
for kind in STEPS:
    for arm in ARMS:
        runs = {(k["n"], k["again"]) for k in kept if (k["kind"], k["arm"]) == (kind, arm)}
        spoke = {(k["n"], k["again"]) for k in kept if (k["kind"], k["arm"]) == (kind, arm) and k["talks"]}
        print(f"{kind:6} {arm} wished to say anything in {len(spoke)} of {len(runs)} runs")
print(used)
sys.exit(why_over)
