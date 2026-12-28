#!/usr/bin/env python3
"""Who turned a skill off or on, with which word, and what was it before? From one list on a lamp; no model is asked, no word of anybody's is printed, nothing is written.

    python3 -B who_turned.py [--from HH:MM] [--to HH:MM] [--day YYYY-MM-DD] FILE_OR_FOLDER...
    python3 -B who_turned.py --test

FILE: the bus (`bus.jsonl`, {"t", "at", "b"} a line) and memory's `day.*.jsonl`, packed or not, or a folder with either. From the bus come `act/progress` (what it was and what it is since)
and `hearing/line` (which line of the list it was); from the record each `turn_skills` that the talk called, with its `to`. One is enough, both together say most.

Three things can leave a skill off for good after "not today", and they look the same afterwards:
- **the talk** calls it with `off` at once: its first call for that line has `to: off`
- **a second call** writes over the right one: the same line, or the next, has `off_until_tomorrow` first and `off` behind it
- **it was off for good before,** and "until tomorrow" leaves that as it is, on purpose: `was` is `off` already
A call whose id ends in `-no` is the small question of `a_no.rs`, behind an answer that had called nothing."""
import argparse, datetime, gzip, json, os, re, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))


def lines(file):
    with open(file, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(file, "rt", errors="replace") as rows:
        while True:
            try:
                text = rows.readline()
            except EOFError:
                return
            if not text:
                return
            if any(word in text for word in ("turn_skills", "hearing/line", '"by":"talker"', '"by": "talker"')):
                try:
                    yield json.loads(text)
                except ValueError:
                    continue


def arguments(call):
    given = call.get("args") if "args" in call else (call.get("function") or {}).get("arguments")
    return json.loads(given) if isinstance(given, str) else given or {}


def found_in(files):
    found, number = [], {}
    for file in files:
        for row in lines(file):
            topic, body = row.get("t"), row.get("b") or {}
            if topic == "hearing/line" and body.get("final"):
                found.append((row["at"], "line", body.get("line"), ""))
            elif topic == "act/progress" and str(body.get("what", "")).endswith("turn_skills") and body.get("status") in ("done", "failed", "stopped"):
                each = ", ".join(f"{one.get('thing')}: {one.get('was')} -> {one.get('now')}" for one in body.get("changes") or []) or "nothing told of what changed"
                found.append((row["at"], "end", body.get("asked_by") or body.get("cause"), f"{body['status']}, {'the small question' if body['id'].endswith('-no') else 'a call'}, {body.get('effect') or 'no effect told'}: {each}"))
            elif row.get("by") == "talker" and row.get("what") == "answered":
                for call in (row.get("words") or {}).get("calls") or []:
                    if (call.get("name") or (call.get("function") or {}).get("name")) == "turn_skills":
                        given = arguments(call)
                        found.append((row["at_ms"], "call", (row.get("facts") or {}).get("cause"), f"round {(row.get('facts') or {}).get('round', '?')}, to {given.get('to', 'left out')}: {', '.join(given.get('skills') or [])}"))
    found.sort(key=lambda one: one[0])
    for _, kind, line, _ in found:
        if kind == "line":
            number.setdefault(line, len(number) + 1)
    return found, number


def show(found, number, begin, end):
    print("| clock | which line | | |\n|---|---:|---|---|")
    now = 0
    for at, kind, line, text in found:
        if kind == "line":
            now = number[line]
        elif begin <= at < end:
            clock = datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")
            print(f"| {clock} | {number.get(line) or f'after {now}'} | {'the talk calls' if kind == 'call' else 'so it is'} | {text} |")


def test():
    import tempfile  # noqa: E401
    day = [{"t": "hearing/line", "at": 1, "b": {"line": "l-1", "final": True}}, {"by": "talker", "what": "answered", "at_ms": 2, "facts": {"round": 1}, "words": {"calls": [{"name": "turn_skills", "args": {"skills": ["meal-check"], "to": "off_until_tomorrow"}}]}},
           {"t": "act/progress", "at": 3, "b": {"id": "d-1", "what": "call.turn_skills", "status": "done", "asked_by": "l-1", "effect": "changed", "changes": [{"thing": "meal-check", "was": "on", "now": "off_until_tomorrow"}]}},
           {"t": "act/progress", "at": 4, "b": {"id": "l-1-no", "what": "turn_skills", "status": "done", "asked_by": "l-1", "changes": []}}]
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        file.write("\n".join(json.dumps(row) for row in day))
        file.flush()
        found, number = found_in([file.name])
    assert [kind for _, kind, *_ in found] == ["line", "call", "end", "end"] and "to off_until_tomorrow: meal-check" in found[1][3] and "on -> off_until_tomorrow" in found[2][3] and "the small question" in found[3][3], found
    show(found, number, 0, 10)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    return show(*found_in(files), ms(given.begin), ms(given.to))


if __name__ == "__main__":
    main()
