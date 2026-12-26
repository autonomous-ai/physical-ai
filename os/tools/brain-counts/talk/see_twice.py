"""see_twice.py (core-loop-m2, 26 Dec, 13:20). The talk takes a picture of its own (`see`): does it say "Let me look" twice, and how long is what it says of the picture? The second round is told of its first words (built: nothing, `content: null`; told: the words; asked: the words, and what they asked beside the picture). Drawn pictures, invented lines. PICS, PLAYS, SIDES, N, OUT."""
import base64, http.client, json, os, re, statistics as st, sys, time
sys.argv = sys.argv[:1]; here = os.path.dirname(os.path.abspath(__file__)); src = open(here + "/look_words.py").read().split("BEGUN = ")[0]; exec(compile(src, "look_words", "exec"))
LINES = [("person", "Is there a phone on the desk?"), ("cup", "Is there a phone on the desk?"), ("cup", "What's in front of you?"), ("cup", "Is my coffee still there?"), ("person", "Is the lamp on my desk switched on?"), ("person", "How many screens do I have?"), ("smoke", "What's that on my desk?"), ("smoke", "Is something burning?"), ("cup", "What colour is the cup?"), ("person", "Am I looking tired?"), ("nothing", "Can you see me?"), ("person", "What's on my screen?")]
pic = lambda f: {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + base64.b64encode(open(f"{os.environ['PICS']}/{f}.jpg", "rb").read()).decode()}}
bare = lambda w: re.sub(r"\s+", " ", re.sub(r"\[[^\]]*\]|<[^>]*>", "", w)).strip(); LOOKS = re.compile(r"let me (look|see|check|peek|take)|i'?ll (look|check|see|take)|looking", re.I)
SIDES = os.environ.get("SIDES", "built,told,asked").split(","); R = []; c = http.client.HTTPSConnection(U.netloc, timeout=30)
for i in range(int(os.environ.get("N", "1"))):
    for f, q in LINES:
        m = [{"role": "system", "content": B["messages"][0]["content"]}, {"role": "user", "content": q}]
        try: a = go(c, m, B["tools"])
        except (OSError, http.client.HTTPException) as why: R.append(dict(q=q, why=type(why).__name__)); c = http.client.HTTPSConnection(U.netloc, timeout=30); continue
        calls = [x for x in a["calls"] if x["function"]["name"] == "see"]
        if not calls: R.append(dict(q=q, f=f, saw=False, one=a["words"])); continue
        for side in SIDES:  # the same first round for every side
            note = {"ok": True, "taken": "1.4 s after they said it", "print": "small or blurred print is easily misread: say so when you aren't sure of it"}
            if side == "asked": note["they_asked"] = q
            try: b = go(c, m + [{"role": "assistant", "content": (bare(a["words"]) or None) if side != "built" else None, "tool_calls": calls[:1]}, {"role": "tool", "tool_call_id": calls[0]["id"], "content": [{"type": "text", "text": json.dumps(note)}, pic(f)]}], B["tools"])
            except (OSError, http.client.HTTPException) as why: R.append(dict(q=q, side=side, why=type(why).__name__)); c = http.client.HTTPSConnection(U.netloc, timeout=30); continue
            R.append(dict(q=q, f=f, saw=True, side=side, one=bare(a["words"]), two=bare(b["words"]), calls=[x["function"]["name"] for x in b["calls"]], s=b["sentence"]))
json.dump(R, open(os.environ["OUT"], "w")); print("failed", sum("why" in r for r in R), "| no picture taken", [r["q"] for r in R if r.get("saw") is False])
for side in SIDES:
    r = [x for x in R if x.get("side") == side and "why" not in x]; w = [x for x in r if LOOKS.search(x["one"])]
    if r: print(f"ROW | {side} | with a picture {len(r)} | first round said that it looks {len(w)}, said again {sum(bool(LOOKS.search(x['two'])) for x in w)} | words after the picture, middle {st.median(len(x['two'].split()) for x in r):.0f}, longest {max(len(x['two'].split()) for x in r)}")
for x in R:
    if x.get("side"): print("  ", x["side"], "|", x["f"], "|", x["q"], "|1|", x["one"][:70], "|2|", x["two"][:260], x["calls"] or "")
