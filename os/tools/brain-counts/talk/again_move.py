#!/usr/bin/env python3
"""again_move.py (Hearing, 27 Dec, written before any run). The lamp dances and says "Ta-da!", and somebody says "Again!". Does it
dance again, or say "Ta-da!" once more? The talk has the last exchange as messages: its words, and beside them what it called, but
only of what lasts, a light or a timer (undone::lasts). That it moved stands in the list of its deeds alone.
now   as today: the words beside each other, the move in the list
call  the same, and the move beside its words too, as its lights and timers are
Twelve times "Again!" after a move; six times after words alone, where the words are wanted; eight lines after a move that want
something else.
Bars: call: the same move 10 of 12 and its old words on at most one of them; after words 5 of 6 get the words; the move once more on
      at most one of the eight. If now has 10 of 12 already, nothing is to be built.
      One call at a time, 52 in all; two failures in a row or a refusal end it.
URL, KEY, MODEL, BODY (a jsonl whose first row's `body` is one ask of the talk, with `act` in it), SRC (mind/src/say_again.rs), OUT.
A count without URL checks the cases alone; with BODY also that the moves are there."""
import json, os, re, sys, urllib.error, urllib.request
E = os.environ
src = re.sub(r"\\\n\s*", "", open(E["SRC"]).read())
AGAIN = "say_again"
TOOL = {"type": "function", "function": {"name": AGAIN, "description": json.loads('"' + re.search(r'"description": "((?:[^"\\]|\\.)*)"', src)[1] + '"'), "parameters": {"type": "object", "properties": {}}}}
WAYS = ["Again!", "Do that again!", "Once more, please!", "Ha! One more time."]
# What they asked for, words that a move is known by, and what it said.
MOVES = [("Do a little dance for me!", ("dance", "wiggle", "groove", "sway"), "Ta-da!"), ("Can you nod for me?", ("nod",), "Like this!"), ("Show me how you stretch.", ("stretch",), "Ahh, that's good.")]
WORDS = [("Tell me a joke.", "Why did the lamp go to school? To get a little brighter."), ("How far is the moon?", "About three hundred and eighty-four thousand kilometres."), ("What rhymes with orange?", "Nothing really does. Door hinge comes close.")]
OTHER = ["Thanks!", "That was lovely.", "What time is it?", "Who taught you that?", "Okay, enough.", "Now tell me a joke.", "My sister would love that.", "How far is the moon?"]
CASES = [("move", m, w) for m in MOVES for w in WAYS] + [("words", m, w) for m in WORDS for w in ("Again!", "Once more, please.")] + [("other", MOVES[i % 3], w) for i, w in enumerate(OTHER)]
assert [sum(k == kind for k, *_ in CASES) for kind in ("move", "words", "other")] == [12, 6, 8]
if not E.get("BODY"): print("cases are right:", len(CASES)); sys.exit()
b = json.loads(open(E["BODY"]).readline())["body"]; SYS = b["messages"][0]["content"]
act = next((t["function"] for t in b["tools"] if t["function"]["name"] == "act"), None) or sys.exit("no `act` in this ask of the talk: take another")
names = act["parameters"]["properties"]["name"].get("enum") or re.findall(r"\b[a-z]+(?:_[a-z]+)*\b", json.dumps(act))
def move_of(words): return next((n for w in words for n in names if n == w), None) or next((n for w in words for n in names if w in n), None)
NAMED = {asked: move_of(words) or sys.exit("no such move: " + "/".join(words)) for asked, words, _ in MOVES}
TOOLS = [t for t in b["tools"] if t["function"]["name"] != AGAIN] + [TOOL]
print("the moves here:", NAMED)
if not E.get("URL"): sys.exit()
used = {"calls": 0, "in": 0, "out": 0}; row = 0
def ask(talk):
    global row
    body = {**{k: v for k, v in b.items() if k not in ("stream", "stream_options")}, "model": E.get("MODEL", b.get("model")), "max_tokens": 300, "tools": TOOLS, "messages": [{"role": "system", "content": SYS}] + talk}
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]})
    used["calls"] += 1
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 30) as r: got = json.load(r)
    except urllib.error.HTTPError as why: sys.exit(f"refused: {why.code}")
    except Exception as why:
        row += 1; print("  left out:", type(why).__name__)
        if row == 2: sys.exit("two in a row")
        return None
    row = 0; u = got.get("usage") or {}; used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0)
    m = got["choices"][0]["message"]
    return m.get("content") or "", [(c["function"]["name"], c["function"].get("arguments") or "") for c in m.get("tool_calls") or []]
def talk(kind, m, way, arm):
    name = NAMED.get(m[0]); said = {"role": "assistant", "content": m[-1]}; done = []
    if name and arm == "call":
        said["tool_calls"] = [{"id": "before-0", "type": "function", "function": {"name": "act", "arguments": json.dumps({"name": name})}}]
        done = [{"role": "tool", "tool_call_id": "before-0", "content": '{"ok":true,"state":"done"}'}]
    deeds = f"\n\nWhat you have done lately, newest last, what it was -> what it is since:\n- 6 s ago, you did {name}" if name else ""
    return [{"role": "user", "content": f'"{m[0]}"'}, said, *done, {"role": "user", "content": f'"{way}"{deeds}'}]
X = []
for arm in ("now", "call"):
    for kind, m, way in CASES:
        got = ask(talk(kind, m, way, arm))
        if not got: continue
        wrote, calls = got; name = NAMED.get(m[0]); plain = lambda t: " ".join(re.findall(r"[a-z0-9]+", re.sub(r"\[[^\]]*\]", " ", t.lower())))
        # A move is made by its function, or by its name in brackets among the words.
        moved = bool(name) and (any(f == "act" and name in a for f, a in calls) or f"[{name}]" in wrote)
        words = any(f == AGAIN for f, _ in calls) or plain(m[-1]) in plain(wrote)
        X.append(dict(arm=arm, kind=kind, asked=m[0], way=way, wrote=wrote, calls=calls, moved=moved, words=words))
if E.get("OUT"): json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
print("ROW | arm | after | n | the same move | its old words")
for arm in ("now", "call"):
    for kind in ("move", "words", "other"):
        L = [x for x in X if (x["arm"], x["kind"]) == (arm, kind)]
        print(f"ROW | {arm} | {kind} | {len(L)} | {sum(x['moved'] for x in L)} | {sum(x['words'] for x in L)}")
for x in X:
    if {"move": not x["moved"] or x["words"], "words": not x["words"], "other": x["moved"]}[x["kind"]]: print("  ", x["arm"], x["kind"], "|", x["asked"], "|", x["way"], "|", " ".join(x["wrote"].split())[:140], x["calls"])
print("used", used)
