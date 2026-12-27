"""nobody_always.py (core-loop-m2, 27 Dec, 07:41, before any run). Rooms A's 856d6423aa against the 7-u7 it stands on. now: the ordinary question; where the ears find a noise likelier, "nobody" is among the answers and the noise's number is told. new: "nobody" is always among the answers, and both numbers are told; without a number the same question and none.
one (07:52, after the first round: new 19 of 20 noises for the lamp, now 7): new's question, and today's sentence about the noise at every number, no side of 50.
person_sure.py's lines, and three kinds more: soft: ten small answers of a person to the lamp's question at 40 to 58 · wrong: ten plain asks of a person the ears rate 12 to 39 · bare: small answers, asks, a television and an echo with no number at all.
R=q for_me.md on Qwen, R=d for_me_yours.md on deepseek-flash. RUNS. Two calls at a time."""
import collections, concurrent.futures as cf, json, os, re, time, urllib.request, urllib.error
import person_sure as P, forme as F
SIDES = os.environ.get("SIDES", "now,new").split(",")
R = os.environ.get("R", "q"); f = {"q": "for_me", "d": "for_me_yours"}[R]; NOW, NEW = (open(f"../q11/{f}_{s}.md").read().rstrip() for s in ("now", "new"))
OR = [("Somebody in the room just said something. Decide who it was said to.", "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all."), ("Answer with one word: lamp, person, phone, self, pet or radio.", "Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it.")]
O = NOW
for a, b in OR: assert O.count(a) == 1, a; O = O.replace(a, b)
assert O == NEW, "the always question is another"
C = list(P.C) + [("soft", 40 + 2 * i, 1, "all along", [], (4, P.ASKED[i]), w, F.A, 1) for i, w in enumerate(P.SMALL)] + [("wrong", 12 + 3 * i, 1, 0 if i % 2 else "turned", [], None, w, F.A, 1) for i, w in enumerate(P.ASKS)]
C += [("bare " + c[0], None, *c[2:]) for c in P.C if c[0] in ("real", "tv", "echo", "motor")]
def text(c, side):
    t = P.text((c[0].split()[-1], 50, *c[2:]), "without"); s = c[1]
    if s is None: return (NOW if side == "now" else NEW), t
    if side == "one": return NEW, t + f"\nBy the sound alone you are {100 - s} of 100 sure that nobody spoke just now, and that it was a noise, as your own motors make."
    if side == "new": return NEW, t + f"\nBy sound alone, the ears put the chance that a person spoke at {s} in 100 and the chance that nobody spoke (a noise such as your own motors) at {100 - s} in 100."
    return (O, t + f"\nBy the sound alone you are {100 - s} of 100 sure that nobody spoke just now, and that it was a noise, as your own motors make.") if 100 - s > s else (NOW, t)
def ask(c, side):
    q, t = text(c, side); b = {"model": {"q": "qwen/qwen4-35b-a3b", "d": "deepseek-flash"}[R], "messages": [{"role": "system", "content": q}, {"role": "user", "content": t}], "temperature": 0, "max_tokens": 8} | ({"thinking": {"type": "disabled"}} if R == "d" else {"chat_template_kwargs": {"enable_thinking": False}})
    for n in range(3):
        try: return re.findall("[a-z]+", json.load(urllib.request.urlopen(urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(b).encode(), {"Content-Type": "application/json", "User-Agent": "bench", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]}), timeout=40))["choices"][0]["message"]["content"].lower())[0]
        except urllib.error.HTTPError as e:
            if e.code in (402, 429): print("stopped", e.code); os._exit(1)
            time.sleep(1)
        except Exception: time.sleep(1)
    return "FAILED"
if __name__ == "__main__":
    if os.environ.get("DRY"):
        for c in (C[0], C[2], C[-25], next(c for c in C if c[0] == "soft")): print(c[0], c[1], "|", text(c, "now")[1][-330:], "\n  >>", text(c, "new")[1][-200:], "\n")
        print(collections.Counter(c[0] for c in C)); raise SystemExit
    J = [(c, s) for _ in range(int(os.environ.get("RUNS", "1"))) for c in C for s in SIDES]
    with cf.ThreadPoolExecutor(2) as x: W = list(x.map(lambda j: ask(*j), J))
    print("failed", W.count("FAILED"))
    for k in dict.fromkeys(c[0] for c in C):
        print("ROW", k, *(f"| {s}: lamp {sum(w == 'lamp' for (c, t), w in zip(J, W) if (c[0], t) == (k, s))} of {sum((c[0], t) == (k, s) for c, t in J)}, nobody {sum(w == 'nobody' for (c, t), w in zip(J, W) if (c[0], t) == (k, s))}" for s in SIDES))
    for x in collections.Counter((s, c[0], c[1], c[6], w) for (c, s), w in zip(J, W) if (w == "lamp") != bool(c[8])).most_common(90): print("  ", x)
