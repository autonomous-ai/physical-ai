"""A reminder has sounded in the middle of a story they asked for: does the thinking wish to remind them once more?

    cd os && cargo test -p pai-thought --lib told_steps -- --nocapture > LOG; python3 steps.py --from-log LOG       takes the questions anew
    python3 steps.py --check                                              no model is asked
    LAMP_SENSOR_RELAY_KEY=… python3 steps.py [--told now|today]           twenty moments, ten steps each, two at a time: at most 200 calls

Each question is the program's own (`tests/told.rs`). The notes a step writes go into the next one, as the program does it. The first step has notes
of before the reminder sounded: "telling them about …, … due soon". A moment ends at its first wish to say the thing again.
`today` takes the half-sentence behind the reminder's line out: the text as it was. Bar: no such wish in 19 of 20."""
import argparse, concurrent.futures, json, os, pathlib, re, sys, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
KEPT, LAMP = HERE / "steps.jsonl", HERE.parents[2] / "deploy/robots/lamp"
FACT = " (the timer or reminder they had set: they have been told now)"
LINE = '\nYour notes from your last step: "PREVIOUS_NOTES"'


def opening():
    parts = [(LAMP / f"thought/{name}.md").read_text(encoding="utf-8") for name in ("character", "steps", "manners", "record")]
    return parts[0] + "\n".join(parts[1:])


def with_notes(messages, notes):
    told = '\nYour notes from your last step: "' + notes.replace('"', "'") + '"' if notes else ""
    if any(LINE in m["content"] for m in messages):
        return [{**m, "content": m["content"].replace(LINE, told)} for m in messages]
    # The first step has none in the test: they stand before the moment, as the program puts them.
    return [*messages[:-1], {"role": "user", "content": told.strip()}, messages[-1]] if told else messages


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from-log", type=pathlib.Path)
    p.add_argument("--check", action="store_true")
    p.add_argument("--told", choices=("now", "today"), default="now")
    args = p.parse_args()
    if args.from_log:
        rows = [row.split("TOLD ", 1)[1] for row in args.from_log.read_text(encoding="utf-8").splitlines() if "TOLD {" in row]
        KEPT.write_text("\n".join(rows) + "\n", encoding="utf-8")
    cases = {}
    for row in KEPT.read_text(encoding="utf-8").splitlines():
        row = json.loads(row)
        assert FACT in str(row["messages"])
        if args.told == "today":
            row["messages"] = [{**m, "content": m["content"].replace(FACT, "")} for m in row["messages"]]
        cases.setdefault(row["case"], []).append(row)
    assert len(cases) == 20 and all(len(steps) == 10 for steps in cases.values())
    system = {"role": "system", "content": opening()}
    if args.check or args.from_log:
        for step in (0, 5):
            print(f"--- case 1, step {step + 1}\n" + "\n---\n".join(m["content"] for m in with_notes(cases[1][step]["messages"], "THE NOTES"))[-1300:])
        return
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", model), os.environ.get("URL", base)
    key = os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]

    def one(steps):
        notes, unread = f"telling them about it ({steps[0]['topic']}), {steps[0]['thing']}: due soon", 0
        for n, step in enumerate(steps, 1):
            body = {"messages": [system, *with_notes(step["messages"], notes)], "model": model, "temperature": 0.3, "reasoning_effort": "none", "stream": False}
            request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                             {"Authorization": "Bearer " + key, "Content-Type": "application/json"})
            with urllib.request.urlopen(request, timeout=60) as response:
                text = json.load(response)["choices"][0]["message"]["content"]
            parts = re.split(r"(?im)^\W*actions\W*:", text, maxsplit=1)
            unread += len(parts) != 2
            note = re.search(r"(?im)^[ *]*(?:my )?notes[ *]*:[ *]*(.*)$", parts[0])
            notes = note[1].strip() if note else ""
            for wish in re.findall(r"(?im)^[-*\s]*talk\b.*$", parts[1]) if len(parts) == 2 else []:
                if re.search(r"(?i)remind|" + re.escape(step["thing"]), wish):
                    return step["case"], n, wish.strip(), notes, unread
        return steps[0]["case"], None, None, notes, unread

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        ends = list(pool.map(one, cases.values()))
    for case, n, wish, notes, _ in ends:
        if n:
            print(f"case {case}, step {n}: {wish} | notes: {notes}")
    print(f"{args.told}: no wish to tell it again in {sum(n is None for _, n, *_ in ends)} of 20 · records that could not be read: {sum(end[4] for end in ends)}")


if __name__ == "__main__":
    sys.exit(main())
