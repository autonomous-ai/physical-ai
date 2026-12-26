"""Script only the two models. Use run-scene for the virtual lamp and bus recorder."""
import argparse
import importlib.util
import json
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from count import CUE, count

RUNNER = Path(__file__).resolve().parents[2] / "brain-v3-acceptance/run-scene.py"
QUIET = """seeing: someone at the desk
listening: nothing
the people: one
the mood: calm
awareness: nothing new
thought: nothing
habits: nothing
action selection: nothing
learning: nothing
actions: nothing"""


def water(directory, case):
    events = ["0:04 arrive", "0:07 sit", "0:09 look away", "0:16 talk 0:18.5", "0:18 say " + CUE]
    if case.endswith("interrupt"):
        events.append("0:22.5 speak 0:24.5 Hey Lamp, not now.")
    events += ["0:32 say Hey Lamp, what did you just do?", "0:44 talk 0:46.5", "0:46 say " + CUE, "0:57 end"]
    (directory / "water.scene").write_text("\n".join(events) + "\n")

    question = "these are your skills, each with what it is for"
    answer = QUIET.replace("thought: nothing", "thought: they have been without a drink").replace(
        "action selection: nothing", "action selection: one water hint").replace(
        "actions: nothing", "actions:\n- skill: sip-of-water")
    choice = (dict(first=question, when=f'heard in the room: "{CUE}"', first_ms=400,
                   say="sip-of-water: they said they have had no drink since breakfast")
              if case.startswith("fit") else dict(first="You are Lamp:", when=f'"words":"{CUE}"', first_ms=220, say=answer))
    thinking = [choice, dict(first=question, again=True, say="none"),
                dict(again=True, first_ms=300, every_ms=5, say=QUIET)]
    talk = [
        dict(role="tool", say="Okay, I’ll leave that for today."),
        dict(when="Suggest a sip of water in one short", first_ms=400,
             say="How about a sip of water while you take a breather?"),
        dict(role="user", when="not now", calls=[dict(name="turn_skills", arguments=dict(
            skills=["sip-of-water"], to="off_until_tomorrow"))]),
        dict(again=True, first_ms=300, say="Okay."),
    ]
    for name, model, turns in [("thinking", "lamp-stream", thinking), ("talk", "lamp-mind", talk)]:
        (directory / (name + ".json")).write_text(json.dumps(dict(model=model, turns=turns)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=["finish", "interrupt", "fit", "fit-interrupt", "task"])
    parser.add_argument("--read", type=Path, help="recount an existing run folder")
    args, options = parser.parse_known_args()
    if args.read:
        return count(args.read, args.case)
    spec = importlib.util.spec_from_file_location("runner", RUNNER)
    runner = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(runner)
    scene = "thought-skill" if args.case == "task" else "water"
    if scene == "thought-skill":
        # Finish the simulated task before this one-minute scene ends.
        spec = runner.SCENES[scene]
        spec["run"] = tuple("28" if arg == "60" else arg for arg in spec["run"])
    else:
        directory = Path(tempfile.mkdtemp(prefix="skill-start-"))
        water(directory, args.case)
        runner.SCENES[scene] = dict(file=str(directory / "water.scene"), at="14:38", speed=1, installs=True,
                                    run=runner.LOOP + ("--tasks", "--tasks-for", "3", "--mind-script",
                                                       str(directory / "talk.json"), "--thought-script",
                                                       str(directory / "thinking.json")))
        install = runner.install_skills

        def install_water(folder):
            (Path(folder) / "cases.json").write_text(json.dumps(dict(cases=[dict(skill="sip-of-water")])))
            install(folder)

        runner.install_skills = install_water
    runner.check = lambda _args, _scene, folder, *_: count(Path(folder), args.case)
    return runner.main([scene, *options])


if __name__ == "__main__":
    sys.exit(main())
