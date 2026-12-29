"""Run one D22 block from Pipeline's Mac. Does not select a voice, change volume or record sound."""
import argparse
from contextlib import ExitStack
import json
from pathlib import Path
import subprocess
import threading
import time
import wave

from lamp_list import LEAD, cases

# Only timing and outcome fields. No private audio, words, addresses or other topics.
FIELDS = {
    "act/progress": ("id", "at_us", "took_ms"),
    "speaker/played": ("of", "from", "to", "start_us", "end_us", "ended", "level"),
    "stop/heard": ("word_us", "word"),
}


def play_case(robot, case, play_stop, pause=0.65):
    """Keep the entire pair together. A second ask has its own id and sample counter."""
    events = {topic: [] for topic in FIELDS}
    row = {"id": case["id"], "events": events}
    sounding = threading.Event()
    done = threading.Event()

    def receive(topic, msg):
        if topic == "act/progress" and (msg.get("status"), msg.get("kind"), msg.get("what")) != (
                "started", "speech", "say"):
            return
        events[topic].append({k: msg[k] for k in FIELDS[topic] if k in msg})
        if topic == "speaker/played" and msg["to"] > msg["from"]:
            sounding.set()

    def interrupt():
        # Schedule from observed playback, so a slow voice doesn't get stopped before it starts.
        if sounding.wait(8) and not done.wait(pause):
            row["stop_ns"] = time.time_ns()
            try:
                play_stop()
            except (OSError, subprocess.CalledProcessError):
                row["stop_error"] = True
            row["stop_done_ns"] = time.time_ns()

    def send(key, text):
        row[key + "_ns"] = time.time_ns()
        answer = robot.say(text, retries=0, timeout=35)
        row[key + "_done_ns"] = time.time_ns()
        row[key] = answer["outcome"]

    with ExitStack() as stack:
        for topic in FIELDS:
            subscription = robot.subscribe(topic, lambda msg, key=topic: receive(key, msg),
                                           timeout=None if topic == "stop/heard" else 5, queue_size=2048)
            stack.callback(subscription.close)
        if case["after_stop"]:
            cut = threading.Thread(target=interrupt)
            cut.start()
            try:
                send("lead", LEAD)
            finally:
                done.set()
                sounding.set()
                cut.join()
        send("line", case["text"])
        time.sleep(0.35)  # drain the three subscriptions after the reply
    return row


def main():
    import pai
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("address", help="explicit test lamp address")
    p.add_argument("folder", type=Path, help="new private run folder")
    p.add_argument("--block", choices=["core", "more"], default="core")
    p.add_argument("--stop", type=Path, required=True, help="trimmed spoken Stop WAV")
    p.add_argument("--build", required=True)
    p.add_argument("--lamp", required=True, help="test lamp label, never an address")
    p.add_argument("--minutes", type=int, choices=range(1, 26), default=12)
    args = p.parse_args()
    with wave.open(str(args.stop)) as src:
        if not 0 < src.getnframes() / src.getframerate() <= 2:
            p.error("Use one short Stop cue of at most two seconds.")
    args.folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    meta = {"block": args.block, "lamp": args.lamp, "build": args.build}
    (args.folder / "run.json").write_text(json.dumps(meta))
    with (args.folder / "review.tsv").open("x") as review:
        print("# id\tvoice\twrong\tgap\tstop", file=review)
    deadline = time.monotonic() + args.minutes * 60

    def stop():
        subprocess.run(["/usr/bin/afplay", str(args.stop.resolve())], check=True, timeout=4)

    with pai.connect(args.address) as robot, (args.folder / "plays.jsonl").open("x") as log:
        for c in cases(args.block):
            if deadline - time.monotonic() < (80 if c["after_stop"] else 40):
                print("Time reserved for restoring the voice. Remaining lines unplayed.")
                break
            print("begin", c["id"], flush=True)
            row = play_case(robot, c, stop)
            print(json.dumps(row, separators=(",", ":")), file=log, flush=True)
            with (args.folder / "review.tsv").open("a") as review:
                print(c["id"], "?", "?", "?", "?" if c["after_stop"] else "-", sep="\t", file=review)
            print("end", c["id"], row["line"], len(row["events"]["speaker/played"]), flush=True)
            if not row["events"]["speaker/played"] or row.get("stop_error"):
                raise SystemExit("Missing playback or stop cue. Check capture before continuing.")
            time.sleep(1)


if __name__ == "__main__":
    main()
