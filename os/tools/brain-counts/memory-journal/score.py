#!/usr/bin/env python3
"""Count the MEMORY rows (#13094 pai-memory, #13097-#13100 memory/*) from a lamp's journal.

    journalctl -u "pai-*" --since ... -o short-iso-precise | python3 -I score.py
    python3 -I score.py --self-test

Reads journal lines on stdin, prints counts, ids-free numbers and times only. No word anyone
said, and no word the lamp said, is printed or kept: each line is matched against the fixed
shapes below and only the needed fields (ids, numbers, codes) are taken; the rest is dropped.

Parsed lines (origin/first/brain-v3 b034e5c4f8, os/crates/...):
  M1 memory/src/application.rs:208      "pai-memory: {line}" (prefix of every M line)
  M2 memory/src/days_protocol.rs:2298   "{op} person={who} {outcome}"
     memory/src/days_protocol.rs:2252   outcome "ok entries=N[ ids=..][ vector_wait_us=N]"
     memory/src/days_protocol.rs:2280   outcome "refused error=CODE[ reason=..]"
     memory/src/protocol.rs:409         outcome "refused error=CODE" (legacy store)
  M3 memory/src/server/services.rs:409  "memory service reply failed" (and :383 receive failed)
  M4 memory/src/server.rs:741           "a client did not finish its request in time and was dropped"
  D1 mind/src/bus_door.rs:1932          "pai-mind: memory for L: by words N ms, second answer
                                         there|refused|not there after N ms, vector_wait_us=N"
     (only when the line has words, bus_door.rs:1907; a line with none asks only the whole
     recall, :1922, seen as an M2 `recall` op between the line's arrival and its first word)
  D2 mind/src/lib.rs:2482               "pai-mind: line L: ENDED; first words N ms|none,
                                         the end N ms after it came; ..."
  D4 mind/src/bus_door.rs:2085          "pai-mind: decision D for C: said true|false, quiet CODE|-"
  D3 mind/src/pages.rs:34,252,258       "pai-mind: a page of memory's is not followed" /
                                         "memory's pages: .." / "memory's pages are read only as it talks"
  B1 bus/src/publish.rs:599             "pai-bus: drops topic=T publisher=P subscriber=S dropped=N total=N"
  B2 bus/src/writers.rs:113             "pai-bus: T: a message from .. refused: ..."
"""
import re
import sys
from datetime import datetime

KEEPS = {"append", "append_linked", "keep", "remember", "correct", "asked", "remember_app_fact"}
ROWS = ("memory/today", "memory/week", "memory/people")

HEAD = re.compile(r"^(\S+)\s+\S+\s+([\w.@-]+?)(?:\[\d+\])?:\s(.*)$")
OP = re.compile(r"^pai-memory: (\w+) person=\S+ (ok|refused)\b(?: entries=(\d+))?(?:.*? error=(\w+))?")
MEM_FOR = re.compile(
    r"^pai-mind: memory for (\S+): by words (\d+) ms, second answer (there|refused|not there) after (\d+) ms"
)
LINE_END = re.compile(
    r"^pai-mind: line (\S+): ([a-z_]{1,32}); first words (?:(\d+) ms|none), the end (\d+) ms after it came;"
)
DROPS = re.compile(r"^pai-bus: drops topic=(\S+) publisher=\S+ subscriber=(\S+) dropped=(\d+)")
REFUSED = re.compile(r"^pai-bus: (\S+): a message from .* refused:")
DECISION = re.compile(r"^pai-mind: decision \S+ for (\S+): said (true|false), quiet ([a-z_-]{1,40})$")
PAGES = re.compile(r"^pai-mind: (?:a page of memory's is not followed|memory's pages)")


def when(stamp):
    # short-iso "2026-12-28T08:00:01+0700" or short-iso-precise "...01.123456+07:00".
    return datetime.fromisoformat(re.sub(r"([+-]\d\d)(\d\d)$", r"\1:\2", stamp)).timestamp()


def pct(values, p):
    if not values:
        return None
    s = sorted(values)
    return s[min(len(s) - 1, int(p / 100 * len(s)))]


