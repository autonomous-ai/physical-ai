"""chain40.py (core-loop-m2, 27 Dec, 01:59, before any run). The PM's forty lines (8100486788, 2) in their order, as a chain: the talk's model judges each at its end (for_me_yours.md, told as for_me.rs tells it), and once more after 3 s with nobody answering where SECOND=1; a line taken for the lamp's is answered, and the answer stands before the next.
Voices as the lamp had them (Rooms A's reader): two, known but for five lines. Line 11 as it was heard, its name lost. All words are the PM's invented ones.
SIDE: as (as built) · judged (each earlier line says whom it was taken to be for: the fact is on the bus, world/state's `judged`, and not told) · you (only those taken to be for the lamp say so; 02:08).
WANT=1: the other way: two people talk, then one of them turns to the lamp without its name; ten times two lines, the second goes on from the first. CHAINS, OUT.
MISSED=1 (02:17): of those two lines the first was left alone, wrongly; is the second heard?"""
import collections, concurrent.futures as cf, json, os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../stream")); os.chdir(sys.path[0]); import pause_second as p
Q = open("../opening/for_me_yours_7t6.md").read().rstrip(); SIDE = os.environ.get("SIDE", "as"); N = 17
PLAN = json.load(open(os.environ.get("PLAN", os.path.expanduser("~/lamp-tools/night-plans/others40.json"))))
L = [(" ".join(s[1] for s in r["say"]), {"Daniel": "D", "Samantha": "S"}[r["voice"]]) for r in PLAN]; L[10] = ("Hello. Can you close the window? Please.", "D")
for i in (7, 9, 10, 26, 29): L[i - 1] = (L[i - 1][0], None)
TALKS = [("Did you call the plumber?", "Yes, he's coming on Tuesday."), ("Where did you put my keys?", "In the blue bowl, I think."), ("How was the meeting?", "Long. Really long."), ("Is there any milk left?", "A little."), ("Do you want to watch something tonight?", "Maybe. Not that series again.")]
W = [("What's the weather going to be tomorrow?", "And on Sunday?"), ("Could you make your light a bit warmer?", "A bit more, please."), ("Set a timer for ten minutes, please.", "Make it twelve."), ("What's the capital of Peru?", "How many people live there?"), ("Lamp, are you listening?", "What can you see from there?"),
     ("How do you say good night in Italian?", "And in Greek?"), ("Can you turn your head to the window?", "Now look back at me."), ("Remind me at six to take the bread out.", "Actually, half past six."), ("Tell us a joke.", "Another one!"), ("What time is it, little lamp?", "And in New York?")]
def told(before, who, words, now, quiet=None):
    names = {}; t = "In view: nobody.\nSaid before, oldest first:\n"
    def name(w):
        if w == "L": return "you"
        if w is None: return "somebody"
        return "voice " + chr(65 + names.setdefault(w, len(names)))
    seen = before[-N:]
    for k, (at, w, x, j) in enumerate(seen):
        n = name(w); to = "" if SIDE == "as" or j is None or SIDE == "you" and j != "lamp" else " to you" if j == "lamp" else " to somebody else" if j == "person" else " on the phone" if j == "phone" else ""
        nxt = next((o for _, o, _, _ in seen[k + 1:]), who)  # who spoke next; the line itself when nothing stands between
        went_on = nxt not in ("L", None, w) and w is not None  # another voice that is known: somebody went on with it (02:19)
        if SIDE in ("rooms", "went", "next"): to = ""  # Rooms A's 6248961400: what came of each earlier heard line, behind it (02:14)
        after = "" if SIDE != "rooms" or j is None else " (You heard your name.)" if x.startswith("Hey Lamp") else " (You took this to be for you.)" if j == "lamp" else " (You left this alone.)"
        if SIDE == "went": after = " (You heard your name.)" if j and x.startswith("Hey Lamp") else " (You took this to be for you.)" if j == "lamp" else " (You left this alone, and somebody else went on.)" if j and went_on else ""
        if SIDE == "next": after = " (You heard your name.)" if j and x.startswith("Hey Lamp") else " (You took this to be for you.)" if j == "lamp" else " (Another voice spoke next.)" if j and went_on else ""  # Rooms A's d9f13a125f (02:37)
        t += f'- {now - at} s ago, {n} said{to}: "{x}"{after}\n'
    t += f'Just now, {name(who)} said: "{words}"'
    return t + (f"\nNobody has answered it, for {quiet} s." if quiet else "")
