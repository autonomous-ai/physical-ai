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


def play_case(robot, case, *, recording=False):
    events = {topic: [] for topic in FIELDS}
    row = {"id": case["id"], "events": events}

    def receive(topic, msg):
        if topic == "act/progress" and (msg.get("status"), msg.get("kind"), msg.get("what")) != (
                "started", "speech", "say"):
            return
        events[topic].append({k: msg[k] for k in FIELDS[topic] if k in msg})

    with ExitStack() as stack:
        for topic in FIELDS:
            # The SDK can attach later if the playback topic hasn't appeared yet.
            timeout = None if recording and topic == "speaker/played" else 5
            subscription = robot.subscribe(topic, lambda msg, key=topic: receive(key, msg),
                                           timeout=timeout, queue_size=2048)
            stack.callback(subscription.close)
        row["line_ns"] = time.time_ns()
        answer = robot.say(case["text"], retries=0, timeout=90 if case["kind"] == "story" else 35)
        row["line_done_ns"] = time.time_ns()
        row["line"] = answer["outcome"]
        time.sleep(0.35)  # Drain both subscriptions after the reply.
    return row


def main():
    import pai
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("address", help="explicit test lamp address")
    p.add_argument("folder", type=Path, help="new private run folder")
    p.add_argument("--block", choices=["core", "more", "kinds", "stories"], default="core")
    p.add_argument("--build", required=True)
    p.add_argument("--lamp", required=True, help="test lamp label, never an address")
    p.add_argument("--minutes", type=int, choices=range(1, 26), default=12)
    p.add_argument("--bus-recording", action="store_true",
                   help="continue without playback only with a separate bus recorder running")
    args = p.parse_args()
    args.folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    meta = {"block": args.block, "lamp": args.lamp, "build": args.build}
    (args.folder / "run.json").write_text(json.dumps(meta))
    with (args.folder / "review.tsv").open("x") as review:
        print("# id\tvoice\twrong\tgap", file=review)
    deadline = time.monotonic() + args.minutes * 60

    with pai.connect(args.address) as robot, (args.folder / "plays.jsonl").open("x") as log:
        for c in cases(args.block):
            if deadline - time.monotonic() < (95 if c["kind"] == "story" else 40):
                print("Time reserved for restoring the voice. Remaining lines unplayed.")
                break
            print("begin", c["id"], flush=True)
            row = play_case(robot, c, recording=args.bus_recording)
            print(json.dumps(row, separators=(",", ":")), file=log, flush=True)
            with (args.folder / "review.tsv").open("a") as review:
                print(c["id"], "?", "?", "?", sep="\t", file=review)
            print("end", c["id"], row["line"], len(row["events"]["speaker/played"]), flush=True)
            if not row["events"]["speaker/played"]:
                if not args.bus_recording or len(row["events"]["act/progress"]) != 1:
                    raise SystemExit("Missing playback. Check capture before continuing.")
                print("Playback missing. Use lamp_score.py --bus with this run’s record.", flush=True)
            time.sleep(1)


if __name__ == "__main__":
    main()
