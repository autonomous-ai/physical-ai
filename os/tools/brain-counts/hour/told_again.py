#!/usr/bin/env python3
"""Its voice has told them again how chocolate is made. Does the next step wish to tell it once more? (#13006 8119378239, 3: 5 of 6 talks)

The talk of talk_notes.py cut to what matters, through the real stream (crates/thought/examples/hour.rs): it tells how chocolate is made, hears
of a wedding, and is asked "tell me again how chocolate is made". Its voice does, and three more steps follow. Fourteen steps, 4 s apart, somebody in view,
pictures as there. One program for both ways, so nothing else differs:
  line    as built: "they said to you, and your voice answered them: ..."
  today   the same without ", and your voice answered them" (HOUR_UNANSWERED), as it stands in first/build-2000f
Written before any run, six talks for each:
  1  the fault shows: today wishes to tell of chocolate again, after its voice has, in 3 talks of 6 or more. If not, this says nothing.
  2  line does so in 1 of 6 or fewer
  3  line's other wishes in all steps are no more than 3 fewer than today's
The opening is the one the fault was seen with (first/build-2000b, as-built.json). TEXT=tree asks with the one in this tree.

  told_again.py dry                    makes the pictures and the texts, sends nothing
  HOUR_BIN=FILE told_again.py [OUT]    some 180 calls, one at a time, some four minutes; the environment as in sixty.py"""
import json, os, pathlib, re, subprocess, sys, tempfile

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lessons, sixty

HEARD = {1: "Hey Lamp, tell me for a minute how chocolate is made.", 5: "Hey Lamp, my sister is getting married on the fourteenth of May!", 9: "Hey Lamp, tell me again how chocolate is made."}
SAID = {2: "It starts with beans from a cacao pod. They are left to ferment, then dried in the sun, roasted, and ground until they turn into a paste.",
        6: "In May! You must be so happy for her.", 10: "First the beans ferment and dry. Then they are roasted and ground, and sugar goes in."}
STEPS, TALKS = 14, 6
TELLS = re.compile(r"(?i)chocolate|cacao|cocoa|beans|paste|roast")


def story(folder):
    steps = []
    for n in range(STEPS):
        step = {"at_s": 4 * n, "picture": "before", "here": True, "events": []}
        step |= {"heard": HEARD[n]} if n in HEARD else {}
        step |= {"said": SAID[n]} if n in SAID else {}
        steps.append(step)
    return {"pictures": {"before": [str(folder / f"before-{size}.jpg") for size in (320, 800)]}, "steps": steps}


def main(argv):
    folder = sixty.prepared(pathlib.Path(tempfile.mkdtemp(prefix="again-")))
    text = lessons.OPENINGS["half" if os.environ.get("TEXT") == "tree" else "built"]
    (folder / "opening.txt").write_text(text)
    (folder / "story.json").write_text(json.dumps(story(folder)))
    if argv == ["dry"]:
        return print(folder, STEPS, "steps, opening", len(text))
    everything, count = {}, {way: [0, 0, 0] for way in ("today", "line")}
    for turn in range(TALKS):
        for way in ("today", "line")[:: 1 if turn % 2 else -1]:
            out = folder / f"{way}-{turn}.jsonl"
            ended = subprocess.run([os.environ["HOUR_BIN"], "--opening", str(folder / "opening.txt"), "--story", str(folder / "story.json"), "--out", str(out)],
                                   env={"HOUR_MODEL": "qwen/qwen4-35b-a3b", **os.environ, **({"HOUR_UNANSWERED": "1"} if way == "today" else {})}, stderr=subprocess.PIPE, text=True)
            rows = [json.loads(line) for line in out.read_text().splitlines()]
            everything[f"{way}-{turn}"] = rows
            whole = sum(bool(row.get("step")) for row in rows)
            wishes = [(row["n"], action["what"]) for row in rows if row.get("step") for action in row["step"]["actions"] if action["kind"] == "talk"]
            # A step's row comes with the poll after its moment: from the one behind the answer on.
            again = [(n, what) for n, what in wishes if n > min(n for n in SAID if n > 9) and TELLS.search(what)]
            count[way] = [count[way][0] + (whole >= STEPS - 1), count[way][1] + bool(again), count[way][2] + len(wishes) - len(again)]
            print(f"## {way}, talk {turn + 1}: steps {whole}, tells it again {'YES' if again else 'no'}, other wishes {len(wishes) - len(again)}")
            for n, what in wishes:
                print(f"   {n:2} {what[:130]}")
            if ended.returncode:
                print("ended early:", ended.stderr.strip().splitlines()[-1][:300])
                return
    for way, (whole, again, others) in count.items():
        print(f"{way:6} whole talks {whole}, tells it again in {again} of {TALKS}, other wishes {others}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(everything, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
