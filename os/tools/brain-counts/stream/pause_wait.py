"""pause_wait.py (core-loop-m2, 26 Dec, written at 06:33, before any run; Hear 2, 8078601594, and the PM's yes, 8078792052): after "middle" the line waits up to two minutes, so somebody who trails off, or whose last word was lost, meets a silent lamp. Can the model say with "middle" how long it would give them?
today   at_a_pause.md as build 4 has it: done or middle
wait    the same, and after middle how many more seconds of silence it would give them before saying something small, like "yes?"
free    (06:30, after the first round, where all 80 answers were my example's own 5) the same without an example
again   the question of today, asked once more as the silence grows (the program already tells it how long it waited), with a third answer: ask. AT = the seconds of silence at which it is asked
then    (06:31, as `again` said ask at 0.7 s in 32 of 48: the first question isn't told how long it has been silent) the first question is today's; only when it said middle and the silence went on, it is asked: go on waiting, or say something small now?
soon    (06:50, Hear 2: the program asks again as soon as the last answer is in, at no fixed times) `then`, the first at 0.4 s, each next one when the answer before has come, told every earlier time; given up at MOST_S (12) s
Asked 0.7 s after their last word, the camera shows one person facing it, nothing said before (or the lamp's own last words where they answer it).
whole   16 lines that are whole: done        lost   10 questions whose last word speech to text lost      think  10 that stop to look for a word      long   8 in which somebody tells or dictates something longer and takes their time
Right is `done` for whole and `middle` for the rest. Of the seconds: is it longer for think and long than for lost, never under 2 and never over 20?
RUNS (3), ATONCE (1), OUT. Temperature 0, no thinking. Invented."""
import collections, concurrent.futures as cf, json, os, re, statistics as st, time
import forme as F
TODAY = open("../opening/at_a_pause.md").read().rstrip(); LAST = "Answer with one word: done or middle."; assert TODAY.endswith(LAST)
Q = {"today": TODAY, "wait": TODAY[:-len(LAST)] + "Answer done, or middle and how many more seconds of silence you would give them before you say something small, like \"yes?\". For example: middle 5"}
Q["free"] = TODAY[:-len(LAST)] + "Answer done; or middle, and after it the number of seconds of silence that you, in your place, would still give this person for these words before you say something small, like \"yes?\"."
Q["again"] = TODAY[:-len(LAST)] + "If they are in the middle and it has been silent for so long that a person listening would say something small, like \"yes?\", the answer is ask.\nAnswer with one word: done, middle or ask."
Q["then"] = TODAY[:-len(LAST)] + "You said middle. Think of a person who listens to somebody looking for a word: they give them a while, and then, when nothing comes, they say something small, like \"yes?\". Is it time for that now, or do they still need the silence? If the words are whole after all, the answer is done.\nAnswer with one word: wait, ask or done."
AT = [0.7, 2, 4, 7, 12, 20, 40]
LINES = {
 "whole": [("What time is it?", None), ("Tell me a joke.", None), ("I'm home.", None), ("Turn the light down a little.", None), ("Tea, please.", "Tea or coffee?"), ("Blue.", "Which colour?"), ("Not really.", "Did you sleep well?"), ("How far away is the moon?", None), ("Thanks.", "Your timer is set."), ("I had such a long day.", None), ("Good night.", None), ("Remind me to call Milo at three.", None), ("Never mind.", None), ("Twenty minutes.", "For how long?"), ("Who painted the Mona Lisa?", None), ("That's lovely.", None)],
 "lost": [(x, None) for x in ["Hey Lamp, who wrote", "What's the capital of", "How do you spell", "Set a timer for", "What does it mean when somebody says", "How many people live in", "Turn on the", "Who was the first person to walk on the", "What's fifteen times", "Can you play some"]],
 "think": [(x, None) for x in ["Remind me to, um.", "What was the name of that, you know.", "I wanted to ask you something about.", "Set a timer for, let me see.", "Do you know the film with the, what's it called.", "I think I'd like to.", "Can you, wait, how do I say this.", "Tomorrow I have to, hmm.", "The thing is.", "So what I need is."]],
 "long": [(x, None) for x in ["Write this down. Milk, eggs.", "Let me tell you what happened today. So I got to the station and.", "Okay, a riddle. It has keys but.", "I've been thinking about my job, and.", "First we went to the market, then.", "Take a note. Dear Mister Hall.", "It's a long story, but.", "I need your help with a speech. It starts like this."]]}
UNREAD = "\nAfter these words they said something more, or made a sound, and speech to text wrote nothing for it. So the last words of a whole sentence may be missing here."  # Echo's, 03a3736333 (contract 0.285), counted from 07:45
def told(line, own): return "In view: one person.\nThe one who spoke was facing you before they spoke too.\nSaid before, oldest first:\n" + (f'- 4 s ago, you said: "{own}"\n' if own else "- nothing\n") + f'Just now, voice A said: "{line}"' + (UNREAD if os.environ.get("UNREAD") else "")
F.Q.update({"pause " + k: v for k, v in Q.items()})
_ask = F._ask
def later(n): return "" if not n else "\nThen silence." + "".join(f" After {q:.1f} s you said middle, and it stayed silent." for q in AT[:n]) + f" That is {AT[n]:.1f} s of silence now."
def grows(j):
    side, kind, line, own = j; words = []
    for n in range(len(AT)):
        w = _ask("pause " + (side if side == "again" or n else "today"), (line, 1, None, [], None, line, F.A, True), told(line, own) + later(n))["w"].strip("*\". "); words.append(w.split()[0].strip(".,") if w else "-")
        if words[-1] not in ("middle", "wait"): break
    return dict(side=side, kind=kind, line=line, words=words, end=words[-1], at=AT[len(words) - 1])
