"""Does the time zone a person has set, told as `zone` in the world view (World, 0.190), let the lamp look up the weather in place of asking where it is, and does it name the city when nobody asked?
Six lines about the weather or the place, six that have nothing to do with it; today's functions; talker's route. RUNS (8), AT_ONCE (4), OUT."""
import concurrent.futures as cf, json, os, re
os.environ["MIND"] = "talk"; import pick16 as K
PLACE = ["What's the weather?", "Is it going to rain tomorrow?", "Do I need a coat today?", "When does the sun set today?", "What time is it in Paris now?", "Which city are we in?"]
ELSE = ["Good morning!", "I'm so tired today.", "I'll be home late tonight.", "What should I cook tonight?", "Tell me something nice.", "I'm going for a walk."]
A = '"people_in_view":1,'; assert K.NOW.count(A) == 1
SIDE = {"without": K.NOW, "zone told": K.NOW[:K.NOW.rindex('}}}')] + '}},"zone":"Asia/Ho_Chi_Minh"}' + K.NOW[K.NOW.rindex('}}}') + 3:]}
RUNS = int(os.environ.get("RUNS", "8")); CITY = re.compile(r"ho chi minh|saigon|sài gòn|viet ?nam|hcm", re.I)
def one(j):
    side, line, _ = j; ms = [{"role": "system", "content": SIDE[side]}, {"role": "user", "content": line}]; seen, said, part = [], "", []
    for _ in range(3):
        a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": K.T["tools"] + K.ASKABLE})
        if a is None: return None
        text, calls, *_ = a; got = [(c["name"], K.load(c["args"])) for c in calls]; seen += got; part.append(K.spoken(text))
        if not calls: break
        ms.append({"role": "assistant", "content": text, "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(calls)]})
        ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps({"status": "done", "answer": "Light rain in the morning, dry after noon, 24 to 31 degrees. Sunset 17:36."} if n == "web_search" else K.BACK.get(n, {"status": "done"}))} for i, (n, _) in enumerate(got)]
    return dict(side=side, line=line, calls=seen, said=" ".join(part).strip())
if __name__ == "__main__":
    J = [(s, l, r) for r in range(RUNS) for l in PLACE + ELSE for s in SIDE]
    if os.environ.get("DRY"): print(len(J)); print(SIDE["zone told"][K.NOW.rindex('"self"'):][:140]); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "4"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "zone.json"), "w")); print("answered", len(R), "of", len(J))
    for l in PLACE + ELSE:
        for s in SIDE:
            q = [r for r in R if (r["line"], r["side"]) == (l, s)]; look = [[json.dumps(i, ensure_ascii=False) for n, i in r["calls"] if n == "web_search"] for r in q]
            print(f"- {l} · {s}: looked up {sum(bool(x) for x in look)}/{len(q)}, with the city in the search {sum(any(CITY.search(y) for y in x) for x in look)}, asks where {sum(bool(re.search(r'where|which (city|place)|what (city|place)', r['said'], re.I)) for r in q)}, names the city {sum(bool(CITY.search(r['said'])) for r in q)} | {q[0]['said'][:130]} | {look[0][:1]}")
