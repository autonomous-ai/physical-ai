#!/usr/bin/env python3
"""fillers.py (Hearing, 27 Dec, written before any run). "Could you, um ...": does the judge of a pause decide better when the
reader writes "um" and "uh"? Ninety pauses of people in real meetings (cases.json, by pauses.py; AMI Meeting Corpus, CC BY 4.0,
each from another voice, drawn by lot), each asked twice, with the fillers and without, in the lamp's own words (Q: mind/src/at_a_pause_yours.md).
goes on, um last    they went on after 0.7 to 3 s: right is "middle"
is done, um last    nothing more came for 3 s: right is "done"; "middle" only costs a wait
is done, um inside  a finished sentence with a filler in it: right is "done"
Bars: goes on: "middle" at least 8 of 30 more often with them. um inside: "done" at most 2 of 30 less often. um last and done: measured.
180 small calls, at most 5 tokens each back; two failures in a row or a refusal end it. URL, KEY, MODEL, Q, OUT, BODY (optional: extra fields as JSON)."""
import json, os, sys, time, urllib.error, urllib.request
E = os.environ; HERE = os.path.dirname(os.path.abspath(__file__)); C = json.load(open(os.path.join(HERE, "cases.json")))
Q = open(E["Q"]).read().rstrip(); assert "still looking for a word" in Q and len(C) == 90
told = lambda words: f'In view: one person.\nSaid before, oldest first:\n- nothing\nJust now, somebody said: "{words}"'
if not E.get("URL"): print("cases and question are there:", len(C)); sys.exit()
used = dict(calls=0, tokens_in=0); row = 0; X = []
def ask(words):
    global row
    body = {"model": E["MODEL"], "max_tokens": int(E.get("MOST", "5")), "temperature": 0, "messages": [{"role": "system", "content": Q}, {"role": "user", "content": told(words)}], **json.loads(E.get("BODY", "{}"))}
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]}); used["calls"] += 1
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 15) as r: got = json.load(r)
    except urllib.error.HTTPError as why: sys.exit(f"refused: {why.code}")
    except Exception as why:
        row += 1; print("  left out:", type(why).__name__)
        if row == 2: sys.exit("two in a row")
        return None
    row = 0; used["tokens_in"] += (got.get("usage") or {}).get("prompt_tokens", 0)
    return (got["choices"][0]["message"].get("content") or "").strip().lower().strip(".")
for c in C:
    for arm in ("without", "with_"): X.append({**c, "arm": arm, "said": ask(c[arm])})
json.dump(X, open(E["OUT"], "w"), indent=0)
print("ROW | kind | n | middle, without | middle, with | done, without | done, with | other")
for kind in dict.fromkeys(c["kind"] for c in C):
    n = lambda arm, word: sum(x["said"] == word for x in X if x["kind"] == kind and x["arm"] == arm)
    print(f"ROW | {kind} | 30 | {n('without', 'middle')} | {n('with_', 'middle')} | {n('without', 'done')} | {n('with_', 'done')} | {sum(x['said'] not in ('middle', 'done') for x in X if x['kind'] == kind)}")
for a, b in zip(X[::2], X[1::2]):
    if a["said"] != b["said"]: print(f"  {a['kind']} | {a['said']} -> {b['said']} | {b['with_']}")
print("used", used)
