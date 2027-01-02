#!/usr/bin/env python3
"""The outside memory test, answered and judged as fixed on 25 December (8067733159), by answers.py beside this, its words untouched.

    judge_parts.py ask FOLDER PART      one answer a question for each arm that is whole for PART and not judged yet, then one shuffled pile of verdicts
    judge_parts.py hand FOLDER PART     hand-PART-LOT.jsonl: every "never_said" of the arms not read yet and some "right" ones in one pile, no arm, no verdict; and its key, apart
    judge_parts.py count FOLDER PART    the judge's count beside the count by hand (hand-PART-LOT-mine.json: {"n": true or false})

Arms are FOLDER/run-PART-ARM/found.jsonl. ARMS MAY COME LATER: run `ask` again and only the new ones are asked, by the same page and the same judge; what was judged stays as it is. Every answer is
judged by itself, so the others beside it change nothing. By hand later arms are read in as few lots as can be, and 20 rows of the lots before are mixed in again: so a lot isn't one system's alone, and
it shows whether the reader still marks as before. The same question with the same answer stands in a lot once, for all arms that said it.
What this adds around answers.py: every reply is kept the moment it is there (calls-PART.jsonl), so a break loses nothing and nothing is asked twice; one call at a time unless BENCH_AT_ONCE says more; a call
that fails on the way is asked again with the same words; a question refused for its length is not shortened: its answer stands as LONG, goes to no judge and counts as not right ("unread"), and how many
there were is told for each arm; two out of time in a row, or a refusal, end it. Prints counts alone."""
import glob, hashlib, json, os, random, sys, threading, time, urllib.error
import answers as A
A.AT_ONCE = int(os.environ.get("BENCH_AT_ONCE", "1"))
DO, F, PART = sys.argv[1:4]; LONG = "(no answer: too long for the model)"
os.umask(0o077)
size = lambda p: sum(1 for _ in open(p, encoding="utf-8"))
JUDGED = f"{F}/judged-{PART}.json"; J = json.load(open(JUDGED)) if os.path.exists(JUDGED) else None
LOTS = [n for n in range(1, 50) if os.path.exists(f"{F}/hand-{PART}-{n}-key.jsonl")]
if DO == "ask":
    there = {os.path.dirname(p): size(p) for p in sorted(glob.glob(f"{F}/run-{PART}-*/found.jsonl"))}
    full = J["questions"] if J else max(there.values(), default=0); arms = [p for p, n in there.items() if n == full and not (J and os.path.basename(p) in J["arms"])]
    if not J and len(arms) < 2: sys.exit(f"{PART}: {len(arms)} arm whole, nothing to hold it against")
    if not arms: sys.exit(f"{PART}: no new arm is whole; judged already: {len(J['arms'])}")
    first = A.rows(f"{F}/{J['arms'][0]}" if J else arms[0], "found.jsonl"); same = lambda R: [(r["id"], r["text"], r["rule"]) for r in R]
    for a in arms: assert same(A.rows(a, "found.jsonl")) == same(first), f"{os.path.basename(a)} has other questions or keys"
    kept = f"{F}/calls-{PART}.jsonl"; C = {r["k"]: r["said"] for r in map(json.loads, open(kept))} if os.path.exists(kept) else {}
    ARM = []; plain, late, again, t0, n = A.model, 0, 0, time.time(), 0; L = threading.Lock(); ended = []
    def end(why): ended.append(why); sys.exit(why)
    def model(system, words):
        global late, again, n
        k = hashlib.sha256((system + "\0" + words).encode()).hexdigest()
        if ended: sys.exit(ended[0])
        if k in C: return C[k]
        if system == A.JUDGE and words.endswith("The robot's answer: " + LONG): return "{}"
        for turn in range(4):
            try: said = plain(system, words); break
            except urllib.error.HTTPError as e:
                if e.code in (401, 402, 403): end(f"refused, {e.code}: stopped")
                if e.code in (400, 413) and system == A.ANSWER:
                    why = e.read(4000).decode("utf-8", "replace").lower()
                    if e.code == 413 or any(w in why for w in ("context length", "maximum context", "too long", "too large")): said = LONG; break
                if e.code == 400: end("refused, 400, and not for its length: stopped")
                with L: again += 1
            except (TimeoutError, OSError):
                with L: late += 1; again += 1
                if late >= 2: end("two in a row didn't come: stopped; run it again and it goes on here")
            if ended: sys.exit(ended[0])
            time.sleep(5)
        else: end("four times no answer: stopped")
        with L:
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
    J = J or dict(arms=[], questions=full, calls=0, too_long={}, asked_again=0, seconds=0); J["arms"] += [os.path.basename(a) for a in arms]
    J["too_long"].update({os.path.basename(a): sum(r["answer"] == LONG for r in A.rows(a, "answers.jsonl")) for a in arms}); J["calls"] += n; J["asked_again"] += again; J["seconds"] += round(time.time() - t0)
    with open(JUDGED + ".new", "w") as o: json.dump(J, o)
    os.replace(JUDGED + ".new", JUDGED); print(json.dumps(J))
