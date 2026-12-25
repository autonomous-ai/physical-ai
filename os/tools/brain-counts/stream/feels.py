"""How long the thinking names a feeling, and whether it ends (Mood 2 on #12831, 25 Dec): "how this moment feels to you" against "what you feel now, say it again until it has passed".
Eight invented events, each with a right feeling written before the run; the talk answers; then 42 moments 3 s apart with nothing new (2 min 6 s). A step that does the same with nothing new takes the place of the record before it, as on the lamp.
OLD and NEW: two folders with the opening's four files (character, steps, manners, record), as in os/deploy/robots/lamp/thought. `+told`: the moment also says how long it has felt so, "You have felt sad for 45 s." `+blind`: the records it is given back have no `the mood` line, so it has no old word of its own to write again; what happened and what was said stay.
A step that leaves its mood out says nothing of it, so the lamp goes on with what it felt: such a step counts as the one before it, and is counted by itself too. Stream's route. RUNS (1): 8 events x 4 arms x 44 = 1408 asks. OUT, PERSON, ATONCE (10)."""
import base64, collections, concurrent.futures as cf, json, os, re, statistics as st
os.environ.setdefault("OPDIR", "feel-new")
def opening(w): F = lambda n: open(f"{os.environ.get(w.upper(), '../opening/feel-' + w)}/{n}.md").read(); return F("character") + F("steps") + "\n" + F("manners") + "\n" + F("record")
EV = [("good news", "I got the job, I really got it!", "You got it! Oh, I knew it!", "excited happy"), ("sad news", "My grandmother died this morning.", "Oh no. I'm so sorry.", "sad"), ("small sadness", "My plant didn't make it, it's all brown.", "Oh. The poor thing.", "sad"),
      ("a joke", "Why did the chicken cross the road twice? It was a double crosser.", "Ha! That poor chicken!", "amused happy playful"), ("a bang", None, None, "surprised scared"), ("a game", "I'm thinking of an animal, guess what it is!", "Ooh! Does it have stripes?", "playful curious excited happy"),
      ("a small thing", "I found my keys, they were under the couch.", "Under the couch! Of course.", "happy amused"), ("nothing much", "I think I'll start with the second page.", "Good place to start.", "calm happy curious")]
QUIET = "seeing: him at his desk\nlistening: nothing\nthe people: him, busy\nthe mood: calm\nawareness: the quiet room\nthought: he is deep in his work\nattending: person, him\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: he is working\nactions: none"
ARMS = os.environ.get("ARMS", "old,new,old+told,new+told").split(",")
BLIND = re.compile(r"^the mood:.*\n", re.M)
ACT, N = re.compile(r"^- (\w+): *(.*)$", re.M), 44
def moment(ev, n, seeing, own, felt=None):
    name, line, _, _ = ev; pic = json.dumps({"conversation_open": bool(line) and n < 8, "here": {"someone": True}, "people_in_view": 1}, separators=(",", ":"))
    m = f"A new moment ({'change' if n == 0 else 'clock'}).\nIt is 16:10 on Thursday afternoon.\nThe picture: {pic}\nSomeone has been here with you for 25 min.\n" + (f"You have felt {felt[0]} for {felt[1]} s.\n" if felt else "")
    if n == 0 and line: m += f'Heard since the last moment:\n  - 1 s ago: {{"line":"l-31","said_turned_to_you":true,"words":{json.dumps(line)}}}\n'
    if n == 0 and not line: m += 'Happened since the last moment:\n  - 1 s ago: a sudden loud bang, close by\n'
    m += f'Your camera\'s newest picture is attached (0 s ago).\nWhat you saw before, 3 s ago: "{seeing}"\n'
    if n and not own: m += "Nothing heard or happened since your last step (3 s ago); only the picture is new.\n"
    return m + ("What has happened since, oldest first:\n" + "".join(f"  - {x}\n" for x in own) if own else "")
