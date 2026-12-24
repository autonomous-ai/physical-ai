"""PM 22:46, first: the model's "for me?" on hear-m2's 18 follow-ups (follow.py, list C). The module's own words (../opening/for_me.md) at temperature 0; the lamp's answers are written by me, as hear-m2 keeps none. Each question comes about 8 s after the lamp's last words.
Beside them 12 lines to somebody else at the same moment, right after the lamp's answer."""
import collections, concurrent.futures as cf, json, os, re, forme as F
from forme_real import real
A, B, T = F.A, F.B, "all along"
C = [[("Hey Lamp, in a few words, what is the highest mountain in Africa?", "Kilimanjaro, almost six thousand metres."), ("And which country is it in?", "Tanzania, close to the border with Kenya."), ("How long does it take to walk up?", "Most people take six or seven days."), ("Is it cold at the top?", "")],
 [("Hey Lamp, in a few words, what do owls eat?", "Mice, mostly. Some take insects or fish."), ("Do they hunt at night?", "Most do, though a few like the day."), ("How do they see in the dark?", "Huge eyes that catch a lot of light, and very sharp ears."), ("And how long do they live?", "")],
 [("Hey Lamp, in a few words, why is the sea salty?", "Rivers wash salt out of rocks, and it stays."), ("Is every sea like that?", "Nearly, but some are much less salty."), ("Which one is the saltiest?", "The Dead Sea is the famous one."), ("Can you swim in it?", "")],
 [("Hey Lamp, in a few words, who painted the Mona Lisa?", "Leonardo da Vinci."), ("Where can I see it?", "In the Louvre, in Paris."), ("Was he Italian?", "Yes, from near Florence."), ("What else is he known for?", "")],
 [("Hey Lamp, in a few words, how far away is the moon?", "About three hundred and eighty thousand kilometres."), ("How long did it take to fly there?", "Around three days."), ("Who was the first to walk on it?", "Neil Armstrong, in 1969."), ("Has anyone been back since?", "")],
 [("Hey Lamp, in a few words, how do you make good rice?", "Rinse it, simmer it gently, then let it rest."), ("How much water do I need?", "About one and a half cups for each cup of rice."), ("Should I wash it first?", "Yes, until the water runs almost clear."), ("And how long does it cook?", "")]]
FOLLOW, OTHER = [], []
def case(i, before, own, line, who, want): return (i, 1, T, before, own, line, who, want)
for c, q in enumerate(C):
    for k in range(1, 4):
        room, own = [], []
        for j in range(k): t = 8 + 3 + 14 * (k - 1 - j); room.append((t + 3, A, q[j][0])); own.append((t - 3, q[j][1]))
        # all but the newest own line go into the room list as the lamp's
        FOLLOW.append(case(f"{c+1}.{k}", room + [(a, "you", w) for a, w in own[:-1]], own[-1], q[k][0], A, 1))
TO = ["Honey, have you seen my keys?", "Did you feed the cat?", "What time is your train?", "Can you pass me that pen?", "Are you coming to bed?", "Shall we order something?", "Who was that on the phone?", "Is your sister coming on Sunday?", "Did you lock the door?", "Where did you put the charger?", "Do you want some tea?", "How was the dentist?"]
for i, x in enumerate(TO):
    q = C[i % 6]; OTHER.append(case(f"o{i}", [(14, A, q[0][0])], (8, q[0][1]), x, B if i % 2 else A, 0))
def two(c): return (c[0], 2, c[2], c[3], c[4], c[5], c[6], c[7])
fix = lambda s: re.sub(r"\byou said: ", "you said: ", s)
def nobody(c): return fix(real((c[0], 0, None) + c[3:], False))
def cut(c): return (c[0], 0, None, c[3], c[4], " ".join(c[5].rstrip("?").split()[1:]).lower(), c[6], c[7])
M = {"nobody in view (hear-m2's test: a loudspeaker)": nobody, "one in view, not known who spoke": lambda c: fix(real(c)), "one in view, known, facing": lambda c: fix(F.facts(c)), "one in view, known, turned away": lambda c: fix(F.facts((c[0], 1, 0) + c[3:])), "two in view, not known who spoke": lambda c: fix(real(two(c))), "nobody in view, first word lost": lambda c: fix(real(cut(c), False))}
if __name__ == "__main__":
    if os.environ.get("DRY"): print(len(FOLLOW), "\n" + M[list(M)[0]](FOLLOW[2]), "\n\n" + M[list(M)[4]](OTHER[1])); raise SystemExit
    J = [(m, c) for _ in range(int(os.environ.get("RUNS", "4"))) for c in FOLLOW + OTHER for m in M]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "10"))) as p: R = list(p.map(lambda j: dict(m=j[0], x=j[1][5], **F.ask_with(M[j[0]](j[1]), j[1])), J))
    json.dump(R, open("forme_18.json", "w"))
    for m in M:
        q = [r for r in R if r["m"] == m]; w = [r for r in q if r["want"]]; o = [r for r in q if not r["want"]]
        bad = collections.Counter(r["x"] for r in w if not r["yes"]); ids = {r["id"] for r in w if not r["yes"]}
        print(f"{m:48} follow-ups for it: {18 - len(ids)} of 18 every time, {sum(r['yes'] for r in w)}/{len(w)} {dict(bad)} | to somebody else, wrongly taken {sum(r['yes'] for r in o)}/{len(o)} {dict(collections.Counter(r['x'] for r in o if r['yes']).most_common(5))}")
    print(F.times(R))
