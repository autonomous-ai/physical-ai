#!/usr/bin/env python3
"""How often is our Qwen asked in an hour, for what, and how much of it brought nothing? The PM's table (#13331, 8246635975), for any stretch. No model; numbers alone, no word printed.

    python3 -B -I calls_an_hour.py --journal FOLDER [--record FOLDER] --from "YYYY-MM-DD HH:MM" --to "YYYY-MM-DD HH:MM" [--model qwen] [--bus FILE...]
    python3 -B -I calls_an_hour.py --test

FOLDER of the journals: `pai-mind.txt` and `pai-thought.txt`, a line as `journalctl -o short-unix` gives it. FOLDER of the record: `day.*.jsonl`, what the stream keeps of each ask.
Counted from the journals, which name each ask when it's over, and the model that answered it.
An ask belongs to the stretch it was begun in.
- **whole:** answered to its end by our Qwen.
- **given up:** the journal names no model there. It counts for our Qwen where that question was answered by it at least once in the stretch; a question that only another service answers is left out.
  *beside another service:* the same question, as long to the letter, was answered there within 3 s: asked twice for one answer.
FILE: `world/state`, packed or not, either row form. **Minutes with somebody near:** the seconds in which somebody in `people` is `near`, by the eyes; an arm alone isn't one.
What brought nothing, each by a fact of the record or the journal:
- the look: "changed: no". A skill: broken off, "none", or a pick of which nothing was done. Any other: given up. *A thought without an act is shown apart: it isn't wasted by that alone.*
- whose words, where a thing is: `?`. Whether that answer changed anything isn't in either."""
import argparse, base64, collections, glob, gzip, json, os, re, sys, time

ASK = re.compile(r"\]: \S+: an ask( was given up at (\d+) ms(?:, without a word yet)?)?: (.+?), told (\d+) bytes, functions \d+, lines (\d+)(.*)")
ROWS = (("what it sees", "the look"), ("whether a skill fits", "a skill"), ("whose words they are", "whose words"), ("a thought", "the thought"), ("where a thing is", "where a thing is"), ("who a line is for", "who a line is for"))
BESIDE_S = 3.0


def asks(folder):
    """(over at, question, model or None, given up, begun at, letters, tokens told, tokens the server knew) of each ask."""
    for name in ("pai-mind.txt", "pai-thought.txt"):
        path = os.path.join(folder, name)
        if not os.path.exists(path):
            sys.exit(f"no {name} in the journals: no count")
        with open(path, errors="replace") as lines:
            for line in lines:
                m = ASK.search(line)
                if not m:
                    continue
                at, rest = float(line.split(" ", 1)[0]), m[6]
                by, whole = re.search(r"\bby (\S+)", rest), re.search(r"whole at (\d+) ms", rest)
                tokens, known = re.search(r"; (\d+) tokens", rest), re.search(r"(\d+) known from before", rest)
                took = int(m[2] or (whole or [0, 0])[1]) / 1000
                yield at, m[3], by[1] if by else None, bool(m[1]), at - took, (m[4], m[5]), int(tokens[1]) if tokens else 0, int(known[1]) if known else 0


def of_record(folder, start, end):
    """What the look and the skill answered, and which thoughts had an act."""
    asked, told, turned, dropped, did = {}, {}, set(), set(), set()
    paths = glob.glob(os.path.join(folder, "day.*.jsonl"))
    if not paths:
        sys.exit("no day.*.jsonl in the record: no count")
    for path in paths:
        with open(path, errors="replace") as lines:
            for line in lines:
                try:
                    r = json.loads(line)
                except ValueError:
                    continue
                if not isinstance(r, dict) or r.get("at_ms") is None:
                    continue
                name, what, facts = str(r.get("id")), r.get("what"), r.get("facts") or {}
                if r.get("by") == "stream" and what == "asked" and start * 1000 <= r["at_ms"] < end * 1000:
                    asked[name] = r["at_ms"]
                elif r.get("by") == "stream" and what == "answered":
                    told[name] = (facts.get("ended"), str((r.get("words") or {}).get("text") or ""))
                elif what == "turn":
                    turned.add(str(facts.get("cause")))
                    turned.add(re.sub(r"-[a-z]+\d*$", "", name))
                elif what == "did":
                    (dropped if facts.get("outcome") in ("dropped", "refused") else did).add(re.sub(r"-fits-.*$", "-fits", str(facts.get("cause"))))
    looks, skills, thoughts = collections.Counter(), collections.Counter(), collections.Counter()
    for name in asked:
        ended, text = told.get(name, (None, ""))
        if name.endswith("-look"):
            looks["the same" if re.search(r"(?mi)^\W*changed:\s*no\b", text) else "something"] += 1
        elif name.endswith("-fits"):
            none = re.match(r"\W*none\b", text, re.I)
            skills["broken off" if ended != "whole" else "none" if none else "done" if name in did else "a pick nothing was done of"] += 1
        elif re.search(r"-\d+$", name):
            thoughts["with an act" if name in turned else "without an act"] += 1
    return looks, skills, thoughts


