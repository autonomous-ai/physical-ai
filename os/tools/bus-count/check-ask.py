"""Match actual send, receipt and answer on the virtual lamp, including repeat receives."""

import codecs
import gzip
import json
import re
import runpy
import sys
from pathlib import Path

bus = runpy.run_path(str(Path(__file__).with_name("count.py")))
PACKET = re.compile(r'"(\{\\"topic\\":(?:[^"\\]|\\.)*)"')
KEYS = ("source", "boot", "seq")


def trace(folder):
    programs, parents, events = {}, {}, []
    with gzip.open(folder / "wire.gz", "rt", errors="replace") as f:
        for line in f:
            thread, raw = line.split(" ", 1)
            match = bus["LINE"].match(raw)
            if not match:
                continue
            stamp, call, rest, result, _error, duration = match.groups()
            if int(result) < 0:
                continue
            if call == "execve":
                programs[thread] = Path(rest.split('"')[1]).name
                continue
            if call in ("clone", "clone3", "fork", "vfork"):
                if "CLONE_THREAD" in rest:
                    parents[result] = thread
                continue
            if not int(result):
                continue
            found = PACKET.search(rest)
            if not found:
                continue
            decoded = codecs.escape_decode(found[1].encode())[0]
            if b"\n" not in decoded:
                continue
            header, body = decoded.split(b"\n", 1)
            try:
                h, p = json.loads(header), json.loads(body)
            except ValueError:
                continue
            recv = call.startswith("recv")
            at = round(float(stamp) * 1e6) + (
                round(float(duration or 0) * 1e6) if recv else 0
            )
            events.append((at, thread, "take" if recv else "send", h, p))
    for at, thread, way, h, p in sorted(events, key=lambda x: x[0]):
        while thread in parents:
            thread = parents[thread]
        yield at, programs.get(thread, "?"), way, h, p


def key(header):
    return tuple(header[k] for k in KEYS)


def check(folder):
    case = json.loads((folder / "cases.json").read_text())
    events = list(trace(folder))

    def find(topic, way="send", by=None):
        return [
            (at, h, p)
            for at, program, direction, h, p in events
            if h["topic"] == topic
            and way == direction
            and (by is None or program == by)
        ]

    # A publisher sends the same event to each subscriber. Keep the first
    # send for each event identity, and every receipt by the intended reader.
    def emitted(topic, by=None):
        sent = {}
        for at, h, p in find(topic, "send", by):
            sent.setdefault(key(h), (at, h, p))
        return list(sent.values())

    task = case["topic"] == "tasks/request"
    wire = "tasks/request" if task else "search/ask/request"
    reader = "pai-sim" if task else "pai-search"
    asks = emitted(wire, "pai-thought")
    result = {
        "seed": case["seed"],
        "kind": case["kind"],
        "topic": case["topic"],
        "sends": len(asks),
    }
    errors = []

    def require(ok, why):
        if not ok:
            errors.append(why)

    require(len(asks) == 1, "expected one ask")
    if asks:
        sent, h, p = asks[0]
        received = find(wire, "take", reader)
        took = [t for t, other, body in received if key(other) == key(h) and body == p]
        result.update(
            sent_us=sent, request=key(h), receipts=len(received), same=len(took)
        )
        require(len(received) == len(took) == 1, "receipt count or contents")
        if took:
            result["arrival_ms"] = (took[0] - sent) / 1000
            require(0 <= took[0] - sent <= 100000, "delivery outside 100 ms")
        spans = []
        if case["kind"] in ("talk", "quiet"):
            start = None
            for t, _, body in emitted("voice/state"):
                if body.get("state") == "speaking":
                    if start is None:
                        start = t
                elif start is not None:
                    spans.append((start, t))
                    start = None
        else:
            starts = {}
            for t, _, body in emitted("act/progress"):
                if body.get("what") != "act." + case["move"]:
                    continue
                if body["status"] == "started":
                    starts[body["id"]] = t
                if body["status"] == "done" and body["id"] in starts:
                    spans.append((starts.pop(body["id"]), t))
        result["spans_us"] = spans
        inside = any(a <= sent <= max(took or [sent]) <= b for a, b in spans)
        # Quiet: no speech may be going on while the ask is in flight.
        busy = any(a <= max(took or [sent]) and sent <= b for a, b in spans)
        require(not busy if case["kind"] == "quiet" else inside, "wrong activity")
        if task:
            ask = p["id"]
            result["id"] = ask
            require(
                p.get("skill") == "act-it-out" and p.get("words") in case["action"],
                "wrong skill",
            )
            # This is a kept topic. Thought reads its file via bus.latest.
            # Count the one work it announces, then the terminal outcome
            # that thought actually receives by datagram below.
            progress = [
                (t, x)
                for t, _, body in emitted("tasks/progress", "pai-sim")
                for x in body.get("tasks", [])
                if x.get("ask") == ask
            ]
            ids = sorted({x["id"] for _, x in progress})
            result["work"] = ids
            require(len(ids) == 1, "expected one work id")
            if progress:
                result["ack_ms"] = (progress[0][0] - sent) / 1000
            # A task's end is told on act/progress since a139f2a10b (robot/outcome is gone).
            ends = [
                (t, b)
                for t, _, b in find("act/progress", "take", "pai-thought")
                if b.get("id") == ask and b.get("kind") == "work"
                and b.get("status") in ("done", "failed", "stopped")
            ]
            result["answers"] = [b.get("status") for _, b in ends]
            require(
                len(ends) == 1 and ends[0][1]["status"] == "done",
                "expected one successful task outcome",
            )
        else:
            result["id"] = p.get("call_id")
            require(p["body"]["query"] in case["action"], "wrong query")
            replies = emitted("search/ask/reply", "pai-search")
            ends = [
                (t, b)
                for t, r, b in find("search/ask/reply", "take", "pai-thought")
                if key(b["to"]) == key(h)
                and any(key(r) == key(rh) and b == rb for _, rh, rb in replies)
            ]
            result["answers"] = [b.get("ok") for _, b in ends]
            require(
                len(replies) == len(ends) == 1
                and ends[0][1].get("ok")
                and ends[0][1]["body"].get("results")
                == [
                    {
                        "title": "Tides",
                        "url": "https://example.org/tides",
                        "text": "High at six.",
                    }
                ],
                "expected one matching page",
            )
        if ends:
            result["answer_ms"] = (ends[0][0] - sent) / 1000
            require(ends[0][0] >= max(took or [sent]), "answer before receipt")
    result["errors"] = errors
    return result


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    r = check(folder)
    print(json.dumps(r), flush=True)
    (folder / "result.json").write_text(json.dumps(r) + "\n")
    ok = not r["errors"]
    detail = ", ".join(r["errors"]) or f"{r['arrival_ms']} ms"
    (folder / "check.log").write_text(
        f"CASE {'ok' if ok else 'bad'} {r['topic']} {r['kind']} | seed {r['seed']}: {detail}\n{'PASS' if ok else 'FAIL'} ask\n"
    )
