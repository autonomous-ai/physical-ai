"""#13165 8199919946. Which of the seven repeats had the previous reply last?

Run separately on each time-again play (01248d2738), only its own bus.
python3 -B last_clock.py --bus PLAY --day DAY
PLAY is a list folder or bus.jsonl[.gz]. DAY is the matching day.*.jsonl
file (plain or gzip) or folder for that build. Without DAY only the bus
is measured. No network, model, spoken words, identifiers or times output.

The default expects exactly eight distinct final lines with words in order.
If there are extra lines, --positions 1 2 4 5 6 7 8 9 gives the eight
one-based ordinals from the playback log. Use 0 for a missing question.
Do not select by what the lamp answered. Unselected speech between two
questions excludes the pair. Re-readings of the same line count once.

Compare the positions to the independent hand read of the clock replies.
--clock TTTTTTTT is optional. T means the person heard a time (even if
wrong), N something else, ? unknown. The mark used is the PREVIOUS one.
A link on the bus alone cannot prove which messages the writer saw.
"""
import argparse
import json
from pathlib import Path
import sys

from removal_order import rows

AGE = "(For you to know: that was "


def read_bus(path):
    if path.is_dir():
        path = next(p for p in (path / "bus.jsonl", path / "bus.jsonl.gz") if p.is_file())
    events, heard = [], {}
    for raw in rows([path]):
        if not raw.strip():
            continue
        row = json.loads(raw)
        topic = row.get("t", row.get("topic"))
        if topic not in ("voice/line", "hearing/line"):
            continue
        b = row.get("b", row.get("body"))
        if not isinstance(b, dict):
            raise ValueError("missing body")
        if topic == "voice/line":
            events.append(("voice", b))
        elif b.get("final") and b.get("words") and not b.get("since_name"):
            key = b["line"]
            if key and key not in heard:
                heard[key] = len(events)
                events.append(("heard", key))
    return events, list(heard.items())


def first_asks(paths, keys):
    found = {}
    if not paths:
        return found
    for raw in rows(paths):
        if not raw.strip():
            continue
        row = json.loads(raw)
        if row.get("by") not in ("mind", "talker") or row.get("what") != "asked":
            continue
        facts = row.get("facts") or row
        key = facts.get("cause_id")
        if key not in keys or facts.get("cause") != "line" or facts.get("round") != 1:
            continue
        messages = None if row.get("withheld") else (row.get("words") or row).get("messages")
        decisions = found.setdefault(key, {})
        if row["id"] in decisions and decisions[row["id"]] != messages:
            raise ValueError("conflicting first asks")
        decisions[row["id"]] = messages
    return found


def writer(asks, reply):
    if not asks:
        return "unavailable"
    if len(asks) > 1:
        return "ambiguous"
    messages = next(iter(asks.values()))
    if not messages or messages[0]["role"] != "system":
        return "unavailable"
    assistants = [i for i, m in enumerate(messages) if m["role"] == "assistant"]
    if not assistants:
        return "no exchange"
    i = assistants[-1]
    content = messages[i].get("content")
    if not isinstance(content, str) or not content.strip():
        return "unavailable"
    # lately.rs in_a_row, the complete answer. Skip any tool results.
    expected = reply.strip().replace('"', "'").replace("\r", " ").replace("\n", " ")
    if content != expected:
        return "different"
    note = next((m for m in messages[i+1:] if m["role"] != "tool"), {})
    age = note.get("content")
    if note.get("role") == "user" and isinstance(age, str) and age.startswith(AGE) and age.endswith(".)"):
        return "same + age"
    return "same"


def compare(events, questions, asks, clock):
    for k in range(1, 8):
        previous, current = questions[k-1:k+1]
        if previous is None or current is None:
            yield "missing question", "-"
            continue
        key, start = previous
        line, end = current
        between = events[start+1:end]
        if not between:
            yield "no reply", "-"
        elif len(between) != 1 or between[0][0] != "voice":
            yield "intervening or multiple lines", "-"
        else:
            reply = between[0][1]
            if reply.get("answers") != key or reply.get("source") != "reply":
                yield "other or unlinked", "-"
            elif reply.get("cut") or reply.get("private_read") or not (reply.get("text") or "").strip():
                yield "cut or unavailable", "-"
            elif clock[k-1] == "N":
                yield "other answer", "-"
            else:
                label = "time" if clock[k-1] == "T" else "prior reply"
                yield label, writer(asks.get(line), reply["text"])


