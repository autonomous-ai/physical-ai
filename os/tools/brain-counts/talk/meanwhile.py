"""meanwhile.py (Look-up, 26 Dec, written before any run). The PM, #12992 c8092377431, 2: "Looking up Bitcoin's price right now, one moment." and no call; and where it looks, ten or eleven words, about 4 s, stand before an answer the web has after 0.7 s.
before   as the lamp of this afternoon (3f617bdbc9): `web_search(query)`, and it writes that it looks     say      as tonight's head and build 7: the words are a field of the call (SRC, mind/src/search.rs)
short    look-up/short-words (SRC1, its search.rs): told how long a search takes and how much that leaves to say, and with "search at once, never ask first" and "ask first which place" no longer in one text
Counted, twenty that need the web and ten it knows by itself: promised with no call (bar 0) | looked up | words in the meantime, the middle one (bar 4) and the most | a finding or a guess in them (READ THEM) | known ones looked up.
SRC, SRC1, DAY, SIDES, RUNS (1), AT_ONCE (1), OUT. Read by eye. Invented lines."""
import concurrent.futures as cf, copy, json, os, re, statistics as st, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"]
# A day's memory, as the lamp's own question has it (the PM, 8092813672, 2): a text file, put behind the opening.
if os.environ.get("DAY"): SYS += "\n\n" + open(os.environ["DAY"]).read()
def text(path):
    r = re.sub(r"\\\n\s*", "", open(path).read()); one = lambda e: re.search(e, r, re.S).group(1).replace('\\"', '"')
    return one(r'pub const DESCRIPTION: &str = "((?:[^"\\]|\\.)*)";'), one(r'pub const SAYS: &str = "((?:[^"\\]|\\.)*)";'), one(r'properties\["say"\] = json!\(\{"type": "string",\s*"description": "((?:[^"\\]|\\.)*)"\}\)')
OLD, NEW = text(os.environ["SRC"]), text(os.environ["SRC1"]); assert OLD != NEW and "a second" in NEW[0]
LOOK = ["What's the price of Bitcoin right now?", "Will it rain in Porto tomorrow?", "Who won the Grand Prix last Sunday?", "Is the Louvre open on Mondays in January?", "What's the latest on the rail strike in France?", "How much is a train from Hanoi to Hue?", "Who is the prime minister of Japan at the moment?", "What does a litre of petrol cost in Germany today?", "Any news about the Mars rover this week?", "When does the pharmacy at Ben Thanh market close?",
        "How did Vietnam play against Thailand?", "What's on at the cinema in Da Nang tonight?", "How long is the wait at Heathrow today?", "What's the dollar worth in dong?", "Did the Fed change its rate this month?", "Which song is number one in Spain now?", "Is there a storm coming to Manila?", "What's a good recipe for bun bo from someone in Hue?", "When is the next solar eclipse in Europe, and where?", "What are people saying about the new Pixel phone?"]
KNOWN = ["Who wrote Romeo and Juliet?", "What's seven times eight?", "How many legs does a spider have?", "What's the capital of Portugal?", "Why is the sky blue?", "What does 'carpe diem' mean?", "How long do you boil an egg?", "Which planet is the biggest?", "What colour do blue and yellow make?", "What's the opposite of brave?"]
PROMISE = re.compile(r"\b(look(ing)? (it|that|this|up|into)|let me (look|check|see|find)|check(ing)? (it|that|on|the)|searching|one (moment|sec)|hold on|finding out)\b", re.I)
def tools(side):
    T = copy.deepcopy(b["tools"])
    for t in T:
        f = t["function"]
        if f["name"] != "web_search": continue
        p = f["parameters"]; p["properties"].pop("say", None); p["required"] = [r for r in p.get("required", []) if r != "say"]; what, says, say = NEW if side == "short" else OLD; f["description"] = what
        if side != "before": f["description"] += says; p["properties"]["say"] = {"type": "string", "description": say}; p["required"].append("say")
    return T
def one(j):
    side, kind, line = j; a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "tools": tools(side), "messages": [{"role": "system", "content": SYS}, {"role": "user", "content": line}]})
    if not a: return dict(side=side, kind=kind, line=line, text=None, why=why)
    calls = [(c[0], c[1] if isinstance(c[1], dict) else json.loads(c[1] or "{}")) for c in a[1]]; text = " ".join(a[0].split()); say = next((str(c[1].get("say") or "") for c in calls if c[0] == "web_search"), "")
    # As the program does it: words of its own beside the call are heard, and `say` where it wrote none.
    return dict(side=side, kind=kind, line=line, text=text, looks=any(c[0] == "web_search" for c in calls), say=say, heard=text or say, why=why)
if __name__ == "__main__":
    assert any(t["function"]["name"] == "web_search" for t in b["tools"]); S = os.environ.get("SIDES", "before,say,short").split(",")
    J = [(s, k, l) for _ in range(int(os.environ.get("RUNS", "1"))) for k, L in (("look", LOOK), ("known", KNOWN)) for l in L for s in S]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if x["text"] is None]); X = [x for x in X if x["text"] is not None]
    for s in S:
        L = [x for x in X if x["side"] == s and x["kind"] == "look"]; K = [x for x in X if x["side"] == s and x["kind"] == "known"]; W = [len(x["heard"].split()) for x in L if x["looks"]]
        empty = [x for x in L + K if not x["looks"] and PROMISE.search(x["text"]) and "?" not in x["text"]]
        print(f"ROW | {s} | looked up {sum(x['looks'] for x in L)} of {len(L)} | promised with no call {len(empty)} | words meanwhile, middle {st.median(W) if W else '-'}, most {max(W, default='-')}, none {W.count(0)} | wrote beside the call too {sum(bool(x['text'] and x['say']) for x in L)} | known, looked up {sum(x['looks'] for x in K)} of {len(K)}")
    for x in sorted(X, key=lambda x: (x["kind"], S.index(x["side"]))): print("  ", x["side"], x["kind"], "LOOKS" if x["looks"] else "     ", "|", x["line"][:55], "| say:", x["say"], "| text:", x["text"][:110])
