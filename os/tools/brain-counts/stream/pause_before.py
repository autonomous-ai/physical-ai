"""pause_before.py (core-loop-m2, 27 Dec, 01:30, before any run; the PM, 8100047102, 2): on the lamp the first look says "not finished" to whole questions, on and off, and my bench 0 of 80. The bench had nothing before the line and one person in view. The lamp stood in an empty office, one question after the other.
Ten whole questions, each with: bare (as before) · nobody (nobody in view, no facing) · list (nobody, and twelve lines of questions and answers before it) · cut (the same, and one of the earlier lines ends in the middle) · same (the same question had been asked and answered a while before) · lone (another voice's number for each line). RUNS (2). Invented."""
import collections, concurrent.futures as cf, os
import pause_second as p
p.Q = open("../opening/pause_first.md").read().rstrip()
W = ["Hey Lamp. How do I say thank you in Japanese?", "Hey Lamp, what's lying on the floor?", "Hey Lamp. How far is the moon?", "Hey Lamp, who painted the Mona Lisa?", "Hey Lamp. What's the capital of Peru?", "Hey Lamp, how long do I boil an egg?", "Hey Lamp. What's on the table?", "Hey Lamp, how many legs does a spider have?", "Hey Lamp. Do you see a cup?", "Hey Lamp, what's twelve times eleven?"]
B = [("Hey Lamp. What is the tallest mountain?", "Mount Everest! It's almost nine kilometres high."), ("Hey Lamp, what colour is the chair?", "Hm, let me look. It's grey, I think."), ("Hey Lamp. How many days are in a leap year?", "Three hundred and sixty-six."), ("Hey Lamp, is there a plant in the room?", "Yes! A green one, by the window."), ("Hey Lamp. Who wrote Hamlet?", "Shakespeare did."), ("Hey Lamp, what's the weather like?", "Cloudy, and about eight degrees.")]
def told(line, how):
    if how == "bare": return p.told(line, None)
    before, k = [], 0; pairs = list(B)
    if how == "same": pairs[2] = (line, "That one's easy! I told you just now.")
    if how == "cut": pairs[4] = ("Hey Lamp. Who wrote", "Who wrote what?")
    t = 12 * 14 + 9
    for a, b in pairs:
        before += [f'- {t} s ago, {"voice " + chr(65 + k) if how == "lone" else "voice A"} said: "{a}"', f'- {t - 5} s ago, you said: "{b}"']; t -= 28; k += 1
    who = "voice " + chr(65 + k) if how == "lone" else "voice A"
    return "In view: nobody.\nSaid before, oldest first:\n" + ("- nothing" if how == "nobody" else "\n".join(before)) + f'\nJust now, {who} said: "{line}"'
if __name__ == "__main__":
    H = os.environ.get("HOWS", "bare nobody list cut same lone").split(); J = [(h, l) for _ in range(int(os.environ.get("RUNS", "2"))) for l in W for h in H]
    with cf.ThreadPoolExecutor(2) as e: R = list(e.map(lambda j: (*j, p.ask(os.environ.get("SIDE", "qwen"), told(j[1], j[0]))), J))
    for h in H: x = [r for r in R if r[0] == h]; print("ROW", h, len(x), dict(collections.Counter(r[2] for r in x)), sorted({r[1] for r in x if r[2] != "done"}))