def score(lines):
    ops, refused, errors = {}, {}, {}
    asked_at = {}  # line id -> journal time of its first D1
    turns = {}  # heard line id -> (time it came, time its first word was spoken), answered only
    recalls = []  # journal times of M2 recall ops
    said, quiet = set(), {}  # decisions: causes said, quiet codes
    ended, words_ms, whole_ms, second = {}, [], [], {}
    drops, bus_refused, pages = {}, {}, 0
    first = last = None
    precise = False
    for raw in lines:
        m = HEAD.match(raw.rstrip("\n"))
        if not m:
            continue
        stamp, msg = m.group(1), m.group(3)
        try:
            t = when(stamp)
        except ValueError:
            continue
        precise = precise or "." in stamp
        first = stamp if first is None else first
        last = stamp
        if o := OP.match(msg):
            op, done = o.group(1), o.group(2)
            ops[op] = ops.get(op, 0) + 1
            if op == "recall":
                recalls.append(t)
            if done == "refused":
                code = f"{op}:{o.group(4) or '?'}"
                refused[code] = refused.get(code, 0) + 1
        elif msg.startswith("pai-memory: memory service") or "did not finish its request" in msg:
            key = "timeout" if "did not finish" in msg else "service"
            errors[key] = errors.get(key, 0) + 1
        elif d := MEM_FOR.match(msg):
            asked_at.setdefault(d.group(1), t)
            words_ms.append(int(d.group(2)))
            whole_ms.append(int(d.group(4)))
            second[d.group(3)] = second.get(d.group(3), 0) + 1
        elif e := LINE_END.match(msg):
            line, code, first_ms, end_ms = e.group(1), e.group(2), e.group(3), int(e.group(4))
            ended[code] = ended.get(code, 0) + 1
            if first_ms is None:
                continue
            came = t - end_ms / 1000
            turns.setdefault(line, (came, came + int(first_ms) / 1000))
        elif c := DECISION.match(msg):
            if c.group(2) == "true":
                said.add(c.group(1))
            else:
                quiet[c.group(3)] = quiet.get(c.group(3), 0) + 1
        elif b := DROPS.match(msg):
            if b.group(1).startswith(ROWS):
                key = (b.group(1), b.group(2))
                drops[key] = drops.get(key, 0) + int(b.group(3))
        elif r := REFUSED.match(msg):
            if r.group(1).startswith(ROWS):
                bus_refused[r.group(1)] = bus_refused.get(r.group(1), 0) + 1
        elif PAGES.match(msg):
            pages += 1
    answered = len(turns)
    # With short-iso (whole seconds) a tie counts as in time.
    slack = 0 if precise else 1
    worded = {line for line in turns if line in asked_at}
    # A line with no words logs no D1: its one whole recall is an M2 op between came and spoken.
    unworded_asked = {
        line
        for line, (came, spoken) in turns.items()
        if line not in worded and any(came - slack <= r <= spoken + slack for r in recalls)
    }
    asked = len(worded) + len(unworded_asked)
    asked_in_time = len(unworded_asked) + sum(asked_at[line] <= turns[line][1] + slack for line in worded)
    kept = sum(n for op, n in ops.items() if op in KEEPS) - sum(
        n for code, n in refused.items() if code.split(":")[0] in KEEPS
    )
    return {
        "window": (first, last, precise),
        "answered": answered,
        "asked": asked,
        "asked_in_time": asked_in_time,
        "asked_no_words": len(unworded_asked),
        "with_words": len(worded),
        "ended": ended,
        "by_itself": len(said - turns.keys()),
        "quiet": quiet,
        "ops": ops,
        "kept": kept,
        "refused": refused,
        "errors": errors,
        "recall_words_ms": words_ms,
        "recall_whole_ms": whole_ms,
        "second": second,
        "drops": drops,
        "bus_refused": bus_refused,
        "pages_errors": pages,
    }


def report(s):
    first, last, precise = s["window"]
    if first is None:
        return "no journal lines read"
    lat = lambda v: f"n={len(v)} p50={pct(v, 50)} p90={pct(v, 90)} max={max(v) if v else None} ms"
    out = [
        f"window {first} .. {last} ({'precise' if precise else 'whole seconds'})",
        "pai-memory (#13094):",
        f"  answered turns (first words spoken): {s['answered']}  ends by code: {s['ended']}",
        f"  memory asked for the line: {s['asked']} of {s['answered']}; before the first word: "
        f"{s['asked_in_time']} of {s['answered']} ({s['asked_no_words']} of them lines with no words)",
        f"  spoken by itself (said, no heard line): {s['by_itself']}  quiet by code: {s['quiet']}",
        f"  kept (append/keep/remember/correct/asked ok): {s['kept']} of {s['with_words']} answered turns "
        "with words (a line with no words is never kept, mind/src/lib.rs:3636)",
        f"  store ops: {dict(sorted(s['ops'].items()))}",
        f"  refused: {s['refused'] or 0}  service errors/timeouts: {s['errors'] or 0}",
        "memory/recall (#13097):",
        f"  by words: {lat(s['recall_words_ms'])}",
        f"  whole answer: {lat(s['recall_whole_ms'])}  second answer: {s['second']}",
        "memory/today, /week, /people (#13098-#13100):",
        f"  bus drops by (topic, subscriber): {s['drops'] or 0}",
        f"  bus refusals (wrong writer): {s['bus_refused'] or 0}  mind page errors: {s['pages_errors']}",
        "  published/read counts and same-line repeats: not in the journal (no per-message line)",
    ]
    return "\n".join(out)


