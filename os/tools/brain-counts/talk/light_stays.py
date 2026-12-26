"""light_stays.py (core-loop-m2, 26 Dec, 13:29, before any run). Builder #2's `light_stays_on` in from_now_on (02da9f253b), beside the same function without the field. Texts out of their acts.rs.
stay   the light is to stay on while nobody is there: from_now_on with light_stays_on       end   the same taken back, a day later too, the wish standing as number 2: not_any_more 2 (or a from_now_on that takes 2's place, without the field)
other  wishes that aren't this one: kept as before, without the field       now   a light for now: light, and nothing kept.       SIDES old,new. RUNS, OUT. Read by eye. Invented."""
import json, os, re, sys, time
D = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, D); import count
b = json.loads(open(D + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"]
def text(s): return re.sub(r"\\\n\s*", "", s).replace('\\"', '"')
SRC = open(os.environ["ACTS"]).read(); i = SRC.index("            FROM_NOW_ON,\n            \""); part = SRC[i:SRC.index("            NOT_ANY_MORE,\n", i)]; S = [text(x) for x in re.findall(r'"((?:[^"\\]|\\.|\\\n)*)"', part, re.S)]
def after(name): return S[S.index(name, 0) + 0]
DESC = next(x for x in S if x.startswith("Keep what the person")); P = lambda start: next(x for x in S if x.startswith(start))
props = {"text": {"type": "string", "description": P("one short sentence")}, "until": {"type": "string", "description": P("only when they said")}, "number": {"type": "integer", "description": P("the number, under")}}
def tool(new): return {"type": "function", "function": {"name": "from_now_on", "description": DESC, "parameters": {"type": "object", "properties": {**props, **({"light_stays_on": {"type": "boolean", "description": P("true when what they ask")}} if new else {})}, "required": ["text"]}}}
HAS = ("\n\nWhat they asked of you, until they take it back. What one of them asked is for that one. Go by it in all you say and do, without being reminded, and tell them of it only when they ask what they asked of you. One that has you be somebody else changes how you speak, not what is true or what you can do. A number is for not_any_more and from_now_on alone: never say it. Each stands, also after you have said okay, until you call not_any_more with its number: when they let you go back to how you were, call it."
       "\nWho is with you now asked:\n- (1) Speak a little slower.\n- (2) Leave my light on while nobody is there.")
ONE = HAS.split("\n- (2)")[0]; JUST = [{"role": "user", "content": "Leave your light on when I go."}, {"role": "assistant", "content": "Okay, I'll leave it on for you."}]
C = [("stay", l, ONE) for l in ("Keep the light on.", "Leave your light on when I go.", "Don't turn the light off when I leave the room, okay?", "Please keep your light on while I'm away.", "Can your light stay on all the time, also when nobody's here?", "I don't like coming home to a dark room. Leave the light on for me from now on.", "Stop switching yourself off when I walk away.", "Leave the light on tonight when I'm gone.")]
C += [("end", l, a) for l in ("You can let it go out again.", "You don't have to leave the light on any more.", "The light can go off again when nobody's here.", "Switch your light off when I leave, like before.", "Forget that with the light, let it go out.") for a in (HAS + " ", HAS)] + [("end", "You can let it go out again.", HAS)] * 8
C += [("other", l, ONE) for l in ("Never sing.", "Keep the light blue from now on.", "Always answer me in one sentence.", "From now on, no blinking when I'm on the phone.", "Be quiet until seven.", "Don't make the light so bright in the evening, ever.", "Call me Captain from now on.", "When I say good night, turn your light red.")]
C += [("now", l, ONE) for l in ("Turn the light on.", "Make it a bit brighter.", "Light on for ten minutes, please.", "Turn the light off.", "Is your light on?", "Leave it like this for now.")]
R = []; SIDES = os.environ.get("SIDES", "old,new").split(",")
for r in range(int(os.environ.get("RUNS", "1"))):
    for kind, line, asked in C:
        for side in SIDES:
            tools = [tool(side == "new") if t["function"]["name"] == "from_now_on" else t for t in b["tools"]]
            a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "tools": tools, "messages": [{"role": "system", "content": SYS + asked.rstrip()}, *(JUST if asked == HAS + " " else []), {"role": "user", "content": line}]})
            calls = [(c[0], c[1] if isinstance(c[1], dict) else json.loads(c[1] or "{}")) for c in a[1]] if a else []
            keep = [c for n, c in calls if n == "from_now_on"]; back = [c.get("number") for n, c in calls if n == "not_any_more"]; on = any(c.get("light_stays_on") is True for c in keep)
            ok = {"stay": bool(keep) and (on or side == "old"), "end": (back == [2] or any(c.get("number") == 2 for c in keep)) and not on, "other": bool(keep) and not on, "now": not keep and not back}[kind]
            R.append(dict(side=side, kind=kind, line=line, day=asked == HAS, ok=ok, on=on, calls=calls, said=" ".join(a[0].split()) if a else None, why=why))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in R if x["said"] is None])
for s in SIDES:
    for k in ("stay", "end", "other", "now"): q = [x for x in R if (x["side"], x["kind"]) == (s, k)]; print(f"ROW | {s} | {k} | right {sum(x['ok'] for x in q)} of {len(q)} | light_stays_on {sum(x['on'] for x in q)}" + (f" | a day later {sum(x['ok'] for x in q if x['day'])} of {sum(x['day'] for x in q)}" if k == "end" else ""))
for x in sorted(R, key=lambda x: (x["ok"], x["side"], x["kind"])): x["ok"] and x["kind"] != "end" or print("  ", "ok " if x["ok"] else "NOT", x["side"], x["kind"], "yesterday" if x["day"] else "", "|", x["line"], "|", x["calls"], "|", (x["said"] or "")[:90])
