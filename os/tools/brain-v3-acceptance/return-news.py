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


def lasts(seed):
    # Vary whether the person's last words still count as a recent voice.
    return (20, 28, 40, 52, 67)[(seed-1)//4]


def generate(seed, folder):
    n, k = divmod(seed-1, 4)
    kind = ("news", "two", "none", "visitor")[k]
    side = ("left", "right")[n % 2]
    back_side = ("right", "left")[n % 2]
    start = 15 if kind == "visitor" else 4
    ask = start + 6
    done = ask + 3
    leave = done + 8
    back = leave + 96 + 2*n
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
    case = dict(seed=seed, kind=kind, job_seconds=lasts(seed) if kind!="none" else None, leave=leave, back=back, owner=owner, end=owner+16)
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
        {"when":"you had not seen them for", "holds":['"people_in_view":1',": known"], "first_ms":600,
         "every_ms":5,"say":"thought: the visitor is back\nactions:\n- talk: welcome them back"},
        {"again":True,"first_ms":800,"every_ms":5,"say":"thought: a quiet desk\nactions: nothing"},
    ]
    for name, model, script in (("model","lamp-mind",turns),("thought","lamp-stream",thoughts)):
        (folder/f"made.{name}.json").write_text(json.dumps(dict(model=model, turns=script),indent=2))


def rows(folder):
    with (folder/"rec.jsonl").open() as f:
        zero = json.loads(next(f))["recording"]["recv_us"]
        for line in f:
            entry = json.loads(line)
            header = entry.get("header", {})
            topic = header.get("topic")
            if topic in ("tasks/progress", "schedule/due", "voice/said", "voice/line", "thought/step",
                         "world/state", "robot/outcome", "act/request", "voice/state", "gate/senses"):
                when = (entry["recv_us"]-zero)/1e6
                yield entry["n"], when, topic, json.loads(base64.b64decode(entry["payload_b64"]))


def prompts(folder, name):
    with (folder/"rec.jsonl").open() as rec:
        zero = json.loads(next(rec))["recording"]["recv_us"]
    for line in (folder/"brain"/f"{name}.asked.jsonl").open():
        entry = json.loads(line)
        text = entry["body"]["messages"][-1]["content"]
        if isinstance(text, list):
            text = "\n".join(piece.get("text","") for piece in text)
        yield (entry["scene_us"]-zero)/1e6, entry["turn"], text


def audit(folder):
    case, = json.loads((folder/"cases.json").read_text())
    kind = case["kind"]
    back, owner = case["back"], case["owner"]
    two = kind == "two"
    guest = kind == "visitor"
    work = kind != "none"
    spoken, lines, waiting, pending, returns = [], [], [], [], []
    failures = []
    asks, finished, turns = [], [], []
    def require(ok, reason):
        if not ok:
            failures.append(reason)

    for n, t, topic, p in rows(folder):
        if topic == "voice/said" and t >= case["leave"]:
            spoken.append((t, n, p["text"]))
        if topic == "voice/line" and t >= case["leave"]:
            # A voluntary greeting uses an exact line. Its start is recorded
            # here, and its end in robot/outcome, with the same ask.
            if p.get("source")=="exact":
                spoken.append((t,n,p["text"]))
            lines.append((t,n,p["text"]))
            asks.append(p.get("ask"))
        if topic == "robot/outcome" and p.get("who")=="voice" and t >= case["leave"] and p["outcome"]=="did":
            if p.get("what")=="say":
                finished.append(p["ask"])
            if p.get("what")=="talk":
                turns.append(p["ask"])
        if topic == "tasks/progress":
            for job in p["tasks"]:
                if job["status"]=="done":
                    waiting.append((t, n, job.get("person"), job.get("untold")))
        if topic == "schedule/due":
            pending.append((t,n,p["pending"]))
        if topic == "world/state" and t >= back:
            for person in p.get("people",[]):
                if person.get("person") and person.get("away_s") is not None:
                    returns.append((t,n,person["person"]))
    require(returns and returns[0][2] == (GUEST if guest else ANA), "the expected person did not return")
    require(any(t >= owner and who == ANA for t, _, who in returns), "requester did not return")
    if work:
        require(any(case["leave"] < t < back and who == ANA and word is not None for t,_,who,word in waiting),
                "job for requester not waiting before return")
        require(waiting and waiting[-1][3] is None and waiting[-1][0] >= owner, "job not cleared")
        require(not any(t<owner and word is None for t,_,who,word in waiting), "early job receipt")
    else:
        require(not waiting,"unexpected work")
    require(any(t < back and items for t,_,items in pending) == two, "waiting timer count")
    if two:
        require(pending and pending[-1][-1]==0 and pending[-1][0] >= owner,"timer not cleared")
    want = [WELCOME] if guest else []
    want.append(WELCOME + (" "+(BOTH if two else RESULT) if work else ""))
    require([text for _,_,text in spoken] == want, "wrong utterances or order")
    require([text for _,_,text in lines] == want, "wrong completed lines")
    require(asks == finished and len(turns)==len(want), "voice outcomes do not confirm each turn")
    require(not any(t < back for t,_,_ in spoken), "spoke before return")
    if guest:
        require([text for t,_,text in spoken if t<owner] == [WELCOME],"visitor did not hear just hello")
    model = list(prompts(folder,"model"))
    think = list(prompts(folder,"thought"))
    visits = [(t,msg) for t,_,msg in model if "has been back in view" in msg]
    cue = [(t,msg) for t,_,msg in think if "The talker has news" in msg and "you had not seen them for" in msg]
    require(any(": known" in msg and "you had not seen them for" in msg for _,_,msg in think),
            "no recognition in thinker prompt")
    require(bool(cue) == work, "wrong thinker handoff")
    require(all(t >= owner for t,_ in cue), "notice for another person")
    require(len(visits)==int(work), "wrong number of return prompts")
    if work:
        require(any(t>=owner and "tidy my notes" in msg and ('"text":"tea"' in msg)==two for t,msg in visits),
                "wrong items or recipient in wording prompt")
    return case, spoken, lines, failures


def check(args, scene, folder, recording, speed, load):
    folder = Path(folder)
    case, spoken, lines, failures = audit(folder)
    good = not failures
    result = (f"CASE {'ok' if good else 'bad'} {case['kind']} | seed {case['seed']} {spoken} {failures}\n"
              f"{'PASS' if good else 'FAIL'} {scene}\n")
    (folder/"check.log").write_text(result)
    print(result, flush=True)
    return 0 if good else 1



if __name__ == "__main__":
    if sys.argv[1] == "return":
        generate(int(sys.argv[2]), Path(sys.argv[3]))
    else:
        runner = runpy.run_path(str(Path(__file__).resolve().with_name("run-scene.py")))
        runner["SCENES"]["made-return"] = dict(made="return", at="10:00", speed=1, owner="Ana",
                                                 run=runner["LOOP"] + ("--tasks","--tasks-for",str(lasts(int(sys.argv[1])))))
        runner["run"].__globals__.update(MADE=str(Path(__file__).resolve()), check=check)
        sys.exit(runner["main"](["made-return","--root",str(Path.home()/".p"),"--no-build","--seed",sys.argv[1]]))
