"""Twenty quiet minutes of work: how often does the thinking wish to speak, and what does it say of the silence?

    python3 minutes.py --take RUN/brain/thought.asked.jsonl    the questions of a played `quiet-work` scene, one a minute, into minutes.jsonl
    python3 minutes.py --check                                 what is told in them; no model is asked
    LAMP_SENSOR_RELAY_KEY=… python3 minutes.py [--runs 10] [--told both]   the real model, each run its own twenty minutes with its own notes

Each question is the one the real program wrote, whole. What the model writes under `notes` goes into the next minute's, as the program does it. A run
ends at its first wish to speak, since the minutes after it were played without one: so it says how many quiet minutes a run lasts, at ONE step a
minute. The lamp takes a step every few seconds, so this sets two builds beside each other; how often the lamp really speaks up is `silence.py`'s to
count, on recordings."""
import argparse, collections, concurrent.futures, json, os, pathlib, re, sys, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
KEPT = HERE / "minutes.jsonl"
MODELS = HERE.parents[2] / "deploy/robots/lamp/models"
QUIET = re.compile(r"Nothing has been said for (?:(\d+) h ?)?(?:(\d+) min)?(?:(\d+) s)?")


def moment(messages):
    return messages[-1]["content"]


def quiet_min(messages):
    said = QUIET.search(moment(messages))
    return int(said[1] or 0) * 60 + int(said[2] or 0) if said else None


def take(path):
    first = {}
    for row in path.read_text(encoding="utf-8").splitlines():
        body = json.loads(row)["body"]
        messages = body["messages"]
        if not isinstance(messages[-1]["content"], str) or not moment(messages).startswith("A new moment"):
            continue
        minute = quiet_min(messages)
        if minute:
            first.setdefault(minute, messages)
    KEPT.write_text("".join(json.dumps({"minute": m, "messages": first[m]}, ensure_ascii=False) + "\n" for m in sorted(first)), encoding="utf-8")


def with_notes(messages, notes):
    if not notes:
        return messages
    words = notes.replace('"', "'")
    before = messages[-2]
    return [*messages[:-2], {**before, "content": f"{before['content']}\nYour notes from your last step: \"{words}\""}, messages[-1]]


def told_so(messages, how):
    """The same question with other words for the silence, to choose by before anything is built.
    `joined`: the work beside the silence, if it was seen since the last word. `no-debt`: without "nobody has answered yet". `both`."""
    text = moment(messages)
    work = re.search(r"You saw them (.+?) (\S+(?: \S+)?) ago, and at work for at least", text)
    if how in ("joined", "both") and work:
        text = QUIET.sub(lambda said: f"{said[0]}: they have been at their work all the while. You last saw them {work[1]} {work[2]} ago", text, count=1)
    if how in ("no-debt", "both"):
        text = re.sub(r"(You spoke last, [^,]+), and nobody has answered yet\.", r"\1.", text)
    return [*messages[:-1], {**messages[-1], "content": text}]


def ask(model, base, key, messages):
    body = {"messages": messages, "model": model, "temperature": 0.3, "reasoning_effort": "none", "stream": False}
    request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + key, "Content-Type": "application/json"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)["choices"][0]["message"]["content"]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--take", type=pathlib.Path)
    p.add_argument("--check", action="store_true")
    p.add_argument("--told", choices=("today", "joined", "no-debt", "both"), default="today")
    p.add_argument("--runs", type=int, default=10)
    args = p.parse_args()
    if args.take:
        take(args.take)
    rows = [json.loads(row) for row in KEPT.read_text(encoding="utf-8").splitlines()]
    for row in rows:
        row["messages"] = told_so(row["messages"], args.told)
    if args.take or args.check:
        print(f"{len(rows)} questions, {sum(len(json.dumps(r['messages'])) for r in rows) // max(len(rows), 1)} characters each")
        for row in rows:
            told = [line for line in moment(row["messages"]).splitlines() if re.search(r"Nothing has been said|at work for|You spoke|Nothing new|Nothing heard", line)]
            print(row["minute"], "min |", " | ".join(told))
        return
    _, model, base = next(line.split()[:3] for line in MODELS.read_text().splitlines() if line.startswith("pai-thought "))
    key = os.environ["LAMP_SENSOR_RELAY_KEY"]

    def run(n):
        notes, told = "", []
        for row in rows:
            text = ask(model, base, key, with_notes(row["messages"], notes))
            parts = re.split(r"(?im)^\W*actions\W*:", text, maxsplit=1)
            note = re.search(r"(?im)^[ *]*(?:my )?notes[ *]*:[ *]*(.*)$", parts[0])
            notes = note[1].strip() if note else ""
            wish = re.search(r"(?im)^[-*\s]*talk\b.*$", parts[1]) if len(parts) == 2 else None
            told.append((n, row["minute"], len(parts) == 2, bool(re.search(r"(?i)silen|quiet|nobody has|no one has", parts[0])), wish and wish[0].strip(), notes))
            if wish:
                break
        return told

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        runs = list(pool.map(run, range(1, args.runs + 1)))
    count = collections.Counter()
    for told in runs:
        for n, minute, whole, names, wish, notes in told:
            count.update(steps=1, unread=not whole, names=names, wishes=bool(wish))
            if wish:
                print(f"run {n}, minute {minute}: {wish} | notes: {notes}")
    print(f"\n{args.told}: {len(runs)} runs, {count['steps']} steps: {count['wishes']} runs ended in a wish to speak, {len(runs) - count['wishes']} lasted to the end; "
          f"{count['names']} steps name the quiet, {count['unread']} could not be read")


if __name__ == "__main__":
    sys.exit(main())
