"""Count recordings with evidence of a skill starting. No words or IDs leave this process.

python3 skill_starts.py ~/lamp-camera ~/lamp-sessions
One vote per skill, source and recording. An ask or a waiting/refused act is not a start.
"""
from collections import Counter, defaultdict
import gzip
import json
from pathlib import Path
import sys

# Only public catalogue names may be printed, even with locally made skills installed.
PRODUCT = """act-it-out calendar mail bedtime-morning not-feeling-well prepare-unplug
startle sit-back faq pose move light-scenes point-light company-lean company-look""".split()
KNOWN = set(PRODUCT + """ask-grok comfort-break desk-tutor desk-tutor-marks dusty-air guard-mode
light-out look-for-things meal-check morning-agenda morning-mail posture quiet-focus
rest-your-eyes room-humidity room-temperature sip-of-water stand-up stretch-break
stuffy-air tomorrows-plan who-was-here wind-down""".split())
TOPICS = ("act/request", "act/progress", "tasks/request", "tasks/progress",
          "skills/events", "skills/brief/reply")
NEEDLES = tuple(('"' + t + '"').encode() for t in TOPICS)
COLUMNS = ("time", "thought", "talk", "other", "unknown", "event_done", "ask", "listed")


def scan(path):
    seen = set()
    requests = {}
    started = set()
    topics = set()
    bad = 0
    with (gzip.open if path.suffix == ".gz" else open)(path, "rb") as stream:
        for line in stream:
            if not any(k in line[:256] for k in NEEDLES):
                continue
            try:
                row = json.loads(line)
                topic = row.get("t", row.get("topic"))
                body = row.get("b", row.get("body"))
                if topic not in TOPICS or not isinstance(body, dict):
                    continue
                topics.add(topic)
                if topic in ("act/request", "tasks/request"):
                    action = body.get("action") or {}
                    if topic == "act/request" and action.get("kind") != "skill":
                        continue
                    skill = body.get("skill") or action.get("what")
                    if skill not in KNOWN:
                        continue
                    src = body.get("from")
                    if (action.get("args") or {}).get("at_its_time") is True or (
                            topic == "tasks/request" and str(body.get("cause")).startswith("installed-")):
                        src = "time"
                    elif src != "talk" and (src != "thought" or body.get("asked_by")):
                        src = "other"
                    requests[topic.split("/")[0], body["id"]] = (skill, src)
                    seen.add((skill, "ask"))
                elif topic == "act/progress" and body.get("kind") == "skill":
                    if body["status"] in ("started", "done", "stopped", "failed") and body.get("began", True):
                        skill = body.get("what", "").split(".")[-1]
                        started.add(("act", body["id"], skill))
                elif topic == "tasks/progress":
                    for job in body.get("tasks") or []:
                        if job.get("skill") in KNOWN and job["status"] in ("started", "done"):
                            started.add(("tasks", job.get("ask"), job["skill"]))
                elif topic == "skills/events" and body.get("stage") == "done":
                    seen.add((body["skill"], "event_done"))
                elif topic == "skills/brief/reply":
                    for item in body.get("skills") or []:
                        seen.add((item["skill"], "listed"))
            except (ValueError, KeyError, TypeError, AttributeError):
                bad += 1
    for kind, key, skill in started:
        req = requests.get((kind, key))
        if req and (req[0] == skill or skill not in KNOWN):
            seen.add(req)
        elif skill in KNOWN:
            seen.add((skill, "unknown"))
    return {(s, k) for s, k in seen if s in KNOWN}, topics, bad


def files(root):
    if root.is_file():
        yield root
    elif root.is_dir():
        pattern = "*.jsonl*" if root.name == "lamp-sessions" else "bus.jsonl*"
        for path in root.rglob(pattern):
            if path.name.endswith((".jsonl", ".jsonl.gz")):
                if path.suffix != ".gz" or not path.with_suffix("").is_file():
                    yield path


def main(roots):
    counts = defaultdict(Counter)
    topics = Counter()
    read = missing = bad = 0
    for path in sorted({p for root in roots for p in files(Path(root))}):
        try:
            seen, present, errors = scan(path)
        except (OSError, EOFError):
            missing += 1
            continue
        read += 1
        bad += errors
        topics.update(present)
        for skill, key in seen:
            counts[skill][key] += 1
    print("files", read, "unreadable", missing, "bad rows", bad)
    print("files with topics", dict(topics))
    print("skill", *COLUMNS)
    for skill in PRODUCT + sorted(counts.keys() - set(PRODUCT)):
        print(skill, *(counts[skill][key] for key in COLUMNS))


if __name__ == "__main__":
    main(sys.argv[1:])
