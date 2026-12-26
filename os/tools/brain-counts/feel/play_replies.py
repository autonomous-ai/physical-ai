"""Plays replies on one virtual lamp and films them: play_replies.py BIN FOLDER ANSWERS PART OF

ANSWERS: [{"id", "said", "reply"}], the reply as the talk's model wrote it, its marks in it. Each line is said to the lamp by its
name; the scripted model gives that reply, and the lamp's own programs do the rest. Part PART of OF. `times.json` has when each
line was over; the ring is in `ring-film.jsonl`, the bus in `rec.jsonl`."""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lift_count import Lamp, name, speech  # noqa: E402

SHOWN = 15


class Told(Lamp):
    def __init__(self, programs, folder, answers):
        self.answers = answers
        super().__init__(programs, folder)

    def start(self, what, command):
        if what == "sim":
            turns = [{"when": one["said"], "first_ms": 400, "every_ms": 20, "say": one["reply"]} for one in self.answers]
            script = {"model": "lamp-talk", "turns": [*turns, {"again": True, "first_ms": 400, "every_ms": 20, "say": "[quiet]"}]}
            with open(f"{self.folder}/talk.json", "w") as file:
                json.dump(script, file)
            command = [*command, "--mind-script", f"{self.folder}/talk.json"]
        super().start(what, command)

    def calm(self):
        subprocess.run([f"{self.programs}/pai-bus", "--root", f"{self.folder}/bus", "call", "expression/feel", "pai_msgs/ExpressionFeel",
                        '{"kind": "calm"}', "--private", "on"], env=self.env, capture_output=True)


def main():
    programs, folder, answers, part, of = sys.argv[1:]
    mine = [one for one in json.load(open(answers)) if one.get("said")][int(part)::int(of)]
    lamp, times = Told(os.path.abspath(programs), folder, mine), []
    try:
        lamp.tell("light/command", "latest", {"on": True, "colour": "white", "level": 1}, "pai_msgs/Light")
        subprocess.run([f"{lamp.programs}/pai-sim", "people", "1", folder], env=lamp.env, capture_output=True)
        time.sleep(12)
        for one in mine:
            speech(lamp, "", False)
            time.sleep(.4)
            name(lamp, "name/heard", .97, 250)
            time.sleep(1)
            times.append([one["id"], time.time(), 0, one["reply"]])
            speech(lamp, "Hey Lamp, " + one["said"], True)
            time.sleep(SHOWN)
            lamp.calm()
            times.append(["calm", time.time(), 0, ""])
            time.sleep(6)
    finally:
        lamp.stop()
    json.dump(times, open(f"{folder}/times.json", "w"))
    print(f"FELT {len(mine)} replies played")


main()
