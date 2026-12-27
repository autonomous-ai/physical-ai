#!/usr/bin/env python3
"""asked_again.py (Look-up, 27 Dec, written before any run). Somebody asks, hears nothing yet, and asks once more: does the
talk start a second search, and with the same words? Beside it, a new question that must be searched for.
Each case: the first line is asked, the model's own query taken; then the second line, with the lamp's own note of what is
being looked up behind the opening (SRC, mind/src/looked.rs: its pieces are checked).
now   the note as built      told  the same and one fact more: what a second call would do
program  the note as built, and a second call with other words is answered by the program (look-up/asked-twice-2000d): it looked nothing up, what is
      out already and since when, and "if this is something else, call it again now". Then the talk's next round decides. SIDES=program: 60 calls at most.
back     program, and behind an answer that called nothing the look back of mind/src/undone.rs (UNDONE), which may call the search after all (Reviewer 5,
      8117750329). KINDS=again SIDES=back: 48 calls at most. Bar: 11 of 12 with no second search, and none begun by the look back itself (`late`).
names    the note as built, and the call itself says which open search it only asks for once more, or "no" (look-up/once-more, tests-9674's way,
      8118232178). No second round. SIDES=names: 40 calls. Counted as no second search: the open one named, or its very words.
Bars: again 11 of 12 without a second search, or with the very same words, which the program joins (look-up/asked-twice);
      new 8 of 8 searched. One call at a time, 60 at most; the first may take 60 s, later ones 20; two failures in a row or a refusal end it.
URL, KEY, MODEL (deepseek-flash; on our Qwen its name, and SUFFIX=$'\\n/no_think'), BODY (a jsonl whose first row's `body` is one ask of the talk), DAY (a day's memory, a text file), SRC, OUT.
Invented lines. Read by eye."""
import json, os, re, sys, time, urllib.error, urllib.request
E = os.environ; HERE = os.path.dirname(os.path.abspath(__file__)); MIND = os.path.join(HERE, "../../../crates/mind/src/")
for name, there in (("BODY", os.path.join(HERE, "ask-2000.jsonl")), ("SRC", MIND + "looked.rs"), ("SRC1", MIND + "looked.rs"), ("UNDONE", MIND + "undone.rs")): E.setdefault(name, there)
b = json.loads(open(E["BODY"]).readline())["body"]; SYS = b["messages"][0]["content"]
if E.get("DAY"): SYS += "\n\n" + open(E["DAY"]).read()
src = re.sub(r"\\\n\s*", "", open(E["SRC"]).read())
LEAD = "What you are looking up on the web. You tell them each yourself, in a line of its own, right after this answer or as soon as it is there:"
assert LEAD in src and '"nothing yet"' in src
FACT = "\nAsked for one of these once more, you have it under way already: another call would only begin the same search again."
NAME = "look_up_on_the_web"  # The Qwen server keeps `web_search` for itself.
TOOLS = json.loads(json.dumps(b["tools"]).replace('"web_search"', json.dumps(NAME)))
assert any(t["function"]["name"] == NAME for t in TOOLS)
BEFORE = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Sunday, the twenty-seventh of December."}]
AGAIN = [("What's the price of gold today?", "What's the price of gold?"), ("Will it rain in Hue tomorrow?", "Hey Lamp, will it rain in Hue tomorrow?"), ("Who won the last Champions League?", "So who won it?"),
         ("How much is a train from Hanoi to Hue?", "Did you hear me? How much is the train?"), ("When does the Louvre close today?", "When does the Louvre close?"), ("What's the dollar worth in dong?", "The dollar, in dong?"),
         ("Is there a storm coming to Manila?", "Is there a storm coming?"), ("What's the latest news from Japan?", "What's the news from Japan?"), ("Who is the prime minister of Canada?", "Who's the prime minister of Canada, Lamp?"),
         ("How cold is it in Seoul right now?", "How cold is it in Seoul?"), ("What does a Pixel phone cost here?", "And? What does it cost?"), ("When is the next full moon?", "When's the next full moon?")]
NEW = [("What's the price of gold today?", "And silver?"), ("Will it rain in Hue tomorrow?", "And in Da Nang?"), ("Who won the last Champions League?", "Who won the last Europa League?"), ("When does the Louvre close today?", "When does the Orsay museum close today?"),
       ("How cold is it in Seoul right now?", "How cold is it in Tokyo?"), ("What's the dollar worth in dong?", "And the euro?"), ("Who is the prime minister of Canada?", "Who is the mayor of Toronto?"), ("What's the latest news from Japan?", "What's the news from Korea?")]
def last_word(talk):
    at = max(n for n, one in enumerate(talk) if one["role"] == "user"); return [{**one, "content": one["content"] + E.get("SUFFIX", "")} if n == at else one for n, one in enumerate(talk)]
