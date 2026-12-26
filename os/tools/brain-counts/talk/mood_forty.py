"""mood_forty.py (core-loop-m2, 26 Dec, 14:42, before any run). Mood 2's forty moments (ec6677e339, feel/moments.json), the 31 for the talk. The talk's request as kept, its feeling paragraph replaced by `note()` of 200d0a4363 (words and act list from the files: SRC, ACTS). Sides: plain (what they said) | face (and "How the people there looked to you 1 s ago: ..."). What `happens` says and nobody would tell the lamp is not told. RUNS, OUT. Per moment: the whole answer, its marks, seconds to the first word that sounds. Mood 2 judges; counted here: is the first feeling one of `right`; does [feel calm] end a [feel sad] in the same answer. Invented."""
import collections, glob, json, os, re, statistics, time, urllib.request
D = os.path.dirname(os.path.abspath(__file__)); b = json.loads(open(D + "/account-count-45274091ae/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; S = b["messages"][0]["content"]; src = open(os.environ["SRC"]).read()
def rust(t): return re.sub(r"\\\n\s*", "", t).replace("\\n", "\n").replace('\\"', '"')
def lit(after): i = src.index(after); m = re.compile(r'"((?:[^"\\]|\\.|\\\n)*)"', re.S).search(src, i + len(after)); return rust(m[1])
acts = {}
for f in sorted(glob.glob(os.environ["ACTS"] + "/*.py")):
    m = re.search(r'async def (\w+)\(.*?\):\s+"""(.*?)"""', open(f).read(), re.S); acts[m[1]] = " ".join(m[2].split())
names = "curious, excited, happy, amused, playful, surprised, scared, shy, sad, sleepy, confused"; lights = ["warm", "dim", "lift", "settle"]
known = lambda line: all(k in acts or k in lights or k.startswith("feel ") for k in re.findall(r"\[([^\]]+)\]", line))
feel = lit("let feel = format!(").replace("{names}", names); moments = "\n".join(l for l in lit("const MOMENTS: &str = ").split("\n") if known(l)); story = " ".join(rust(x) for x in re.findall(r'^    "((?:[^"\\]|\\.)*)",$', src[src.index("const STORY"):src.index("];", src.index("const STORY"))], re.M) if known(rust(x)))
tail = lit("    format!(\n"); assert tail.count("{}") == 3 and tail.startswith("{feel}") and "Everything you say has a feeling" in feel, tail[:200]
listed = "\n".join(f"{k}: {v}" for k, v in acts.items()); text = tail.replace("{feel}", feel).replace("{}", story, 1).replace("{}", ", ".join(lights), 1).replace("{}", moments, 1).replace("{list}", listed); assert "{" not in text, text[-300:]
i = S.index("When your feeling changes, one mark gives you"); j = S.index("write [feel calm].", i) + len("write [feel calm]."); S = S[:i] + text.strip() + S[j:]
SIDES = ("plain", "face") if __name__ != "__main__" or not os.environ.get("FACE") else ("face",)
m = re.search(r"\nSomeone has been here with you for [^\n]*", S)
L = [x for x in json.load(open(os.environ["FORTY"])) if x["half"] == "talk"]; assert len(L) == 31
def ask(system, words):
    body = {**b, "messages": [{"role": "system", "content": system}, {"role": "user", "content": words}]}; t = time.time(); first = None; said = ""; calls = []
    req = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {"authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "content-type": "application/json", "user-agent": "count"})
    try:
        with urllib.request.urlopen(req, timeout=40) as a:
            for l in a:
                l = l.decode("utf-8", "replace").strip()
                if not l.startswith("data:") or l[5:].strip() == "[DONE]": continue
                d = (json.loads(l[5:]).get("choices") or [{}])[0].get("delta") or {}; said += d.get("content") or ""
                calls += [c["function"]["name"] for c in d.get("tool_calls") or [] if (c.get("function") or {}).get("name")]
                if first is None and re.sub(r"\[[^\]]*\]?", "", said).strip(): first = time.time() - t
    except (OSError, ValueError) as e: return dict(error=type(e).__name__)
    return dict(said=said, calls=calls, first_s=first)
R = []
if __name__ == "__main__":
    print("system", len(S), "of it the feeling", len(text)); 
    for k in range(int(os.environ.get("RUNS", "1"))):
        for x in L:
            for side in SIDES:
                s = S if side == "plain" else S[:m.end()] + f"\nHow the people there looked to you 1 s ago: {x['face']}" + S[m.end():]; R.append(dict(round=k + 1, id=x["id"], side=side, right=x["right"], trap=x["trap"], asked=x["said"], **ask(s, x["said"])))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
    for side in SIDES:
        z = [r for r in R if r["side"] == side and "error" not in r]; f = lambda r: (re.findall(r"\[feel (\w+)\]", r["said"]) or [None]); ok = [f(r)[0] in r["right"] for r in z]; sec = sorted(r["first_s"] for r in z if r["first_s"]); ends = [r["id"] for r in z if "sad" in f(r) and f(r)[-1] == "calm" and len(f(r)) > 1]
        print(f"ROW | {side} | first feeling right {sum(ok)} of {len(z)} | no feeling {sum(f(r)[0] is None for r in z)} | sad then calm {len(ends)} of {sum('sad' in f(r) for r in z)} {ends} | first word s {statistics.median(sec):.2f}, nine in ten {sec[int(len(sec) * .9)]:.2f}")
    for r in R: print("  ", r["side"], r["id"], "|", (r.get("said") or r.get("error") or str(r.get("calls")))[:150].replace("\n", " "))
