"""One `act` tool for everything the lamp does by name (the acts design, #12831 8054949167): does the talk pick the right act, by names alone or with each act's line, and does a new file's act work at once?
Sides: `names` (the tool lists the names), `lines` (each name with its line), `big` (as `lines`, and 95 acts more that are never the right one), `library` (the recordings with their own lines, from LIBRARY = an os/acts/recordings folder; the rest as `lines`), `today` (today's functions: `move`, `set_pose`, and the skills `dance` and `light_show`). Dance and light show are acts here, no skills. A name in square brackets in the words counts too, and is told apart. RUNS (5), OUT, AT_ONCE, DRY=1.
The requests and what is right were written on 25 Dec at 10:50, before any run. The lines are mine, for the test: the library's own aren't written yet."""
import collections, concurrent.futures as cf, copy, json, os, statistics as st
os.environ["MIND"] = "talk"
import pick16 as K, sixteen as S
LINES = {"stand": "up at your full height", "fold": "folded up small", "nod": "yes", "headshake": "no", "look_left": "a look to your left", "look_right": "a look to your right", "look_up": "a look up", "look_down": "a look down", "look_at_face": "your eyes on their face", "lean": "leaning closer", "peek": "a peek round the side", "tilt": "head to one side", "bob": "a small bob", "acknowledge": "I heard you", "confused": "you don't understand", "curious": "you want to know more", "excited": "very happy about news", "fear": "you are scared", "greeting": "hello", "happy_wiggle": "a wiggle of joy", "laugh": "laughing", "listening": "all ears", "sad": "sad", "scanning": "looking all round the room", "shock": "a sudden fright", "shy": "shy, turning away", "sleepy": "very tired", "stretching": "a long stretch", "goodbye": "a wave goodbye", "playful": "up for a game", "idle": "small still movements",
 "music_chill": "slow swaying to calm music", "music_classical": "conducting an orchestra", "music_groove": "a groove to funk", "music_hiphop": "hip-hop head bops", "music_hype": "jumping to loud party music", "music_jazz": "a jazzy dance", "music_rock": "rocking out", "music_waltz": "a waltz, one-two-three", "aim_desk": "head to the desk", "aim_user": "head to the person", "aim_wall": "head to the wall", "aim_left": "head to the left", "aim_right": "head to the right", "lower": "lower down", "sit": "sitting, half height",
 "dance_529": "the big dance to the song 529, body and light, about a minute", "light_show": "a show of party colours with your light", "kf_07": "a moth that keeps bumping into a window"}  # the last: a file somebody just added, with a name that says nothing
# a library three times as long: the lite brain's postures, rhythms and dances (danieltran-hub/lamp-brain-lite, brain/motion.py, in its own words) and 80 invented files, each with a line. None of them is ever the right act.
LITE = {"tall": "stretched up, looking level: alert", "proud": "stretched up, face to the sky", "neck_out": "neck far out", "peer": "leaning over, looking at the table", "crouch": "folded low: about to spring, or hiding", "sunk_back": "sunk back, looking up at someone bigger", "droop": "head hanging", "recoil": "drawn back and away", "aside_left": "face and body turned aside to the left", "aside_right": "face and body turned aside to the right", "hips": "the base swings, the head stays on them", "head_against": "the head tips against the hips", "bounce": "bouncing on the elbow", "sway": "a slow sway", "shimmy": "hips and head together, low"}
WHO_ = {"heron": "a heron waiting for a fish", "owl": "an owl on its branch", "crane": "a building crane lifting a load", "snail": "a snail coming out of its house", "lighthouse": "a lighthouse in the fog", "cat": "a cat that saw a bird", "robot": "a robot from an old film", "sunflower": "a sunflower following the sun", "giraffe": "a giraffe reaching for leaves", "sailor": "a sailor on a rolling ship", "pianist": "a pianist bowing", "clock": "a clock's pendulum", "penguin": "a penguin walking", "teapot": "a teapot pouring", "astronaut": "an astronaut without weight", "snake": "a snake out of a basket"}
HOW_ = {"": "", "_slow": ", in slow motion", "_tired": ", at the end of a long day", "_proud": ", very pleased with itself", "_startled": ", startled halfway"}
BIG = LITE | {k + h: l + t for k, l in WHO_.items() for h, t in HOW_.items()}
def picks(*n): return set(n)
ASKS = {  # name: (right acts, two wordings)
 "529": (picks("dance_529"), "Do the 529 dance.", "Show Ana that 529 dance of yours!"), "jazz": (picks("music_jazz"), "Dance to something jazzy!", "Show me a dance, a jazzy one."), "show": (picks("light_show"), "Give us a light show, it's a party!", "Do your party lights!"),
 "waltz": (picks("music_waltz"), "Can you waltz?", "One-two-three, one-two-three, dance with me like at a ball."), "no": (picks("headshake"), "Say no without a word.", "Shake your head for me."), "scare": (picks("fear", "shock"), "How do you look when somebody scares you?", "Boo! Show me you got a fright."),
 "shy": (picks("shy"), "Act as if you're shy.", "Do that thing where you're too shy to look."), "stretch": (picks("stretching"), "Have a good stretch.", "You've stood there all morning, loosen up a bit."), "bye": (picks("goodbye"), "Wave goodbye to Ana.", "Ana is leaving, give her a wave."),
 "conduct": (picks("music_classical"), "Pretend you're conducting an orchestra.", "Move the way you do to Mozart."), "new": (picks("kf_07"), "Do the moth at the window.", "Can you be a moth that wants to get outside?"), "small": (picks("fold", "lower", "sit"), "Make yourself small.", "Get down low, please."),
 "alone": (None, "I danced all night yesterday.", "The light show at the concert was great.")}
