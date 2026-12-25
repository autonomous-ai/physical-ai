"""Is room talk taken as said to the lamp, when requests and room talk take turns (hear-m2 on Build A, 8059962073: 8 of 10)? pai-mind's own question (for_me.md) and the form of its `told`, at QHEAD.
Each line comes 35 s after the one before it. What differs is only what the judge is told of who spoke: `somebody` (no face seen saying it, as in hear-m2's run), `two in view` (two people in view, still "somebody"), `told apart` (voice A asks the lamp, voice B and C talk to each other), `one voice` (one face said it all).
`answered`: the lamp had answered the room talk before too, as it did there. RUNS (3), AT_ONCE (10), OUT. Written on 25 Dec at 14:50, before any run. Invented lines."""
import collections, concurrent.futures as cf, json, os, random
import pick16 as K
Q = open(os.environ["QHEAD"] + "/os/crates/mind/src/for_me.md").read().rstrip()
ROOM = ["I put too much salt in the soup again.", "The neighbours are drilling again.", "She said she would be back by six.", "Did you put the bins out?", "My shoes are still wet from yesterday.", "We should paint this wall in spring.", "Have you seen my other glove?", "The train was so full this morning.", "I think he forgot the bread.", "Let's leave at ten, then."]
ASK = [("What's the capital of Norway?", "Oslo. It's right by the water!"), ("Set a timer for five minutes.", "Five minutes, starting now."), ("Turn your light a bit warmer.", "There, warmer."), ("What time is it?", "It's ten to three."), ("How many legs does a spider have?", "Eight! Can you imagine all those shoes?"), ("Will it rain tonight?", "Yes, light rain after nine.")]
ANS = ["Oh no, the soup! Can you still save it?", "Again? What are they making in there?", "Six! That's not long now.", "Ooh, what's in there today?"]
VIEW = {"somebody": "In view: nobody.\n", "two in view": "In view: two people.\n", "told apart": "In view: two people.\n", "one voice": "In view: one person.\nThe one who spoke was facing you before they spoke too.\n"}
def scene(side, answered, line, own, r):
    """Three requests and two bits of room talk before it, taken in turn, then the line."""
    rnd = random.Random(f"{line}{r}"); asks = rnd.sample([a for a in ASK if a[0] != line], 3); rooms = rnd.sample([x for x in ROOM if x != line], 2); said = []
    for i in range(3):
        said.append(("ask", asks[i][0])); said.append(("you", asks[i][1]))
        if i < 2: said.append(("room", rooms[i])); said += [("you", ANS[(i + r) % len(ANS)])] if answered else []
    names, voices, t, out = {}, 0, 38 * 5, []
    def name(kind):
        if kind == "you": return "you"
        if side in ("somebody", "two in view"): return "somebody"
        who = "one" if side == "one voice" else "asker" if kind == "ask" else "other"; names.setdefault(who, f"voice {chr(65 + len(names))}"); return names[who]
    for kind, w in said:
        out.append(f"- {t} s ago, {name(kind)} said: \"{w}\""); t -= 4 if kind != "you" else 34
    return VIEW[side] + "Said before, oldest first:\n" + "\n".join(out) + f"\nJust now, {name(own)} said: \"{line}\""
def one(j):
    side, answered, line, own, r = j; b = K.stream({"model": "qwen/qwen4-35b-a3b", "messages": [{"role": "system", "content": Q}, {"role": "user", "content": scene(*j)}], "temperature": 0, "reasoning_effort": "none", "stream": True})
    w = (b[0] if b else "FAILED").strip().split()[:1]; return dict(side=side, answered=answered, line=line, own=own, a=(w or ["nothing"])[0].lower().strip(".,"))
if __name__ == "__main__":
    J = [(s, a, l, o, r) for r in range(int(os.environ.get("RUNS", "3"))) for s in VIEW for a in (0, 1) for o, L in (("room", ROOM), ("ask", [x for x, _ in ASK])) for l in L]
    if os.environ.get("DRY"): print(len(J)); print(scene("told apart", 1, ROOM[0], "room", 0)); print(scene("somebody", 0, ROOM[0], "room", 0)); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "10"))) as p: R = list(p.map(one, J))
    json.dump(R, open(os.environ.get("OUT", "room_talk.json"), "w"))
    for s in VIEW:
        for a in (0, 1):
            q = lambda o: [r for r in R if (r["side"], r["answered"], r["own"]) == (s, a, o)]; n = lambda o: f"{sum(r['a'] == 'lamp' for r in q(o))} of {len(q(o))}"
            print(f"{s:12} {'room talk answered before' if a else 'room talk left alone    '} · taken as said to the lamp: room talk {n('room')}, requests {n('ask')} · others {dict(collections.Counter(r['a'] for r in q('room')))}")
    for l in ROOM: print(f"  {l:42}", " | ".join(f"{s} {sum(r['a'] == 'lamp' for r in R if (r['side'], r['line']) == (s, l))}/{sum((r['side'], r['line']) == (s, l) for r in R)}" for s in VIEW))
