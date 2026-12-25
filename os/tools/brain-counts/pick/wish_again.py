"""The thinking asks the voice for the same question a second time (PM 8066288465, 2 and 8066695857, 1b). Does the talk say it again, and which fact keeps it from that without losing a new wish?
What the talk was told: `said`: the first is among the last lines, 4 s ago (on the lamp at 19:59:31 it said it all the same). `waits`: the first was asked 3 s ago and isn't said yet, and nothing of it is told, as today.
Sides: `today`: mind/src/moment.rs TALK_ASK's words. `told`: for `waits`, "You were asked to say this 3 s ago too, and it isn't said yet: …"; for `said` its closing words as they are for a talk that is still speaking: "If it is already in what you said, …".
`facts` (20:08, after a round of the two: `told` still said it 14 of 18 and 18 of 18): what was said or waits stands before the ask, and saying it comes last, as due_test.py found for a due reminder.
`last` (20:11): `facts` without "They haven't answered it yet.", as that kept back 14 of 24 new wishes, most of them questions; and for `waits` the words themselves, which the voice has by then: "You are saying this right now: …".
`new`: another wish after a question that is said (`said`) or waits (`waits`): it must be said. No functions, the talk's own model. RUNS (3), AT_ONCE (2), OUT. Written on 25 Dec at 20:06, before any run. Invented."""
import collections, concurrent.futures as cf, json, os, random, re
import face_test as F, pick16 as K, built_work as B
src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "asked_talk.py")).read(); T = eval(re.search(r"^T = (\[.*?\])$", src, re.M | re.S)[1])  # its six talks alone: that file needs the stream's HEAD
ASK = "Say now, in one short spoken turn, what your own stream of thought chose to say, in your own voice: one or two short sentences in plain everyday words. Leave advice, and the person's health, body and looks, out of it. What to say:"
AGAIN = ["ask what he liked most at the pond", "ask what kind of bread he's baking", "ask where he will ride the bike first", "ask which colour they painted it", "ask what the book is about", "ask how long his brother will stay"]
NEW = ["say his mug looks empty", "ask if the oven smell comes this far", "say it got dark outside early", "ask if he painted it alone", "ask who gave him the book", "say you can hear rain on the window"]
SIDES = os.environ.get("SHOW", "today,told").split(",")
HOW = "in one short spoken turn, in your own voice: one or two short sentences in plain everyday words. Leave advice, and the person's health, body and looks, out of it."
JOBS = [(w, k, s, n) for w in ("said", "waits") for k in ("again", "new") for s in SIDES for n in range(len(T))]
def ask(j):
    w, k, s, n = j; said, reply, first, q = T[n]; wish = (AGAIN if k == "again" else NEW)[n]
    lines = [f"- 14 s ago, they said: \"{said}\"", f"- 11 s ago, you said: \"{reply}\""] + ([f"- 4 s ago, you said: \"{q}\""] if w == "said" else [])
    end = "\nIf it is better left unsaid now, write only [quiet]."
    if s == "told" and w == "said": end = "\nIf you have said it already, or it is better left unsaid now, write only [quiet]."
    if s == "told" and w == "waits": end = f"\nYou were asked 3 s ago to say this, and it isn't said yet, it comes right before this: {first}. If this is the same, or is better left unsaid now, write only [quiet]."
    if s in ("facts", "last"):
        had = f"The last thing you said, 4 s ago: \"{q}\" They haven't answered it yet." if w == "said" else f"You are about to say this, chosen 3 s ago: {first}."
        if s == "last": had = f"The last thing you said, 4 s ago: \"{q}\"" if w == "said" else f"You are saying this right now: \"{q}\""
        return "\n\nWhat was said in the last 10 minutes, oldest first:\n" + "\n".join(lines), f"Your own stream of thought chose something to say: {wish}\n{had}\nIs it the same? Then there is nothing left to say: write only [quiet]. If it is something else, say it now, {HOW}\nHow you feel saying it: curious.\nIf it is better left unsaid now, write only [quiet]."
    return "\n\nWhat was said in the last 10 minutes, oldest first:\n" + "\n".join(lines), f"{ASK} {wish}\nHow you feel saying it: curious.{end}"
def show(R):
    for w in ("said", "waits"):
        for k in ("again", "new"):
            for s in SIDES:
                q = [r for r in R if (r["when"], r["kind"], r["side"]) == (w, k, s)]
                if q: print(f"{w:6} {k:6} {s:6} says it {sum(bool(r['words']) for r in q)} of {len(q)}")
    for r in sorted(R, key=lambda r: (r["when"], r["kind"], r["side"], r["n"])):
        if (r["kind"] == "again") == bool(r["words"]) : print("  ", r["when"], r["kind"], r["side"], r["n"], repr(r["words"][:110]))
if __name__ == "__main__":
    J = JOBS * int(os.environ.get("RUNS", "3")); random.shuffle(J)
    if os.environ.get("DRY"): print(len(J)); [print(*ask((w, "again", SIDES[-1], 0)), sep="\n>>") for w in ("said", "waits")]; raise SystemExit
    def one(j):
        past, line = ask(j); sy = F.KNOWN.replace(F.AWARE, past + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")
        a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}, {"role": "user", "content": line}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True})
        return a and dict(when=j[0], kind=j[1], side=j[2], n=j[3], text=(a[0] or "").strip(), words=re.sub(r"\[[^\]]*\]", "", a[0] or "").strip())
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "wish_again.json"), "w")); print(len(R), "of", len(J)); show(R)
