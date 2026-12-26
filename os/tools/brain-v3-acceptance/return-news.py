"""Return with news. Same two model scripts across all seeds. No injected tasks or announcements."""
import base64
import json
from pathlib import Path
import runpy
import sys

ANA = "p-24d4b96f58da6d4a"
GUEST = "p-00000000000000bb"
WELCOME = "Welcome back!"
RESULT = "Your notes are tidy."
TIMER = "Your tea timer is done."
BOTH = "Your notes are tidy and your tea timer is done."


def at(t):
    return f"{int(t)//60}:{t%60:04.1f}"


def generate(seed, folder):
    n, k = divmod(seed-1, 4)
    kind = ("news", "two", "none", "visitor")[k]
    side = ("left", "right")[n % 2]
    back_side = ("right", "left")[n % 2]
    start = 15 if kind == "visitor" else 4
    ask = start + 6
    done = ask + 3
    leave = done + 8
    back = leave + 24 + 2*n
    events = []
    if kind == "visitor":
        events += [(4, f"known {GUEST}"), (4, "arrive left there"), (9, "leave"),
                   (10, "known nobody"), (start, "face new")]
    events += [(start, f"known {ANA}"), (start, f"arrive {side} there"), (start+2, "sit")]
    if kind == "two":
        events += [(ask, f"speak {at(done)} Hey Lamp, set a timer for tea.")]
        ask, done, leave, back = (v+9 for v in (ask, done, leave, back))
        # Keep the timer waiting too. No unmute until the person is back.
        events += [(leave+2, "mute"), (back+1.5, "unmute")]
    if kind != "none":
        events += [(ask, f"speak {at(done)} Hey Lamp, ask the agent to tidy my notes.")]
    returns = GUEST if kind == "visitor" else ANA
    events += [(leave-1, "stand"), (leave, "leave"), (leave+1, "known nobody"),
               (back, "face new"), (back, f"known {returns}"), (back, f"arrive {back_side} there")]
    owner = back
    if kind == "visitor":
        owner = back + 21
        events += [(back+13, "leave"), (back+14, "known nobody"), (owner, "face new"),
                   (owner, f"known {ANA}"), (owner, f"arrive {side} there")]
    events.append((owner+16, "end"))
    case = dict(seed=seed, kind=kind, leave=leave, back=back, owner=owner, end=owner+16)
    (folder/"cases.json").write_text(json.dumps([case]))
    (folder/"made.scene").write_text("".join(f"{at(t)} {what}\n" for t, what in sorted(events, key=lambda e:e[0])))

    def reply(when, say, *keys, **kw):
        return dict(when=when, holds=list(keys), again=True, first_ms=350, every_ms=12, say=say, **kw)

    heard = "Heard of the lamp's words"
    visit = "has been back in view"
    turns = [
        reply(heard, "yes", "Your notes are tidy", "tea timer is done"),
        reply(heard, "no"),
        reply(visit, WELCOME+" "+BOTH, "tidy my notes", '"text":"tea"'),
        reply(visit, WELCOME+" "+RESULT, "tidy my notes"),
        reply(visit, WELCOME+" "+TIMER, '"text":"tea"'),
        reply("you to tell them is due now", TIMER),
        reply("has a word for them", RESULT),
        {"role":"tool","first_ms":300,"again":True,"say":"My agent is working on the notes."},
        reply("set a timer for tea", "I've set the timer.", calls=[{"name":"set_timer","arguments":{"text":"tea","seconds":27}}]),
        {"when":"tidy my notes", "first_ms":350,"calls":[{"name":"start_agent_task","arguments":{"task":"tidy my notes"}}]},
        reply("welcome them back", WELCOME),
        {"again":True, "first_ms":350, "say":"Okay."},
    ]
    thoughts = [
        reply("The talker has news", "thought: they will hear the welcome with the news\nactions: nothing"),
        {"when":"you had not seen them for", "holds":['"people_in_view":1',": arrived"], "first_ms":600,
         "every_ms":5,"say":"thought: the visitor is back\nactions:\n- talk: welcome them back"},
        {"again":True,"first_ms":800,"every_ms":5,"say":"thought: a quiet desk\nactions: nothing"},
    ]
    for name, model, script in (("model","lamp-mind",turns),("thought","lamp-stream",thoughts)):
        (folder/f"made.{name}.json").write_text(json.dumps(dict(model=model, turns=script),indent=2))


def check(args, scene, folder, recording, speed, load):
    print("Pilot only", folder)
    return 0


if __name__ == "__main__":
    if sys.argv[1] == "return":
        generate(int(sys.argv[2]), Path(sys.argv[3]))
    else:
        runner = runpy.run_path(str(Path(__file__).resolve().with_name("run-scene.py")))
        runner["SCENES"]["made-return"] = dict(made="return", at="10:00", speed=1, owner="Ana",
                                                 run=runner["LOOP"] + ("--tasks","--tasks-for","20"))
        runner["run"].__globals__.update(MADE=str(Path(__file__).resolve()), check=check)
        sys.exit(runner["main"](["made-return","--root",str(Path.home()/".p"),"--no-build","--seed",sys.argv[1]]))