def near(files, start, end):
    """(minutes with somebody near, minutes the world was told at all)"""
    there, told = set(), set()
    for name in files:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
            try:
                for line in lines:
                    if "world/state" not in line[:300]:
                        continue
                    try:
                        r = json.loads(line)
                        at, body = (r["at"], r["b"]) if "b" in r else (r["header"]["at_unix_ms"], json.loads(base64.b64decode(r["payload_b64"])))
                    except (ValueError, KeyError):
                        continue
                    second = int(at // 1000)
                    if start <= second < end:
                        told.add(second)
                        if any(p.get("near") for p in body.get("people") or []):
                            there.add(second)
            except EOFError:
                pass
    if not told:
        sys.exit("no world/state in that stretch: no count")
    return len(there) / 60, len(told) / 60


def table(journal, record, start, end, model, out=print, bus=()):
    every = list(asks(journal))
    here = [a for a in every if start <= a[4] < end]
    ours = {q for _, q, by, *_ in here if by and model in by.lower()}
    if not here:
        sys.exit("no ask in that stretch: no count")
    elsewhere = collections.defaultdict(list)
    for at, q, by, up, begun, size, _, _ in here:
        if by and model not in by.lower():
            elsewhere[q, size].append(begun)
    n, up, twice, tokens, known = (collections.Counter() for _ in range(5))
    for at, q, by, gone, begun, size, told, before in here:
        if by and model in by.lower():
            n[q] += 1
            tokens[q] += told
            known[q] += before
        elif gone and q in ours:
            n[q] += 1
            up[q] += 1
            twice[q] += any(abs(begun - other) < BESIDE_S for other in elsewhere[q, size])
    looks, skills, thoughts = of_record(record, start, end) if record else ({}, {}, {})
    hours, named = (end - start) / 3600, dict(ROWS)
    rest = [q for q in n if q not in named]
    out(f"{(end - start) / 60:.0f} minutes; numbers as they are, not made into an hour" if abs(hours - 1) > 0.02 else "one hour")
    if bus:
        out("somebody near for {:.1f} of the {:.0f} minutes the world was told".format(*near(bus, start, end)))
    out("\n| the question | calls | brought nothing | why | read, tokens each | of these known already |\n|---|---:|---:|---|---:|---:|")
    total = nothing = 0

    def row(name, qs, lost, why):
        nonlocal total, nothing
        calls, whole = sum(n[q] for q in qs), sum(n[q] - up[q] for q in qs)
        total, nothing = total + calls, nothing + (lost or 0)
        read, knew = sum(tokens[q] for q in qs), sum(known[q] for q in qs)
        out(f"| {name} | {calls} | {'?' if lost is None else lost} | {why} | {round(read / whole) if whole else '-'} | {f'{100 * knew / read:.0f} %' if read else '-'} |")
    for q, name in ROWS:
        lost, why = up[q], f"{up[q]} given up" + (f", {twice[q]} of them beside another service" if twice[q] else "")
        if q == "what it sees" and looks:
            lost, why = looks["the same"], f'"changed: no", of {sum(looks.values())} in the record'
        elif q == "whether a skill fits" and skills:
            lost = sum(v for k, v in skills.items() if k != "done")
            why = ", ".join(f"{skills[k]} {k}" for k in ("broken off", "none", "a pick nothing was done of", "done"))
        elif q == "a thought" and thoughts:
            why += f"; *{thoughts['without an act']} of {sum(thoughts.values())} without an act*"
        elif q in ("whose words they are", "where a thing is") and not lost:
            lost, why = None, "not in the record"
        row(name, [q], lost, why)
    row("others: " + ", ".join(sorted(rest)), rest, sum(up[q] for q in rest), f"{sum(up[q] for q in rest)} given up")
    out(f"| **all** | **{total}** | **at least {nothing}** | {sum(up.values())} given up, where the journal names no model | | |")
    other = collections.Counter(by for _, _, by, *_ in here if by and model not in by.lower())
    out("\nasked of other services in the same time: " + (", ".join(f"{k} {v}" for k, v in other.most_common()) or "none"))
    return total, nothing, dict(n), dict(up), dict(twice)


def test():
    import tempfile
    line = "{} lamp pai-x[1]: pai-x: an ask{}: {}, told {} bytes, functions 0, lines {}{}\n"
    whole = "; 100 tokens, 40 known from before, 2 in the answer; headers at 5 ms, begun at 5 ms, whole at 500 ms; by {} (x)"
    with tempfile.TemporaryDirectory() as d:
        with open(d + "/pai-mind.txt", "w") as f:
            f.write(line.format(1010.0, "", "who a line is for", 9, 7, whole.format("deepseek-flash")))
            f.write(line.format(1010.1, " was given up at 600 ms", "who a line is for", 9, 7, "; first piece at 6 ms"))
            f.write(line.format(1020.0, " was given up at 600 ms, without a word yet", "who a line is for", 9, 8, ""))
            f.write(line.format(1021.0, "", "who a line is for", 9, 8, whole.format("qwen/qwen4-35b-a3b")))
            f.write(line.format(1022.0, " was given up at 600 ms", "the talk", 9, 8, ""))
            f.write(line.format(1023.0, "", "whether they have finished, afresh", 9, 8, whole.format("deepseek-flash")))
            f.write(line.format(5000.0, "", "whose words they are", 9, 8, whole.format("qwen/qwen4-35b-a3b")))
            f.write("1024.0 lamp pai-x[1]: pai-x: an ask of nothing\n")
        with open(d + "/pai-thought.txt", "w") as f:
            for i in range(3):
                f.write(line.format(1030.0 + i, "", "what it sees", 9, 7, whole.format("qwen/qwen4-35b-a3b")))
            f.write(line.format(1040.0, "", "a thought", 9, 7, whole.format("qwen/qwen4-35b-a3b")))
        with open(d + "/day.1.jsonl", "w") as f:
            say = lambda i, what, facts, text="", at=1030_000, by="stream": f.write(json.dumps({"id": i, "by": by, "what": what, "at_ms": at, "facts": facts, "words": {"text": text}}) + "\n")
            for i, text in ((1, "changed: no\nthing:"), (2, "changed: yes\nthing: a cup, no change"), (3, "seen: nothing changed: no")):
                say(f"a-{i}-look", "asked", {}), say(f"a-{i}-look", "answered", {"ended": "whole"}, text)
            for i, ended, text in ((1, "whole", "none: x"), (2, "over_it_happened", ""), (3, "whole", "stuffy-air: x"), (4, "whole", "music: x")):
                say(f"a-{i}-fits", "asked", {}), say(f"a-{i}-fits", "answered", {"ended": ended}, text)
            say("s", "did", {"cause": "a-3-fits-0", "outcome": "dropped"}, by="act"), say("t", "did", {"cause": "a-4-fits-0-again-1", "outcome": "did"}, by="act")
            say("a-7", "asked", {}), say("a-8", "asked", {}), say("a-8-m1", "turn", {"cause": "x"}, by="act"), say("a-9", "asked", {}, at=9_000_000)
            f.write("half a li")
        looks, skills, thoughts = of_record(d, 1000, 2000)
        assert looks == {"the same": 1, "something": 2}, looks
        assert skills == {"none": 1, "broken off": 1, "a pick nothing was done of": 1, "done": 1}, skills
        assert thoughts == {"without an act": 1, "with an act": 1}, thoughts
        said = []
        total, nothing, n, up, twice = table(d, d, 1000, 2000, "qwen", said.append)
        assert n == {"who a line is for": 3, "what it sees": 3, "a thought": 1} and up == {"who a line is for": 2} and twice["who a line is for"] == 1, (n, up, twice)
        assert total == 7 and nothing == 1 + 3 + 2, (total, nothing)
        assert any("deepseek-flash 2" in x for x in said) and not any("cup" in x for x in said), said
        with open(d + "/bus.jsonl", "w") as f:
            for i in range(120):
                body = {"people": [{"near": i < 30}, {}]}
                f.write(json.dumps({"t": "world/state", "at": 1000_000 + i * 1000, "b": body} if i % 2 else {"header": {"topic": "world/state", "at_unix_ms": 1000_000 + i * 1000}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}) + "\n")
            f.write('{"t": "voice/line", "at": 1000000, "b": {}}\n{"t": "world/st')
        assert near([d + "/bus.jsonl"], 1000, 2000) == (0.5, 2.0)
        said.clear()
        table(d, d, 1000, 2000, "qwen", said.append, [d + "/bus.jsonl"])
        assert any("near for 0.5 of the 2" in x for x in said), said
        assert table(d, None, 1000, 2000, "qwen", said.append)[1] == 2
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        sys.exit(test())
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--journal", required=True), p.add_argument("--record"), p.add_argument("--from", dest="a", required=True), p.add_argument("--to", dest="b", required=True), p.add_argument("--model", default="qwen"), p.add_argument("--bus", nargs="+", default=[])
    o = p.parse_args()
    a, b = (time.mktime(time.strptime(x, "%Y-%m-%d %H:%M")) for x in (o.a, o.b))
    table(o.journal, o.record, a, b, o.model.lower(), bus=o.bus)
