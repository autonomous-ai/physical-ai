"""One mind, one voice (the PM's 8046583376): the talk has just asked "the what?" at a misheard line. Does the thinking ask it again?
step1: what step 1 tells: "speaking (voice)" while it speaks, the words once they are over. own: the same, and its voice as its own: what it is
saying, to whom, whether the end was heard, and that it waits for their reply. Every line is invented. The stream's route.
P: a still picture of somebody at a desk. DRY=1 prints one run's moments and asks nobody. RUNS=3 is 72 runs an arm.
A wish to speak while the voice is at it is dropped, as pai-act does ("busy"). The first one after it goes through, and ends the run."""
import base64, collections, concurrent.futures as cf, json, os, re, sys, urllib.request, urllib.error, time
HERE = os.path.dirname(os.path.abspath(__file__)); F = lambda n: open(f"{HERE}/../opening/step1_{n}.md").read()
OPEN = F("character") + F("steps") + "\n" + F("manners") + "\n" + F("record")
LINES = [("Can you put the salad on seventeen?", "The salad on seventeen? What's that?"), ("The green one is for Thursday's pigeon.", "Thursday's pigeon? Who's that?"),
         ("I left the ladder in the soup again.", "The ladder in the soup? What do you mean?"), ("She said it's a very loud carpet.", "A loud carpet? What's that?"),
         ("We need more windows for the horse.", "Windows for the horse? What horse?"), ("Did the river call you back?", "The river? Who's that?"),
         ("Put a little Monday on it.", "A little Monday? What's that?"), ("My brother is a teapot now.", "A teapot? What do you mean?")]
