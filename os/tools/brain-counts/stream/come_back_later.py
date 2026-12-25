"""come_back_later.py (core-loop-m2, 26 Dec, written at 01:21, before any run; Reviewer 1's question in 8072998583): "Before that you had not seen them for 1 h" stands in every moment of the whole stay. Does it greet them again ten minutes later?
A step after a saved step of come_back.py (side `told`, STEPS) in which it had greeted them: its own record stands, ten minutes of nothing new, then a moment in which they look up from their work.
  stays  both sentences still stand (as built)     once  they stood in the first moment alone
Again = its `talk:` greets (hello, hi, welcome, back, good morning) or asks again what it asked before. Every line is printed. RUNS (1), KINDS, OUT. One ask at a time."""
import collections, json, os, random, re, sys
import come_back as C
STEPS = [r for r in json.load(open(os.environ["STEPS"])) if r["side"] == "told" and r["kind"] in os.environ.get("KINDS", "hour,morning,friend").split(",") and r["says"]]
CASE = {(c["kind"], c["talk"]): c for c in C.D["cases"] if c["side"] == "told"}
GREET = r"(?i)\b(hello|hi|hey|welcome|back|good morning|greet)\b"
def later(r, side):
    *before, now = CASE[(r["kind"], r["talk"])]["messages"]; t = now["content"]
    hh, mm = map(int, re.search(r"It is (\d\d):(\d\d)", t).groups()); m = hh * 60 + mm + 10; clock = f"{m // 60:02d}:{m % 60:02d}"; day = re.search(r"It is [\d:]+ on (\w+)", t)[1]
    t = re.sub(r"It is \d\d:\d\d", f"It is {clock}", t).replace("A new moment (change).", "A new moment (looks up).").replace('"here_s":1', '"here_s":601').replace(", for 1 s.", ", for 10 min.")
    t = re.sub(r"(?ms)^Events since the last moment:\n.*", "Events since the last moment:\n  - 1 s ago: looks at you (f1)\nNothing has been said for 10 min.\n", t)
    if side == "once":
        t = re.sub(r" Before that you had not seen them for [^.]*\.", "", t); t = re.sub(r"(?ms)^The last you two talked, before they came now.*?(?=^Your eyes)", "", t)
    done = f"At {hh:02d}:{mm:02d} on {day}:\n  - you said: \"{SAID[r['says']] if r['says'] in SAID else 'Hi! You are back!'}\"\nFrom {hh:02d}:{mm:02d} to {clock} on {day}, 40 moments alike: they work at the desk, nothing new."
    return [*before, {"role": "user", "content": now["content"]}, {"role": "assistant", "content": r["raw"]}, {"role": "user", "content": done}, {"role": "assistant", "content": "seeing: them at the desk, working\nlistening: nothing\nthe people: one, busy\nthe mood: calm\nawareness: they work, all is quiet\nthought: nothing new\nattending: nothing\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: they are back and working\nactions: none"}, {"role": "user", "content": t}]
SAID = {}
if __name__ == "__main__":
    J = [(r, s) for r in STEPS for s in ("stays", "once")] * int(os.environ.get("RUNS", "1")); random.shuffle(J); R = []
    if os.environ.get("SHOW1"): print(json.dumps(later(STEPS[0], os.environ["SHOW1"])[-3:], ensure_ascii=False, indent=1)); sys.exit()
    for r, s in J:
        *b, now = later(r, s)
        try: raw = C.stream_see.call([*b, {"role": "user", "content": [{"type": "text", "text": now["content"]}, {"type": "image_url", "image_url": {"url": C.PICTURE}}]}])
        except Exception as e: print("failed ask:", type(e).__name__, getattr(e, "code", "")); continue
        says = C.talks(raw); R.append(dict(kind=r["kind"], talk=r["talk"], side=s, first=r["says"], says=says, again=bool(re.search(GREET, says)), about=bool(re.search("(?i)" + C.D["talks"][r["talk"]]["about_right"], says)), raw=raw)); json.dump(R, open(os.environ["OUT"], "w"))
    for s in ("stays", "once"): x = [r for r in R if r["side"] == s]; print(s, len(x), "| says something", sum(bool(r["says"]) for r in x), "| greets again", sum(r["again"] for r in x), "| asks about what they told", sum(r["about"] for r in x))
    for r in sorted(R, key=lambda r: (r["side"], r["kind"])):
        if r["says"]: print("  ", r["side"], "|", r["kind"], "|", C.D["talks"][r["talk"]]["heard"][:32], "|", r["first"][:30], "|", r["says"][:120])
