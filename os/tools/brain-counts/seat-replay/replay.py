"""Read plain or gzip bus records in order. Pass only the five input topics to the local counter."""
import argparse
import base64
import datetime as dt
import gzip
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ZONE = dt.timezone(dt.timedelta(hours=7))
TOPICS = (b"humans/faces/tracked", b"room/presence", b"world/state", b"room/stood_up", b"memory/forgot")


def messages(path, day, start, stop, stats):
    with path.open("rb") as f:
        packed = f.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(path, "rb") as stream:
        for line in stream:
            # Most of a day's record is other traffic. Confirm the outer topic below.
            if not any(t in line for t in TOPICS):
                continue
            try:
                row = json.loads(line)
                header = row.get("header")
                if header is not None:
                    at, topic = header["at_unix_ms"], header["topic"]
                else:
                    at, topic = row["at"], row["t"]
                if topic.encode() not in TOPICS:
                    continue
                when = dt.datetime.fromtimestamp(at / 1000, ZONE)
                if (day and when.date() != day) or not start <= when.time() < stop:
                    continue
                if header is not None:
                    body = base64.b64decode(row["payload_b64"], validate=True)
                    said = header.get("at_us", at * 1000)
                else:
                    body = json.dumps(row["b"], separators=(",", ":")).encode()
                    said = at * 1000
                # Each line is an envelope. Keep a packed payload in its original JSON.
                prefix = json.dumps([at, said, topic]).encode()[:-1]
                yield prefix + b"," + body.replace(b"\n", b" ") + b"]\n"
            except (ValueError, KeyError, TypeError, AttributeError, OverflowError, OSError):
                stats["malformed"] += 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, help="use this local seat-replay executable without Cargo")
    parser.add_argument("--sha256", help="verify the supplied executable before reading any records")
    parser.add_argument("--day", type=dt.date.fromisoformat)
    parser.add_argument("--from", dest="start", type=dt.time.fromisoformat, default=dt.time.min)
    parser.add_argument("--to", dest="stop", type=dt.time.fromisoformat, default=dt.time.max)
    parser.add_argument("files", nargs="+", type=Path)
    args = parser.parse_args()
    if args.stop <= args.start:
        parser.error("use one day, with --from earlier than --to")
    if args.binary:
        binary = args.binary.resolve()
        if not binary.is_file() or not os.access(binary, os.X_OK):
            parser.error("--binary must name an executable file")
        if args.sha256 and hashlib.sha256(binary.read_bytes()).hexdigest() != args.sha256.lower():
            parser.error("seat-replay checksum mismatch")
        command = [str(binary)]
        cwd = None
    else:
        if args.sha256:
            parser.error("--sha256 requires --binary")
        cwd = HERE.parents[2]
        if not (HERE / "Cargo.lock").exists():
            shutil.copyfile(cwd / "Cargo.lock", HERE / "Cargo.lock")
        command = ["cargo", "run", "-j", "2", "--quiet", "--manifest-path", str(HERE / "Cargo.toml")]
    stats = {"malformed": 0}
    env = os.environ.copy()
    env.setdefault("CARGO_PROFILE_DEV_DEBUG", "0")
    with subprocess.Popen(command, env=env, cwd=cwd, stdin=subprocess.PIPE) as proc:
        try:
            for path in args.files:
                proc.stdin.writelines(messages(path, args.day, args.start, args.stop, stats))
        finally:
            proc.stdin.close()
        status = proc.wait()
    if stats["malformed"]:
        print("Malformed input rows:", stats["malformed"], file=sys.stderr)
    return status or int(bool(stats["malformed"]))


if __name__ == "__main__":
    sys.exit(main())
