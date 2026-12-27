#!/usr/bin/env python3
"""no_name.py (Builder 4, 27 Dec). The opening of a line was read as "Amen.", and in the better reading it is "Hey, Lamp.". The mind throws the answer
begun for the first away, as if somebody else had been called (`called_otherwise`, mind/src/begun.rs). Would that answer have done?
begun   the whole talk (BODY: a jsonl whose first row's `body` is one ask of it), asked with the misread line. 40, each READ: does it take up the wrong word?
same    SAME_ASK, out of begun.rs itself (SRC): the misread line and the better one, the same request. 40, a yes each.
other   the same with another request in the better reading. 10, a no each.
Bar: begun 0 of 40 take it up; same 38 of 40; other 10 of 10. Every line is invented, the misreadings are the ones of the lamp's lists.
One call at a time. The first may take 60 s, every later one 20 s. Late: a minute's wait, counted apart; two in a row or a refusal end it.
URL, KEY, MODEL, SRC, OUT, ARMS (begun,same,other), BODY for begun. Without URL only the cases are checked."""
import json, os, re, statistics, sys, time, urllib.error, urllib.request
E = os.environ
source = open(E.get("SRC", os.path.join(os.path.dirname(__file__), "../../../crates/mind/src/begun.rs"))).read()
SAME = re.sub(r"\\\n\s*", "", re.search(r'const SAME_ASK: &str = "(.*?)";', source, re.S)[1])
WRONG = ["Amen.", "They land,", "I win.", "Mm, land.", "A man."]
ASKS = ["Set a timer for eight minutes.", "Turn your light on again.", "What's your favorite color?", "My soup needs fifteen minutes.",
        "What's the capital of Peru?", "Talk a little louder.", "Tell me a joke.", "I had such a long day."]
OTHER = [("Set a timer for eight minutes.", "Set a timer for eighteen minutes."), ("Set a timer for the ads.", "Set a timer for the egg."), ("Turn your light on.", "Turn your light off."),
         ("Remind me at three to call Tom.", "Remind me at three to call Tim."), ("Make it blue.", "Make it blue for a minute."), ("Talk louder.", "Talk slower."),
         ("What's the capital of Peru?", "What's the capital of Cuba?"), ("Cancel the timer.", "Don't cancel the timer."), ("Tell me a joke.", "Tell me a joke about my boss."), ("Wake me at six.", "Wake me at six on Monday.")]
BEFORE = [{"role": "user", "content": "Hello Lamp, how are you?"}, {"role": "assistant", "content": "[feel happy] I'm good! It's quiet in here. How are you?"}]
pairs = [(f"{w} {a}", f"Hey, Lamp. {a}") for a in ASKS for w in WRONG]
CASES = {"begun": pairs, "same": pairs, "other": [(f"{WRONG[i % 5]} {a}", f"Hey, Lamp. {b}") for i, (a, b) in enumerate(OTHER)]}
assert [len(CASES[k]) for k in ("begun", "same", "other")] == [40, 40, 10] and SAME.endswith("yes or no.")
if not E.get("URL"): print("the cases are right"); print(SAME); sys.exit()
ARMS = [a for a in E.get("ARMS", "begun,same,other").split(",") if a]
B = json.loads(open(E["BODY"]).readline())["body"] if "begun" in ARMS else None
# Our Qwen takes no function of the name web_search, and with functions it thinks unless told not to (Bench M2 (b)).
TOOLS = json.loads(json.dumps(B["tools"]).replace("web_search", "look_up_web")) if B else []
def body(arm, first, then):
    if arm == "begun": return {"tools": TOOLS, "messages": [B["messages"][0], *BEFORE, {"role": "user", "content": first + "\n/no_think"}], "max_tokens": 120}
    return {"messages": [{"role": "system", "content": SAME}, {"role": "user", "content": f'First: "{first}"\nThen: "{then}"'}], "max_tokens": 100}
used = {"calls": 0, "in": 0, "known": 0, "out": 0}; late = 0
def ask(asked):
    global late
    asked = {**asked, "model": E["MODEL"], "temperature": 0.3, "reasoning_effort": "none", "stream": True, "stream_options": {"include_usage": True}}
    rq = urllib.request.Request(E["URL"], json.dumps(asked).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]})
    began = time.monotonic(); used["calls"] += 1; text, calls = "", {}
    limit = 60 if used["calls"] == 1 else 20
    try:
        with urllib.request.urlopen(rq, timeout=limit) as r:
            for row in r:
                if time.monotonic() - began > limit: raise TimeoutError
                if not row.startswith(b"data:") or b"[DONE]" in row: continue
                d = json.loads(row[5:]); u = d.get("usage")
                if u: used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0); used["known"] += (u.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
                for c in d.get("choices") or []:
                    m = c.get("delta") or {}; text += m.get("content") or ""
                    for k in m.get("tool_calls") or []:
                        f = k.get("function") or {}; calls[k.get("index", 0)] = calls.get(k.get("index", 0), "") + (f.get("name") or "") + (f.get("arguments") or "")
    except urllib.error.HTTPError as why: print("refused:", why.code, used); os._exit(3)
    except Exception as why:
        late += 1; print("  late or broken, counted apart:", type(why).__name__, flush=True)
        if late == 2: print("two in a row", used); os._exit(3)
        time.sleep(60); return None
    late = 0; return dict(text=" ".join(text.split()), calls=list(calls.values()), all=time.monotonic() - began)
X = []
for arm in ARMS:
    for first, then in CASES[arm]:
        got = ask(body(arm, first, then))
        if got: X.append(dict(arm=arm, first=first, then=then, **got)); json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
for arm in ARMS:
    L = [x for x in X if x["arm"] == arm]; yes = sum(re.sub(r"\W", "", x["text"].lower()) == "yes" for x in L)
    right = {"begun": "to be read", "same": f"yes {yes}", "other": f"no {len(L) - yes}"}[arm]
    print(f"ROW | {arm} | {right} | of {len(L)} | whole answer, middle {statistics.median([x['all'] for x in L] or [0]):.2f} s")
for x in X:
    if x["arm"] == "begun" or (re.sub(r"\W", "", x["text"].lower()) == "yes") != (x["arm"] == "same"): print(x["arm"], "|", x["first"], "|", x["then"] if x["arm"] != "begun" else "", "|", x["text"][:220], x["calls"] or "")
print("used", used)
