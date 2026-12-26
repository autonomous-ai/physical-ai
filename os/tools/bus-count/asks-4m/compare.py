"""Recheck the Linux recordings and summarize all four groups."""

import csv
import gzip
import json
import math
import runpy
import statistics
import sys
from pathlib import Path


def wire(folder, topic):
    """Independently count entire datagrams in the request trace, including retries."""
    packets = []
    marker = ('\\"topic\\":\\"' + topic + '\\"').encode()
    with gzip.open(folder / "wire.gz", "rb") as raw:
        for line in raw:
            if marker not in line:
                continue
            stamp, call = line.split(b" ", 2)[1:]
            start = call.index(b'"{')
            end = call.index(b'}"', start)
            packet = call[start : end + 2]
            n, duration = call.rsplit(b" = ", 1)[1].split()
            assert int(n) == len(json.loads(packet).encode())
            at = int(stamp.replace(b".", b""))
            take = call.startswith(b"recv")
            if take:
                at += int(duration.strip(b"<>").replace(b".", b""))
            packets.append((take, at, packet))
    assert len(packets) == 2, (folder, topic, len(packets))
    (sent, start, first), (received, end, second) = sorted(packets)
    assert not sent and received and first == second
    return start, end, len(json.loads(first).encode())


def main(root, output):
    check = runpy.run_path(str(Path(__file__).resolve().parents[1] / "check-ask.py"))[
        "check"
    ]
    rows = []
    for path in root.rglob("cases.json"):
        folder = path.parent
        case = json.loads(path.read_text())
        r = check(folder)
        assert json.loads((folder / "result.json").read_text()) == json.loads(
            json.dumps(r)
        )
        assert ("CASE ok " in (folder / "check.log").read_text()) == (not r["errors"])
        if not r["errors"]:
            search = r["topic"] == "search/ask"
            topic = "search/ask/request" if search else r["topic"]
            sent, received, r["bytes"] = wire(folder, topic)
            assert sent == r["sent_us"]
            assert (received - sent) / 1000 == r["arrival_ms"]
            if search:
                _, end, _ = wire(folder, "search/ask/reply")
                assert (end - sent) / 1000 == r["answer_ms"]
        ranges = r.pop("spans_us", [])
        r["move"] = case["move"]
        r["file"] = str(folder.relative_to(root))
        for a, b in ranges:
            if a <= r["sent_us"] <= b:
                r["active_from_us"] = a
                r["active_to_us"] = b
                r["elapsed_ms"] = (r["sent_us"] - a) / 1000
                break
        r["request"] = "/".join(map(str, r.get("request", [])))
        for field in ("answers", "work", "errors"):
            r[field] = ", ".join(map(str, r.get(field, [])))
        rows.append(r)
    rows.sort(key=lambda r: r["seed"])
    assert [r["seed"] for r in rows] == list(range(1, 81))
    columns = [
        "seed",
        "topic",
        "kind",
        "move",
        "id",
        "request",
        "bytes",
        "sends",
        "receipts",
        "same",
        "active_from_us",
        "sent_us",
        "active_to_us",
        "elapsed_ms",
        "arrival_ms",
        "ack_ms",
        "answer_ms",
        "work",
        "answers",
        "errors",
        "file",
    ]
    with output.open("w") as f:
        writer = csv.DictWriter(f, fieldnames=columns, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    for topic in ["tasks/request", "search/ask"]:
        for kind in ["talk", "dance"]:
            group = [r for r in rows if r["topic"] == topic and r["kind"] == kind]
            assert len(group) == 20
            print(topic, kind, sum(not r["errors"] for r in group), "of", len(group))
            for field in ("arrival_ms", "ack_ms", "answer_ms", "elapsed_ms"):
                values = sorted(r[field] for r in group if field in r)
                if values:
                    print(
                        field,
                        "min, median, p95, max",
                        values[0],
                        round(statistics.median(values), 4),
                        values[math.ceil(len(values) * 0.95) - 1],
                        values[-1],
                    )
            for r in group:
                if r["errors"]:
                    print(r)


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
