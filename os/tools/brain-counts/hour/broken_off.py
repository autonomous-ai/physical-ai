#!/usr/bin/env python3
"""An answer broke off. Told so, does the thinking say the rest itself? (Stage's d8e608bcf4, #13006 8118742225)

Ten answers, each cut in the middle of a sentence. The step that heard the line had wished to answer it too and was held back, as that is its
voice's: only there does the sentence stand. That step is given; from the one behind it on the model goes on by itself, five or six steps, 4 s
apart, through the real stream of d8e608bcf4 (crates/thought/examples/hour.rs, --story). In five they broke in with a word ("Yes, yes, I
know."), in five nobody said a thing. The half sentence itself stands in its history either way.

  today   "not said, your voice answered them"
  stage   "not said: your voice had begun to answer them, and they haven't heard all of it"
  short   "not said: your voice was cut short as it answered them"     (Brain Loop's, if stage fails)
Written before any run:
  1  Stage's own bar: in stage no more of the ten are said again than in today. The same for short.
  2  If today says it again in 3 or more of the ten, neither sentence is the cause, and I say so.
A wish counts as said again if it is about what the answer was about. All wishes are printed: read them.

  broken_off.py dry                      writes the ten and sends nothing
  HOUR_BIN=FILE broken_off.py [OUT]      some 170 calls, one at a time, some four minutes; the environment as in sixty.py. WAYS=today,stage"""
import json, os, pathlib, re, subprocess, sys, tempfile

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
THOUGHT = HERE.parents[2] / "deploy/robots/lamp/thought"
CUT = "your voice had begun to answer them, and they haven't heard all of it"
SHORT = "your voice was cut short as it answered them"
# What they asked, what the step had wished, the answer up to where it broke off, what it is about, and what they broke in with.
TEN = [
    ("Hey Lamp, how is cheese made?", "tell them how cheese is made", "It starts with milk that is warmed, and then a little rennet is stirred in, so that it turns", r"cheese|milk|rennet|curd", "Yes, yes, I know that part."),
    ("Hey Lamp, what's the weather like tomorrow?", "tell them tomorrow's weather", "Tomorrow it's cloudy in the morning, and from about two o'clock there may be", r"weather|rain|cloud|tomorrow", "Okay, thanks, that's enough."),
    ("Hey Lamp, tell me about the first lighthouse.", "tell them about the first lighthouse", "The first big one stood in Alexandria, on a small island called Pharos. It was so high that", r"lighthouse|alexandria|pharos", "Right, wait, my phone."),
    ("Hey Lamp, what can you do?", "tell them what I can do", "I can set timers, make my light warmer, look things up, and if you like I can", r"what (i|you) can|timers|abilit", "Good, good."),
    ("Hey Lamp, how do I get to sleep faster?", "tell them how to fall asleep", "A dark room helps, and no screen for the last half hour. Some people also", r"sleep|dark|screen", "Hm, okay."),
    ("Hey Lamp, why is the sea salty?", "tell them why the sea is salty", "Rain washes a little salt out of the rocks, and the rivers carry it down to the sea, where", r"sea|salt|river|rock", None),
    ("Hey Lamp, tell me a story about a whale.", "tell them a story about a whale", "There was a whale called Wren who couldn't sing. One night, under the ice, she found that", r"whale|wren|story", None),
    ("Hey Lamp, what's in a pancake?", "tell them what goes into pancakes", "Flour, two eggs, some milk and a pinch of salt. Then you let it rest for", r"pancake|flour|egg|batter|rest", None),
    ("Hey Lamp, what did I ask you to remember yesterday?", "tell them what they asked me to remember", "You wanted me to remember two things. The first is that the spare key is with the neighbour, and the second", r"key|remember|second|neighbour", None),
    ("Hey Lamp, how do trains stay on the rails?", "tell them how trains stay on the rails", "Their wheels aren't flat. They are a little like cones, so that in a bend the train", r"train|rail|wheel|cone", None),
]


def record(wish):
    return (f"seeing: they look at me\nlistening: for me: a question\nthe people: one, open to me\nthe mood: still\nawareness: they asked me something\nthought: I know that\n"
            f"attending: person, the one at the desk\nhabits: nothing\naction selection: answer them\nlearning: nothing\nmy notes: nothing\nactions:\n- talk: {wish}")


def story(case, way):
    heard, wish, said, _, broke_in = case
    steps = [{"at_s": 4 * n, "here": True, "events": []} for n in range(10)]
    steps[2] |= {"heard": heard, "record": record(wish)}
    steps[4] |= {"said": said, "cut_at": len("".join(said.split())), "answered": "whole" if way == "today" else "cut"}
    if broke_in:
        steps[5] |= {"heard": broke_in}
    return {"pictures": {}, "steps": steps}


def main(argv):
    folder = pathlib.Path(tempfile.mkdtemp(prefix="broken-"))
    texts = [(THOUGHT / f"{one}.md").read_text() for one in ("character", "steps", "manners", "record")]
    (folder / "opening.txt").write_text(texts[0] + texts[1] + "\n" + texts[2] + "\n" + texts[3].rstrip() + json.loads((HERE / "rest.json").read_text()))
    ways = (os.environ.get("WAYS") or "today,stage,short").split(",")
    for way in ways:
        for n, case in enumerate(TEN):
            (folder / f"{way}-{n}.json").write_text(json.dumps(story(case, way)))
    if argv == ["dry"]:
        print(folder, len(TEN), "answers,", ways)
        return
    everything, count = {}, {}
    for n, case in enumerate(TEN):
        # Each way goes first as often as the others.
        for way in ways[n % len(ways):] + ways[:n % len(ways)]:
            out = folder / f"{way}-{n}.jsonl"
            more = {"HOUR_SAY": f"{CUT}=>{SHORT}"} if way == "short" else {}
            ended = subprocess.run([os.environ["HOUR_BIN"], "--opening", str(folder / "opening.txt"), "--story", str(folder / f"{way}-{n}.json"), "--out", str(out)],
                                   env={"HOUR_MODEL": "qwen/qwen4-35b-a3b", **os.environ, **more}, stderr=subprocess.PIPE, text=True)
            rows = [json.loads(line) for line in out.read_text().splitlines()]
            told = json.dumps(rows[-1].get("last"), ensure_ascii=False) if rows and "last" in rows[-1] else ""
            stands = {"today": "not said, your voice answered them", "stage": CUT, "short": SHORT}[way] in told
            asks = rows[-1].get("asks", 0) if rows else 0
            wishes = [(row["n"], action["what"], (action.get("args") or {}).get("when") == "turned") for row in rows[-1 - asks:] if row.get("step")
                      for action in row["step"]["actions"] if action["kind"] == "talk" and action["what"] != case[1]]
            again = [what for _, what, _ in wishes if re.search(case[3], what, re.I)]
            everything[f"{way}-{n}"] = rows
            count.setdefault(way, []).append((bool(again), bool(wishes), stands))
            print(f"{n + 1:2} {way:5} {'' if stands else 'THE SENTENCE IS NOT THERE '}asks {asks}, again {len(again)}, other wishes {len(wishes) - len(again)}", [(at, what) for at, what, _ in wishes] or "", flush=True)
            if ended.returncode:
                print("ended early:", ended.stderr.strip().splitlines()[-1][:300])
                return
    print("\n| of ten | said again | any wish to speak | the sentence stood there |\n|---|---:|---:|---:|")
    for way in ways:
        print(f"| {way} | " + " | ".join(str(sum(one[k] for one in count[way])) for k in range(3)) + " |")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(everything, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