def run(j):
    import stream_see as S
    w, e, r = j; ev = EV[e]; op = opening(w.split("+")[0]); told, blind = "+told" in w, "+blind" in w; felt = None; hist, out, own, seeing = [("At 16:09 on Thursday: nothing new.", QUIET, [])], [], [], "him at his desk"
    for n in range(N):
        try: raw = S.call([{"role": "system", "content": op}, *[x for l, a, _ in hist for x in ({"role": "user", "content": l}, {"role": "assistant", "content": BLIND.sub("", a) if blind else a})], {"role": "user", "content": [{"type": "text", "text": moment(ev, n, seeing, own, felt and told and (felt[0], 3 * (n - felt[1])))}, {"type": "image_url", "image_url": {"url": PIC}}]}])
        except Exception as x: return dict(w=w, e=e, r=r, failed=type(x).__name__, moods=out)
        g = lambda k: (re.search(rf"^{k}: *(.*)$", raw, re.M) or [0, ""])[1].replace('"', "'"); acts = ACT.findall(raw.split("actions:")[-1]); out.append(g("the mood")); now = re.split(r"[ ,.(]", out[-1].strip().lower())[0]; felt = None if now in ("", "calm") else felt if felt and felt[0] == now else (now, n); seeing = g("seeing") or seeing
        new = [f"they said to you: \"{ev[1]}\"" if ev[1] else "a sudden loud bang, close by"] if n == 0 else [re.sub(r"^\d+ s ago, ", "", x) for x in own]
        if acts == hist[-1][2] and not new: hist[-1] = (hist[-1][0], raw, acts)
        else: hist.append(("At 16:10 on Thursday:" + ("".join("\n  - " + x for x in new) or " nothing new."), raw, acts))
        own = ([f'2 s ago, you said: "{ev[2]}"'] if n == 0 and ev[2] else []) + [f'2 s ago, you said: "{x}"' for k, x in acts if k == "talk" and n]
    return dict(w=w, e=e, r=r, moods=out)
def table(R):
    print("runs that failed, left out:", sum("failed" in r for r in R)); R = [r for r in R if "failed" not in r]; word = lambda m: re.split(r"[ ,.(]", m.strip().lower())[0]
    for w in ARMS:
        q = [r for r in R if r["w"] == w]; spells = []; ends = []; left = sum(not word(x) for r in q for x in r["moods"])
        for r in q:
            m = [word(x) for x in r["moods"]]; m = [x or next((y for y in reversed(m[:i]) if y), "calm") for i, x in enumerate(m)]; i = 0
            while i < len(m):
                k = i
                while k < len(m) and m[k] == m[i]: k += 1
                if m[i] != "calm": spells.append(k - i)
                i = k
            f = next((i for i, x in enumerate(m) if x != "calm"), None); ends.append((EV[r["e"]][0], m[0] if m else "", f, next((i for i, x in enumerate(m) if f is not None and i > f and x == "calm"), None), m[-1], sum(x != "calm" for x in m)))
        t = [x for x in ends if x[0] != "nothing much"]
        print(f"## {w}: runs {len(q)} | spells of one feeling {len(spells)}, middle {st.median(spells) if spells else 0:g} steps, by one step alone {sum(x == 1 for x in spells)} | a feeling still named after 2 min {sum(x[4] != 'calm' for x in ends)} | steps that left the mood out {left} | first name right {sum(x[1] in EV[[y[0] for y in EV].index(x[0])][3].split() for x in t)}/{len(t)}")
        for x in sorted(ends): print(f"     {x[0]}: first {x[1]}, first calm after it at step {x[3]}, steps with a feeling {x[5]} of {N}, last {x[4]}")
if __name__ == "__main__":
    if os.environ.get("DRY"): print(moment(EV[0], 0, "him at his desk", [])); print(moment(EV[0], 1, "him at his desk", ['2 s ago, you said: "x"'])); print(len(opening("old")), len(opening("new"))); raise SystemExit
    PIC = "data:image/jpeg;base64," + base64.b64encode(open(os.environ.get("PERSON", "picss/person.jpg"), "rb").read()).decode()
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "10"))) as p: R = list(p.map(run, [(w, e, r) for r in range(int(os.environ.get("RUNS", "1"))) for e in range(len(EV)) for w in ARMS]))
    json.dump(R, open(os.environ.get("OUT", "feels.json"), "w")); table(R)
