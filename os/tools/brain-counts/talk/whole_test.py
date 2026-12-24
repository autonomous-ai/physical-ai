"""Whole conversations: the 05:00 talker's words (Bench's H) in pai-mind's layout, against a person another model plays. Invented talk only."""
import collections, concurrent.futures as cf, json, os, re, sys, time, urllib.request
os.chdir("../talk-moves"); sys.path.insert(0, "."); import moves_test as M; os.chdir("../talk-whole")
SCENES = ["You are working late on slides and you mention small things about your evening.", "You just got back from lunch with a friend and feel chatty.", "You are fixing a broken bicycle light at your desk and talk about it.",
          "You are a bit down because a trip was cancelled.", "You are bored and just want company, not questions.", "You are cooking up a birthday surprise for your brother."]
FIRST = ["Hey Lamp, still up?", "I'm back! That was a good lunch.", "This stupid bike light won't turn on.", "Well, the trip's off.", "Hey Lamp. I'm bored.", "Can you keep a secret?"]
if os.environ.get("NEW_SCENES"):
    SCENES = ["You are sorting old photos and find some of your grandmother.", "You are waiting for a phone call about a job.", "You are watching rain from your desk and feel calm.", "You had an argument with your flatmate about the dishes.", "You are learning to juggle at your desk.", "You are tidying your desk before a holiday and thinking out loud."]
    FIRST = ["Look what I found, old photos.", "They said they'd ring by six.", "It's really coming down out there.", "He left the dishes again.", "Watch this, Lamp. Three balls.", "Last day before the holiday."]
def call(messages, t):
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps({"model": "deepseek-flash", "messages": messages, "temperature": t, "thinking": {"type": "disabled"}, "stream": False}).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    for n in range(4):
        try: return json.load(urllib.request.urlopen(q, timeout=40))["choices"][0]["message"]["content"] or ""
        except Exception:
            if n == 3: raise
            time.sleep(2 ** n)
clean = lambda a: re.sub(r"\s+", " ", re.sub(r"<[a-z_ ]+>", "", a)).strip()
EXTRA = {"05:00 prompt": ""}
if os.path.exists("extra.json"): EXTRA.update(json.load(open("extra.json")))
def talk(job):
    v, s, r = job; said = []; line = FIRST[s]; rows = []
    old = "- They tell you a joke."; system0 = M.SYSTEM
    for was, now in (EXTRA[v] or []):
        assert system0.count(was) == 1, was; system0 = system0.replace(was, now)
    assert v == "05:00 prompt" or system0 != M.SYSTEM
    for turn in range(12):
        note = ""
        if said: note = "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(f"\n- {(len(said) - i) * 10} s ago, {w}: \"{x}\"" for i, (w, x) in enumerate(said))[-3600:]
        a = call([{"role": "system", "content": system0 + note}, {"role": "user", "content": line}], .3)
        rows.append({"v": v, "scene": s, "run": r, "turn": turn, "person": line, "answer": a, "clean": clean(a), "marks": re.findall(r"<([a-z_]+)>", a)})
        said = (said + [("they said", line), ("you said", clean(a))])[-12:]
        if turn < 11:
            line = call([{"role": "system", "content": "You play a person at a desk talking out loud with a small curious lamp. " + SCENES[s] + " Say one short spoken line, plain words, no stage directions. React to what the lamp said; now and then change the subject."},
                         {"role": "user", "content": "\n".join(("You: " if w == "they said" else "Lamp: ") + x for w, x in said) + "\nYour next line:"}], .8).strip().strip('"')
            line = re.sub(r"^You:\s*", "", line)
    return rows
def report(rows):
    for v in dict.fromkeys(r["v"] for r in rows):
        q = [r for r in rows if r["v"] == v]; talks = collections.defaultdict(list); [talks[(r["scene"], r["run"])].append(r) for r in q]
        ask = sum("?" in r["clean"] for r in q); runs = []; rep = 0; openers = collections.Counter(); again = collections.Counter()
        for t in talks.values():
            n = best = 0; seen = set()
            for r in t:
                n = n + 1 if "?" in r["clean"] else 0; best = max(best, n)
                for s in re.split(r"(?<=[.!?])\s+", r["clean"]):
                    k = re.sub(r"\W+", " ", s.lower()).strip()
                    if len(k.split()) >= 3:
                        if k in seen: rep += 1; again[k] += 1
                        seen.add(k)
            runs.append(best)
        for r in q: openers[" ".join(re.findall(r"[a-z']+", r["clean"].lower())[:1])] += 1
        print(f"== {v}: {len(q)} answers, {len(talks)} talks · asks {ask} ({100*ask//len(q)}%) · two questions {sum(r['clean'].count('?') > 1 for r in q)} · longest run of asking, by talk {sorted(runs)} · sentences repeated in a talk {rep} · words {sum(len(r['clean'].split()) for r in q)/len(q):.0f}")
        print("   first word:", openers.most_common(7), "· repeated:", again.most_common(5)); print("   marks:", collections.Counter(m for r in q for m in r["marks"]).most_common(9), "· answers with none", sum(not r["marks"] for r in q))
if __name__ == "__main__":
    jobs = [(v, s, r) for v in EXTRA for s in range(6) for r in range(int(os.environ.get("RUNS", "3")))]
    with cf.ThreadPoolExecutor(18) as p: rows = [x for t in p.map(talk, jobs) for x in t]
    open(os.environ.get("OUT", "whole.jsonl"), "w").write("\n".join(map(json.dumps, rows)) + "\n"); report(rows)
    for s in (0, 4):
        print("--- scene", s); [print("  P:", r["person"][:110], "\n  L:", r["answer"][:140].replace("\n", " ")) for r in rows if r["scene"] == s and r["run"] == 0 and r["v"] == list(EXTRA)[-1]]
