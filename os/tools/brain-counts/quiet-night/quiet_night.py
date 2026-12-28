#!/usr/bin/env python3
"""In the quiet night somebody set, does the thinking still pick "Wind down" where it is due, told that it goes without a word then?

    python3 -B quiet_night.py check                asks nobody: the two questions, and how many calls it is
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B quiet_night.py run

Bus's twenty moments for it, ten where it is due and ten where it only looks so, and the list of skills the thinking really had, are read by `git show`
from core-loop-m2's `every-skill` count (COUNT below); each is put to the model as that count does. Into each goes the sentence of the night, as
`crates/mind/src/now.rs` has it. Two ways: **as today**, the list unchanged, and **without words**, as the program gives it now: the skills that only speak
are gone, and behind "Wind down" stands `WITHOUT_WORDS` of `crates/thought/src/fits.rs`.
Bar: 8 of 10 where it is due, 10 of 10 where it isn't. 40 calls, one at a time. All of it is invented."""
import collections
import importlib.util
import pathlib
import re
import subprocess
import sys
import tempfile
import tomllib

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
COUNT = "a99477c116"
FILES = ("every_skill.py", "asks.json.gz", "moments.jsonl")
SKILL = "wind-down"


def the_count():
    folder = pathlib.Path(tempfile.mkdtemp()) / "crates/x/every-skill"
    folder.mkdir(parents=True)
    for name in FILES:
        shown = subprocess.run(["git", "-C", OS, "show", f"{COUNT}:os/tools/brain-counts/every-skill/{name}"], capture_output=True)
        if shown.returncode:
            sys.exit(f"ended before the first call: {COUNT} isn't here, `git fetch origin core-loop-m2/every-skill` first")
        (folder / name).write_bytes(shown.stdout)
    spec = importlib.util.spec_from_file_location("every_skill", folder / FILES[0])
    count = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(count)
    return count


def text(path, pattern):
    return re.sub(r"\\\n\s*", "", re.search(pattern, (OS / path).read_text(encoding="utf-8"), re.S)[1])


def always_speaks(name):
    """As `Skill::always_speaks`: a line goes with whatever it does."""
    path = OS.parent / "skills" / name / "skill.toml"
    steps = tomllib.loads(path.read_text(encoding="utf-8")).get("do", []) if path.is_file() else []
    says = lambda on: any("say" in step and step.get("on") in (None, on) for step in steps)
    return bool(steps) and all(says(on) for on in {step.get("on") for step in steps if step.get("on")} or {None})


def ways(question):
    away = [name for name in re.findall(r"(?m)^- ([\w-]+): ", question) if name != SKILL and always_speaks(name)]
    without = re.sub(rf"(?m)^- (?:{'|'.join(away)}): .*\n", "", question)
    words = text("crates/thought/src/fits.rs", r'const WITHOUT_WORDS: &str = "([^"]*)"')
    return away, {"as today": question, "without words": re.sub(rf"(?m)^(- {SKILL}: .*)$", lambda line: f"{line[1]} {words}", without)}


def at_night(moment):
    night = text("crates/mind/src/now.rs", r'"(It is the quiet night the person you live with set for you\{until\}.*?)\\n"').replace("{until}", ", until 07:00")
    head, now = moment.split("\nNow:\n", 1)
    time, rest = now.split("\n", 1)
    return f"{head}\nNow:\n{time}\n{night}\n{rest}"


def main(what):
    count = the_count()
    away, asked = ways(count.kept()["question"])
    moments = [one for one in count.rows("moments.jsonl") if one["skill"] == SKILL]
    due = sum(one["due"] for one in moments)
    if what == "check":
        print(f"moments: {due} due, {len(moments) - due} not; {len(moments) * len(asked)} calls\naway in the night: {', '.join(away)}")
        for way, question in asked.items():
            print(f"\n{way}, its list:\n" + question.split("You are told", 1)[0].strip())
        return print("\na moment:\n" + at_night(moments[1]["moment"]))
    lane, got = count.Lane(), collections.defaultdict(collections.Counter)
    for one in moments:
        for way, question in asked.items():
            answer = lane.ask([{"role": "system", "content": question}, {"role": "user", "content": at_night(one["moment"])}], thinks=True)
            if not answer:
                got[way, one["due"]]["no answer"] += 1
                continue
            found = re.match(r"\W*([\w-]*)", answer[0])[1].lower()
            good = (found == SKILL) == one["due"]
            got[way, one["due"]]["right" if good else found or "nothing"] += 1
            print(f"{'ok ' if good else 'NO '} {way} · {'due' if one['due'] else 'not due'} · {one['from']} · {answer[0][:200]!r}", flush=True)
    for (way, is_due), marks in sorted(got.items()):
        print(f"| {way}, {'where it is due' if is_due else 'where it is not'} | {', '.join(f'{mark}: {n}' for mark, n in marks.most_common())} | of {marks.total()} |")
    print(dict(lane.used))


if __name__ == "__main__":
    if sys.argv[1:] not in (["check"], ["run"]):
        sys.exit(__doc__)
    if sys.argv[1] == "run":
        import os
        if not all(os.environ.get(name) for name in ("LAMP_SENSOR_RELAY_BASE", "LAMP_SENSOR_RELAY_KEY", "TALK")):
            sys.exit("ended before the first call: LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY or TALK is not set")
    main(sys.argv[1])