elif DO == "hand":
    read = {a for n in LOTS for k in A.rows(F, f"hand-{PART}-{n}-key.jsonl") for a in k["lot_arms"]}; new = [a for a in J["arms"] if a not in read]; lot = len(LOTS) + 1
    if not new: sys.exit("every arm was laid for reading already")
    for n in LOTS: assert os.path.exists(f"{F}/hand-{PART}-{n}-mine.json"), f"lot {n} isn't read yet"
    rnd = random.Random(12831 + lot); one = {}
    for a in new:
        for r in A.rows(f"{F}/{a}", "verdicts.jsonl"):
            if r["verdict"] in ("never_said", "right"): one.setdefault((r["id"], r["answer"], r["verdict"]), (r, []))[1].append(a)
    right = sorted((k for k in one if k[2] == "right"), key=str); pile = [dict(r=one[k][0], arms=one[k][1], verdict=k[2]) for k in one if k[2] == "never_said"]
    pile += [dict(r=one[k][0], arms=one[k][1], verdict="right") for k in rnd.sample(right, min(max(20, 7 * len(new)), len(right)))]
    old = [(n, p, k) for n in LOTS for p, k in zip(A.rows(F, f"hand-{PART}-{n}.jsonl"), A.rows(F, f"hand-{PART}-{n}-key.jsonl")) if not k["again"]]
    pile += [dict(r=dict(p, text=p["question"], id=k["id"]), arms=[], verdict=k["verdict"], again=[n, p["n"]]) for n, p, k in rnd.sample(old, min(20, len(old)))]
    rnd.shuffle(pile)
    A.keep(F, f"hand-{PART}-{lot}.jsonl", [dict(n=n, question=x["r"]["text"], key=x["r"]["key"], answer=x["r"]["answer"]) for n, x in enumerate(pile)])
    A.keep(F, f"hand-{PART}-{lot}-key.jsonl", [dict(n=n, arms=x["arms"], id=x["r"]["id"], verdict=x["verdict"], again=x.get("again"), lot_arms=new) for n, x in enumerate(pile)]); print(f"lot {lot}: {len(new)} arms, {len(pile)} to read")
elif DO == "count":
    # Two columns, as Welcome asks (8303451499): questions that have an answer, and those of which nothing was ever said; who finds nothing at all gets every one of the second kind.
    M = {n: json.load(open(f"{F}/hand-{PART}-{n}-mine.json")) for n in LOTS}; up, seen, bad, read, same, twice = set(), {}, {}, set(), 0, 0
    for n in LOTS:
        K = A.rows(F, f"hand-{PART}-{n}-key.jsonl"); assert len(M[n]) == len(K), "read them all first"
        for k in K:
            mine = M[n][str(k["n"])]; read |= set(k["lot_arms"])
            if k["again"]: twice += 1; same += mine == M[k["again"][0]][str(k["again"][1])]
            for a in k["arms"]:
                if k["verdict"] == "never_said": up |= {(a, k["id"])} if mine else set()
                else: seen[a] = seen.get(a, 0) + 1; bad[a] = bad.get(a, 0) + (not mine)
    for a in J["arms"]:
        V = A.rows(f"{F}/{a}", "verdicts.jsonl"); none = lambda r: r["category"] == "abstention"; good = lambda r: r["verdict"] == "right" or (a, r["id"]) in up
        two = lambda test: " · ".join(f"{sum(test(r) for r in V if none(r) == x)} of {sum(none(r) == x for r in V)}" for x in (False, True))
        print(f"{a}: right, with an answer · nothing was said: judge {two(lambda r: r['verdict'] == 'right')}; " + (f"by hand {two(good)}; of {seen.get(a, 0)} 'right' read again {bad.get(a, 0)} are wrong, left as they are" if a in read else "not read by hand yet")
              + f"; found nothing {sum(not (r.get('found') or r.get('answer')) for r in A.rows(f'{F}/{a}', 'found.jsonl'))}; not to be read {sum(r['verdict'] == 'unread' for r in V)}, of these too long for the model {J['too_long'][a]}")
    if twice: print(f"rows read a second time in a later lot: {twice}, marked the same {same}")
