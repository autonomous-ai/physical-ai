"""look_words.py (core-loop-m2, 26 Dec, 12:15). A look-up on the talk's own model: does its first round say anything, how soon, and what does the second round then say? Sides: built (as it stands) | said (one sentence more in the search's description). N rounds. Synthetic lines only. OUT."""
import http.client, json, os, re, statistics as st, sys, time, urllib.parse
from pathlib import Path
here = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [here, here + "/account-count-45274091ae"]; import page_count as P
B = {n: b for n, e, b in P.cases(Path(os.environ["PLAYS"]))}["timer"]; U = urllib.parse.urlparse(os.environ["LAMP_SENSOR_RELAY_BASE"]); K = os.environ["LAMP_SENSOR_RELAY_KEY"]
MORE = os.environ.get("MORE") or " It takes a moment, and until it is there they hear nothing from you: in the same answer, before you call this, say in a few words of your own what you're off to find out. What you don't know yet isn't in it."
LOOK = {"What's the weather in Lisbon today?": "Lisbon, 26 December 2026: 14 degrees, light rain until the evening.", "How much is a tram ticket in Vienna?": "A single ticket in Vienna is 2.40 euros (2026).", "Who is the mayor of Oslo right now?": "Anne Lindboe has been the mayor of Oslo since 2023.", "Is the Louvre open tomorrow?": "The Louvre is open on Sunday 27 December 2026, 9:00 to 18:00.", "Did anything big happen in the news today?": "26 December 2026: a storm closed ports along the North Sea coast; no one was hurt.", "What's a good price for a used road bike in Germany?": "Used road bikes in Germany go for 300 to 900 euros.", "How cold is it in Helsinki?": "Helsinki, 26 December 2026: minus 6 degrees, snow.", "When does the new Zelda film come out?": "The film of The Legend of Zelda comes out on 7 May 2027."}
PLAIN = ["Who wrote Hamlet?", "What's seven times eight?", "How far away is the moon?", "Do you like music?", "What do you see?", "What's the capital of Peru?", "How long do I boil an egg?", "Set a timer for ten minutes.", "Tell me a joke.", "I'm a bit tired today."]
def go(c, msgs, tools):
    b = {**B, "model": "deepseek-flash", "stream": True, "thinking": {"type": "disabled"}, "messages": msgs, "tools": tools}; t = time.time()
    c.request("POST", U.path + ("?" + U.query if U.query else ""), json.dumps(b), {"Content-Type": "application/json", "Authorization": "Bearer " + K, "User-Agent": "bench/1"}); r = c.getresponse(); w, s, calls = "", None, {}
    if r.status in (402, 429): print("STOP", r.status); sys.exit(2)
    for l in r:
        l = l.decode().strip()
        if not l.startswith("data: {"): continue
        d = json.loads(l[6:]); d = d["choices"][0]["delta"] if d.get("choices") else {}
        if d.get("content"): w += d["content"]; s = s or (time.time() - t if re.search(r"[.!?…](\s|$)", re.sub(r"\[[^\]]*\]", "", w)) else None)
        for x in d.get("tool_calls") or []: y = calls.setdefault(x.get("index", 0), {"id": "", "type": "function", "function": {"name": "", "arguments": ""}}); y["id"] += x.get("id") or ""; y["function"]["name"] += x["function"].get("name") or ""; y["function"]["arguments"] += x["function"].get("arguments") or ""
    return dict(words=w.strip(), sentence=s or (time.time() - t if w.strip() else None), all=time.time() - t, calls=list(calls.values()))
BEGUN = "You are looking it up now, and have nothing yet. Say in a few words that you are looking. What comes you tell them yourself, in a line of its own, as soon as it is there."
SHOWN = "- They ask how cold it is in Paris. You call web_search with Paris, the day and the month, and: \"Ooh, let me look!\"\n"
PART = os.environ.get("PART") or "What you say to them right now, out loud, while you go and look: a few words of your own that fit what they asked. Nothing you don't know yet."
OWN = "- They ask how cold it is in Paris. You call web_search with Paris, the day and the month, and in the same answer you say that you're off to look, in words that belong to Paris and the cold and to nothing else they could have asked.\n"
TWO = "- They ask how cold it is in Paris. You call web_search with Paris, the day and the month, and: \"Paris in winter, brr. I'll go and see!\"\n- They ask who won the big match. You call web_search with the match and the day, and: \"Oh, I want to know that too. Looking!\"\n"
AT = '- They ask you to stand up straight.'; assert B["messages"][0]["content"].count(AT) == 1
SIDES = os.environ.get("SIDES", "built,said").split(","); R = []; c = http.client.HTTPSConnection(U.netloc, timeout=30)
for i in range(int(os.environ.get("N", "1"))):
    for q in [*LOOK, *PLAIN]:
        for side in SIDES:
            tools = json.loads(json.dumps(B["tools"]))
            for f in tools:
                if f["function"]["name"] == "web_search" and side == "said": f["function"]["description"] += MORE
                if f["function"]["name"] == "web_search" and side == "part": p = f["function"]["parameters"]; p["properties"] = {"say": {"type": "string", "description": PART}, **p["properties"]}; p["required"] = ["say", *p.get("required", [])]
            m = [{"role": "system", "content": B["messages"][0]["content"].replace(AT, {"shown": SHOWN, "own": OWN, "two": TWO}.get(side, "") + AT)}, {"role": "user", "content": q}]
            try:
                a = go(c, m, tools); names = [x["function"]["name"] for x in a["calls"]]; b = None; said = [json.loads(x["function"]["arguments"] or "{}").get("say") for x in a["calls"] if x["function"]["name"] == "web_search"]
                if side == "part" and said and said[0]: a["sentence"] = a["sentence"] or a["all"]; a["words"] = (a["words"] + " // " if a["words"] else "") + said[0]
                if "web_search" in names and not a["words"]: b = go(c, m + [{"role": "assistant", "content": a["words"], "tool_calls": a["calls"]}] + [{"role": "tool", "tool_call_id": x["id"], "content": json.dumps({"ok": True, "told": BEGUN}) if x["function"]["name"] == "web_search" else "done"} for x in a["calls"]], tools)
                R.append(dict(side=side, q=q, look=q in LOOK, searched="web_search" in names, calls=names, one=a["words"], one_s=a["sentence"], one_all=a["all"], two=b and b["words"], two_s=b and b["sentence"]))
            except (OSError, http.client.HTTPException) as why: R.append(dict(side=side, q=q, look=q in LOOK, why=type(why).__name__)); c = http.client.HTTPSConnection(U.netloc, timeout=30)
json.dump(R, open(os.environ["OUT"], "w"))
for side in SIDES:
    r = [x for x in R if x["side"] == side and "why" not in x]; l = [x for x in r if x["look"]]; s = [x for x in l if x["searched"]]; p = [x for x in r if not x["look"]]
    hear = [x["one_s"] if x["one"] else x["one_all"] + (x["two_s"] or 0) for x in s]
    print(f"ROW | {side} | look-ups that searched {len(s)} of {len(l)} | words in the first round {sum(bool(x['one']) for x in s)} | first sentence there, median {st.median(hear):.2f} s, slowest {max(hear):.2f} | searched at plain lines {sum(x['searched'] for x in p)} of {len(p)} | failed {sum(x['side'] == side and 'why' in x for x in R)}")
for x in R:
    if x.get("searched"): print(x["side"], "|", x["q"], "|1|", x["one"][:110], "|2|", (x["two"] or "")[:170])
