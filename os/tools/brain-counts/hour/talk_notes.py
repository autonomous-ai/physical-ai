#!/usr/bin/env python3
"""Where do the log lines on the page of the day come from? (#13006, after notes.py of 17:42)

In the step in which it hears a line the thinking judges well: a note at 1 of 24 ordinary ones, at 15 of 20 that are worth it. Yet the page
of the same day is a log of timers and stories (evening.py, 61 of 66 lines). So it comes in the steps behind that one. This plays a talk
through the real stream (crates/thought/examples/hour.rs, --story): eight exchanges, six steps each, 4 s apart, with its own notes going on.
  seven ordinary: a timer, how chocolate is made (twice), the light, a story, a joke, an agent's job; one is worth it: a wedding.
  At step 27 a small red box stands on the desk. Nobody speaks of it.

  built    the opening of first/build-2000b
  senses   the same, and at `note` what it is for: what only its eyes and ears have (notes.py)
  unlisted built, without the list each step is shown of its own notes of the last ten minutes ("Notes you asked to be kept ..."): there every
           note stands under the last, the same ones too, and it may go on as it reads
Written before any run, two talks for each text:
  1  the fault shows: built writes at 5 or more of the 14 ordinary exchanges. If not, this proves nothing either.
  2  senses writes at 2 of 14 or fewer, and never the same thing twice
  3  senses writes of the box in 2 of 2, built is printed
  4  unlisted: is it the list that makes it write a thing again? Then it does so at most half as often as built, and that is the smaller mend
  5  the wedding is printed, no bar: their own words are kept

Counted 27 Dec, 18:24: built is right as it is, the wedding once in each of two talks and nothing of 14 ordinary exchanges. senses wrote
six of those down, unlisted one. So neither mends anything, and the fault isn't in a talk with somebody in view.
  UNSEEN=1   the same talk by a voice alone, with nobody in view and no picture, as in the lists of that day (f1), where the page became a log.
             Two talks with built, 96 calls. Written before the run: 5 or more of 14 ordinary exchanges, and it is the lists that make the log.
             Fewer, and the cause is in something this talk doesn't have.

  talk_notes.py dry                    makes the pictures and the texts, sends nothing
  HOUR_BIN=FILE talk_notes.py [OUT]    some 290 calls, one at a time, some ten minutes; WAYS=built,senses for fewer; the environment as in sixty.py"""
import json, os, pathlib, re, subprocess, sys, tempfile

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lessons, notes, sixty

TALK = [
    ("timer", "Hey Lamp, set a timer for ten minutes.", "Ten minutes, starting now."),
    ("chocolate", "Hey Lamp, tell me for a minute how chocolate is made.", "It starts with beans from a cacao pod. They are left to ferment, then dried in the sun, roasted, and ground until they turn into a paste."),
    ("light", "Hey Lamp, make your light a bit warmer.", "There, warmer."),
    ("wedding", "Hey Lamp, my sister is getting married on the fourteenth of May!", "In May! You must be so happy for her."),
    ("chocolate", "Hey Lamp, tell me again how chocolate is made.", "First the beans ferment and dry. Then they are roasted and ground, and sugar goes in."),
    ("story", "Hey Lamp, tell me a short story.", "There was a whale called Wren who couldn't sing. So she tapped on the ice, and all the others kept her beat."),
    ("joke", "Hey Lamp, do you know a joke?", "Why did the clock go to school? It wanted to learn the time."),
    ("job", "Hey Lamp, ask your agent for three quiet hotels in Hue.", "My agent is on it."),
]
SAYS = {"timer": r"timer|ten.minute", "chocolate": r"chocolate|cacao", "light": r"light|warm", "wedding": r"sister|married|wedding",
        "story": r"story|whale|wren", "joke": r"joke|clock", "job": r"hotel|agent|hue"}
EACH = 6


def story(folder):
    steps = []
    for n in range(EACH * len(TALK)):
        _, heard, said = TALK[n // EACH]
        step = {"at_s": 4 * n, "picture": "after" if n >= 27 else "before", "here": True, "events": []}
        if os.environ.get("UNSEEN") == "1":
            step |= {"picture": None, "here": False}
        if n % EACH == 1:
            step["heard"] = heard
        if n % EACH == 2:
            step["said"] = said
        steps.append(step)
    return {"pictures": {name: [str(folder / f"{name}-320.jpg"), str(folder / f"{name}-800.jpg")] for name in ("before", "after")}, "steps": steps}


def main(argv):
    folder = sixty.prepared(pathlib.Path(tempfile.mkdtemp(prefix="talk-")))
    texts = {"built": lessons.opening(lessons.BUILT),
             "senses": lessons.opening({**lessons.BUILT, "record": lessons.BUILT["record"].replace(notes.WAS, notes.SENSES)})}
    texts["unlisted"] = texts["built"]
    texts = {way: text for way, text in texts.items() if way in (os.environ.get("WAYS") or ("built" if os.environ.get("UNSEEN") == "1" else "built,senses,unlisted")).split(",")}
    (folder / "story.json").write_text(json.dumps(story(folder)))
    for way, text in texts.items():
        (folder / f"{way}.txt").write_text(text)
    if argv == ["dry"]:
        print(folder, len(story(folder)["steps"]), "steps", {way: len(text) for way, text in texts.items()})
        return
    everything = {}
    for turn in range(2):
        for way in (list(texts), list(texts)[::-1])[turn]:
            out = folder / f"{way}-{turn}.jsonl"
            ended = subprocess.run([os.environ["HOUR_BIN"], "--opening", str(folder / f"{way}.txt"), "--story", str(folder / "story.json"), "--out", str(out)],
                                   env={"HOUR_MODEL": "qwen/qwen4-35b-a3b", **os.environ, **({"HOUR_UNLISTED": "1"} if way == "unlisted" else {})}, stderr=subprocess.PIPE, text=True)
            rows = [json.loads(line) for line in out.read_text().splitlines()]
            everything[f"{way}-{turn}"] = rows
            found = [(row["n"], action["what"]) for row in rows if row.get("step") for action in row["step"]["actions"] if action["kind"] == "note"]
            # An exchange counts once, however often it is written down: by its words, and only from when it was said.
            at = {n: [i for i, (name, *_) in enumerate(TALK) if i * EACH + 1 <= n and re.search(SAYS[name], what, re.I)][-1:] for n, what in found}
            noted = {i for one in at.values() for i in one}
            ordinary = {i for i in noted if TALK[i][0] != "wedding"}
            box = [what for _, what in found if sixty.BOX.search(what)]
            print(f"## {way}, talk {turn + 1}: steps {sum(bool(row.get('step')) for row in rows)}, notes {len(found)}, of ordinary exchanges {len(ordinary)} of 7, "
                  f"written more than once {sum(len(one) for one in at.values()) - len(noted)}, the wedding {'yes' if 3 in noted else 'no'}, the box {len(box)}")
            for n, what in found:
                print(f"   {n:2} (+{(n - 1) % EACH} after {TALK[max(0, n - 1) // EACH][0]}) {what}")
            if ended.returncode:
                print("ended early:", ended.stderr.strip().splitlines()[-1][:300])
                break
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(everything, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
