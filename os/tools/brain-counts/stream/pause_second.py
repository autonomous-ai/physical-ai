"""pause_second.py (core-loop-m2, 26 Dec, 23:56, before any run; the PM, 8097982828, 1: a question read whole waited up to 31.8 s, as Qwen said "middle" 17 times).
Qwen has said "middle" at 0.4 s, right or wrong. From then on the second question is asked again as soon as the last answer is there, as `call.rs` does it, told every earlier time, in real time, up to MOST (12) s.
SIDES qwen (as built) · deepseek (the talk's own model takes the second look). How soon does it speak where the words are whole, and how long does it wait where they aren't?
whole 30 lines, with a greeting before many of them · lost 10 whose last word speech to text lost · think 10 that stop to look for a word · long 8 that tell or dictate. RUNS (1). Temperature 0, no thinking, two calls at once. Invented."""
import collections, concurrent.futures as cf, importlib.util, json, os, statistics as st, sys, time, urllib.request
os.environ.setdefault("OPDIR", "7t")
src = open("pause_wait.py").read(); ns = {}; exec("LINES = " + src.split("LINES = ", 1)[1].split("\nUNREAD", 1)[0], ns); LINES = ns["LINES"]
MORE = ["Hi Lamp. How many people are in the room?", "Hey Lamp. What is on the table?", "Hi Lamp. Can you see me?", "Hello. What did I ask you before?", "Hey Lamp. Good morning.", "Hey Lamp. Turn the volume up, please.", "Okay. And in Celsius?", "Hey Lamp. Which of the two is older?", "Hi. How long does rice take?", "So, what's next?", "And the day after?", "Hey Lamp. Look at this.", "Another one, please.", "Now add six."]
LINES["whole"] = LINES["whole"] + [(x, None) for x in MORE]
Q = open(os.environ.get("ASKS", "../opening/pause_second.md")).read().rstrip(); BASE, KEY = os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"]; assert "/qwen/v1/" in BASE
WAY = {"qwen": (BASE, "qwen/qwen4-35b-a3b", {"chat_template_kwargs": {"enable_thinking": False}}), "deepseek": (BASE.replace("/qwen/v1/", "/deepseek/"), "deepseek-flash", {"thinking": {"type": "disabled"}})}
def ask(side, text, question=None):
    url, model, more = WAY[side]
    body = {"model": model, "temperature": 0, "max_tokens": 8, "messages": [{"role": "system", "content": question or Q}, {"role": "user", "content": text}], **more}
    q = urllib.request.Request(url, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + KEY, "User-Agent": "bench/1"})
    for n in range(2):
        try: return json.load(urllib.request.urlopen(q, timeout=20))["choices"][0]["message"]["content"].strip("*\". \n").split()[0].strip(".,").lower()
        except Exception as e: why = type(e).__name__
    return "FAILED " + why
def told(line, own): return "In view: one person.\nThe one who spoke was facing you before they spoke too.\nSaid before, oldest first:\n" + (f'- 4 s ago, you said: "{own}"\n' if own else "- nothing\n") + f'Just now, voice A said: "{line}"'
def play(j):
    side, kind, line, own = j; at, words = [0.4], ["middle"]; quiet = 0.4 + 0.45
    while True:
        text = told(line, own) + "\nThen silence." + "".join(f" After {q:.1f} s you said middle, and it stayed silent." for q in at) + f" That is {quiet:.1f} s of silence now."
        t0 = time.monotonic(); w = ask(side, text); took = time.monotonic() - t0; words.append(w); at.append(quiet); quiet += took
        if w != "wait" or quiet > float(os.environ.get("MOST", "12")): return dict(side=side, kind=kind, line=line, end=w, at=round(quiet, 2), asks=len(words) - 1, took=round(took, 2))
if __name__ == "__main__":
    J = [(s, k, l, o) for _ in range(int(os.environ.get("RUNS", "1"))) for k, ls in LINES.items() for l, o in ls for s in os.environ.get("SIDES", "qwen,deepseek").split(",")]
    with cf.ThreadPoolExecutor(2) as p: R = list(p.map(play, J))
    json.dump(R, open(os.environ["OUT"], "w"))
    for s in dict.fromkeys(r["side"] for r in R):
        for k in LINES:
            x = [r for r in R if (r["side"], r["kind"]) == (s, k)]; g = [r for r in x if r["end"] in ("done", "ask")]; v = sorted(r["at"] for r in g)
            print(f"ROW | {s} | {k} | speaks {len(g)} of {len(x)}: {dict(collections.Counter(r['end'] for r in x))}" + (f" | least {v[0]:.1f}, middle {st.median(v):.1f}, most {v[-1]:.1f} s | within 2 s {sum(a <= 2 for a in v)}, later than 5 s or never {sum(a > 5 for a in v) + len(x) - len(g)}" if v else ""))
    for r in R:
        if r["kind"] == "whole" and (r["end"] == "wait" or r["at"] > 3): print("   ", r["side"], "|", r["line"], "|", r["end"], r["at"], "s,", r["asks"], "asks")
