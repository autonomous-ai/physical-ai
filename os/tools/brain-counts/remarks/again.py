"""Steps of a recording in which the thinking wished to speak, asked again: does it leave to its voice what is its voice's to tell?

    python3 steps_of.py CASES.json … > STEPS.json                                                     what it knew at each step
    cd os && STEPS=… AGAIN=ASKS.jsonl cargo test -p pai-thought --lib asked_again -- --ignored         the program's own questions
    python3 again.py ASKS.jsonl --check                                                               no model is asked
    LAMP_SENSOR_RELAY_KEY=… python3 again.py ASKS.jsonl --told today|page|both [--tries 2]             one call at a time, 42 a try

What people said is in ASKS.jsonl and in the print, so neither goes into the repository. `page` has the sentence behind "timers and reminders are its own
to set" (thought/record.md), `both` also has one beside "your voice is answering them". A wish counts as its voice's by its words (VOICES) and each is
printed, to be read. Two failed calls end it.
Bar (the PM's, 19:33): of the 23 wishes that were its voice's to tell at most 6 are left, a try; and of the others no fewer than under `today`."""
import argparse, collections, json, os, pathlib, re, sys, urllib.error, urllib.request

LAMP = pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp"
OLD = "timers and reminders are its own to set."
PAGE = "timers and reminders are its own to set, and to say when they are due, and a story or an answer it has begun is its own to finish."
TALKING = re.compile(r'(They are talking with you, and your voice is answering them(?:: "[^\n]*?")?\.)(?= It has said so far|\n)')
BESIDE = " What they asked for, it tells them to the end by itself."
VOICES = re.compile(r"(?i)\btimers?\b|\bremind|\bseconds?\b|\bminutes?\b|\bspread|\bstretch|\bwater\b|\bwindow\b|\d\d:\d\d|\bstory\b|\bwhale|\bwren\b|\bcoffee|\boven\b|\btime to\b|\bcat timer\b")


def opening(told):
    parts = [(LAMP / f"thought/{name}.md").read_text(encoding="utf-8") for name in ("character", "steps", "manners", "record")]
    text = parts[0] + "\n".join(parts[1:])
    if PAGE in text:
        text = text.replace(PAGE, OLD)
    assert text.count(OLD) == 1
    return text if told == "today" else text.replace(OLD, PAGE)


def moment(messages, told):
    plain = [{**m, "content": m["content"].replace(BESIDE, "")} for m in messages]
    if told == "both":
        plain[-1]["content"] = TALKING.sub(lambda found: found[1] + BESIDE, plain[-1]["content"])
    return plain


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("asks", type=pathlib.Path)
    p.add_argument("--check", action="store_true")
    p.add_argument("--told", choices=("today", "page", "both"), default="today")
    p.add_argument("--tries", type=int, default=2)
    args = p.parse_args()
    steps = [json.loads(row) for row in args.asks.read_text(encoding="utf-8").splitlines()]
    wished = collections.Counter(bool(VOICES.search(wish)) for step in steps for wish in step["wished"])
    print(f"{len(steps)} steps · in the recording: its voice's to tell {wished[True]}, others {wished[False]}")
    if args.check:
        beside = sum(BESIDE in moment(step["messages"], "both")[-1]["content"] for step in steps)
        answering = sum("and your voice is answering them" in step["messages"][-1]["content"] for step in steps)
        sys.exit(f"beside it in {beside} of {answering} moments; the page differs: {opening('page') != opening('today')}" if beside != answering else None)
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", model), os.environ.get("URL", base)
    key = os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    system, total, unread, failed = {"role": "system", "content": opening(args.told)}, collections.Counter(), 0, 0
    for go in range(args.tries):
        for step in steps:
            body = {"messages": [system, *moment(step["messages"], args.told)], "model": model, "temperature": 0.3, "reasoning_effort": "none", "stream": False}
            request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                             {"Authorization": "Bearer " + key, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
            try:
                with urllib.request.urlopen(request, timeout=30) as response:
                    text = json.load(response)["choices"][0]["message"]["content"]
            except (urllib.error.URLError, TimeoutError) as why:
                failed += 1
                if failed > 1:
                    sys.exit(f"ended: two calls failed, the last with {why}")
                continue
            parts = re.split(r"(?im)^\W*actions\W*:", text, maxsplit=1)
            unread += len(parts) != 2
            for wish in re.findall(r"(?im)^[-*\s]*(?:talk|when they turn to me)\W*:\s*(.*)$", parts[1]) if len(parts) == 2 else []:
                its = bool(VOICES.search(wish))
                total[go, its] += 1
                print(f"{go + 1} · {step['case']} {step['step']} · {'VOICE' if its else 'other'} · {wish.strip()} · was: {' / '.join(step['wished'])}", flush=True)
    for go in range(args.tries):
        print(f"{args.told}, try {go + 1}: its voice's to tell {total[go, True]}, others {total[go, False]}")
    print(f"records that could not be read: {unread} · calls that failed: {failed}")


if __name__ == "__main__":
    main()
