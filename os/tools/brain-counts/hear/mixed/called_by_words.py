#!/usr/bin/env python3
"""Over `reads-of-the-hundred.jsonl`: where today's ear or the pair hands a line to the better reader (a sign, 0.5, or the name in Parakeet's words), do that reader's words open a call, and if not, does the request stand there all the same?
    called_by_words.py READS.jsonl | --test      counts alone. A call: hey, hi, hello or "good morning" right before lamp, lamb or lam, anywhere in the line (`asked.rs`: NAMES, `within`; what the judge says isn't in it). The request: three in five of its words, in order."""
import json,re,sys,difflib
G,NM=("hey","hi","hello","morning"),("lamp","lamb","lam")
ASKS=["what time is it?","how are you today?","can you turn on the light?","tell me a story.","what is the weather tomorrow?","set a timer for ten minutes.","what can you see?","how old is the moon?","are you there?","please look at me."]
w=lambda t:[x.lower() for x in re.findall(r"[\w']+",t.replace("’","'"))]
def called(t): x=w(t); return any(x[i] in NM and x[i-1] in G for i in range(1,len(x)))
def asked(t):
    x=w(t); return max(sum(b.size for b in difflib.SequenceMatcher(None,w(q),x[i:i+len(w(q))+3],False).get_matching_blocks())/len(w(q)) for q in ASKS for i in range(max(1,len(x))))>=.6
if sys.argv[1]=="--test":
    assert called("Oh. Hey, Lamp, go") and called("Good morning lamb") and not called("the lamp") and not called("Hey, ma'am") and asked("so Hey, ma'am. What time is it") and not asked("we could do that"); print("ok"); sys.exit()
L=[json.loads(l) for l in open(sys.argv[1])]; p=lambda n,v:print(f"| {n} | "+" | ".join(map(str,v))+" |")
for at in("alone","10"):
    A,B=({x["n"]:x for x in L if x["at"]==at and x["reader"]==r} for r in("parakeet","nova")); print(f"\n{at}: {len(A)} calls, {len(B)} by the better reader\n| | today's ear | the pair |\n|---|---:|---:|"); H={}
    for k in("ear_today","ear_pair"):
        hand={n for n in A if A[n][k]["sign"] or "lamp" in w(A[n]["text"])}; best={n:(B if n in hand else A)[n]["text"] for n in A}; c={n for n in A if called(best[n])}; s={n for n in A if A[n][k]["sure"]}
        q={n for n in s-c if asked(best[n])}; H[k]=(len(s),len(hand),len(c),len(c&s),len(s-c),len(q),sum(called(A[n]["text"]) for n in s-c),len(set(A)-c-s))
    for i,t in enumerate(("the ear sure","read by the better one","**the call stands in its words**","of these the ear sure","the ear sure, no call in the words","of these the request is written","of these Parakeet has the call","neither")): p(t,[H[k][i] for k in H])
