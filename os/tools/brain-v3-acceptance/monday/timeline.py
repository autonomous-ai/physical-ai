"""Build one timeline per run. All times are on the scene clock."""

import json
import re
import sys
from pathlib import Path


def events(d, kind):
    scene = (d / "scene.log").read_text()
    seconds = int(re.search(r"played (\d+) s", scene)[1])
    zero = int((d / "scene-clock").read_text().split()[0]) - seconds * 1000000
    rows = (d / "trace").read_text().splitlines()
    if not rows or any("panicked" in line for line in rows):
        raise ValueError("observer failed")
    if not any(
        row.startswith("speaker/volume\t") and int(row.split()[1]) <= zero
        for row in rows
    ):
        raise ValueError("missing initial volume, observer late")
    if kind == "find" and not any(row.startswith("search/replied") for row in rows):
        raise ValueError("missing search reply")
    speaking = False
    present = 0
    known = None
    held = None
    log = []
    if kind == "um":
        log += [(5.0, "person “Hey Lamp, can you remind me to, um…”"), (7.0, "pause")]

    def mark(t, msg):
        log.append((t, msg))

    for line in rows:
        fields = line.split("\t")
        if len(fields) < 2:
            continue
        topic = fields[0]
        t = (int(fields[1].split()[0]) - zero) / 1e6
        if topic.startswith("search/"):
            mark(t, topic.split("/")[1])
            continue
        data = json.loads(fields[4])
        if (
            topic
            in [
                "voice/progress",
                "voice/line",
                "speaker/volume",
                "hearing/line",
                "world/state",
            ]
            and fields[3] != "0"
        ):
            raise ValueError("message gap on " + topic)
        if topic == "speaker/volume":
            mark(t, "volume " + str(data["volume"]))
        if topic == "hearing/line" and kind != "um":
            mark(t, "person “" + data["words"] + "”")
        if topic == "hearing/line" and kind == "um" and not data["final"]:
            mark(t, "better" if data.get("again") else "quick")
        if topic == "world/state" and kind == "find":
            here = data.get("here", {}).get("someone")
            if not data["people_in_view"] and here is False and t >= 10 and held:
                mark(t, "absence confirmed")
            held = here
            p = data["people_in_view"]
            if p != present:
                mark(t, "in view" if p else "out of view")
            present = p
            person = next(
                (x.get("person") for x in data.get("people", []) if x.get("person")),
                None,
            )
            if person and person != known:
                mark(t, "recognised")
            known = person
        if topic == "voice/progress":
            new = data["state"] == "speaking"
            if new and not speaking:
                mark(t, "speaks")
            speaking = new
        if topic == "voice/line":
            text = data["text"]
            if data.get("cut"):
                mark(t, "story cut" if kind == "story" else "cut")
            else:
                mark(
                    t,
                    "“"
                    + (
                        "Done. A red kite … home."
                        if text.startswith("Done. A red kite")
                        and text.endswith("kite home.")
                        else text
                    )
                    + "” ends",
                )
        if topic == "call/pause" and data.get("finished") == "yes":
            mark(t, "end accepted")
    if kind == "um":
        asks = [
            json.loads(x)["body"]["messages"]
            for x in (d / "brain/asked.asked.jsonl").read_text().splitlines()
        ]
        prompt = next(
            (
                a[-1]["content"]
                for a in asks
                if "remind me to, um" in a[-1]["content"]
                and "just paused" in a[0]["content"]
            ),
            None,
        )
        mark_prompt = (
            "no question"
            if prompt is None
            else "prior middle"
            if "you said middle" in prompt
            else "fresh question"
        )
        log = [
            (t, msg + " (" + mark_prompt + ")" if msg == "better" else msg)
            for t, msg in log
        ]
    mark(seconds, "end")
    return " · ".join(f"{t:.1f} {msg}" for t, msg in sorted(log, key=lambda x: x[0]))


def read(name):
    runs = {}
    attempt = 1
    for row in Path(name).read_text().splitlines():
        if row.startswith("attempt="):
            attempt = int(row.split("=")[1])
        if row.split(" ")[0] in ["story", "soft", "find", "um"]:
            k, d = row.split(" ", 1)
            if (k, attempt) in runs:
                raise ValueError(f"duplicate {k} {attempt}")
            try:
                runs[k, attempt] = events(Path(d), k)
            except (OSError, KeyError, TypeError, ValueError, IndexError) as e:
                runs[k, attempt] = f"FAILED ({type(e).__name__})"
    return runs


def table(left, right):
    today, candidate = read(left), read(right)
    failed = False
    for k, title in [
        ("story", "Louder"),
        ("soft", "A little softer"),
        ("find", "Away for coffee"),
        ("um", "Half a reminder"),
    ]:
        print(f"\n### {title}\n")
        print("| Play | Today | Candidate |")
        print("|---|---|---|")
        for i in range(1, 4):
            a, b = (r.get((k, i), "FAILED (no play)") for r in [today, candidate])
            print(f"| {i} | {a} | {b} |")
            failed |= "FAILED" in a or "FAILED" in b
    return failed


if __name__ == "__main__":
    sys.exit(table(*sys.argv[1:]))