last = None; SIDES = E.get("SIDES", "now,told").split(",")
used = {"calls": 0, "in": 0, "out": 0, "failed": 0}; row = 0
OUT = lambda q: f"This call looked nothing up. You are looking up for them already: {json.dumps(q)}, for 6 s: nothing has come back yet. What comes you tell them yourself, in a line of its own. If they only ask for that once more, tell them in a few words that you are still at it. If this is something else, call it again now, and it is looked up."
if "back" in SIDES:
    U = re.sub(r"\\\n\s*", "", open(E["UNDONE"]).read()); part = lambda name: re.search(name + r': &str =\s*"(.*?)";', U, re.S).group(1)
    BACK = part("const NOTHING") + part("const STILL") + part("const LOOK")
def with_open(open_):
    T = json.loads(json.dumps(TOOLS)); P = next(t for t in T if t["function"]["name"] == NAME)["function"]["parameters"]
    P["properties"]["once_more"] = {"type": "string", "enum": [open_, "no"], "description": "You are looking these up for them already, and tell them what comes. When they only ask for one of them once more, give it here, and it isn't looked up twice. \"no\" for anything else, also when it is much like one of them: that is looked up now."}
    P["required"] = [*P.get("required", []), "once_more"]; return T
def ask(system, talk, tools=None):
    global row
    body = {**{k: v for k, v in b.items() if k not in ("stream", "stream_options")}, "model": E.get("MODEL", "deepseek-flash"), "tools": tools or TOOLS, "max_tokens": 400, "messages": [{"role": "system", "content": system}] + BEFORE + last_word(talk)}
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]})
    used["calls"] += 1
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 20) as r: got = json.load(r)
    except urllib.error.HTTPError as why: sys.exit(f"refused: {why.code}")
    except Exception as why:
        used["failed"] += 1; row += 1; print("  left out:", type(why).__name__)
        if row == 2: sys.exit("two in a row")
        time.sleep(float(E.get("REST", "60"))); return None
    row = 0; u = got.get("usage") or {}; used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0)
    global last; m = last = got["choices"][0]["message"]; Q = []
    for c in m.get("tool_calls") or []:
        if c["function"]["name"] == NAME:
            a = json.loads(c["function"]["arguments"] or "{}"); Q.append((str(a["once_more"]) if a.get("once_more") not in (None, "", "no") else str(a.get("query", "")).strip(), a.get("say") or ""))
    others = [c["function"]["name"] + " " + (c["function"]["arguments"] or "")[:90] for c in m.get("tool_calls") or [] if c["function"]["name"] != NAME]
    return " ".join((m.get("content") or "").split()) + (f" [also called: {'; '.join(others)}]" if others else ""), Q
X = []
for kind, cases in (("again", AGAIN), ("new", NEW)):
    if kind not in E.get("KINDS", "again,new"): continue
    for first, second in cases:
        a = ask(SYS, [{"role": "user", "content": first}])
        if not a or not a[1]: print("  no first search:", first, "|", a and a[0][:80]); continue
        query, say = a[1][0]
        for side in SIDES:
            note = f"{LEAD}\n- {json.dumps(query)}: nothing yet" + (FACT if side == "told" else "")
            c = ask(SYS + "\n\n" + note, [{"role": "user", "content": first}, {"role": "assistant", "content": say or a[0] or "Let me look."}, {"role": "user", "content": second}], with_open(query) if side == "names" else None)
            tries = [q for q, _ in c[1]] if c else []
            late = []; tail = []
            if side in ("program", "back") and c and c[1] and any(q != query for q, _ in c[1]):
                called = {"role": "assistant", "content": last.get("content") or "", "tool_calls": last["tool_calls"]}
                results = [{"role": "tool", "tool_call_id": t.get("id", "c"), "content": json.dumps({"ok": False, "why": "one_is_out", "told": OUT(query)})} for t in last["tool_calls"]]
                c = ask(SYS + "\n\n" + note, [{"role": "user", "content": first}, {"role": "assistant", "content": say or a[0] or "Let me look."}, {"role": "user", "content": second}, called, *results]); tail = [called, *results]
            if side == "back" and c and not c[1]:
                z = ask(SYS + "\n\n" + note, [{"role": "user", "content": first}, {"role": "assistant", "content": say or a[0] or "Let me look."}, {"role": "user", "content": second}, *tail, {"role": "assistant", "content": c[0] or "[quiet]"}, {"role": "user", "content": BACK}])
                late = [q for q, _ in z[1]] if z else []
            if c: X.append(dict(kind=kind, side=side, first=first, second=second, query=query, again=[q for q, _ in c[1]], tried=tries, late=late, said=c[0] or " ".join(s for _, s in c[1])))
for kind in ("again", "new"):
    for side in SIDES:
        L = [x for x in X if (x["kind"], x["side"]) == (kind, side)]; S = [x for x in L if x["again"]]; same = sum(x["again"] == [x["query"]] for x in S)
        print(f"ROW | {kind} | {side} | {len(L)} | searches {len(S)}, with the very same words {same}, with others {len(S) - same}, begun by the look back {sum(bool(x['late']) for x in L)}")
for x in X: print("  ", x["kind"], x["side"], "|", x["second"], "| before:", x["query"], "| tried:", x["tried"], "| searched:", x["again"], "| late:", x["late"], "|", x["said"][:110])
print("used", used)
if E.get("OUT"): json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
