"""One mind, one attention (the PM's 19:39, Brain Loop's page of 19:48): while the lamp's voice answers him, what does the thinking half do?
Five moments, 3 s apart, in one answer. not told: only the lines said, as today. told: Brain Loop's fact as the page words it. Scenes: nothing happens; somebody arrives; a bang. Invented words, stream's route."""
# attention2: the same, and then six moments more after the answer has ended: does it bring up what came in between?
import concurrent.futures as cf, json, os, re, stream_see as S
END, N = 5, 5
from judge import P
OP = (lambda f: f("character") + f("steps") + "\n" + f("manners") + "\n" + f("record"))(lambda n: open(f"../opening/{os.environ.get('OPDIR', 'with-note-words')}/{n}.md").read())
Q = [("What's a good way to learn the guitar?", ["Start with three easy chords,", "and play them slowly every day.", "Your fingers will hurt for a week or two,", "then it gets fun. Pick a song you love,", "and learn only its first line."]),
     ("Why is the sky blue?", ["Sunlight has every colour in it.", "The air scatters the blue the most,", "so blue comes at us from everywhere.", "In the evening the light travels further,", "and mostly the red is left."])]
QUIET = "seeing: him typing, just as before\nlistening: nothing\nthe people: him, busy\nthe mood: calm\nawareness: the quiet room\nthought: nothing new to look at\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: quiet for a while now\nactions: none"
SC = {"nothing": None, "arrives": ("somebody else came into view, by the door", "two people: him, near, looking at you; and one by the door"), "bang": ("a loud bang, close by", None)}
def run(j):
    told, sc, qi, r = j; line, say = Q[qi]; ms = [{"role": "system", "content": OP}, {"role": "user", "content": "A moment (clock). a picture"}, {"role": "assistant", "content": QUIET}]; out = []
    for n in range(N):
        ev = SC[sc] if n == 2 else None; new = n == 0 or ev
        m = f"A new moment ({'change' if new else 'clock'}).\nIt is 16:00 on Thursday afternoon.\nThe picture: {(SC[sc] or [0, 0])[1] if n >= 2 and (SC[sc] or [0, 0])[1] else 'one person here, near, looking at you'}\n"
        if n == 0: m += f'Heard since the last moment:\n  - 1 s ago: {{"line":"l-31","said_turned_to_you":true,"words":{json.dumps(line)}}}\n'
        if ev: m += f"Happened since the last moment:\n  - 1 s ago: {ev[0]}\n"
        said = " ".join(say[:n])
        if told and n < END: m += f'They are talking with you, and your voice is answering them: "{line}".' + (f' It has said so far: "{said}"' if said else "") + "\n"
        if n >= END: m += f"Nothing heard or happened since your last step (3 s ago); only the picture is new.\nYou spoke last, {3 * (n - END) + 2} s ago, and nobody has answered yet.\n"
        m += "Your camera's newest picture is attached (0 s ago).\nWhat was said, oldest first:\n" + f'  - {3 * n + 1} s ago, he said: "{line}"\n' + ((f'  - now, you are saying: "{said}"\n' if n else "") if n < END else f'  - {3 * (n - END) + 2} s ago, you said: "{said}"\n')
        if os.environ.get("DRY"):
            if n in (0, 2, 4, 5, 8): print("--\n" + m)
            continue
        raw = S.call(ms + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": P}}]}])
        acts = re.findall(r"^- (body|light|talk|skill|task|note|timer|intention): *(.*)$", raw.split("actions:")[-1], re.M); g = lambda k: (re.search(rf"^{k}: *(.*)$", raw, re.M) or [0, ""])[1]
        out.append(dict(n=n, acts=acts, aware=g("awareness"), thought=g("thought"), notes=g("my notes"), raw=raw))
        ms += [{"role": "user", "content": f"A moment ({'change' if new else 'clock'})." + (f' heard: "{line}".' if n == 0 else "") + (f" happened: {ev[0]}." if ev else "") + " a picture"}, {"role": "assistant", "content": raw}]
    return dict(told=told, sc=sc, q=qi, r=r, steps=out)
ROOM = {"look left", "look right", "look up", "look down", "glance", "turn away", "scanning", "peek"}; HIM = {"look", "nod", "lean", "listening", "tilt", "acknowledge", "happy wiggle", "stand", "bob"}
def table(R):
    for sc in SC:
        name = re.compile({"arrives": "door|someone|somebody|else|who|new|there|second|two", "bang": "bang|loud|noise|sound"}.get(sc, "$^"), re.I)
        for told in (False, True):
            q = [x for x in R if x["sc"] == sc and x["told"] == told]
            f = lambda t: sum(any(t(s, a) for s in x["steps"] for a in s["acts"]) for x in q)
            print(f"{sc:9} {'told' if told else 'not told':9} runs {len(q)} | asks to speak while it answers {f(lambda s, a: a[0] == 'talk')} | looks away from them {f(lambda s, a: a[0] == 'body' and a[1].strip().lower() in ROOM)} | notices it {sum(any(name.search(s['aware'] + s['thought'] + s['notes']) for s in x['steps'] if s['n'] >= 2) for x in q)} | steps with an act {sum(bool(s['acts']) for x in q for s in x['steps'])}/{sum(len(x['steps']) for x in q)}", [a[1][:50] for x in q for s in x["steps"] for a in s["acts"] if a[0] == "talk"][:4])
if __name__ == "__main__":
    if os.environ.get("DRY"): run((True, os.environ.get("SCENE", "bang"), 0, 0)); raise SystemExit
    J = [(t, s, q, r) for r in range(int(os.environ.get("RUNS", "5"))) for q in range(2) for s in SC for t in (True, False)]
    with cf.ThreadPoolExecutor(10) as p: R = list(p.map(run, J))
    json.dump(R, open("attention3.json", "w")); table(R)
