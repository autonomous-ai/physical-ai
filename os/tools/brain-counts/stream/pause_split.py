"""pause_split.py (core-loop-m2, 27 Dec, 07:57, before any run; hear-m2, 8107769819, 2: a whole sentence once called "middle" stays so). After the first "middle" (0.4 s) and a silence that goes on:
built   at_a_longer_pause.md: done, wait or ask, told each earlier "you said middle"
split   two questions, each with one thing in it. Once, of the words alone, told no silence and no earlier word of its own: at_a_pause_yours.md (done or middle). And as the silence grows, of the silence alone: pause_silent.md (wait or ask)
alone   (08:12) split, and the silence is asked about with their words alone, without the room: with it, it said wait 14 of 15 times to a line that had lost its end
forced  (08:16) alone, as if the first word had been a wrong "middle": what a whole sentence gets then
The silence is AT, not real time. pause_second.py's lines (30 whole, 10 lost their last word, 10 look for a word, 8 tell or dictate), and MORE. Right: whole: done, soon. The others: never done; "ask" for lost sooner than for think and long. ROOM=1 (08:02): six earlier lines of the room stand before it, as on the lamp. RUNS, two calls at once. Qwen, temperature 0. Invented."""
import collections, concurrent.futures as cf, json, os, statistics as st
import pause_second as P
O = "../opening/"; LONGER, YOURS, SILENT = (open(O + f).read().rstrip() for f in ("u7_at_a_longer_pause.md", "u7_at_a_pause_yours.md", "pause_silent.md"))
if os.environ.get("ROOM"):  # the room's earlier lines, another set for every line
    B = [("voice B", "I'll be back around six, don't wait for me."), ("lamp", "It's ten past two."), ("voice A", "Did you see my blue folder?"), ("voice B", "It's under the newspapers, I think."), ("voice A", "Ah, there it is."), ("lamp", "Your timer has eight minutes left."), ("voice B", "They're coming on Sunday after all."), ("voice A", "Then we need more chairs."), ("voice A", "How far is it to Lisbon?"), ("lamp", "About three hours by plane."), ("voice B", "I like the soup, what's in it?"), ("voice A", "Mostly leeks.")]
    _t = P.told
    def told(line, own):
        n = sum(map(ord, line)) % 6; ago = [95, 71, 52, 38, 27, 14]; t = _t(line, own)
        r = "\n".join(f'- {a} s ago, {"you" if w == "lamp" else w} said: "{x}"' for a, (w, x) in zip(ago, B[n:n + 6])); at = "Said before, oldest first:\n"
        return t.replace(at + "- nothing", at + r).replace(at + "- 4 s", at + r + "\n- 4 s")
    P.told = told
AT = [0.8, 1.3, 2, 3, 4.5, 6.5, 9, 12, 16, 22, 30]  # to 30 from 08:18
if os.environ.get("SILENT"): SILENT = open(O + os.environ["SILENT"]).read().rstrip()
if os.environ.get("KINDS"): L_ = os.environ["KINDS"].split(",")
L = {k: list(v) for k, v in P.LINES.items()}
L["whole"] += [("What is 72 degrees Fahrenheit in Celsius?", None), ("Is it going to rain?", None), ("Hey Lamp. Tell me about the moon.", None), ("Not today.", "Shall we go through your list?"), ("Hey Lamp, cancel the timer.", None), ("I passed my exam!", None), ("Louder.", None), ("What did you say?", "It's seven now."), ("And tomorrow?", "Today it stays dry."), ("Hey Lamp. How do I get wine out of a shirt?", None)]
L["lost"] += [(x, None) for x in ["Hey Lamp, remind me to call", "What's the weather in", "Turn the light to", "How long do I boil", "Tell me a story about"]]
def play(j):
    side, kind, line, own = j; words = []
    if side not in ("built", "forced"):
        words.append(P.ask("qwen", P.told(line, own), YOURS))
        if words[0] == "done": return dict(side=side, kind=kind, line=line, end="done", at=AT[0], words=words)
    for n, quiet in enumerate(AT):
        if side == "built": text, q = P.told(line, own) + "\nThen silence." + "".join(f" After {x:.1f} s you said middle, and it stayed silent." for x in [0.4] + AT[:n]) + f" That is {quiet:.1f} s of silence now.", LONGER
        elif side in ("alone", "forced"): text, q = f'They said: "{line}"\nThen silence, for {quiet:.1f} s now.', SILENT
        else: text, q = P.told(line, own) + f"\nThen silence, for {quiet:.1f} s now.", SILENT
        w = P.ask("qwen", text, q); words.append(w)
        if w != "wait": return dict(side=side, kind=kind, line=line, end=w, at=quiet, words=words)
    return dict(side=side, kind=kind, line=line, end="wait", at=99, words=words)
if __name__ == "__main__":
    if os.environ.get("KINDS"): [L.pop(k) for k in list(L) if k not in L_]
    S = os.environ.get("SIDES", "built,split").split(","); J = [(s, k, l, o) for _ in range(int(os.environ.get("RUNS", "1"))) for k, ls in L.items() for l, o in ls for s in S]
    with cf.ThreadPoolExecutor(2) as p: R = list(p.map(play, J))
    json.dump(R, open(os.environ["OUT"], "w"))
    for s in S:
        for k in L:
            x = [r for r in R if (r["side"], r["kind"]) == (s, k)]; v = sorted(r["at"] for r in x if r["end"] == "ask")
            print(f"ROW | {s} | {k} | of {len(x)}: {dict(collections.Counter(r['end'] for r in x))}" + (f" | ask at least {v[0]}, middle {st.median(v)}, most {v[-1]} s" if v else ""))
    for r in R:
        if (r["kind"] == "whole") != (r["end"] == "done"): print("   ", r["side"], r["kind"], "|", r["line"], "|", r["end"], r["at"])
