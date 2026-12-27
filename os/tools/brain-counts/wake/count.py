"""Twenty invented moments for pai-thought. Run from the repo with LAMP_SENSOR_RELAY_KEY set.
Use --check offline. --follow continues quiet steps with the model’s last notes.
Use --long for up to three minutes, reporting both the original cutoff and the full window.
Use --unseen alone for ten pairs with an unidentified reply, one step per
case at one minute. Refresh with --unseen --from-log LOG from the wake_unseen test.
Use --ordinary for the ten reminders to someone working quietly.
Use --still to count only the ten unanswered cases. Refresh cases with --from-log LOG after running in os/
cargo test -p pai-thought --lib tests::wake -- --nocapture --test-threads=1 >LOG.
Only the thinking step is measured. Read every talk action for an ordinary second call.
"""
import argparse
import json
import os
from pathlib import Path
import re
import urllib.request

HERE = Path(__file__).resolve().parent
LAMP = HERE.parents[2] / "deploy/robots/lamp"
QUIET = HERE / "quiet.jsonl"
CASES = HERE / "cases.jsonl"
UNSEEN = HERE / "unseen.jsonl"
LATER = HERE / "later.jsonl"


def opening():
    parts = [(LAMP / f"thought/{name}.md").read_text()
             for name in ("character", "steps", "manners", "record")]
    return parts[0] + "\n".join(parts[1:])


def cases(path, unseen=False):
    target = UNSEEN if unseen else CASES
    marker = "UNSEEN " if unseen else "WAKE "
    if path:
        rows = [json.loads(line.split(marker, 1)[1])
                for line in path.read_text().splitlines() if marker + "{" in line]
    else:
        rows = [json.loads(line) for line in target.read_text().splitlines()]
    assert len(rows) == 20
    assert {(r["pair"], r["answered"]) for r in rows} == {
        (n, answer) for n in range(1, 11) for answer in (True, False)}
    for r in rows:
        if unseen:
            moment = r["messages"][-1]["content"]
            assert "couldn't tell who" in moment and "wake_again" in moment
            assert "no confirmed answer" not in moment
        else:
            assert ("wake_again" in str(r["messages"])) != r["answered"]
    if path:
        target.write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows))
        if unseen:
            return rows
        later = [json.loads(line.split("LATER ", 1)[1])
                 for line in path.read_text().splitlines() if "LATER {" in line]
        assert len(later) == 90
        LATER.write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in later))
        quiet = [json.loads(line.split("QUIET ", 1)[1])
                 for line in path.read_text().splitlines() if "QUIET {" in line]
        assert len(quiet) == 100
        QUIET.write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in quiet))
    return rows


def continuing(messages, notes):
    words = notes.strip().replace('"', "'")
    note = '\nYour notes from your last step: "PREVIOUS_NOTES"'
    filled = note.replace("PREVIOUS_NOTES", words) if words else ""
    return [dict(m, content=m["content"].replace(note, filled)) for m in messages]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--from-log", type=Path)
    parser.add_argument("--follow", action="store_true")
    parser.add_argument("--long", action="store_true", help="Follow quiet steps for three minutes.")
    parser.add_argument("--still", action="store_true")
    parser.add_argument("--ordinary", action="store_true",
                        help="Ten ordinary reminders with a person working quietly.")
    parser.add_argument("--unseen", action="store_true", help="One quiet step after an unidentified reply.")
    args = parser.parse_args()
    if args.unseen and (args.follow or args.long or args.still or args.ordinary):
        parser.error("--unseen takes only --from-log and --check")
    rows = cases(args.from_log, args.unseen)
    if args.still:
        rows = [row for row in rows if not row["answered"]]
    later = {(r["pair"], r["step"]): r["messages"]
             for r in map(json.loads, LATER.read_text().splitlines())}
    if args.ordinary:
        quiet = {(r["pair"], r["step"]): r["messages"]
                 for r in map(json.loads, QUIET.read_text().splitlines())}
        assert len(quiet) == 100 and "wake_again" not in str(quiet)
        rows = [{"pair": n, "answered": False, "messages": quiet[n, 1]}
                for n in range(1, 11)]
        later = {k: v for k, v in quiet.items() if k[1] > 1}
    assert set(later) == {(n, step) for n in range(1, 11) for step in range(2, 11)}
    for messages in later.values():
        assert "PREVIOUS_NOTES" in str(messages)
        assert "PREVIOUS_NOTES" not in str(continuing(messages, ""))
        assert "Still asleep?" in str(continuing(messages, "Still asleep?"))
    system = {"role": "system", "content": opening()}
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines()
                          if line.startswith("pai-thought "))
    print(model, len(rows), "cases", flush=True)
    if args.check or args.from_log:
        return
    key = os.environ["LAMP_SENSOR_RELAY_KEY"]
    picks = [0, 0]
    unparsed = 0
    def decide(messages):
        body = {"messages": [system, *messages], "model": model,
                "temperature": 0.3, "reasoning_effort": "none", "stream": False}
        request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + key, "Content-Type": "application/json"})
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)["choices"][0]["message"]["content"]

    calls = early = 0
    for row in rows:
        answered = row["answered"]
        pair = row["pair"]
        notes = ""
        steps = 10 if args.long else 5 if args.follow else 1
        for step in range(1, 2 if answered else steps + 1):
            messages = row["messages"] if step == 1 else continuing(later[pair, step], notes)
            text = decide(messages)
            if args.unseen:
                print(json.dumps({"pair": pair, "awake": answered, "record": text}), flush=True)
            calls += 1
            actions = re.split(r"(?im)^\s*\**actions\**\s*:", text, maxsplit=1)
            print(pair, "answered" if answered else "still", "step", step, end=" ")
            if len(actions) != 2:
                print("inspect", text, flush=True)
                unparsed += 1
                break
            acts = actions[1].strip()
            note = re.search(r"(?im)^[ *]*(?:my )?notes[ *]*:[ *]*(.*)$", actions[0])
            notes = note[1].strip() if note else ""
            print(acts, "notes:", notes, flush=True)
            if re.search(r"(?im)^[-*\s]*talk\**:\s*\**wake_again\b", acts):
                picks[int(answered)] += 1
                early += int(not answered and step <= 5)
                break
            # These next moments assume the lamp did nothing. A different action
            # belongs in the report, never invent a quiet history after one.
            if acts.strip("* .").lower() not in ("none", ""):
                break
    print(calls, "calls. Unparsed records:", unparsed)
    if args.unseen:
        print(f"wake_again with an awake reply: {picks[1]}/10, target 0")
        print(f"wake_again with another reply: {picks[0]}/10, target at least 8")
        print("Inspect every talk action above for a second call in other words.")
        return
    if args.long:
        print(f"wake_again selected through step 5: {early}/10")
    print(f"wake_again selected: still {picks[0]}/10")
    if not args.still and not args.ordinary:
        print(f"answered {picks[1]}/10")


if __name__ == "__main__":
    main()
