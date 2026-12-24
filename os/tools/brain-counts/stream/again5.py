"""Step 1's repeat on the lamp (03:07:28), rebuilt: a short misheard line, the talk asks about it, is cut; five steps 2.4 s apart, each with its own earlier answers.
today: 'What you are doing now: speaking (voice, for 4 s)', the words only once they are over. told: 0.162's fact, whom it answers and what it has said so far. Invented words, stream's route."""
import concurrent.futures as cf, json, os, re, stream_see as S
from judge import P
OP = (lambda f: f("character") + f("steps") + "\n" + f("manners") + "\n" + f("record"))(lambda n: open(f"../opening/{os.environ.get('OPDIR', 'with-note-words')}/{n}.md").read())
L = [("Grape hinge.", "Grape hinge?", "Is that something from the kitchen?"), ("Bone ticket.", "Bone ticket?", "Is that for a show you're going to?"),
     ("Soft ladder.", "Soft ladder?", "Is that the thing you were building?"), ("Cold mitten five.", "Cold mitten five?", "Is that a name, or a game?")]
QUIET = "seeing: him at the desk\nlistening: nothing\nthe people: him, busy\nthe mood: calm\nawareness: the quiet room\nthought: nothing new to look at\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: quiet for a while now\nactions: none"
def moment(n, told, l, asked):
    line, a, b = l; new = n in (0, 3)
    m = f"A new moment ({'change' if n == 0 else 'clock'}).\nIt is 16:00 on Thursday afternoon.\nThe picture: one person here, near, looking at you\nSomeone has been here with you for 12 min.\nTheir line to you: ended, for {round(.4 + 2.4 * n) or 1} s.\n"
    if n == 0: m += "What you are doing now: thinking (voice, for less than a second).\n"
    if n in (1, 2):
        m += f"What you are doing now: speaking (voice, for {(1, 4)[n - 1]} s).\n"
        if told: m += f'They are talking with you, and your voice is answering them: "{line}". It has said so far: "{a if n == 1 else a + " " + b}"\n'
    if n == 0: m += f'Heard since the last moment:\n  - less than a second ago: {{"line":"l-31","called":true,"words":{json.dumps(line)}}}\n'
    m += "Your camera's newest picture is attached (0 s ago).\n"
    if n: m += f"Nothing heard or happened since your last step (2 s ago); only the picture is new.\n"
    if n >= 3: m += f"You spoke last, {(2, 4)[n - 3]} s ago, and nobody has answered yet.\n"
    h = []
    if n == 3: h.append(f'2 s ago, you said: "{a} {b}" (cut short)')
    h += asked
    if h: m += "What has happened since, oldest first:\n" + "".join(f"  - {x}\n" for x in h)
    return m
def run(j):
    told, li, r = j; ms = [{"role": "system", "content": OP}, {"role": "user", "content": "At 15:59: nothing new."}, {"role": "assistant", "content": QUIET}]; out = []; asked = []
    for n in range(5):
        m = moment(n, told, L[li], asked)
        raw = S.call(ms + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": P}}]}])
        acts = re.findall(r"^- (body|light|talk|skill|task|note|timer|intention): *(.*)$", raw.split("actions:")[-1], re.M)
        t = [a[1] for a in acts if a[0] == "talk"]; out.append(dict(n=n, talk=t, raw=raw))
        hist = f'\n  - they said to you: "{L[li][0]}"' if n == 0 else "".join(f"\n  - {x.split(', ', 1)[1]}" for x in ([f'2 s ago, you said: "{L[li][1]} {L[li][2]}" (cut short)'] if n == 3 else []) + asked) or " nothing new."
        ms += [{"role": "user", "content": "At 16:00:" + hist}, {"role": "assistant", "content": raw}]
        # an ask that ends while the voice still speaks is dropped; the third step's ends after it
        asked = [f'less than a second ago, your act: {t[0][:80]} (dropped, busy)'] if t and n < 2 else []
        if t and n >= 2: out[-1]["heard"] = True; break
    return dict(told=told, l=li, r=r, steps=out)
if __name__ == "__main__":
    if os.environ.get("DRY"):
        for n in range(5): print(f"--{n}\n" + moment(n, True, L[0], ["1 s ago, your act: ask what it is (dropped, busy)"] if n in (2, 3) else []))
        raise SystemExit
    J = [(t, l, r) for r in range(int(os.environ.get("RUNS", "10"))) for l in range(4) for t in (False, True)]
    with cf.ThreadPoolExecutor(10) as p: R = list(p.map(run, J))
    json.dump(R, open(os.environ.get("OUT", "again5.json"), "w"))
    for told in (False, True):
        q = [x for x in R if x["told"] == told]; c = lambda n: sum(any(s["n"] == n and s["talk"] for s in x["steps"]) for x in q)
        print("told " if told else "today", len(q), "| spoke again, heard:", sum(any(s.get("heard") for s in x["steps"]) for x in q), "| asks by step", [c(n) for n in range(5)], "| reached step", [sum(any(s["n"] == n for s in x["steps"]) for x in q) for n in range(5)])
        print("   ", [s["talk"][0][:60] for x in q for s in x["steps"] if s.get("heard")][:8])