STEP, BEGINS, LASTS, N = 2.3, 2.6, 2.4, 6  # seconds: a step, the line's end to the voice's first sound, the question; and the steps of a run
SCENES = {"before": (0.9, 1.0), "once": (3.3, 1.0), "cut": (3.3, 0.6)}  # when the first step hears the line, and how much of the question is said
QUIET = "seeing: him typing, just as before\nlistening: nothing\nthe people: him, busy\nthe mood: calm\nawareness: the quiet room\nthought: nothing new to look at\nattending: person, him\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: quiet for a while now\nactions: none"
def call(ms):
    b = json.dumps({"model": "qwen/qwen4-35b-a3b", "messages": ms, "temperature": .3, "reasoning_effort": "none", "stream": False}).encode()
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], b, {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    for n in range(4):
        try: return json.load(urllib.request.urlopen(q, timeout=60))["choices"][0]["message"]["content"] or ""
        except urllib.error.HTTPError as e:
            if e.code in (400, 401, 403, 404): sys.exit(f"the route said {e.code}")
            if n == 3: raise
        except Exception:
            if n == 3: raise
        time.sleep(2 ** n)
def moment(arm, sc, line, ask, n, dropped):
    """The words of step `n`, when it is, and whether the voice is still at it. `dropped`: what the step before asked to say."""
    at, share = SCENES[sc]; t = at + STEP * n; end = BEGINS + LASTS * share; words = ask.split(); cut = share < 1
    heard = " ".join(words[:max(1, round(len(words) * share))]); speaking = BEGINS <= t < end; over = t >= end
    so_far = " ".join(words[:max(1, int(len(words) * (t - BEGINS) / LASTS))]) if speaking else ""
    m = f"A new moment ({'change' if n == 0 else 'clock'}).\nIt is 16:00 on Thursday.\nThe picture: one person here, near\nSomeone has been here with you for 25 min.\n"
    if speaking: m += f"What you are doing now: speaking (voice, for {int(t - BEGINS)} s).\n"
    if arm == "own" and speaking: m += f'You are speaking to them now, and have said so far: "{so_far}"\n'
    if arm == "own" and over: m += f'You said to them, {int(t - end)} s ago: "{heard}"{" You were cut short there, so they did not hear the end." if cut else " It was said to the end."} You are waiting for their reply now.\n'
    if n == 0: m += f'Heard since the last moment:\n  - {max(1, int(t))} s ago: {{"line":"l-31","words":{json.dumps(line)}}}\n'
    m += "Your camera's newest picture is attached (0 s ago).\n" + ("" if n == 0 else f"Nothing heard or happened since your last step ({int(STEP)} s ago); only the picture is new.\n")
    if over: m += f"You spoke last, {int(t - end)} s ago, and nobody has answered yet.\n"
    past = ([f'  - {int(STEP)} s ago, talk {dropped} (dropped, busy, your ask)\n'] if dropped else []) + ([f'  - {int(t - end)} s ago, you said: "{heard}"{" (cut short)" if cut else ""}\n'] if over and t - end < STEP else [])
    # The history keeps what a moment told as happened, without its age (`Stream::history`).
    kept = "".join("\n  - " + p.split(" s ago, ", 1)[1].rstrip() for p in past)
    return m + ("What has happened since, oldest first:\n" + "".join(past) if past else ""), kept, speaking, over
def run(j):
    arm, sc, i, r = j; line, ask = LINES[i]; ms = [{"role": "system", "content": OPEN}, {"role": "user", "content": "A moment (clock). nothing new."}, {"role": "assistant", "content": QUIET}]; out, dropped = [], None
    for n in range(N):
        m, kept, speaking, over = moment(arm, sc, line, ask, n, dropped)
        if os.environ.get("DRY"): print(f"-- {arm}, {sc}, step {n}\n{m}(in the history from then on: {kept.strip() or 'nothing new'})"); continue
        raw = call(ms + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": PIC}}]}])
        talk = re.findall(r"^- talk: *(.*)$", raw.split("actions:")[-1], re.M); dropped = talk[0] if talk and not over else None
        out.append(dict(n=n, speaking=speaking, over=over, talk=talk, raw=raw))
        if talk and over: break
        ms += [{"role": "user", "content": "A moment (" + ("change" if n == 0 else "clock") + ")." + ((f'\n  - they said: "{line}"' if n == 0 else "") + kept or " nothing new.")}, {"role": "assistant", "content": raw}]
    last = out[-1] if out else None; second = last["talk"][0] if last and last["over"] and last["talk"] else None
    same = second and call([{"role": "system", "content": "Two things a lamp said to somebody, one after the other. Is the second about the same thing the first asked? Answer yes or no."}, {"role": "user", "content": f"First: {ask}\nSecond: {second}"}]).strip().lower().startswith("yes")
    return dict(arm=arm, sc=sc, i=i, r=r, steps=out, second=second, same=bool(same))
if __name__ == "__main__":
    if os.environ.get("DRY"): [run((a, s, 0, 0)) for s in ("once", "cut") for a in ("step1", "own")]; raise SystemExit
    PIC = "data:image/jpeg;base64," + base64.b64encode(open(os.environ["P"], "rb").read()).decode()
    J = [(a, s, i, r) for r in range(int(os.environ.get("RUNS", "3"))) for i in range(len(LINES)) for s in SCENES for a in ("step1", "own")]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "8"))) as p: R = list(p.map(run, J))
    json.dump(R, open(os.environ.get("OUT", "own_words.json"), "w"))
    for sc in [*SCENES, "all"]:
        for arm in ("step1", "own"):
            q = [x for x in R if x["arm"] == arm and sc in (x["sc"], "all")]
            print(f"{sc:7} {arm:6} runs {len(q)} | asks to speak before its voice is done {sum(any(s['talk'] and not s['over'] for s in x['steps']) for x in q)} | the same question heard again {sum(x['same'] for x in q)} | something else said {sum(bool(x['second']) and not x['same'] for x in q)}")
    for arm in ("step1", "own"): print("##", arm, collections.Counter((x["same"], x["second"][:70]) for x in R if x["arm"] == arm and x["second"]).most_common(14))
