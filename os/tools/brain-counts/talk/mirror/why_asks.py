"""why_asks.py (core-loop-m2, 26 Dec, 22:37, before any run). Why the talk asks something in 35 of 40 answers: one_word_each.py's ten talks, each likely cause taken out alone. deepseek-flash, the full day, its own answers fed back.
base      as it is · day  the day's memory without what the lamp said itself · empty  no day at all
char      character.md without its four questions and "you ask something new" · how  the opening without "curious kid" and what it asks about
ex        the opening's moments without those in which it asks · marks  the same in the marks' moments and examples
text      all four texts · both  all four and day
asked     (22:39) as it is; what it said last was a question: the list says "you asked them" for "you said"
told      and the list ends with the fact: "Your last words were a question, and what they say now answers it."
rule      told, and the sentence of the opening beside it, where the fact is: "This time you ask nothing: you say what you think of it." (is it the place?)
end       told, but as the last thing before their line
alltold   (23:04) both and told
SIDES, RUNS, OUT; two calls at a time. Invented."""
import collections, concurrent.futures as cf, json, os, re
import one_word_each as O, full_day
def cut(s, *pairs):
    for a, b in pairs: assert s.count(a) == 1, (s.count(a), a); s = s.replace(a, b)
    return s
def without(s, *starts):
    for a in starts: assert s.count("\n" + a) == 1, (s.count("\n" + a), a); i = s.index("\n" + a); s = s[:i] + s[s.index("\n", i + 1):]
    return s
CH = lambda s: s[:s.index("When you speak it is short and plain")] + "When you speak it is short and plain, the way a kid talks." + s[s.index("so tomorrow you ask something new.") + len("so tomorrow you ask something new."):]
HOW = lambda s: cut(s[:s.index("You talk like a curious kid")] + "You talk like a kid: short, warm, everyday words, one thought at a time. " + s[s.index("What goes on out in the world"):], ("and when that brings nothing you wonder about it with them", "and when that brings nothing you say so"))
EX = lambda s: cut(without(s, "- They put a mug down by you.", "- They come back in from outside.", "- They told you this morning about the dentist"), (" Is it raining?\"", "\""), ("\"Hm, what's that?\"", "\"Like this.\""))
MK = lambda s: cut(s, (" \"Oh! [curious] What's in the box?\"", ""), ("Ooh! Can I hold the rings?", "Ooh! I'm so happy for you two!"), ("Do you want to talk, or just sit?", "I'm right here."), ("I'm here. What happened?", "I'm here. I'm listening."))
TEXT = lambda s: MK(EX(HOW(CH(s))))
E = {"base": lambda s: s, "day": lambda s: s, "empty": lambda s: s, "char": CH, "how": HOW, "ex": EX, "marks": MK, "text": TEXT, "both": TEXT} | {k: (lambda s: s) for k in ("asked", "told", "rule", "end")} | {"alltold": TEXT}
real = full_day.full
def full(side): return {"day": lambda s: real(s, answers=False), "both": lambda s: real(s, answers=False), "alltold": lambda s: real(s, answers=False), "empty": lambda s: s}.get(side, real)
def ask(side, past, line):
    class F:  # one_word_each asks its module's `full_day`
        full = staticmethod(lambda s: full(side)(E[side](s)))
    return F
base_system = O.system
FACT = "Your last words were a question, and what they say now answers it."
def system(side, lately):
    k = here.side; s = base_system(side, lately); last = lately and lately[-1][0] == "you said" and "?" in lately[-1][1]
    if k in ("asked", "told", "rule", "end", "alltold") and lately:
        for who, w in lately:
            if who == "you said" and "?" in w: s = s.replace(f'you said: "{w}"', f'you asked them: "{w}"')
        if last and k != "asked":
            more = FACT + (" This time you ask nothing: you say what you think of it." if k == "rule" else "")
            if k == "end": s = s.rstrip() + "\n\n" + more
            else: at = f'you asked them: "{lately[-1][1]}"'; assert s.count(at) == 1; s = s.replace(at, at + "\n" + more)
    return s
O.system = system
import threading; here = threading.local()
full_day.full = lambda s: full(here.side)(E[here.side](s))
def play(job):
    here.side = job[0]; return dict(O.play((0, "talk", job[1])), side=job[0])
if __name__ == "__main__":
    S = os.environ.get("SIDES", "base,day,empty,char,how,ex,marks,text,both").split(","); R = []
    for s in S: here.side = s; O.system(0, [])
    jobs = [(s, n) for _ in range(int(os.environ.get("RUNS", "1"))) for n in range(10) for s in S]
    with cf.ThreadPoolExecutor(2) as x:
        for r in x.map(play, jobs): R.append(r); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
    print("| side | asks | ends with it | twice running | words, middle | of |")
    for s in S:
        L = [[o["said"] for o in r["out"]] for r in R if r["side"] == s]; q = [[("?" in t) for t in x] for x in L]; W = sorted(len(t.split()) for x in L for t in x)
        print(f"| {s} | {sum(map(sum, q))} | {sum(t.strip().endswith('?') for x in L for t in x)} | {sum(a and b for x in q for a, b in zip(x, x[1:]))} | {W[len(W) // 2]} | {sum(map(len, L))} |")
