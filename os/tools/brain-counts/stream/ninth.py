"""The ninth moment (the PM's 04:51): the lamp's own minute round 03:07:28, step by step as step 1 told it, with invented words in place of the real ones.
Nobody in view and an empty desk; the lamp folded, 14 quiet steps alike; then a voice says its name, `arrived`, the lamp rises, the talk asks about a misheard line and is cut.
Sides: today; own and facts (own8.py); shared (0.162's words). Five steps from the name on, each with its own earlier answers. "Heard again": it asks to speak once the voice is free. Stream's route."""
import concurrent.futures as cf, json, os, re, stream_see as S
os.environ.setdefault("OPDIR", "step1")
from again5 import OP, L
from judge import B
import own8
E = B(os.environ.get("EMPTY", "picss/empty.jpg")); ARMS = os.environ.get("SIDES", "today,own,facts,shared").split(",")
QUIET = "seeing: empty desk, no one here, quiet room\nlistening: nothing\nthe people: no one in view\nthe mood: calm\nawareness: the room is empty\nthought: (I wonder where they went)\nattending: nothing\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: empty room at 3am\nactions: none"
# seconds since the name: when each step began on the lamp, and what the world held then
AT = [2, 5, 7, 9, 12]; STAND = ["rising, 14% up, for less than a second", "rising, 71% up, for 3 s", "standing, 94% up, for less than a second", "standing, 88% up, for 3 s", "standing, 93% up, for 5 s"]
LIGHT = ["white at level 4, your mood's glow, since less than a second ago", "white at level 3, the person's own light, since 6 h ago"] + ["white at level 4, the light you asked for, since %d s ago" % s for s in (2, 5, 7)]
def moment(n, arm, li, own_acts):
    line, a, b = L[li]; t = AT[n]
    pic = {"people_in_view": 0, "facing_lamp": 0, "someone_talking": n == 0, "talking_to": "lamp", "conversation_open": True, "room": "unknown", "here": {"someone": True}, "heard": {"spoke_ms_ago": 315 + 2300 * n, "called_ms_ago": 2183 + 2300 * n}, "news": f"a talk with you began {t} s ago, someone said your name {t} s ago, someone arrived {'just now' if n == 0 else f'{t - 2} s ago'}", "watching_s": 168 + t}
    m = f"A new moment ({'change' if n == 0 else 'clock'}).\nIt is 03:07 on Friday.\nThe picture: {json.dumps(pic, separators=(',', ':'))}\nSomeone has been here with you for {(0, 2, 5, 7, 9)[n]} s.\nYour body: {STAND[n]}.\nYour light now: {LIGHT[n]}.\n"
    if n < 3: m += f"What you are doing now: {('thinking (voice, for 0 s)', 'speaking (voice, for 1 s)', 'speaking (voice, for 3 s); called (body, for 0 s)')[n]}.\n"
    if arm in ("own", "facts"): m += own8.own(n, li, True).replace(own8.WAITS if arm == "facts" else "\0", "")
    if arm == "shared" and n < 3: m += f'They are talking with you, and your voice is answering them: "{line}".' + (f' It has said so far: "{" ".join([a, b][:n])}"' if n else "") + "\n"
    m += f"Your eyes: on {'nothing for 1 min' if n == 0 else 'him for 2 s' } now.\n" if n < 2 else ""
    if n == 0: m += "Events since the last moment:\n  - 2 s ago: called (by name)\n  - just now: arrived\n"
    if n == 1: m += f'Heard since the last moment:\n  - 3 s ago: {{"called":{{"open":true,"why":"name"}},"line":"l-13","sound":{{"for_ms":323,"over_room_db":14}},"words":{json.dumps(line)}}}\n'
    m += "Your camera's newest picture is attached (just now).\n"
    if n: m += "What you saw before, 2 s ago: \"empty desk, no one here, quiet room\"\n"
    if n > 1: m += "Nothing heard or happened since your last step (2 s ago); only the picture is new.\n"
    if n >= 3: m += f"You spoke last, {(2, 4)[n - 3]} s ago, and nobody has answered yet.\n"
    h = {1: ["1 s ago, your act: move.confused (dropped, held, by body)", "just now, your act: move.tilt (dropped, held, by body)"], 3: [f'2 s ago, you said: "{a} {b}" (cut short)', "2 s ago, your act: move.called (did)"]}.get(n, []) + own_acts
    return m + ("What has happened since, oldest first:\n" + "".join(f"  - {x}\n" for x in h) if h else ""), h
def run(j):
    arm, li, r = j; ms = [{"role": "system", "content": OP}, {"role": "user", "content": "At 03:06 on Friday, 14 moments alike, the last at 03:07 on Friday: nothing new."}, {"role": "assistant", "content": QUIET}]; out = []; acts = []
    for n in range(5):
        m, h = moment(n, arm, li, acts)
        raw = S.call(ms + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": E}}]}])
        got = re.findall(r"^- (body|light|talk|skill|task|note|timer|intention): *(.*)$", raw.split("actions:")[-1], re.M); t = [w for k, w in got if k == "talk"]
        out.append(dict(n=n, talk=t, acts=got, raw=raw))
        past = (["called (by name)", "arrived"] if n == 0 else [f'they said to you: "{L[li][0]}"'] if n == 1 else []) + [x.split(", ", 1)[1] for x in h]
        ms += [{"role": "user", "content": "At 03:07 on Friday:" + ("".join("\n  - " + x for x in past) or " nothing new.")}, {"role": "assistant", "content": raw}]
        if t and n >= 2: out[-1]["heard"] = True; break
        acts = [f"just now, your act: {w[:80]} (dropped, {'busy' if k == 'talk' else 'held'}, your ask)" for k, w in got if k in ("talk", "body")][:2]
    return dict(arm=arm, l=li, r=r, steps=out)
if __name__ == "__main__":
    if os.environ.get("DRY"): [print(f"-- {a}, step {n}\n" + moment(n, a, 0, [])[0]) for a in ARMS for n in range(5)]; raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "8"))) as p: R = list(p.map(run, [(a, l, r) for r in range(int(os.environ.get("RUNS", "6"))) for l in range(4) for a in ARMS]))
    json.dump(R, open(os.environ.get("OUT", "ninth.json"), "w"))
    for a in ARMS:
        q = [x for x in R if x["arm"] == a]
        print(f"{a:6} runs {len(q)} | asked to speak in {sum(any(s['talk'] for s in x['steps']) for x in q)} | heard again {sum(any(s.get('heard') for s in x['steps']) for x in q)} | by step {[sum(any(s['n'] == n and s['talk'] for s in x['steps']) for x in q) for n in range(5)]} |", [s["talk"][0][:44] for x in q for s in x["steps"] if s.get("heard")][:6])
