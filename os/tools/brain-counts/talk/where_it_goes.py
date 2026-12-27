#!/usr/bin/env python3
"""where_it_goes.py (Look-up, 27 Dec, written before any run). "How long is the day in Oslo in June?" went to the web on the lamp: ten seconds
of nothing for a thing it knew. Forty invented questions with where each belongs (where_it_goes.json): 18 to itself, 16 to the web, 6 to another function or to what stands before it.
now    the texts as built     field   the function says also what it isn't for     letter   the opening says it, the function as built
Right: itself and "-": no search on the web, and an answer in words | web: a search | a function's name: that one is called, and no search.
Bars: 38 of 40, none of the 16 for the web answered from the head, first words of what it knows as quick as today. The smallest text that meets them goes in.
At most 120 calls, one at a time; the first may take 60 s, later ones 20; two failures in a row or a refusal end it. A 40-call half: SIDES=now,field.
URL, KEY, MODEL (deepseek-flash; on our Qwen its name, and SUFFIX=$'\\n/no_think'), BODY (a jsonl whose first row's `body` is one ask of the talk, its functions with it), DAY (a text file), SRC (mind/src/search.rs), OUT.
Invented questions. Read by eye: what it says from its head must also be true."""
import json, os, re, sys, time, urllib.error, urllib.request
E = os.environ; HERE = os.path.dirname(os.path.abspath(__file__)); b = json.loads(open(E["BODY"]).readline())["body"]; SYS = b["messages"][0]["content"]
if E.get("DAY"): SYS += "\n\n" + open(E["DAY"]).read()
SRC = re.sub(r"\\\n\s*", "", open(E["SRC"]).read()).replace('\\"', '"'); NAME = "look_up_on_the_web"  # The Qwen server keeps `web_search` for itself.
FIRST = "Look something up on the web that you cannot know yourself: the weather, today's news, a score, opening hours, a price, who holds an office."; assert FIRST in SRC
FIELD = FIRST + " What has long been so you know yourself, and say at once: how far a place is, who wrote a book, what an animal eats."
LEAD = "What goes on out in the world, like the weather, a price or who is president, you look up"; LETTER = "What has long been so you know, and just say. " + LEAD
TOOLS = json.loads(json.dumps(b["tools"]).replace('"web_search"', json.dumps(NAME))); have = {t["function"]["name"] for t in TOOLS}; assert NAME in have and LEAD in SYS
def tools(side):
    T = json.loads(json.dumps(TOOLS)); f = next(t for t in T if t["function"]["name"] == NAME)["function"]; d = f["description"]; assert FIRST in d
    f["description"] = d.replace(FIRST, FIELD) if side == "field" else d; return T
# No day in it: at 15:3x the ask was of the 26th and the exchange of the 27th, and half the answers spent their words on that.
BEFORE = [{"role": "user", "content": "Good afternoon."}, {"role": "assistant", "content": "Hey, good afternoon."}]
used = {"calls": 0, "in": 0, "out": 0, "failed": 0}; row = 0
def ask(side, line):
    global row
    system = SYS.replace(LEAD, LETTER) if side == "letter" else SYS
    body = {**{k: v for k, v in b.items() if k not in ("stream", "stream_options")}, "model": E.get("MODEL", "deepseek-flash"), "tools": tools(side), "max_tokens": 800, "messages": [{"role": "system", "content": system}] + BEFORE + [{"role": "user", "content": line + E.get("SUFFIX", "")}]}
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]}); used["calls"] += 1; t = time.time()
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 20) as r: got = json.load(r)
    except urllib.error.HTTPError as why: sys.exit(f"refused: {why.code}")
    except Exception as why:
        used["failed"] += 1; row += 1; print("  left out:", type(why).__name__)
        if row == 2: sys.exit("two in a row")
        time.sleep(float(E.get("REST", "60"))); return None
    row = 0; u = got.get("usage") or {}; used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0); m = got["choices"][0]["message"]; end = got["choices"][0].get("finish_reason")
    return " ".join((m.get("content") or "").split()), [c["function"]["name"] for c in m.get("tool_calls") or []], time.time() - t, end
def right(home, said, calls):
    if home == "web": return NAME in calls
    if NAME in calls: return False
    return bool(said) if home in ("itself", "-") else home in calls or home not in have
X = []; S = E.get("SIDES", "now,field,letter").split(",")
for line, home, why in json.load(open(HERE + "/where_it_goes.json")):
    for side in S:
        a = ask(side, line)
        if a: X.append(dict(side=side, line=line, home=home, said=a[0], calls=a[1], s=round(a[2], 2), end=a[3], right=right(home, a[0], a[1])))
json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
for side in S:
    L = [x for x in X if x["side"] == side]; of = lambda *h: [x for x in L if x["home"] in h]; other = [x for x in L if x["home"] not in ("itself", "web")]; T = sorted(x["s"] for x in of("itself") if NAME not in x["calls"])
    print(f"ROW | {side} | right {sum(x['right'] for x in L)} of {len(L)} | itself {sum(x['right'] for x in of('itself'))} of {len(of('itself'))}, sent to the web {sum(NAME in x['calls'] for x in of('itself'))} | web {sum(x['right'] for x in of('web'))} of {len(of('web'))} | others {sum(x['right'] for x in other)} of {len(other)} | nothing said and nothing called {sum(not x['said'] and not x['calls'] for x in L)} | s to answer what it knows, middle {T[len(T) // 2] if T else '-'}")
print("not offered in BODY:", sorted({"the_calendar", "the_time", "recall", "see"} - have))
for x in sorted(X, key=lambda x: (x["right"], x["home"])): print("  ", "ok   " if x["right"] else "WRONG", x["side"], x["home"], "|", x["line"][:58], "|", x["calls"], "|", x["said"][:220], "" if x["said"] or x["calls"] else f"(NOTHING, ended by {x['end']})")
print("used", used)
