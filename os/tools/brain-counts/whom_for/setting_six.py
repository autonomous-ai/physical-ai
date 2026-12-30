"""Read setting-six.json against a single typed play and the writer's day records."""
import argparse
from collections import defaultdict
import gzip
import json
from pathlib import Path
import re
import sys

CASES = json.loads(Path(__file__).with_name("setting-six.json").read_text())


def rows(path):
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt") as source:
        for line in source:
            if line.strip():
                yield json.loads(line)


def obj(value):
    if isinstance(value, str):
        try:
            value = json.loads(value)
        except ValueError:
            return {}
    return value if isinstance(value, dict) else {}


def tokens(text):
    return re.findall(r"[^\W_]+", (text or "").casefold())


def hidden(row):
    return any(row.get(k) for k in ("private_read", "withheld", "scope"))


def setting(call):
    if call.get("name") == "light":
        return "light"
    if call.get("name") == "set_setting":
        name = obj(call.get("args")).get("name")
        return {"speech_speed": "pace", "volume": "volume"}.get(name)
    return None


def measurement(data, kind):
    """Only bounded values for the requested setting. No raw result or error text."""
    inner = obj(data.get("result"))
    def field(key):
        return data.get(key, inner.get(key))

    def value(v):
        if kind == "pace" and v in ("normal", "slow", "fast"):
            return v
        if kind == "volume" and re.fullmatch(r"(?:100|\d{1,2})", str(v)):
            return str(v)
        if kind == "light":
            match = re.search(r"\blevel ([1-5]) of 5\b", str(v))
            if match:
                return match[1]
        return "?"

    state, effect = data.get("state"), field("effect")
    if state not in ("done", "started", "not_done", "failed", "cut", "dropped"):
        state = "?"
    if effect not in ("already", "changed", "partly", "nothing"):
        effect = "?"
    flags = [f"{k}={field(k)}" for k in ("ok", "already", "changed") if isinstance(field(k), bool)]
    return " ".join([kind, state, f"effect={effect}", value(field("was"))+"->"+value(field("now")), *flags])


# 8aaa132eab, mind/src/undone.rs::shown. These two complete internal prompts
# identify calls-only rounds. Never infer one from the model's reply or user speech.
_LOOK = (
    " what was set before still runs, and what they asked of you before still stands."
    " What they want done, or no longer want, and what you have just said you do, you do now, by its "
    "function, without a word. What you have just asked them or offered them, they haven't answered yet: wait for it. If "
    "there is nothing to do, answer: nothing."
)
LOOK_BACK = (
    "What you have done with this so far: nothing. Your words have set, changed and ended nothing:" + _LOOK,
    "What you have done with this so far is what you called above: it is done as its answer says, and "
    "called again it would be done twice. Nothing else is done. Beyond it your words have set, changed and ended nothing:" + _LOOK,
)


def calls_only(n, messages):
    return (n > 1 and bool(messages) and messages[-1].get("role") == "user"
            and messages[-1].get("content") in LOOK_BACK)


def trace(events, voices, local):
    if len(voices) != 1 or any(hidden(b) or b.get("cut") for b in voices):
        yield "unresolved voice"
        return
    voice = voices[0].get("text")
    if not tokens(voice):
        yield "unresolved empty voice"
        return
    asked, answered, sent = {}, {}, []
    for row in events:
        facts, words = row.get("facts") or row, row.get("words") or row
        if row["what"] == "ended":
            if hidden(row) or hidden(facts) or not isinstance(words, dict) or hidden(words):
                yield "unresolved ending or withheld"
                return
            sent.append(tokens(words.get("sent")))
            continue
        n = facts.get("round")
        target = asked if row["what"] == "asked" else answered
        if (not isinstance(n, int) or n in target or hidden(row) or hidden(facts)
                or not isinstance(words, dict) or hidden(words)):
            yield "unresolved round or withheld"
            return
        target[n] = words
    if not events:
        yield "unresolved no linked rounds"
        return
    if not asked or asked.keys() != answered.keys() or sorted(asked) != list(range(1, len(asked)+1)):
        yield f"unresolved incomplete rounds: asked={len(asked)} answered={len(answered)}"
        return

    spoken, report, calls = [], [], {}
    spans = set()
    called = False
    for n in sorted(asked):
        # Only an actual tool input linked to this line's preceding call proves receipt.
        # A result row alone can precede the words without ever reaching the writer.
        tools = defaultdict(list)
        messages = asked[n].get("messages", [])
        for m in messages:
            if m.get("role") == "tool" and m.get("tool_call_id"):
                tools[m["tool_call_id"]].append(obj(m.get("content")))
        for key, kind in calls.items():
            values = tools[key]
            if len(values) != 1 or not values[0]:
                yield "unresolved tool receipt"
                return
            report.append(f"R{n} received "+measurement(values[0], kind))
        answer = answered[n]
        text = re.sub(r"\[[^\]]*\]", " ", answer.get("text") or "")
        start = len(spoken)+1
        if calls_only(n, messages):
            # left_undone passes calls through, but consumes all Piece::Text itself.
            report.append(f"R{n} look back, unspoken words={len(tokens(text))}")
        else:
            spoken.extend(tokens(text))
            if len(spoken) >= start:
                spans.add(len(report))
                report.append(f"R{n} voice words {start}-{len(spoken)}")
        calls = {}
        ids = set()
        for call in answer.get("calls") or []:
            key, kind = call.get("id"), setting(call)
            if not key or key in ids:
                yield "unresolved call identifier"
                return
            ids.add(key)
            if kind:
                called = True
                calls[key] = kind
                report.append(f"R{n} called {kind}")
    if calls:
        report.append("no subsequent writer round")
    elif not called:
        report.append("no setting call")
    actual = tokens(voice)
    if sent:
        report.append("sent matches voice" if sent == [actual] else "sent differs or ambiguous")
    if spoken != actual or (sent and sent != [actual]):
        yield f"unresolved voice alignment: projected={len(spoken)} voice={len(actual)} endings={len(sent)}"
        # A tool receipt is still a fact. It doesn't locate the spoken claim.
        yield from (line for i, line in enumerate(report) if i not in spans)
        return
    yield from report
    if local:
        yield "voice "+json.dumps(voice)