def report(path, day, positions, clock):
    events, heard = read_bus(path)
    print("Final worded lines", len(heard))
    if positions is None:
        if len(heard) != 8:
            sys.exit("Need eight positions from this play. No alignment assumed.")
        positions = range(1, 9)
    used = [i for i in positions if i]
    if used != sorted(set(used)) or any(i < 1 or i > len(heard) for i in used):
        sys.exit("Bad final-line positions. No count.")
    questions = [heard[i-1] if i else None for i in positions]
    asks = first_asks(day, {q[0] for q in questions if q})
    result = list(compare(events, questions, asks, clock))
    print("Repeat | bus | first request")
    for i, (bus, ask) in enumerate(result, 2):
        print(f"{i:02} | {bus} | {ask}")
    print("Prior reply alone", sum(b in ("time", "prior reply") for b, _ in result), "/ 7")
    if not asks:
        print("No matching first requests. Exposure unmeasured.")
        return
    readable = sum(a not in ("-", "ambiguous", "unavailable") for _, a in result)
    print("Readable requests for linked replies", readable)
    if not readable:
        print("Exposure unmeasured.")
        return
    print("Same in first request", sum(a.startswith("same") for _, a in result), "/ 7")
    print("Same with age", sum(a == "same + age" for _, a in result), "/ 7")
    if "?" in clock[:-1]:
        print("Check prior answers against the independent clock read. Unknown is ungraded.")
    else:
        print("Previous time last on bus and in request",
              sum(b == "time" and a.startswith("same") for b, a in result), "/ 7")


def check():
    def pair(i):
        return [("heard", i), ("voice", dict(source="reply", answers=i, text=f"reply {i}"))]
    def messages(i, age=False):
        m = [dict(role="system"), dict(role="assistant", content=f"reply {i}"), dict(role="tool")]
        if age:
            m.append(dict(role="user", content=AGE + "2 min ago.)"))
        return m + [dict(role="user", content="question")]
    events = [row for i in range(8) for row in pair(i)]
    questions = [(i, 2*i) for i in range(8)]
    asks = {i: {i: messages(i-1, True)} for i in range(1, 8)}
    def run(marks="T"*8):
        return list(compare(events, questions, asks, marks))
    assert run() == [("time", "same + age")]*7
    assert run("NTTTTTTT")[0] == ("other answer", "-")
    assert run("TTTTTTTN")[-1] == ("time", "same + age")
    asks[1] = {1: messages(0)}
    asks[2] = {2: messages(0, True)}
    asks[3] = {3: None}
    asks[4][44] = messages(3)
    events[9][1]["cut"] = True
    events[11][1]["answers"] = 2
    events.insert(13, ("heard", 99))
    questions[7] = (7, 15)
    assert run() == [("time", "same"), ("time", "different"), ("time", "unavailable"),
                     ("time", "ambiguous"), ("cut or unavailable", "-"),
                     ("other or unlinked", "-"), ("intervening or multiple lines", "-")]
    questions[5] = None
    assert run()[4:6] == [("missing question", "-")]*2


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--bus", type=Path)
    parser.add_argument("--day", type=Path, nargs="+")
    parser.add_argument("--positions", type=int, nargs=8)
    parser.add_argument("--clock", default="?"*8)
    args = parser.parse_args()
    if args.check:
        check()
        print("Clock linkage controls passed.")
    else:
        if len(args.clock) != 8 or set(args.clock) - set("TN?"):
            parser.error("give eight T, N or ? marks in playback order")
        try:
            report(args.bus, args.day, args.positions, args.clock)
        except (KeyError, TypeError, AttributeError, OSError, ValueError, IndexError, EOFError, StopIteration) as err:
            sys.exit(f"Unavailable input ({type(err).__name__}). No count.")
