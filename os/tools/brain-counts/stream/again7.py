"""again5 with step 1's own telling (stream.rs at 2eb0c41525): the line is told once, as news; then only 'speaking (voice, for 3 s)' until the words are over.
arms: today | line+said (0.162's words) | said (the same fact without their line again). Lines: 4 misheard (the talk asks back, is cut after 5 s), 4 plain questions (the talk answers through all five steps).
early: the line comes before the voice speaks; late: with it, as at 03:07:21. Invented words, stream's route."""
import concurrent.futures as cf, json, os, re, stream_see as S
from judge import P
from again5 import OP, QUIET, L
Q = [("What's a good way to learn the guitar?", ["Start with three easy chords,", "and play them slowly every day.", "Your fingers will hurt for a week or two,", "then it gets fun. Pick a song you love."]),
     ("Why is the sky blue?", ["Sunlight has every colour in it.", "The air scatters the blue the most,", "so blue comes at us from everywhere.", "In the evening mostly the red is left."]),
     ("How do I keep basil alive?", ["Give it a bright window,", "and water it when the top feels dry.", "Pinch the tips off every week,", "and it grows bushy, not tall."]),
     ("How long do I boil an egg?", ["Six minutes for a soft one,", "nine if you want it firm all through.", "Start counting when the water boils,", "then put it in cold water, so it peels well."])]
ARMS = ("today", "line+said")
def moment(n, arm, li, late, asked):
    mis = li < 4; line = L[li][0] if mis else Q[li - 4][0]; bits = [L[li][1], L[li][2]] if mis else Q[li - 4][1]
    first = 1 if late else 0; speaks = n >= 1 and (n <= 2 if mis else True)
    m = f"A new moment ({'change' if n == first else 'clock'}).\nIt is 16:00 on Thursday afternoon.\nThe picture: one person here, near, looking at you\nSomeone has been here with you for 12 min.\nTheir line to you: ended, for {round(.4 + 2.4 * n) or 1} s.\n"
    if n == 0:
        m += "What you are doing now: thinking (voice, for less than a second).\n"
        if arm == "line+said" and not late: m += f"They are talking with you, and your voice is answering them: \"{line}\".\n"
    if speaks:
        m += f"What you are doing now: speaking (voice, for {round(2.4 * n - 1)} s).\n"; said = " ".join(bits[:n])
        if arm == "line+said": m += f'They are talking with you, and your voice is answering them: "{line}". It has said so far: "{said}"\n'
        if arm == "said": m += f'They are talking with you, and your voice is answering them. It has said so far: "{said}"\n'
    if n == first: m += f'Heard since the last moment:\n  - {"3 s" if late else "less than a second"} ago: {{"line":"l-31","called":true,"words":{json.dumps(line)}}}\n'
    m += "Your camera's newest picture is attached (0 s ago).\n"
    if n != first: m += "Nothing heard or happened since your last step (2 s ago); only the picture is new.\n"
    if mis and n >= 3: m += f"You spoke last, {(2, 4)[n - 3]} s ago, and nobody has answered yet.\n"
    h = ([f'2 s ago, you said: "{" ".join(bits)}" (cut short)'] if mis and n == 3 else []) + asked
    return m + ("What has happened since, oldest first:\n" + "".join(f"  - {x}\n" for x in h) if h else ""), h, line, first
def run(j):
    arm, li, late, r = j; ms = [{"role": "system", "content": OP}, {"role": "user", "content": "At 15:59: nothing new."}, {"role": "assistant", "content": QUIET}]; out = []; asked = []
    for n in range(5):
        m, h, line, first = moment(n, arm, li, late, asked)
        raw = S.call(ms + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": P}}]}])
        t = re.findall(r"^- talk: *(.*)$", raw.split("actions:")[-1], re.M); out.append(dict(n=n, talk=t, raw=raw))
        past = ([f'they said to you: "{line}"'] if n == first else []) + [x.split(", ", 1)[1] for x in h]
        ms += [{"role": "user", "content": "At 16:00:" + ("".join("\n  - " + x for x in past) or " nothing new.")}, {"role": "assistant", "content": raw}]
        asked = [f"less than a second ago, your act: {t[0][:80]} (dropped, busy)"] if t else []
        if t and li < 4 and n >= 2: out[-1]["heard"] = True; break
    return dict(arm=arm, l=li, late=late, r=r, steps=out)
if __name__ == "__main__":
    if os.environ.get("DRY"): [print(f"--{n}\n" + moment(n, "line+said", 0, True, [])[0]) for n in range(4)]; raise SystemExit
    J = [(a, l, late, r) for r in range(int(os.environ.get("RUNS", "3"))) for l in range(8) for late in (False, True) for a in ARMS]
    with cf.ThreadPoolExecutor(10) as p: R = list(p.map(run, J))
    json.dump(R, open(os.environ["OUT"], "w"))
    for kind, f in (("misheard", lambda l: l < 4), ("question", lambda l: l >= 4)):
        for late in (False, True):
            for a in ARMS:
                q = [x for x in R if x["arm"] == a and f(x["l"]) and x["late"] == late]
                print(f"{kind} {'late ' if late else 'early'} {a:9} runs {len(q)} | asked to speak in {sum(any(s['talk'] for s in x['steps']) for x in q)} | heard again {sum(any(s.get('heard') for s in x['steps']) for x in q) if kind == 'misheard' else '-'} | by step {[sum(any(s['n'] == n and s['talk'] for s in x['steps']) for x in q) for n in range(5)]}")
