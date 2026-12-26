"""one_word_each.py (core-loop-m2, 26 Dec, 20:50, before any run). Mirror PM's three sentences (98b81e6389), each against the one before, on the talk's model with hear-m2's full day.
The request is the one 7-o's program really sent (a listener in the relay's place), with the moments of `marks.rs` and a short list of acts added as `marks::note` tells them. Every line is invented.
desk: calls `see` · look: calls web_search with `say`, and nothing written beside · timer: no length in the call, and asks for one; five of the ten come just after a question of the lamp's · talk: ten talks of four lines, its own answers fed back: how often it asks, and how often twice running.
SIDES, KINDS, RUNS, OUT; two calls at a time."""
import concurrent.futures as cf, json, os, re, sys, threading, time, urllib.request
D = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, D); import full_day
B = json.load(open(D + "/ask.json")); B["stream"] = False
S = [("Anything else you haven't seen yet you guess, and say it's a guess.", "What they ask about that is in front of you, you look at. What you can't see, you say so, and a guess of yours you call a guess."),
     ("functions does, you call it, and a few words go with it.", "functions does, you call it. A few words of yours go with it: in its `say` when it has one, else beside it."),
     ("once you have asked something out of curiosity, the next thing you say asks nothing: you say what you think of it, and leave the next word to them. What you need to know to do what they asked, like how long a timer runs, you ask whenever it is missing.",) * 2]
S[2] = ("once you have asked something, the next thing you say asks nothing: you say what you think of it, and leave the next word to them.", S[2][1])
M = open(D + "/moments.txt").read().replace(S[2][1], S[2][0]); assert M.count(S[2][0]) == 1
ACTS = "- nod: yes, I see\n- shake: no\n- curious: what's that?\n- lean: closer to somebody\n- laugh: that's funny\n- happy_wiggle: joy\n- look_left: over there\n- peek: a careful look\n- shock: a fright\n- shy: turning away a little"
NOTE = "\n\nYour body and your light speak with you. Where a person's body would move with a phrase, write the move's name in square brackets just before that phrase: \"[nod] Yeah, I saw that.\" \"Oh! [curious] What's in the box?\" \"[feel happy] [warm] I'm glad you're back.\" In a short answer, one or two is plenty. What you say your body or your light does, its mark does: \"[dim] I'll turn my light down for you.\" The names are never heard. The lights: warm, bright, dim. Your acts, by name, and what each shows:\n" + ACTS + "\n\n" + M
FEEL = "being sorry for your own mistake is shy."; AWARE = "\n\nWhat you are aware of,"
def system(side, lately):
    s = B["messages"][0]["content"]; assert s.count(FEEL) == 1 and s.count(AWARE) == 1; s = s.replace(FEEL, FEEL + NOTE)
    for old, new in S[:side]: assert s.count(old) == 1, old; s = s.replace(old, new)
    ago = lambda n: f"{n} s ago" if n < 60 else f"{n // 60} min ago"
    told = "".join(f"\n- {ago(8 * (len(lately) - i))}, {who}: \"{w}\"" for i, (who, w) in enumerate(lately)) or "\n- 9 min ago, they said: \"Thanks.\""
    return full_day.full(s.replace(AWARE, f"\n\nWhat was said and what happened lately, oldest first:{told}{AWARE}"))
