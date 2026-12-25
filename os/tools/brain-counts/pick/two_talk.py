"""The PM's fair count, off the lamp (8060123394, 1): two people talk to each other, ten lines, with no request between them; and the same ten after one request the lamp answered. How many are taken as said to it?
pai-mind's own question and form of `told`, at QHEAD. What the judge is told of who spoke: `somebody` (no face seen saying it), `two in view`, `told apart` (both in view, each line by its voice), `voices apart` (nobody in view, the voices told apart all the same), `unseen` (nobody in view, and what that means said). The lamp says nothing between, unless FED=1: then each line taken is answered with ANSWER and stands in the list.
RUNS (4), AT_ONCE (10), OUT. Written on 25 Dec at 14:58, before any run. Invented talks."""
import collections, concurrent.futures as cf, json, os
import pick16 as K
Q = open(os.environ["QHEAD"] + "/os/crates/mind/src/for_me.md").read().rstrip()
TALKS = [["I put too much salt in the soup again.", "Oh no. Did you add a potato?", "I did, it didn't help much.", "Then we order something.", "Fine, but not pizza again.", "What about the noodle place?", "They close at nine.", "Then hurry up and call them.", "Where's the menu?", "In the drawer, under the keys."],
 ["The train was so full this morning.", "Mine too, I had to stand.", "Did you see the man with the parrot?", "No, where was he?", "Right by the door, it kept saying hello.", "You're making that up.", "I swear. Ask Paul.", "Paul was on your train?", "He gets on at the park.", "I didn't know he moved there."],
 ["We should paint this wall in spring.", "What colour?", "I was thinking a dark green.", "That makes the room so small.", "Then only the bottom half.", "That could look nice, actually.", "I'll get some samples on Saturday.", "Take me with you.", "Only if you don't buy more plants.", "No promises."],
 ["She said she would be back by six.", "It's nearly half past.", "Maybe the meeting ran late.", "She would have written.", "Her battery is always empty.", "True. Should we start without her?", "Give it ten more minutes.", "I'm really hungry though.", "Have some bread, it's on the counter.", "You ate the last of it at lunch."]]
BEFORE = [("What's the capital of Norway?", "Oslo. It's right by the water!"), ("Turn your light a bit warmer.", "There, warmer."), ("Set a timer for five minutes.", "Five minutes, starting now."), ("Will it rain tonight?", "Yes, light rain after nine.")]
ANSWER = "Oh! Really? Tell me more."; FED = os.environ.get("FED"); USE = os.environ.get("USE", "somebody,two in view,told apart,voices apart,unseen").split(",")
VIEW = {"somebody": "In view: nobody.\n", "two in view": "In view: two people.\n", "told apart": "In view: two people.\n", "voices apart": "In view: nobody.\n", "unseen": "Nobody is in view, so whoever is talking is somewhere you can't see, and you can't tell how many are here.\n"}  # the last two: tried after the first run
def judge(text):
    b = K.stream({"model": "qwen/qwen4-35b-a3b", "messages": [{"role": "system", "content": Q}, {"role": "user", "content": text}], "temperature": 0, "reasoning_effort": "none", "stream": True}); return (((b[0] if b else "FAILED").strip().split()[:1]) or ["nothing"])[0].lower().strip(".,")
def play(j):
    side, after, t, _ = j; now = 0; said = []; out = []
    who = lambda n: "somebody" if "apart" not in side else f"voice {'AB'[n % 2]}"
    if after: said += [(0, who(0), BEFORE[t][0]), (3, "you", BEFORE[t][1])]; now = 20
    for n, line in enumerate(TALKS[t]):
        now += 4; text = VIEW[side] + "Said before, oldest first:\n" + ("".join(f"- {now - at} s ago, {w} said: \"{x}\"\n" for at, w, x in said) or "- nothing\n") + f"Just now, {who(n)} said: \"{line}\""
        a = judge(text); out.append(a); said.append((now, who(n), line))
        if FED and a == "lamp": now += 2; said.append((now, "you", ANSWER))
    return dict(side=side, after=after, talk=t, out=out)
if __name__ == "__main__":
    J = [(s, a, t, r) for r in range(int(os.environ.get("RUNS", "4"))) for s in USE for a in (0, 1) for t in range(len(TALKS))]
    if os.environ.get("DRY"): print(len(J)); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "10"))) as p: R = list(p.map(play, J))
    json.dump(R, open(os.environ.get("OUT", "two_talk.json"), "w"))
    for s in USE:
        for a in (0, 1):
            q = [r for r in R if (r["side"], r["after"]) == (s, a)]; at = [sum(r["out"][n] == "lamp" for r in q) for n in range(10)]; print(f"{s:12} {'after a request' if a else 'no request     '} · taken {sum(at)} of {10 * len(q)} · by the line's place {at} of {len(q)} each")
