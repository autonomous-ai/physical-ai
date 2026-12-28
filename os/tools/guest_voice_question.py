"""Read-only witness around ten's installed updater in a synthetic ARM64 guest.

Run before the first delivery on the unmodified released image. Save stdout
outside the guest. Feed it to 'after' on stdin after the updater exits.
Pass both builds' identities and the two binary hashes from CI's own inputs.
Use the same read-only seed as guest_migration.py. On a fresh throwaway VM
with synthetic stores only, pipe the first command's stdout to the CI host.

    python3 -B guest_voice_question.py before --sequence "$OLD" --commit "$BASE"

Run the ordinary delivery on that same VM. With the first output on stdin:

    python3 -B guest_voice_question.py after --sequence "$NEW" --commit "$HEAD" \
        --mind-sha256 "$MIND" --selftest-sha256 "$SELFTEST"

The caller pins the released disk and runs the updater. This checks the
result without installing anything. In update/src/round/question.rs the
timing line is written even on failure. Only a successful question permits
the switch in round.rs, so the line must belong to the switched round.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

from guest_migration import RECORDS, read, require, sha, synthetic

TOOLS = ("systemd-nspawn", "espeak-ng", "pocketsphinx_continuous")
PARTS = ("mind", "selftest")


def identity(sequence, commit):
    require(type(sequence) is int and sequence > 0 and re.fullmatch("[0-9a-f]{40}", commit),
            "expected a pinned build")
    return {"sequence": sequence, "commit": commit}


def snapshot(host, expected, records=RECORDS, bin_dir=Path("/usr/bin")):
    require(read(records / "state.json")["installed"] == expected, "wrong starting build")
    require(not any((bin_dir / name).exists() for name in TOOLS), "guest tools already installed")
    log = records / "log.jsonl"
    data = log.read_bytes() if log.exists() else b""
    rotated = records / "log.jsonl.1"
    return dict(host=host, prior=expected, offset=len(data), prefix=sha(data),
                rotated=sha(rotated.read_bytes()) if rotated.exists() else None)


def new_entries(records, prior):
    """Never count a receipt from before this delivery, even across log rotation."""
    data = (records / "log.jsonl").read_bytes()
    n = prior["offset"]
    require(type(n) is int and n >= 0, "invalid log position")
    rotated = records / "log.jsonl.1"
    if rotated.exists():
        previous = rotated.read_bytes()
        if sha(previous) != prior["rotated"]:
            data = previous + data
    require(len(data) >= n and sha(data[:n]) == prior["prefix"], "lost the start of the trial")
    return [json.loads(line) for line in data[n:].splitlines() if line.strip()]


def check(host, prior, expected, hashes, records=RECORDS, opt=Path("/opt/pai")):
    require(host == prior["host"] and expected["sequence"] > prior["prior"]["sequence"],
            "wrong guest or old candidate")
    state = read(records / "state.json")
    require(state["installed"] == expected and state["previous"] == prior["prior"],
            "the expected switch was not kept")
    seq = expected["sequence"]
    log = new_entries(records, prior)
    rounds = [i for i, entry in enumerate(log) if entry.get("round") is True and entry.get("sequence") == seq]
    require(len(rounds) == 1 and rounds[0] > 0, "expected one fresh round for the candidate")
    index = rounds[0]
    details, end = log[index - 1:index + 1]
    require(details.get("event") == end.get("event") == "switched" and "round" not in details,
            "missing successful switch and its detail")
    times = [int(match[1]) for line in details.get("lines", [])
             if (match := re.fullmatch(rf"private voice question for build {seq} took ([0-9]+) ms", line))]
    require(len(times) == 1 and times[0] > 0, "expected one timed private question in the successful round")
    for part in PARTS:
        with (opt / part / "current" / ("pai-" + part)).open("rb") as binary:
            digest = hashlib.sha256()
            for block in iter(lambda: binary.read(1024 * 1024), b""):
                digest.update(block)
        require(digest.hexdigest() == hashes[part], "unexpected installed " + part)
    return dict(installed=expected, private_question_ms=times[0])


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("phase", choices=("before", "after"))
    args.add_argument("--sequence", type=int, required=True)
    args.add_argument("--commit", required=True)
    for part in PARTS:
        args.add_argument("--" + part + "-sha256")
    given = args.parse_args()
    build = identity(given.sequence, given.commit)
    host = synthetic()
    if given.phase == "before":
        return snapshot(host, build)
    hashes = {part: getattr(given, part + "_sha256") for part in PARTS}
    return check(host, json.load(sys.stdin), build, hashes)


if __name__ == "__main__":
    try:
        print(json.dumps(main()))
    except (OSError, ValueError, KeyError, TypeError) as error:
        # Only controlled errors. No build log, file contents or guest identity on failure.
        sys.exit(str(error) if type(error) is ValueError else "missing or invalid guest evidence")
