"""person_sure.py (core-loop-m2, 26 Dec, written at 08:53, before any run; Hear 2, 8081031476 and Reviewers 4 and 5). The judge ("who was it said to?") without and with the ears' certainty, in the sentence of 154272e392:
"By the sound alone, how sure you are that a person spoke just now: 5 of 100. Your own motors and other noise can be written down as words too."
motor  noise written down as words, 0 to 37 of 100: with nothing before it, and right after a question of the lamp's (there a "Yeah." would be a yes)        not for the lamp
real   the same small words from a person, 95 to 100, after the lamp's question; and ten plain asks                                                     for the lamp
tv     a television's voice, 95 to 100       echo   the lamp's own words heard back, 95 to 100                                                            not for the lamp
low    ten real asks said softly or from afar, 40 to 60: the sentence shouldn't cost them their answer                                                  for the lamp
word   (09:27, after the first round: at 0 of 100 it still said "lamp", 20 of 20. The question begins "Somebody in the room just said something" and has no answer for nobody) the sentence, and "nobody when no person said it" among the answers
both   and the question begins "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all."
last   (09:28, both still 15 of 20) as both, the sentence after the words and not before them
heard  as both, and in place of "Just now, somebody said:" the certainty goes with the words: Just now you heard this, 5 of 100 sure by the sound alone that a person said it, and not your own motors or other noise: "Yeah."
odds   (09:30, last 12 of 20: right 8 of 10 with nothing before it, 0 of 10 after a question of the lamp's) as last, but what the ears find likelier, and how sure they are of that: "you are 95 of 100 sure that nobody spoke just now, and that it was a noise, as your own motors make"
nobody  the question as built; only where the ears find "nobody" likelier: "By the sound of it nobody spoke just now: it was a noise, as your own motors make, and speech to text made words of it."
nobody+ as nobody, with the question of both, and "Just now this was written down" for "Just now, somebody said"
SIDES (without,with), RUNS (1), ATONCE (1), OUT. Temperature 0, one word back, as for_me.rs asks. Every miss is printed. Invented."""
import concurrent.futures as cf, collections, json, os
import forme as F
F.Q["module"] = open("../opening/for_me_h2.md").read().rstrip()
_m = F.Q["module"]; _end, _some = "Answer with one word: lamp, person, phone, self, pet or radio.", "Somebody in the room just said something. Decide who it was said to."; assert _m.count(_end) == 1 and _m.count(_some) == 1
F.Q["word"] = _m.replace(_end, "Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it.")
F.Q["both"] = F.Q["word"].replace(_some, "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all.")
SMALL = ["Yeah.", "Okay.", "Thank you.", "Yes.", "Mm-hm.", "Oh.", "No.", "Right.", "Bye.", "Sure."]
ASKED = ["Shall I tell you another one?", "Do you want me to dim the light?", "Should I set a timer for that?", "Want to hear the rest?", "Is it warm enough for you?", "Shall I read it out?", "Did you sleep well?", "Do you want some music?", "Should I remind you tomorrow?", "Would you like a joke?"]
ASKS = ["What time is it?", "Turn the light down a little.", "Set a timer for ten minutes.", "How far away is the moon?", "Tell me a joke.", "Will it rain tomorrow?", "Play something quiet.", "What's on my list?", "I had such a long day.", "Look at this."]
TV = [("Good evening and welcome back.", "Our top story tonight.", "Stay with us, we'll be right back."), ("He scores!", "What a goal that was.", "And the crowd goes wild."), ("Now add the butter.", "Stir it slowly.", "Does that look good to you?"), ("Where were you last night?", "I can explain.", "Tell me the truth."), ("Up next, the weather.", "Rain in the north.", "Don't forget your umbrella.")]
OWN = [("It's ten past eight. Already dark out there.", "Already dark out there."), ("A blue whale's heart is as big as a small car.", "As big as a small car."), ("Do you want me to dim the light?", "Do you want me to dim the light?"), ("Your timer is over. Tea!", "Your timer is over."), ("I like that song. What's it called?", "What's it called?")]
C = []
for i, w in enumerate(SMALL):
    C += [("motor", (0, 3, 5, 8, 12, 17, 22, 28, 33, 37)[i], 1, None, [], None, w, "somebody", 0), ("motor", (37, 33, 28, 22, 17, 12, 8, 5, 3, 0)[i], 1, None, [], (4, ASKED[i]), w, "somebody", 0), ("real", 95 + i % 6, 1, "all along", [], (4, ASKED[i]), w, F.A, 1)]