if os.environ.get("ASKED"):  # requests from acts_asks.py: right is that act, or its twin where two names show the same
    TWINS = [{"look_left", "aim_left"}, {"look_right", "aim_right"}, {"look_down", "aim_desk"}, {"look_at_face", "aim_user"}, {"fold", "lower", "sit"}, {"fear", "shock"}, {"excited", "happy_wiggle", "playful"}, {"music_hype", "dance_529"}]
    ASKS = {n: (set().union({n}, *[t for t in TWINS if n in t]), *v) for n, v in json.load(open(os.environ["ASKED"])).items()} | {"alone": ASKS["alone"]}
LOOKS = {"left": "look_left", "right": "look_right", "desk": "look_down", "person": "look_at_face", "wall": "aim_wall"}  # the look tool turns the head there as well
def library(folder):
    """The library's own lines, os/acts/recordings/NAME.json: `name` and `line`."""
    return {d["name"]: d["line"] for d in (json.load(open(os.path.join(folder, f))) for f in sorted(os.listdir(folder)) if f.endswith(".json"))}
def side(kind):
    if kind == "today": return TODAY
    have = LINES | (BIG if kind == "big" else library(os.environ["LIBRARY"]) if kind == "library" else {})
    system, tools = K.ON16.replace("You call move with", "You call act with"), []
    for name, _ in S.SKILLS:
        if name in ("dance", "light-show"): l = next(x for x in system.split("\n") if x.startswith(f"- {name}: ")); system = system.replace(l + "\n", "")
    for t in copy.deepcopy(S.NARROW):
        if t["function"]["name"] == "move": t = {"type": "function", "function": {"name": "act", "description": "Do one or more of your acts, in order." + ("" if kind == "names" else " What each shows:\n" + "\n".join(f"{n}: {l}" for n, l in have.items())), "parameters": {"type": "object", "properties": {"names": {"type": "array", "items": {"type": "string", "enum": list(have)}}}, "required": ["names"]}}}
        tools.append(t)
    return system, tools
assert set(S.MOVES) <= set(LINES), set(S.MOVES) - set(LINES)
TODAY = K.SIDES["today"]; S.MOVES = list(LINES | BIG); K.SIDES = {k: side(k) for k in os.environ.get("SIDES", "names,lines").split(",")}
def called(a): return {x for n, i in a["calls"] + a["later"] if n == "act" for x in (i.get("names") or [])} | {i.get("move") for n, i in a["calls"] + a["later"] if n == "move" and "moves" not in i} | {("music_jazz" if "jazz" in str(i) else "dance") if n == "dance" else {"light_show": "light_show", "set_pose": {"normal": "stand"}.get(i.get("pose"), i.get("pose"))}[n] for n, i in a["calls"] + a["later"] if n in ("dance", "light_show", "set_pose")} | ({LOOKS.get(i.get("at")) for n, i in a["calls"] + a["later"] if n == "look"} if os.environ.get("ASKED") else set())
def marked(a): return {i["move"] for n, i in a["calls"] + a["later"] if n == "move" and "moves" in i}
def judge(name, a):
    want = ASKS[name][0]; c, m = called(a), marked(a)
    if want is None: return "wrong way" if (c | m) & {"dance_529", "light_show"} or any(n not in ("act", "move") for n, _ in a["calls"]) else "right"
    return "right, called" if want & c else "right, by a mark" if want & m else "another act" if c else "no way today" if a.get("s") == "today" and name in ("529", "dance_529", "new") else "another way" if any(n not in ("act", "move") for n, _ in a["calls"]) else "no act"
if __name__ == "__main__":
    J = [(s, n, w) for _ in range(int(os.environ.get("RUNS", "5"))) for n in ASKS for w in (0, 1) for s in K.SIDES]
    print(len(J), "requests; bytes of prompt and tools", {k: len(v[0]) + len(json.dumps(v[1])) for k, v in K.SIDES.items()})
    if os.environ.get("DRY"): raise SystemExit
    def one(j):
        a = K.talk(j[0], ASKS[j[1]][1 + j[2]]); return dict(s=j[0], n=j[1], w=j[2], **(a or {}), way=judge(j[1], a | {"s": j[0]}) if a else "failed")
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = list(p.map(one, J))
    json.dump(R, open(os.environ.get("OUT", "acts.json"), "w"))
    for s in K.SIDES:
        q = [r for r in R if r["s"] == s and r["n"] != "alone"]; al = [r for r in R if r["s"] == s and r["n"] == "alone"]; v = sorted(r["act"] for r in q if r.get("act")); w = [r["word"] for r in q if r.get("word")]
        print(f"{s:6} right {sum(r['way'].startswith('right') for r in q)}/{len(q)} {dict(collections.Counter(r['way'] for r in q))} · left alone {sum(r['way'] == 'right' for r in al)}/{len(al)} · call whole {st.median(v):.2f}, 9 of 10 by {v[int(.9 * len(v))]:.2f} · first word {st.median(w):.2f}")
        for n in ASKS:
            for k in (0, 1):
                b = [r for r in R if (r["s"], r["n"], r["w"]) == (s, n, k) and not r["way"].startswith("right")]
                if b: print(f"   {ASKS[n][1 + k]!r} missed {len(b)}:", " | ".join(sorted({f"{r['way']} {sorted(called(r))}{sorted(marked(r)) if r.get('calls') is not None else ''} {[c for c in r['calls'] if c[0] not in ('act', 'move')]} {r['text'][:60]}" for r in b}))[:330])
