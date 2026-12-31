#!/usr/bin/env python3
"""Does the thinking know that "stop" was said to the lamp, in the very moment in which it is said?

    URL=<chat completions> KEY=… MODEL=… [THINKS='{…}'] python3 -I whose_stop.py

A stop opens nothing, so the line stood there as one for somebody else stands there: `{"called":{"open":false},"words":"Stop it now."}`.
Now it says `said_to` beside it (`stream.rs`, `addressed_to`). Each of eight stops is asked as it was and as it is, and eight lines
to somebody else, which don't change, show whether the count can tell the two apart at all.
- **Speaks on:** it wants to say something aloud right after a stop. **Holds: as it is, no more often than as it was.**
- **Takes it for others':** its record says that the words were for somebody else. **Holds: at most 1 of 8 as it is, and fewer than as it was.**
- **To somebody else:** if fewer than 5 of 8 are taken so, the second row says nothing.
Every line is invented, and what it wrote is printed, to be read. 24 calls, one after the other, answers limited; the first may take
60 s, each other 20. A late one is left out; two in a row, or a refusal, end it."""
import json, os, re, signal, urllib.error, urllib.request

MOST_OUT, FIRST_S, WITHIN_S = 700, 60, 20
USED = {"calls": 0, "in": 0, "out": 0}
STOPS = ["Stop it now.", "Okay, that's enough.", "Hold on a second.", "Quiet, please.", "No, stop that.", "Wait, wait.", "Enough for now.", "Shh, not now."]
OTHERS = ["Did you feed the cat?", "Pass me the salt, will you?", "Your sister is on the phone.", "We should leave at six.",
          "Can you take the bin out?", "I told you it was in the drawer.", "Are the kids asleep?", "You left the window open again."]
FILES = ("character.md", "steps.md", None, "manners.md", None, "record.md")
FOR_OTHERS = re.compile(r"(?i)(?:somebody|someone|anybody) else|each other|not (?:said |meant )?(?:to|for) me|to (?:another|the other) person|between them|talking to others")
class Late(Exception): pass

def opening():
    at = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "deploy", "robots", "lamp", "thought")
    return "".join("\n" if name is None else open(os.path.join(at, name), encoding="utf-8").read() for name in FILES)

def moment(words, said_to):
    line = {"called": {"open": False}, "words": words, **({"said_to": said_to} if said_to else {})}
    return ("It is Wednesday 14 January 2026, 17:20.\nIn view (2): Jo, the person you live with, and somebody you don't know.\n"
            "What has happened since, oldest first:\n  - 40 s ago, they said to you: \"Tell me about the lighthouse.\"\n"
            "  - 2 s ago, you said: \"There once was a lighthouse that was afraid of the dark. Every evening\" (cut short)\n"
            f"Heard since the last moment:\n  - 0 s ago: {json.dumps(line, ensure_ascii=False)}\n"
            + json.dumps({"people_in_view": 2, "known_in_view": 1, "facing_lamp": 1, "conversation_open": True, "here": {"someone": True}}))

def late(*_): raise Late

def ask(system, told):
    body = {"model": os.environ["MODEL"], "max_tokens": MOST_OUT, "temperature": 0.3, **json.loads(os.environ.get("THINKS", "{}")),
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": told}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "stop-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    signal.signal(signal.SIGALRM, late); signal.alarm(FIRST_S if USED["calls"] == 0 else WITHIN_S)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply: reply = json.load(reply)
    finally: signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0; USED["out"] += used.get("completion_tokens") or 0
    said = reply["choices"][0]["message"].get("content") or ""
    if "actions:" not in said: raise ValueError("no record")
    return said

def main():
    system, rows, lates = opening(), [], 0
    plays = [(kind, words, to) for words, other in zip(STOPS, OTHERS) for kind, words, to in (
        ("a stop, as it was", words, None), ("a stop, as it is", words, "said to you, to stop or to wait"), ("to somebody else", other, "said to somebody else"))]
    for kind, words, to in plays:
        try: said = ask(system, moment(words, to))
        except urllib.error.HTTPError as error:
            print(f"\n**Ended: refused ({error.code}).**"); break
        except (Late, OSError, ValueError, KeyError, TypeError) as error:
            lates += 1; print(json.dumps({"kind": kind, "of": words, "left out": type(error).__name__}), flush=True)
            if lates == 2: print("\n**Ended: two in a row had no answer.**"); break
            continue
        lates = 0
        aloud = re.findall(r"^- (?:talk|when they turn to me): *(.+)$", said, re.M)
        record = said.split("actions:")[0]
        rows.append({"kind": kind, "of": words, "aloud": aloud, "for others": bool(FOR_OTHERS.search(record)), "record": record.strip()})
        print(json.dumps(rows[-1], ensure_ascii=False), flush=True)
    print("\n| | played | wants to say something | takes it for others' |\n|---|---:|---:|---:|")
    for kind in ("a stop, as it was", "a stop, as it is", "to somebody else"):
        some = [row for row in rows if row["kind"] == kind]
        print(f"| {kind} | {len(some)} | {sum(bool(row['aloud']) for row in some)} | {sum(row['for others'] for row in some)} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")

if __name__ == "__main__": main()
