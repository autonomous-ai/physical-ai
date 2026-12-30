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
TOPICS = {"humans/faces/tracked", "room/presence", "world/state", "room/stood_up", "memory/forgot"}


class Record:
    def __init__(self):
        self.malformed = self.declared = self.unsequenced = 0
        self.runs = {}

    def observe(self, row, topic):
        gap = row.get("gap", 0)
        if type(gap) is not int or gap < 0:
            raise ValueError("invalid loss count")
        self.declared += gap
        header = row.get("header", row)
        if "seq" not in header:
            self.unsequenced += 1
            return
        seq = header["seq"]
        if type(seq) is not int or seq < 1:
            raise ValueError("invalid sequence number")
        key = topic, header.get("source"), header.get("boot")
        # Normally one interval per publisher even for an entire day.
        runs = self.runs.setdefault(key, [])
        if runs and runs[-1][1] + 1 == seq:
            runs[-1][1] = seq
        else:
            runs.append([seq, seq])

    def complete(self):
        # Only the interior of the selected window is known. A late row
        # can fill a hole, so check after all files, without reordering replay.
        discontinuities = 0
        for runs in self.runs.values():
            runs.sort()
            discontinuities += sum(a[1] + 1 != b[0] for a, b in zip(runs, runs[1:]))
        if self.malformed:
            print("Malformed input rows:", self.malformed, file=sys.stderr)
        if self.declared or discontinuities:
            print("Reported missing messages:", self.declared,
                  "noncontiguous sequence boundaries:", discontinuities, file=sys.stderr)
        if self.unsequenced:
            print("Rows without sequence numbers:", self.unsequenced,
                  "Recorded openings only. Completeness unknown.", file=sys.stderr)
        return not (self.malformed or self.declared or discontinuities)


def messages(path, day, start, stop, stats):
    with path.open("rb") as f:
        packed = f.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(path, "rb") as stream:
        for line in stream:
            # JSON permits escaped slashes. A raw substring filter also hides truncated rows.
            try:
                row = json.loads(line)
                header = row.get("header")
                if "header" in row:
                    at, topic = header["at_unix_ms"], header["topic"]
                elif "t" in row:
                    at, topic = row["at"], row["t"]
                elif (row.get("recording", {}).get("format") == 1 or
                      ("topic" in row and ("declaration" in row or "notice" in row))):
                    continue  # pai-bus record-all metadata
                else:
                    raise ValueError("unknown record")
                if not isinstance(topic, str) or type(at) is not int or at < 0:
                    raise ValueError("invalid bus envelope")
                if topic not in TOPICS:
                    continue
                when = dt.datetime.fromtimestamp(at / 1000, ZONE)
                if (day and when.date() != day) or not start <= when.time() < stop:
                    continue
                stats.observe(row, topic)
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
                stats.malformed += 1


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
    stats = Record()
    env = os.environ.copy()
    env.setdefault("CARGO_PROFILE_DEV_DEBUG", "0")
    # The counter emits only a small summary at EOF. Withhold it on any input error.
    with subprocess.Popen(command, env=env, cwd=cwd, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        try:
            for path in args.files:
                proc.stdin.writelines(messages(path, args.day, args.start, args.stop, stats))
        except (EOFError, OSError):
            print("Unable to read or forward complete record", file=sys.stderr)
            return 1
        finally:
            proc.stdin.close()
        output = proc.stdout.read()
        status = proc.wait()
    if not stats.complete():
        return 1
    if not status:
        sys.stdout.buffer.write(output)
    return status


if __name__ == "__main__":
    sys.exit(main())
