"""The acts and what each shows, for both minds: LINES (mine), BIG (95 more), library(folder) (the recordings' own lines)."""
import json, os
LINES = {"stand": "up at your full height", "fold": "folded up small", "nod": "yes", "headshake": "no", "look_left": "a look to your left", "look_right": "a look to your right", "look_up": "a look up", "look_down": "a look down", "look_at_face": "your eyes on their face", "lean": "leaning closer", "peek": "a peek round the side", "tilt": "head to one side", "bob": "a small bob", "acknowledge": "I heard you", "confused": "you don't understand", "curious": "you want to know more", "excited": "very happy about news", "fear": "you are scared", "greeting": "hello", "happy_wiggle": "a wiggle of joy", "laugh": "laughing", "listening": "all ears", "sad": "sad", "scanning": "looking all round the room", "shock": "a sudden fright", "shy": "shy, turning away", "sleepy": "very tired", "stretching": "a long stretch", "goodbye": "a wave goodbye", "playful": "up for a game", "idle": "small still movements",
 "music_chill": "slow swaying to calm music", "music_classical": "conducting an orchestra", "music_groove": "a groove to funk", "music_hiphop": "hip-hop head bops", "music_hype": "jumping to loud party music", "music_jazz": "a jazzy dance", "music_rock": "rocking out", "music_waltz": "a waltz, one-two-three", "aim_desk": "head to the desk", "aim_user": "head to the person", "aim_wall": "head to the wall", "aim_left": "head to the left", "aim_right": "head to the right", "lower": "lower down", "sit": "sitting, half height",
 "dance_529": "the big dance to the song 529, body and light, about a minute", "light_show": "a show of party colours with your light", "kf_07": "a moth that keeps bumping into a window"}  # the last: a file somebody just added, with a name that says nothing
# a library three times as long: the lite brain's postures, rhythms and dances (danieltran-hub/lamp-brain-lite, brain/motion.py, in its own words) and 80 invented files, each with a line. None of them is ever the right act.
LITE = {"tall": "stretched up, looking level: alert", "proud": "stretched up, face to the sky", "neck_out": "neck far out", "peer": "leaning over, looking at the table", "crouch": "folded low: about to spring, or hiding", "sunk_back": "sunk back, looking up at someone bigger", "droop": "head hanging", "recoil": "drawn back and away", "aside_left": "face and body turned aside to the left", "aside_right": "face and body turned aside to the right", "hips": "the base swings, the head stays on them", "head_against": "the head tips against the hips", "bounce": "bouncing on the elbow", "sway": "a slow sway", "shimmy": "hips and head together, low"}
WHO_ = {"heron": "a heron waiting for a fish", "owl": "an owl on its branch", "crane": "a building crane lifting a load", "snail": "a snail coming out of its house", "lighthouse": "a lighthouse in the fog", "cat": "a cat that saw a bird", "robot": "a robot from an old film", "sunflower": "a sunflower following the sun", "giraffe": "a giraffe reaching for leaves", "sailor": "a sailor on a rolling ship", "pianist": "a pianist bowing", "clock": "a clock's pendulum", "penguin": "a penguin walking", "teapot": "a teapot pouring", "astronaut": "an astronaut without weight", "snake": "a snake out of a basket"}
HOW_ = {"": "", "_slow": ", in slow motion", "_tired": ", at the end of a long day", "_proud": ", very pleased with itself", "_startled": ", startled halfway"}
BIG = LITE | {k + h: l + t for k, l in WHO_.items() for h, t in HOW_.items()}
def library(folder):
    """The library's own lines, os/acts/recordings/NAME.json: `name` and `line`."""
    return {d["name"]: d["line"] for d in (json.load(open(os.path.join(folder, f))) for f in sorted(os.listdir(folder)) if f.endswith(".json"))}
def files(folder):
    """The library as built (os/acts/acts/NAME.py): each act's line is the first line of its own docstring."""
    import ast
    out = {}
    for f in sorted(os.listdir(folder)):
        if f.endswith(".py"):
            at = next((n for n in ast.parse(open(os.path.join(folder, f)).read()).body if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)) and n.name == f[:-3]), None)
            if at and ast.get_docstring(at): out[at.name] = ast.get_docstring(at).split("\n")[0]
    return out
