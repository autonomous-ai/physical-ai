"""first_word.py (core-loop-m2, 26 Dec, written at 06:07, before any run; Brain Loop's 4a7f9a2d09): today's lines after the moment had to be read again with every line, as the moment changes; as a list of their own before it they only grow at the end. Does the model service keep the start, and is the first word sooner?
A made day of 90 lines (another for each day, so nothing of it was asked before). Four lines a day, one after the other, each with a new minute and the lines before it added.
none   no lines of today      after   they stand with what the line found, after the moment      first   they stand before the moment
DAYS (5), OUT. One ask at a time. Seconds from the ask to the first word. Invented."""
import json, os, random, statistics, time, urllib.request
import memory as M, hours_apart as A
WHAT = ["the glue", "the train", "a letter from Oslo", "the blue paint", "lunch", "the loose screw", "my sister", "the market", "a parcel", "the drawing", "the rain", "a new song", "the plumber", "the lamp shade", "the bakery", "a long call"]
SAY = ["I think {} can wait until later", "did I tell you about {} already?", "{} was better than I thought", "somebody asked me about {} again", "I can't find {} anywhere", "remind me what I said about {}"]
ASKS = ["How are you?", "What should I do next?", "Is it late?", "Tell me something nice."]
def day(seed):
    g = random.Random(seed); return [f"- {8 + i // 9:02}:{(i % 9) * 6 + g.randrange(6):02} the person here now said: {g.choice(SAY).format(g.choice(WHAT))}, {g.randrange(1000, 9999)} (you answered then: {g.choice(['Hm, I see.', 'Good, tell me more.', 'I kept an eye on it.', 'Oh, that one.'])})" for i in range(90)]
def request(side, seed, n):
    t = next(c for c in M.D["cases"] if c.get("calls") != "correct")["messages"][0]["content"]; t = f"Day {seed}.\n" + t.replace("7:32", f"7:{32 + n}").replace("seven thirty-two", f"seven {['thirty-two', 'thirty-three', 'thirty-four', 'thirty-five'][n]}")
    lines = "\n".join(day(seed) + [f"- 19:{32 + k} the person here now said: {ASKS[k]} (you answered then: Hm, let me think.)" for k in range(n)])
    if side == "first": t = t.replace(A.MOMENT, A.FIRST + "\n" + lines + A.MOMENT)
    if side == "after": t = t.replace(A.H.END, "\n- today, Sunday 20 December (the day before was Saturday 19 December):\n" + lines.replace("- ", "  - ") + A.H.END)
    return [{"role": "system", "content": t}, {"role": "user", "content": ASKS[n]}]
def seconds(messages):
    body = {"model": "deepseek-flash", "messages": messages, "temperature": M.D["temperature"], "thinking": {"type": "disabled"}, "stream": True, "stream_options": {"include_usage": True}, "tools": M.D["tools"]}
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "bench/1", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]}); began = time.monotonic(); at = None; usage = {}
    for line in urllib.request.urlopen(q, timeout=40):
        line = line.decode().strip()
        if not line.startswith("data:") or line == "data: [DONE]": continue
        got = json.loads(line[5:]); usage = got.get("usage") or usage
        for c in got.get("choices") or []:
            d = c.get("delta") or {}
            if at is None and (d.get("content") or d.get("tool_calls")): at = time.monotonic() - began
    return at, usage
if __name__ == "__main__":
    base = int(time.time()) % 100000; R = []
    for d in range(int(os.environ.get("DAYS", "5"))):
        sides = ["none", "after", "first"]; random.shuffle(sides)
        for k, s in enumerate(sides):
            for n in range(4):
                try: at, u = seconds(request(s, f"{base}{d}{k}", n))
                except Exception as e: print("failed", type(e).__name__); continue
                R.append(dict(side=s, day=d, n=n, at=at, usage=u)); json.dump(R, open(os.environ["OUT"], "w"))
    for s in ("none", "after", "first"):
        for name, ns in (("first line", (0,)), ("lines 2 to 4", (1, 2, 3))):
            x = [r for r in R if r["side"] == s and r["n"] in ns and r["at"]]; kept = [(r["usage"].get("prompt_tokens_details") or {}).get("cached_tokens", r["usage"].get("prompt_cache_hit_tokens")) for r in x]
            print(f"ROW | {s} | {name} | middle {statistics.median(r['at'] for r in x):.2f} s, slowest {max(r['at'] for r in x):.2f} | of {len(x)} | tokens {statistics.median(r['usage'].get('prompt_tokens', 0) for r in x):.0f}, kept {kept[:6]}")