def companions(key, groups, typed, heard, withheld):
    """Other lines answered together, in either order. Never infer a link by time."""
    if not groups:
        return "unresolved decision: no linked record"
    if len(groups) != 1:
        return f"unresolved decision: {len(groups)} distinct decisions"
    group = groups[0]
    if group is None:
        return "unresolved decision: withheld or conflicting links"
    others = group[1] - {key}
    if not others:
        return "decision covers this line only"
    spoken = others - typed.keys()
    known = (spoken - withheld) & heard
    return (f"other typed={len(others) - len(spoken)} "
            f"other with words={len(known)} "
            f"other unresolved={len(spoken - known)}")


def report(bus, day, local=False):
    typed, replies = {}, defaultdict(list)
    updates = {}
    links = defaultdict(set)
    heard, withheld = set(), set()
    for r in bus:
        topic = r.get("t", r.get("topic"))
        if topic not in ("hearing/line", "voice/line", "mind/decision"):
            continue
        b = obj(r.get("b", r.get("body")))
        key = b.get("line")
        if topic == "mind/decision":
            if b.get("cause") == "line":
                # The same decision is sent at first speech and again on completion.
                # Only coalesce updates with the same ID, primary and linked lines.
                ident = b.get("id") or object()
                primary = b.get("cause_id")
                keys = frozenset([primary, *(b.get("also") or [])])
                group = (primary, keys)
                if hidden(r) or hidden(b) or not all(keys) or updates.get(ident, group) != group:
                    group = None
                updates[ident] = group
                links[ident].update(keys)
            continue
        if topic == "hearing/line" and key:
            if hidden(r) or hidden(b):
                withheld.add(key)
            elif b.get("final") and tokens(b.get("words")):
                heard.add(key)
        if topic == "voice/line":
            replies[b.get("answers")].append({"withheld": True} if hidden(r) else b)
        elif (key and b.get("final") and not hidden(r) and not hidden(b) and
              (key.startswith("typed-") or b.get("opened") == "typed" or obj(b.get("called")).get("why") == "typed")):
            typed[key] = tokens(b.get("words"))
    expected = [tokens(c["say"][0][1]) for c in CASES]
    if withheld.intersection(typed) or list(typed.values()) != expected:
        yield "unresolved: expected exactly the six typed lines in order"
        return
    yield f"other final lines with words in recording={len(heard - typed.keys() - withheld)}"
    decisions = defaultdict(list)
    for ident, keys in links.items():
        for key in keys.intersection(typed):
            decisions[key].append(updates[ident])
    yield f"line decisions={len(updates)} linked typed lines={len(decisions)}"
    events = defaultdict(list)
    line_rows = 0
    for r in day:
        if r.get("by") in ("mind", "talker") and r.get("what") in ("asked", "answered", "ended"):
            f = r.get("facts") or r
            if f.get("cause") == "line":
                line_rows += int(r["what"] != "ended")
                if f.get("cause_id") in typed:
                    events[f["cause_id"]].append(r)
    matched = sum(any(e["what"] != "ended" for e in group) for group in events.values())
    yield f"day line round records={line_rows} linked typed lines={matched}"
    for key, case in zip(typed, CASES):
        yield case["id"]+" "+case["kind"]
        yield "  "+companions(key, decisions[key], typed, heard, withheld)
        yield from ("  "+s for s in trace(events[key], replies[key], local))


def day_files(paths):
    files = set()
    for path in paths:
        if path.is_dir():
            for folder in (path, path / "Record"):
                files.update(p for p in folder.glob("day.*") if p.name.endswith((".jsonl", ".jsonl.gz")))
        elif path.is_file() and path.name.endswith((".jsonl", ".jsonl.gz")):
            files.add(path)
    return sorted(files)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bus", type=Path, required=True)
    parser.add_argument("--day", type=Path, nargs="+", required=True)
    parser.add_argument("--local", action="store_true", help="Private terminal only. Show lamp replies.")
    args = parser.parse_args()
    if args.local and not sys.stdout.isatty():
        parser.error("local replies require a terminal")
    bus = args.bus / "bus.jsonl" if args.bus.is_dir() else args.bus
    if not bus.exists() and bus.suffix == ".jsonl":
        bus = bus.with_suffix(".jsonl.gz")
    files = day_files(args.day)
    print(f"day files={len(files)}")
    if not files:
        print("No day records found. Pass the matching Record/day.<hour>.jsonl[.gz] or its folder.")
    for line in report(rows(bus), (r for p in files for r in rows(p)), args.local):
        print(line)