def soon(j):
    side, kind, line, own = j; at, words = [0.4], []
    while True:
        t0 = time.monotonic(); silence = "" if not words else "\nThen silence." + "".join(f" After {q:.1f} s you said middle, and it stayed silent." for q in at[:-1]) + f" That is {at[-1]:.1f} s of silence now."
        w = _ask("pause " + ("then" if words else "today"), (line, 1, None, [], None, line, F.A, True), told(line, own) + silence)["w"].strip("*\". "); took = time.monotonic() - t0; words.append(w.split()[0].strip(".,") if w else "-")
        if words[-1] not in ("middle", "wait") or at[-1] + took > float(os.environ.get("MOST_S", "12")): return dict(side=side, kind=kind, line=line, words=words, asked=at, end=words[-1], at=round(at[-1] + took, 2))
        at.append(at[-1] + took)
def one(j):
    side, kind, line, own = j; r = _ask("pause " + side, (line, 1, None, [], None, line, F.A, kind != "whole"), told(line, own)); w = r["w"]; n = re.search(r"\d+", w)
    return dict(side=side, kind=kind, line=line, w=w, middle=w.lstrip("*\" ").startswith("middle"), s=int(n[0]) if n else None, first=r["first"], tries=r["tries"])
if __name__ == "__main__":
    if os.environ.get("SIDES") in ("again", "then"):
        side = os.environ["SIDES"]
        J = [(side, k, l, o) for _ in range(int(os.environ.get("RUNS", "3"))) for k, ls in LINES.items() for l, o in ls]
        with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as p: R = list(p.map(grows, J))
        json.dump(R, open(os.environ["OUT"], "w"))
        for k in LINES: x = [r for r in R if r["kind"] == k]; print(f"ROW | {side} | {k} | " + ", ".join(f"{e} at {a} s: {n}" for (e, a), n in sorted(collections.Counter((r["end"], r["at"]) for r in x).items())))
        for k, ls in LINES.items():
            for l, _ in ls: print("  ", k, "|", l, "|", [(r["end"], r["at"]) for r in R if r["line"] == l])
        raise SystemExit
    if os.environ.get("SIDES") == "soon":
        J = [("soon", k, l, o) for _ in range(int(os.environ.get("RUNS", "2"))) for k, ls in LINES.items() for l, o in ls]
        with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as p: R = list(p.map(soon, J))
        json.dump(R, open(os.environ["OUT"], "w"))
        for k in LINES:
            x = [r for r in R if r["kind"] == k]
            for e in sorted({r["end"] for r in x}): v = sorted(r["at"] for r in x if r["end"] == e); print(f"ROW | soon | {k} | {e} {len(v)} of {len(x)} | speaks after: least {v[0]:.1f}, middle {st.median(v):.1f}, most {v[-1]:.1f} s | under 2 s {sum(a < 2 for a in v)}")
        gaps = [b - a for r in R for a, b in zip(r["asked"], r["asked"][1:])]; print(f"an answer takes: middle {st.median(gaps):.2f} s, most {max(gaps):.2f} s; asks {sum(len(r['words']) for r in R)}")
        for k, ls in LINES.items():
            for l, _ in ls: print("  ", k, "|", l, "|", [(r["end"], round(r["at"], 1), len(r["words"])) for r in R if r["line"] == l])
        raise SystemExit
    Q.pop("again"); Q.pop("then")
    if os.environ.get("SIDES"): [Q.pop(k) for k in list(Q) if k not in os.environ["SIDES"].split(",")]
    J = [(s, k, l, o) for _ in range(int(os.environ.get("RUNS", "3"))) for k, ls in LINES.items() for l, o in ls for s in Q]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as p: R = list(p.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w")); G = [r for r in R if r["w"] != "FAILED"]; print("failed", len(R) - len(G))
    for s in Q:
        for k in LINES:
            x = [r for r in G if (r["side"], r["kind"]) == (s, k)]; sec = sorted(r["s"] for r in x if r["middle"] and r["s"] is not None)
            print(f"ROW | {s} | {k} | right {sum(r['middle'] == (k != 'whole') for r in x)} of {len(x)}" + (f" | seconds: middle {st.median(sec)}, {sec[0]} to {sec[-1]}, {dict(collections.Counter(sec))}, no number {sum(r['middle'] and r['s'] is None for r in x)}" if s in ("wait", "free") and sec else ""))
    by = collections.defaultdict(dict)
    for r in G: by[(r["kind"], r["line"])].setdefault(r["side"], []).append(r["w"])
    for (k, l), v in by.items(): print("  ", k, "|", l, "|", v)
    print(F.times(G))
