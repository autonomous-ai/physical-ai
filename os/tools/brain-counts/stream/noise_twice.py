"""noise_twice.py (core-loop-m2, 26 Dec, 22:24, before any run). person_sure.py's lines on what is built: a noise is told only where it is likelier (Rooms A's 2060ad010d), each question in its own words.
built: the certainty told of every line, as in 7-t a7ab6fe41c     rooms-a: only below 50     R=q for_me.md on Qwen, R=d for_me_yours.md on deepseek-flash. RUNS (1). Two calls at a time."""
import collections, concurrent.futures as cf, json, os, re, time, urllib.request, urllib.error
import person_sure as P
R = os.environ["R"]; Q = open({"q": "../for_me.md", "d": "../for_me_yours.md"}[R]).read().rstrip()
OR = [("Somebody in the room just said something. Decide who it was said to.", "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all."), ("Answer with one word: lamp, person, phone, self, pet or radio.", "Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it.")]
N = Q
for a, b in OR: assert Q.count(a) == 1, a; N = N.replace(a, b)
def ask(c, side):
    text = P.text(c, "odds"); q = N
    if side == "rooms-a" and c[1] >= 50: text, q = P.text(c, "without"), Q
    b = {"model": {"q": "qwen/qwen4-35b-a3b", "d": "deepseek-flash"}[R], "messages": [{"role": "system", "content": q}, {"role": "user", "content": text}], "temperature": 0, "max_tokens": 8} | ({"thinking": {"type": "disabled"}} if R == "d" else {"chat_template_kwargs": {"enable_thinking": False}})
    for n in range(3):
        try: return re.findall("[a-z]+", json.load(urllib.request.urlopen(urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(b).encode(), {"Content-Type": "application/json", "User-Agent": "bench", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]}), timeout=40))["choices"][0]["message"]["content"].lower())[0]
        except urllib.error.HTTPError as e:
            if e.code in (402, 429): print("stopped", e.code); os._exit(1)
            time.sleep(1)
        except Exception: time.sleep(1)
    return "FAILED"
J = [(c, s) for _ in range(int(os.environ.get("RUNS", "1"))) for c in P.C for s in ("built", "rooms-a")]
with cf.ThreadPoolExecutor(2) as x: W = list(x.map(lambda j: ask(*j), J))
print("noises rated 50 or more:", sum(c[0] == "motor" and c[1] >= 50 for c in P.C), "failed", W.count("FAILED"))
for k in ("motor", "real", "low", "tv", "echo"):
    print(k, *(f"| {s}: lamp {sum(w == 'lamp' for (c, t), w in zip(J, W) if (c[0], t) == (k, s))} of {sum((c[0], t) == (k, s) for c, t in J)}, nobody {sum(w == 'nobody' for (c, t), w in zip(J, W) if (c[0], t) == (k, s))}" for s in ("built", "rooms-a")))
print(collections.Counter((s, c[0], c[1], c[6], w) for (c, s), w in zip(J, W) if (w == "lamp") != bool(c[8]) and c[0] in ("motor", "real", "low")).most_common(40))