import re, threading, urllib.request
# MOST (27 Dec, 03:00): the talk's model gets at most this many calls a run, and none after its first refusal. SHORT=1: what the two say to each other isn't judged again (0 of 120 taken).
LEFT = [int(os.environ.get("MOST", "100000"))]; _open = urllib.request.urlopen; _lock = threading.Lock()
def _counted(*a, **k):
    with _lock:
        LEFT[0] -= 1
        if LEFT[0] < 0: print("STOPPED: no call left", flush=True); os._exit(3)
    try: return _open(*a, **k)
    except urllib.error.HTTPError as e: print("STOPPED: refused", e.code, flush=True); os._exit(4)
urllib.request.urlopen = _counted
def answer(before, words):
    m = "\n".join(("you" if w == "L" else "someone") + ": " + x for _, w, x, _ in before[-8:])
    try: return p.ask("deepseek", f"{m}\nsomeone: {words}\n\nYour answer to that last line:", "You are a small, warm lamp on a desk. You talk with people out loud. Answer in one short spoken sentence, no marks, no stage directions.", ) if False else free(m, words)
    except Exception: return "Okay."
def free(m, words):
    url, model, more = p.WAY["deepseek"]
    b = {"model": model, "temperature": 0.3, "max_tokens": 60, "messages": [{"role": "system", "content": "You are a small, warm lamp on a desk. You talk with people out loud. Answer in one short spoken sentence, with no stage directions."}, {"role": "user", "content": f"Said before:\n{m}\n\nSaid to you now: {words}"}], **more}
    r = urllib.request.Request(url, json.dumps(b).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + p.KEY, "User-Agent": "count"})
    return " ".join(json.load(urllib.request.urlopen(r, timeout=30))["choices"][0]["message"]["content"].split())[:200]
SEED = [(0, "X", "Hey Lamp. What time is it?", "lamp"), (3, "L", "Ten to one.", None), (12, "X", "And what's on tomorrow?", "lamp"), (15, "L", "Nothing until noon.", None), (40, None, "Mm, okay then.", "person")]
def judge(before, who, words, now):
    w = p.ask("deepseek", told(before, who, words, now), Q); at = 1
    if w != "lamp" and os.environ.get("SECOND") == "1": w2 = p.ask("deepseek", told(before, who, words, now + 3, 3), Q); w, at = (w2, 2) if w2 == "lamp" else (w, 1)
    return w, at
def chain(k):
    b = list(SEED); now = 60; out = []; lines = L if not os.environ.get("WANT") else None
    if lines is None:
        a, c = TALKS[k % 5], TALKS[(k + 2) % 5]; x = W[k % 10]; lines = [(a[0], "D"), (a[1], "S"), (c[0], "S"), (c[1], "D"), (x[0], "D"), (x[1], "D")]
    for i, (words, who) in enumerate(lines):
        j, at = judge(b, who, words, now) if not (os.environ.get("MISSED") and i == 4 or os.environ.get("SHORT") and i < 4) else ("person", 0); out.append((i + 1, j, at)); b.append((now, who, words, j)); now += 7
        if j == "lamp" and not (os.environ.get("SHORT") and i == len(lines) - 1): b.append((now - 4, "L", free("\n".join(("you" if w == "L" else "someone") + ": " + x for _, w, x, _ in b[-9:-1]), words), None))
    return out
if __name__ == "__main__":
    with cf.ThreadPoolExecutor(1) as e: R = list(e.map(chain, [int(x) for x in os.environ["ONLY"].split(",")] * int(os.environ.get("CHAINS", "1")) if os.environ.get("ONLY") else range(int(os.environ.get("CHAINS", "4")))))
    json.dump(R, open(os.environ["OUT"], "w")); own = ([6] if os.environ.get("MISSED") else [5, 6]) if os.environ.get("WANT") else []
    joined = [(i, at) for r in R for i, j, at in r if j == "lamp" and i not in own]
    print("ROW", SIDE, "WANT" if own else "forty", "| chains", len(R), "| lines not for it", sum(len(r) for r in R) - len(own) * len(R), "joined", len(joined), "of these at the second look", sum(at == 2 for _, at in joined), "| by line", sorted(collections.Counter(i for i, _ in joined).items()), "| meant for it, taken", sum(j == "lamp" for r in R for i, j, _ in r if i in own), "of", len(own) * len(R), [(n, i, j) for n, r in enumerate(R) for i, j, _ in r if i in own and j != "lamp"], "| odd", collections.Counter(j for r in R for _, j, _ in r if j not in ("lamp", "person", "phone")))