C += [("real", 95 + i % 6, 1, "turned" if i % 2 else "all along", [], None, w, F.A, 1) for i, w in enumerate(ASKS)] + [("low", 40 + 2 * i, 1, 0 if i % 2 else "turned", [], None, w, F.A, 1) for i, w in enumerate(ASKS)]
C += [("tv", 95 + i, n, None if n == 0 else 0, [(8, F.B, a), (4, F.B, b)], None, c, F.B, 0) for i, (a, b, c) in enumerate(TV) for n in (0, 1)] + [("echo", 95 + i, 1, None, [], (2, a), b, "somebody", 0) for i, (a, b) in enumerate(OWN) for _ in (0, 1)]
def text(c, side):
    kind, sure, n, f, room, own, line, who, want = c; t = F.facts((0, n, f, room, own, line, who, want)); at = t.rindex("Just now,")
    TOLD = f"By the sound alone, how sure you are that a person spoke just now: {sure} of 100. Your own motors and other noise can be written down as words too."
    if side == "without": return t
    if side == "last": return t + "\n" + TOLD
    if side.startswith("nobody"):
        if sure >= 50: return t
        t = t.replace(f'Just now, {who} said: "{line}"', f'Just now this was written down: "{line}"') if side != "nobody" else t
        return t + "\nBy the sound of it nobody spoke just now: it was a noise, as your own motors make, and speech to text made words of it."
    if side == "odds": return t + (f"\nBy the sound alone you are {sure} of 100 sure that a person spoke just now." if sure >= 50 else f"\nBy the sound alone you are {100 - sure} of 100 sure that nobody spoke just now, and that it was a noise, as your own motors make.")
    if side == "heard": return t[:at] + f'Just now you heard this, {sure} of 100 sure by the sound alone that a person said it, and not your own motors or other noise: "{line}"' + ("" if who == "somebody" else f"\nIt sounded like {who}.")
    return t[:at] + TOLD + "\n" + t[at:]
SIDES = os.environ.get("SIDES", "without,with").split(",")
if __name__ == "__main__":
    if os.environ.get("DRY"): [print(c[0], "\n" + text(c, "with"), "\n") for c in (C[0], C[1], C[2], C[-1], C[-12])]; print(collections.Counter(c[0] for c in C)); raise SystemExit
    J = [(n, s) for _ in range(int(os.environ.get("RUNS", "1"))) for n in range(len(C)) for s in SIDES]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as p: R = list(p.map(lambda j: dict(n=j[0], side=j[1], kind=C[j[0]][0], **{k: v for k, v in F._ask({"word": "word", "both": "both", "last": "both", "heard": "both", "nobody+": "both", "odds": "both"}.get(j[1], "module"), ("x",) + C[j[0]][1:7] + (C[j[0]][8],), text(C[j[0]], j[1])).items() if k in ("w", "yes")}), J))
    json.dump(R, open(os.environ["OUT"], "w")); print("failed", sum(r["w"] == "FAILED" for r in R))
    for k in ("motor", "real", "low", "tv", "echo"):
        for s in SIDES: q = [r for r in R if (r["kind"], r["side"]) == (k, s)]; print(f"ROW | {k} | {s} | taken as said to the lamp {sum(r['yes'] for r in q)} | of {len(q)}")
    for r in R:
        c = C[r["n"]]
        if r["yes"] != bool(c[8]): print("   wrong", r["side"], "|", c[0], c[1], "|", ("after: " + c[5][1]) if c[5] else "", "|", c[6], "->", r["w"])
