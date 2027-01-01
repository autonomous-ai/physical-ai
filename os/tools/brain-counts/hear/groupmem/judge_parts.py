#!/usr/bin/env python3
"""The outside memory test, answered and judged as fixed on 25 December (8067733159), by answers.py beside this, its words untouched.

    judge_parts.py ask FOLDER PART      one answer a question for each arm that is whole for PART, then one shuffled pile of verdicts
    judge_parts.py hand FOLDER PART     hand-PART.jsonl: every "never_said" and 20 "right" ones in one pile, no arm, no verdict; and its key, apart
    judge_parts.py count FOLDER PART    the judge's count beside the count by hand (hand-PART-mine.json: {"n": true or false})

Arms are FOLDER/run-PART-ARM/found.jsonl. A part is judged once: with the arms that are whole as it begins, at least two (WHOLE=715 parts' sizes by the longest).
What this adds around answers.py: every reply is kept the moment it is there (calls-PART.jsonl), so a break loses nothing and nothing is asked twice; one call at a time; a call that fails on
the way is asked again with the same words; a question refused for its length is not shortened: its answer stands as LONG, goes to no judge and counts as not right ("unread"), and how many there were is told for each arm; two out of time in a row, or a refusal, end it. Prints counts alone."""
import glob, hashlib, json, os, random, sys, time, urllib.error
import answers as A
A.AT_ONCE = 1
DO, F, PART = sys.argv[1:4]; LONG = "(no answer: too long for the model)"
os.umask(0o077)
size = lambda p: sum(1 for _ in open(p, encoding="utf-8"))
if DO == "ask":
    there = {os.path.dirname(p): size(p) for p in sorted(glob.glob(f"{F}/run-{PART}-*/found.jsonl"))}
    full = max(there.values(), default=0); arms = [p for p, n in there.items() if n == full]
    if len(arms) < 2: sys.exit(f"{PART}: {len(arms)} arm whole, nothing to hold it against")
    if os.path.exists(f"{F}/judged-{PART}.json"): sys.exit(f"{PART} was judged already")
    ids = [[r["id"] for r in A.rows(a, "found.jsonl")] for a in arms]; assert all(i == ids[0] for i in ids), "the arms have other questions"
    kept = f"{F}/calls-{PART}.jsonl"; C = {r["k"]: r["said"] for r in map(json.loads, open(kept))} if os.path.exists(kept) else {}
    ARM = []; plain, late, again, t0, n = A.model, 0, 0, time.time(), 0
    def model(system, words):
        global late, again, n
        k = hashlib.sha256((system + "\0" + words).encode()).hexdigest()
        if k in C: return C[k]
        if system == A.JUDGE and words.endswith("The robot's answer: " + LONG): return "{}"
        for turn in range(4):
            try: said = plain(system, words); break
            except urllib.error.HTTPError as e:
                if e.code in (401, 402, 403): sys.exit(f"refused, {e.code}: stopped")
                if e.code in (400, 413) and system == A.ANSWER:
                    why = e.read(4000).decode("utf-8", "replace").lower()
                    if e.code == 413 or any(w in why for w in ("context length", "maximum context", "too long", "too large")): said = LONG; break
                if e.code == 400: sys.exit("refused, 400, and not for its length: stopped")
                again += 1
            except (TimeoutError, OSError) as e:
                late = late + 1; again += 1
                if late >= 2: sys.exit("two in a row didn't come: stopped; run it again and it goes on here")
            time.sleep(5)
        else: sys.exit("four times no answer: stopped")
        late = 0; n += 1; C[k] = said
        if ARM and n - ARM[2] == 10: print(f"{ARM[0]}: the first ten in {time.time() - ARM[1]:.0f} s", flush=True)
        with open(kept, "a", encoding="utf-8") as o: o.write(json.dumps(dict(k=k, said=said), ensure_ascii=False) + "\n")
        return said
    print("an ordinary line first:", "came" if model("Answer in one word.", "What colour is the sky by day?") else "empty")
    A.model = model
    for a in arms:
        t1, n1 = time.time(), n; ARM[:] = [os.path.basename(a), t1, n1]; A.answer(a); print(f"{os.path.basename(a)}: {n - n1} answers in {time.time() - t1:.0f} s", flush=True)
    ARM[:] = ["verdicts", time.time(), n]
    A.judge(arms)
    json.dump(dict(arms=[os.path.basename(a) for a in arms], questions=full, calls=n, too_long={os.path.basename(a): sum(r["answer"] == LONG for r in A.rows(a, "answers.jsonl")) for a in arms}, asked_again=again, seconds=round(time.time() - t0)), open(f"{F}/judged-{PART}.json", "w"))
    print(open(f"{F}/judged-{PART}.json").read())
elif DO == "hand":
    J = json.load(open(f"{F}/judged-{PART}.json")); all_ = [(a, r) for a in J["arms"] for r in A.rows(f"{F}/{a}", "verdicts.jsonl")]
    rnd = random.Random(12831); right = [x for x in all_ if x[1]["verdict"] == "right"]
    pile = [x for x in all_ if x[1]["verdict"] == "never_said"] + rnd.sample(right, min(20, len(right))); rnd.shuffle(pile)
    A.keep(F, f"hand-{PART}.jsonl", [dict(n=n, question=r["text"], key=r["key"], answer=r["answer"]) for n, (a, r) in enumerate(pile)])
    A.keep(F, f"hand-{PART}-key.jsonl", [dict(n=n, arm=a, id=r["id"], verdict=r["verdict"]) for n, (a, r) in enumerate(pile)]); print(len(pile), "to read")
elif DO == "count":
    J = json.load(open(f"{F}/judged-{PART}.json")); K = A.rows(F, f"hand-{PART}-key.jsonl"); M = json.load(open(f"{F}/hand-{PART}-mine.json"))
    assert len(M) == len(K), "read them all first"
    for a in J["arms"]:
        right = sum(r["verdict"] == "right" for r in A.rows(f"{F}/{a}", "verdicts.jsonl")); mine = [k for k in K if k["arm"] == a]
        up = sum(k["verdict"] == "never_said" and M[str(k["n"])] for k in mine); bad = sum(k["verdict"] == "right" and not M[str(k["n"])] for k in mine)
        print(f"{a}: judge {right} of {J['questions']} right; by hand {right + up}; of {sum(k['verdict'] == 'right' for k in mine)} 'right' read again {bad} are wrong, left as they are")