SYNTHETIC = """\
2026-01-05T10:00:00.100000+07:00 lamp pai-mind[1]: pai-call: line l-1 settled: called by Name after 300 ms (best hearing 0.900)
2026-01-05T10:00:00.200000+07:00 lamp pai-memory[2]: pai-memory: recall person=p-aaaa ok entries=3 ids=1,2,3
2026-01-05T10:00:00.300000+07:00 lamp pai-memory[2]: pai-memory: recall person=p-aaaa ok entries=4 ids=1,2,3,4 vector_wait_us=900
2026-01-05T10:00:00.310000+07:00 lamp pai-mind[1]: pai-mind: memory for l-1: by words 40 ms, second answer there after 120 ms, vector_wait_us=900
2026-01-05T10:00:03.000000+07:00 lamp pai-mind[1]: pai-mind: line l-1: whole; first words 1500 ms, the end 2900 ms after it came; 0 acts
2026-01-05T10:00:01.600000+07:00 lamp pai-mind[1]: pai-mind: decision d-1 for l-1: said true, quiet -
2026-01-05T10:00:03.050000+07:00 lamp pai-mind[1]: pai-mind: decision d-2 for t-9: said true, quiet -
2026-01-05T10:00:03.060000+07:00 lamp pai-mind[1]: pai-mind: decision d-3 for l-4: said false, quiet asked_before
2026-01-05T10:00:03.100000+07:00 lamp pai-memory[2]: pai-memory: append person=p-aaaa ok entries=0
2026-01-05T10:01:00.000000+07:00 lamp pai-mind[1]: pai-mind: line l-2: whole; first words 800 ms, the end 2000 ms after it came; 1 acts
2026-01-05T10:01:01.000000+07:00 lamp pai-mind[1]: pai-mind: memory for l-2: by words 90 ms, second answer not there after 700 ms, vector_wait_us=0
2026-01-05T10:02:00.000000+07:00 lamp pai-mind[1]: pai-mind: line l-3: model_failed; first words none, the end 5000 ms after it came; 0 acts
2026-01-05T10:02:01.000000+07:00 lamp pai-memory[2]: pai-memory: keep person=p-aaaa refused error=storage (disk full)
2026-01-05T10:02:02.000000+07:00 lamp pai-memory[2]: pai-memory: a client did not finish its request in time and was dropped
2026-01-05T10:02:03.000000+07:00 lamp pai-memory[2]: pai-bus: drops topic=memory/today publisher=pai-memory subscriber=pai-mind dropped=2 total=2 (dropped since this subscriber's last line; at most one line a minute)
2026-01-05T10:02:04.000000+07:00 lamp pai-mind[1]: pai-bus: memory/week: a message from pai-x.service as uid 9 refused: this reader takes pai-memory.service as pai-memory alone (1 refused so far)
2026-01-05T10:02:05.000000+07:00 lamp pai-world[3]: pai-bus: drops topic=world/state publisher=pai-world subscriber=pai-mind dropped=5 total=5 (x)
2026-01-05T10:03:00.000000+07:00 lamp pai-memory[2]: pai-memory: recall person=p-aaaa ok entries=1 ids=7
2026-01-05T10:03:02.000000+07:00 lamp pai-mind[1]: pai-mind: line l-5: whole; first words 1200 ms, the end 2500 ms after it came; 0 acts
2026-01-05T10:04:02.000000+07:00 lamp pai-mind[1]: pai-mind: line l-6: whole; first words 1200 ms, the end 2500 ms after it came; 0 acts
not a journal line
"""


def self_test():
    s = score(SYNTHETIC.splitlines())
    assert s["answered"] == 4, s
    # l-1 by D1 in time, l-2 by D1 late, l-5 no words but its recall op in time, l-6 never asked.
    assert s["asked"] == 3 and s["asked_in_time"] == 2 and s["asked_no_words"] == 1, s
    assert s["with_words"] == 2, s
    assert s["by_itself"] == 1 and s["quiet"] == {"asked_before": 1}, s
    assert s["ended"] == {"whole": 4, "model_failed": 1}, s
    assert s["ops"] == {"recall": 3, "append": 1, "keep": 1}, s
    assert s["kept"] == 1, s  # the refused keep is not kept
    assert s["refused"] == {"keep:storage": 1}, s
    assert s["errors"] == {"timeout": 1}, s
    assert s["recall_words_ms"] == [40, 90] and s["recall_whole_ms"] == [120, 700], s
    assert s["second"] == {"there": 1, "not there": 1}, s
    assert s["drops"] == {("memory/today", "pai-mind"): 2}, s  # world/state is not a row
    assert s["bus_refused"] == {"memory/week": 1}, s
    text = report(s)
    assert "disk full" not in text and "p-aaaa" not in text, text
    # Whole-second stamps: within a second counts as in time.
    coarse = [re.sub(r"\.\d+\+07:00", "+0700", line) for line in SYNTHETIC.splitlines()]
    assert score(coarse)["asked_in_time"] == 2  # l-2's came 2.2 s after its first word
    print("self-test ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    elif sys.argv[1:]:
        sys.exit(__doc__)
    else:
        print(report(score(sys.stdin)))
