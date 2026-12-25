"""Does the judge do better when it is told which voice said a line (Hear 2's ac090b6615; the three kinds are Reviewer 1's, 8062084445)? pai-mind's own question (for_me.md) and the form of its `told`, at QHEAD; nobody's face is seen saying anything.
Kinds: `talk` (one of two people asked the lamp something and was answered; then the two talk to each other, and the line goes on with that) and `goes on` (one person goes on with the lamp, without its name).
Told: `somebody` (as today), `right` (each voice its own letter), `as one` (both told as one voice, as two alike ones would be). `by`: who says the line, the one who had asked the lamp or the other.
One ask at a time, none sent twice; PAUSE holds it between two; three failures in a row end it. ROUNDS (2), LOG, OUT. Written on 25 Dec at 16:37, before any run. Invented lines."""
import json, os, random, time, urllib.request
Q = open(os.environ["QHEAD"] + "/os/crates/mind/src/for_me.md").read().rstrip()
ASK = [("What's the capital of Norway?", "Oslo. It's right by the water!", "And of Sweden?"), ("Set a timer for five minutes.", "Five minutes, starting now.", "Make it ten."), ("Turn your light a bit warmer.", "There, warmer.", "A bit more."), ("What time is it?", "It's ten to three.", "And in New York?"), ("How many legs does a spider have?", "Eight! Can you imagine all those shoes?", "How many does a crab have?"), ("Will it rain tonight?", "Yes, light rain after nine.", "So do I need an umbrella?")]
TALK = [("I put too much salt in the soup again.", "Can you still save it?", "I could add a potato."), ("Did you put the bins out?", "Not yet.", "Can you do it before eight?"), ("The neighbours are drilling again.", "Since when?", "Since seven this morning."), ("Have you seen my other glove?", "Look in the car.", "What would it do in the car?"), ("We should paint this wall in spring.", "Which colour?", "What about green?"), ("She said she would be back by six.", "Did she take the key?", "I think so."), ("The train was so full this morning.", "Did you get a seat?", "No, I stood all the way."), ("Let's leave at ten, then.", "Is that not too late?", "How long does it take?")]
def scene(kind, told, by, n, r):
    rnd = random.Random(f"{kind}{n}{r}"); line = []
    if kind == "goes on":
        q, a, line_ = ASK[n]; past = [("A", q), ("you", a)]; own = "A"
    else:
        q, a, _ = ASK[rnd.randrange(len(ASK))]; one, two, line_ = TALK[n]; own = "A" if by == "asker" else "B"; other = "B" if own == "A" else "A"; past = [("A", q), ("you", a), (own, one), (other, two)]
    at = {"goes on": [16, 13], "talk": [44, 40, 12, 8]}[kind]; seen = {}
    def name(who):
        if who == "you": return "you"
        return "somebody" if told == "somebody" else "voice A" if told == "as one" else "voice " + seen.setdefault(who, chr(65 + len(seen)))
    out = [f"- {t} s ago, {name(w)} said: \"{x}\"" for t, (w, x) in zip(at, past)]
    return "In view: nobody.\nSaid before, oldest first:\n" + "\n".join(out) + f"\nJust now, {name(own)} said: \"{line_}\""
J = [(k, t, by, n, r) for r in range(int(os.environ.get("ROUNDS", "2"))) for k, tolds, bys, N in (("talk", ("somebody", "right", "as one"), ("asker", "other"), len(TALK)), ("goes on", ("somebody", "right"), ("asker",), len(ASK))) for n in range(N) for by in bys for t in tolds]
if __name__ == "__main__":
    if os.environ.get("DRY"): print(len(J)); [print(scene(*j), "\n") for j in (("talk", "right", "other", 0, 0), ("talk", "as one", "asker", 1, 0), ("goes on", "right", "asker", 1, 0))]; raise SystemExit
    AT = os.environ["LAMP_SENSOR_RELAY_BASE"]; assert "/qwen/" in AT; bad = 0
    for j in J:
        while os.path.exists(os.environ["PAUSE"]): time.sleep(2)
        body = {"model": "qwen/qwen4-35b-a3b", "messages": [{"role": "system", "content": Q}, {"role": "user", "content": scene(*j)}], "temperature": 0, "reasoning_effort": "none", "stream": False}; t = time.monotonic()
        try:
            a = json.loads(urllib.request.urlopen(urllib.request.Request(AT, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"}), timeout=60).read())["choices"][0]["message"]["content"]; bad = 0
            open(os.environ["OUT"], "a").write(json.dumps(dict(kind=j[0], told=j[1], by=j[2], n=j[3], r=j[4], a=a.strip()[:60], took=round(time.monotonic() - t, 2), at=time.strftime("%H:%M:%S"))) + "\n")
        except Exception as e:
            bad += 1; open(os.environ["OUT"], "a").write(json.dumps(dict(failed=type(e).__name__, at=time.strftime("%H:%M:%S"))) + "\n"); time.sleep(5)
            if bad == 3: break
