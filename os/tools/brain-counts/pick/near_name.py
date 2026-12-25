"""near_name.py (core-loop-m2, 25 Dec, written at 23:46, before any answer): "Calen, how many people live in India?" and "Helen, can you come here?". Both begin with a sound near the lamp's name. Does the judge tell them apart, once it is told how near?
Hear 2's 1ef532104b (`for_me.rs`, `told`): "The start of what was just said sounded much like your name: 59 of 100, and from 90 you are sure. Its words may have another word there." `told` has it before "Just now", `without` is build 2. The judge alone (for_me.md at QHEAD), Qwen.
For the lamp:  `calls`  one person, nothing said before, its name written wrong;  `amid`  the same after four lines of two people's talk
For a person:  `helen`  one person calls Helen, nothing said before;  `helen amid`  one of two says it to Helen, in their talk;  `ours`  a line of that talk that opens with a word like the name
`either` (23:56, after hear-m2's first count, 8071595953: told, it took 5 of 10 "Helen, …" for itself with one person in view): the same fact with the other way it can be, "Either its words have another word there in place of your name, or it was somebody's name that sounds like yours."
The score is told in all of them: the sound was near in all. RUNS (1), AT_ONCE (1), OUT. Invented."""
import collections, json, os, random
import concurrent.futures as cf, who_for as W
NEAR = "The start of what was just said sounded much like your name: {} of 100, and from 90 you are sure. Its words may have another word there.\n"
EITHER = NEAR.replace("Its words may have another word there.", "Either its words have another word there in place of your name, or it was somebody's name that sounds like yours."); assert EITHER != NEAR
SIDES = ("without", "told", "either")
SCORES = [59, 72, 84, 51, 66, 88]
WRONG = ["Calen", "Hey, Helen", "Elan", "Hey ma'am", "Hey mom", "Allan", "Hey, Land", "Hey, Lamb", "Helen", "A lamb", "Hey, Lem", "Galen"]
ASK = ["how many people live in India?", "what time is it?", "set a timer for ten minutes.", "turn your light down a bit.", "what's the weather tomorrow?", "tell me a joke.", "how do you spell necessary?", "is it going to rain?", "can you dance?", "play some music.", "what's seventeen times twelve?", "I got the job!"]
HELEN = ["Helen, can you come here a second?", "Helen, your phone's ringing.", "Hey, Helen, did you eat already?", "Allan, are you taking the car?", "Helen, dinner's ready!", "Mom, where are my shoes?", "Ellen, the taxi is here.", "Hey, Alan, look at this email.", "Helen, have you got the keys?", "Hey mom, can I go out?", "Helen, did you call the bank?", "Alan, it's your turn to cook."]
OURS = ["Helen said so too.", "Land there is so expensive.", "Lamb for dinner, then?", "Helen will be cross.", "Hey, that's mine!", "Alan did it last time.", "Ham or cheese?", "Lamb's too dear now.", "Hey, land one of those jobs yourself.", "Helen's asleep already.", "Hey, listen to this.", "Elaine never told me."]
KINDS = {"calls": True, "amid": True, "helen": False, "helen amid": False, "ours": False}
def cases():
    for n in range(12):
        talk = [(4 * i, f"voice {'AB'[i % 2]}", x) for i, x in enumerate(W.TALKS[n][:4])]
        for kind, line in (("calls", f"{WRONG[n]}, {ASK[n]}"), ("amid", f"{WRONG[(n + 5) % 12]}, {ASK[(n + 7) % 12]}"), ("helen", HELEN[n]), ("helen amid", HELEN[(n + 4) % 12]), ("ours", OURS[n])):
            one = kind in ("calls", "helen"); t = W.text("seen", [] if one else talk, "voice A", line, 18, one)
            for side in SIDES: yield side, kind, line, t if side == "without" else t.replace("Just now, ", (NEAR if side == "told" else EITHER).format(SCORES[n % 6]) + "Just now, ")
def ask(j): side, kind, line, told = j; a = W.T.judge(told); return dict(side=side, kind=kind, line=line, out=a, right=(a == "lamp") == KINDS[kind])
if __name__ == "__main__":
    J = list(cases()) * int(os.environ.get("RUNS", "1")); random.shuffle(J); R = []
    if os.environ.get("DRY"): print(len(J)); print(next(j for j in J if j[:2] == ("told", "amid"))[3]); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p:
        for r in p.map(ask, J): R.append(r); json.dump(R, open(os.environ.get("OUT", "near_name.json"), "w"))
    R = [r for r in R if r["out"] != "failed"]; print(len(R), "of", len(J))
    for k, mine in KINDS.items(): print(f"{k:11} {'for the lamp' if mine else 'for a person'}: " + ", ".join(f"{s} right {sum(r['right'] for r in R if (r['kind'], r['side']) == (k, s))} of {sum((r['kind'], r['side']) == (k, s) for r in R)}" for s in SIDES))
    for (s, k, l, o), n in sorted(collections.Counter((r["side"], r["kind"], r["line"], r["out"]) for r in R if not r["right"]).items()): print("  ", s, "|", k, "|", l, "|", o, n)