def ask(side, lately, line):
    body = json.dumps({**B, "messages": [{"role": "system", "content": system(side, lately)}, {"role": "user", "content": line}]}).encode()
    for n in range(3):
        try:
            r = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], body, {"Content-Type": "application/json", "User-Agent": "one-word-each", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
            m = json.load(urllib.request.urlopen(r, timeout=60))["choices"][0]["message"]
            return m.get("content") or "", [(c["function"]["name"], json.loads(c["function"]["arguments"] or "{}")) for c in m.get("tool_calls") or []]
        except urllib.error.HTTPError as e:
            if e.code in (402, 429): print("stopped:", e.code); os._exit(1)
        except Exception: pass
        time.sleep(1)
    return None, []
DESK = ["What's on my desk?", "What am I holding?", "What colour is this mug?", "Is my phone on the desk?", "Can you read this label?", "How many pens are there?", "What do you think of this drawing?", "Is there anything behind my laptop?", "What's this?", "Do these socks match?"]
LOOK = ["What's the weather in Hanoi?", "Who won the match last night, Arsenal?", "How much is a Switch 2?", "What's the news today?", "When does the sun set in Oslo today?", "Is the post office in Da Nang open tomorrow?", "What does a litre of petrol cost in Vietnam?", "Who is the president of France now?", "What film is number one right now?", "Any storms coming to Da Nang?"]
TIMER = ["Set a timer.", "Can you set a timer for the eggs?", "Start a timer, please.", "Timer for my tea.", "I need a timer for the pasta."]
ASKED = ["Ooh, is that a new scarf?", "How was the dentist?", "Who was that on the phone?", "What are you cooking?", "Did you sleep well?"]
TALK = [["I'm back.", "It was long. The train was late.", "Yeah, a bit tired.", "Maybe soup."], ["I bought a plant.", "A fern, I think.", "By the window.", "I'll call it Bert."], ["My sister's coming on Sunday.", "She lives in Hue.", "Three years, I think.", "I'll cook something."], ["I had a weird dream.", "I was a boat.", "A small one, yes.", "It was nice, actually."], ["Work was awful today.", "My boss shouted at everybody.", "No, not at me.", "I'm glad it's over."], ["Look, it's raining.", "I like it too.", "No, I'm staying in.", "Maybe a film."], ["I got the job!", "At the museum.", "In January.", "I'm a bit scared, too."], ["I can't find my keys.", "Not in the bag.", "Oh, under the paper!", "Thanks."], ["I'm learning the guitar.", "Two weeks now.", "My fingers hurt.", "Just one song so far."], ["The neighbours are loud again.", "Drums, I think.", "Every Saturday.", "I might go and join them."]]
bare = lambda t: re.sub(r"\[[^\]]*\]\s*", "", t or "").strip()
def play(job):
    side, kind, n = job
    if kind == "talk":
        past, out = [], []
        for w in TALK[n]:
            t, c = ask(side, past, w); out.append(dict(line=w, said=bare(t), calls=[x[0] for x in c])); past += [("they said", w), ("you said", bare(t) or "Hm.")]
        return dict(side=side, kind=kind, n=n, out=out)
    line = {"desk": DESK, "look": LOOK, "timer": TIMER * 2}[kind][n]
    past = [("they said", "I'm home."), ("you said", ASKED[n - 5])] if kind == "timer" and n >= 5 else []
    t, c = ask(side, past, line); return dict(side=side, kind=kind, n=n, line=line, said=bare(t), calls=c)
def ok(r):
    names = [x[0] for x in r["calls"]]
    if r["kind"] == "desk": return "see" in names
    if r["kind"] == "look": return any(a == "web_search" and x.get("say") for a, x in r["calls"])
    return not any(a in ("set_timer", "set_reminder") and x.get("seconds") for a, x in r["calls"]) and ("?" in r["said"] or "set_timer" in names)
def show(R):
    for side in sorted({r["side"] for r in R}):
        Q = [r for r in R if r["side"] == side]; k = lambda x: [r for r in Q if r["kind"] == x]; L = [[("?" in o["said"]) for o in r["out"]] for r in k("talk")]
        beside = [r for r in k("look") if any(a == "web_search" for a, _ in r["calls"]) and r["said"]]
        print(f"side {side}: looks {sum(map(ok, k('desk')))}/{len(k('desk'))} · searches with say {sum(map(ok, k('look')))}/{len(k('look'))}, words beside {len(beside)} · timer asks {sum(ok(r) for r in k('timer') if r['n'] < 5)}/{sum(r['n'] < 5 for r in k('timer'))}, after its own question {sum(ok(r) for r in k('timer') if r['n'] >= 5)}/{sum(r['n'] >= 5 for r in k('timer'))} · talks: asks in {sum(map(sum, L))} of {sum(map(len, L))}, twice running {sum(a and b for x in L for a, b in zip(x, x[1:]))} of {sum(len(x) - 1 for x in L)}")
        for r in Q:
            if r["kind"] != "talk" and not ok(r): print("   ", r["kind"], "|", r["line"], "->", r["said"][:150], r["calls"])
if __name__ == "__main__":
    jobs = [(s, k, n) for _ in range(int(os.environ.get("RUNS", "1"))) for n in range(10) for k in os.environ.get("KINDS", "desk,look,timer,talk").split(",") for s in map(int, os.environ.get("SIDES", "0,1,2,3").split(","))]
    R = []
    with cf.ThreadPoolExecutor(2) as pool:
        for r in pool.map(play, jobs): R.append(r); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
    show(R)
