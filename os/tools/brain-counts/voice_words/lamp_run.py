"""Run one D22 block from Pipeline's Mac. Does not select a voice, change volume or record sound."""
import argparse
from contextlib import ExitStack
import json
from pathlib import Path
import time

from lamp_list import cases

# Only timing and outcome fields. No private audio, words, addresses or other topics.
FIELDS = {
    "act/progress": ("id", "at_us", "took_ms"),
    "speaker/played": ("of", "from", "to", "start_us", "end_us", "ended", "level"),
}


def play_case(robot, case):
    events = {topic: [] for topic in FIELDS}
    row = {"id": case["id"], "events": events}

    def receive(topic, msg):
        if topic == "act/progress" and (msg.get("status"), msg.get("kind"), msg.get("what")) != (
                "started", "speech", "say"):
            return
        events[topic].append({k: msg[k] for k in FIELDS[topic] if k in msg})

    with ExitStack() as stack:
        for topic in FIELDS:
            subscription = robot.subscribe(topic, lambda msg, key=topic: receive(key, msg),
                                           timeout=5, queue_size=2048)
            stack.callback(subscription.close)
        row["line_ns"] = time.time_ns()
        answer = robot.say(case["text"], retries=0, timeout=35)
        row["line_done_ns"] = time.time_ns()
        row["line"] = answer["outcome"]
        time.sleep(0.35)  # Drain both subscriptions after the reply.
    return row


def main():
    import pai
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("address", help="explicit test lamp address")
    p.add_argument("folder", type=Path, help="new private run folder")
    p.add_argument("--block", choices=["core", "more"], default="core")
    p.add_argument("--build", required=True)
    p.add_argument("--lamp", required=True, help="test lamp label, never an address")
    p.add_argument("--minutes", type=int, choices=range(1, 26), default=12)
    args = p.parse_args()
    args.folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    meta = {"block": args.block, "lamp": args.lamp, "build": args.build}
    (args.folder / "run.json").write_text(json.dumps(meta))
    with (args.folder / "review.tsv").open("x") as review:
        print("# id\tvoice\twrong\tgap", file=review)
    deadline = time.monotonic() + args.minutes * 60

    with pai.connect(args.address) as robot, (args.folder / "plays.jsonl").open("x") as log:
        for c in cases(args.block):
            if deadline - time.monotonic() < 40:
                print("Time reserved for restoring the voice. Remaining lines unplayed.")
                break
            print("begin", c["id"], flush=True)
            row = play_case(robot, c)
            print(json.dumps(row, separators=(",", ":")), file=log, flush=True)
            with (args.folder / "review.tsv").open("a") as review:
                print(c["id"], "?", "?", "?", sep="\t", file=review)
            print("end", c["id"], row["line"], len(row["events"]["speaker/played"]), flush=True)
            if not row["events"]["speaker/played"]:
                raise SystemExit("Missing playback. Check capture before continuing.")
            time.sleep(1)


if __name__ == "__main__":
    main()
