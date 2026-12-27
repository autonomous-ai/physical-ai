"""Local, synthetic account replies on a virtual lamp. One private run directory per scene."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import socketserver
import tempfile
import threading

OS = Path(__file__).resolve().parents[3]
RUNNER = OS / "tools/brain-v3-acceptance/run-scene.py"
READS = ("morning-mail", "morning-agenda", "tomorrows-plan")
PAGES = ("mail", "calendar")
QUIET = """seeing: someone at the desk
listening: nothing
the people: one, alone
the mood: calm
awareness: nothing new
thought: nothing
habits: nothing
action selection: nothing
learning: nothing
actions: nothing"""


def save(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False) + "\n")


def turns(skill, request, report):
    talk = [
        dict(first="who heard only those words know", again=True, say="yes"),
        dict(when="There is news of a job", say=report),
        dict(role="tool", say="I'll check."),
        dict(when=request, calls=[dict(name="start_skill", arguments=dict(skill=skill, task=request))]),
        dict(again=True, say="Okay."),
    ]
    choices = []
    if skill in READS:
        action = QUIET.replace("actions: nothing", f"actions:\n- skill: {skill}")
        choices.append(dict(when=": sudden_sound", first_ms=300, every_ms=5, say=action))
    choices += [dict(first="these are your skills", again=True, say="none"),
                dict(again=True, first_ms=300, every_ms=5, say=QUIET)]
    return talk, choices


def adapt(fixture, query):
    # Scene-clock uses the most recent occurrence of the chosen local hour on the CI runner (UTC).
    # Shift the synthetic calendar to that date, retaining the times and order inside the day.
    from datetime import datetime, timedelta
    expected = fixture["call"]
    if expected["args"]["service"] == "gmail":
        assert query == expected
        return fixture["answer"]
    args = query["args"]
    first = datetime.fromisoformat(args["from"].replace("Z", "+00:00"))
    last = datetime.fromisoformat(args["to"].replace("Z", "+00:00"))
    assert first.hour == first.minute == first.second == 0 and last-first == timedelta(days=1)
    assert query == dict(expected,args={**expected["args"],"from":args["from"],"to":args["to"]})
    old_day = expected["args"]["from"][:10]
    return json.loads(json.dumps(fixture["answer"]).replace(old_day,first.date().isoformat()))


def switches(skill):
    label = skill.replace("-", " ")
    states = ["off_until_tomorrow", "on", "off", "on"]
    questions = [f"Skip {label} today.", f"Turn {label} back on.", f"Switch {label} off.", f"Enable {label} again."]
    talk = [dict(first="who heard only those words know", again=True, say="yes")]
    events = []
    for question,state,second in zip(questions, states, (14,29,44,59)):
        events.append(f"0:{second} say Hey Lamp, {question}")
        talk.append(dict(when=question, calls=[dict(name="turn_skills",arguments=dict(skills=[skill],to=state))]))
        talk.append(dict(role="tool",say="Okay."))
    talk.append(dict(again=True,say="Okay."))
    return talk, events+["1:14 say Hey Lamp, is that skill on?", "1:29 end"]


def run(args, options):
    spec = importlib.util.spec_from_file_location("runner", RUNNER)
    runner = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(runner)
    skill = args.skill
    directory = Path(tempfile.mkdtemp(prefix="five-", dir=args.folder))
    fixture = json.loads(Path(__file__).with_name("accounts.json").read_text())[skill][args.number]
    request = ("Who sent my newest email and what is the subject?" if skill=="mail" else
               "What's the first event on my calendar today?")
    rows, report = fixture["rows"], fixture["report"] or "No job expected."
    if args.interrupt and skill in ("mail","calendar"):
        request = "Please read me my recent mail subjects." if skill=="mail" else "Please read today's calendar."
        items = fixture["answer"]["result"]["quoted"]
        report = " ".join((row["from"].split("<")[0].strip() + " wrote about " + row["subject"] + ".")
                          if skill=="mail" else (row["summary"] + " at "+ row["start"]["dateTime"][11:16]+".") for row in items)
    save(directory/"case.json", dict(interrupt=args.interrupt, skill=skill, number=args.number, rows=rows, switches=args.switches, request=request, report=report))
    class Service(socketserver.StreamRequestHandler):
        def handle(self):
            query = json.loads(self.rfile.readline())
            with (directory/"reads.jsonl").open("a") as f:
                print(json.dumps(query), file=f)
            answer = adapt(fixture,query)
            self.wfile.write((json.dumps(answer)+"\n").encode())
    socket = str(directory/"account.sock")
    service = socketserver.UnixStreamServer(socket, Service)
    threading.Thread(target=service.serve_forever, daemon=True).start()
    talk, thought = turns(skill, request, report)
    if args.switches:
        talk, extra = switches(skill)
        thought = [dict(again=True, first_ms=300, every_ms=5, say=QUIET)]
    save(directory/"talk.json", dict(model="lamp-mind", turns=talk))
    save(directory/"thought.json", dict(model="lamp-stream", turns=thought))
    (directory/"result.txt").write_text(report)
    events = ["0:05 arrive", "0:08 sit"]
    if args.switches:
        events += extra
    elif skill in READS:
        events += ["1:12 knock"]
        if args.interrupt:
            events += ["1:20 say Hey Lamp, stop that."]
            talk.insert(0,dict(when="stop that",say="[quiet]"))
            save(directory/"talk.json", dict(model="lamp-mind", turns=talk))
        events += ["2:04 end"]
    else:
        events.append("0:13 say Hey Lamp, "+request)
        if args.interrupt:
            events.append("0:22 say Hey Lamp, stop that.")
            talk.insert(0,dict(when="stop that",say="[quiet]"))
            save(directory/"talk.json", dict(model="lamp-mind", turns=talk))
        events.append("0:49 end")
    (directory/"test.scene").write_text("\n".join(events)+"\n")
    install = runner.install_skills
    def add_read(folder):
        save(Path(folder)/"cases.json", dict(cases=[dict(skill=skill)]))
        install(folder)
    runner.install_skills = add_read
    checker = importlib.util.spec_from_file_location("checker", Path(__file__).with_name("check.py"))
    check = importlib.util.module_from_spec(checker)
    checker.loader.exec_module(check)
    save(directory/"expected", check.expected(json.loads((directory/"case.json").read_text())))
    runner.SCENES["five"] = dict(
        file=str(directory/"test.scene"), at="19:10" if skill=="tomorrows-plan" else "08:30", speed=1,
        env={"PAI_SKILLS_SERVICES_SOCKET":socket, "FIVE_SYNTHETIC_CHECK":str(directory)}, owner="Ana",
        installs=skill in READS,
        run=runner.LOOP + ("--tasks", "--tasks-for", "6", "--tasks-answer", str(directory/"result.txt"),
                           "--mind-script", str(directory/"talk.json"), "--thought-script", str(directory/"thought.json")))
    def finish(_args, name, folder, recording, speed, loaded):
        (directory/"record").write_text(folder+"\n")
        print("RECORD", folder, flush=True)
        return 0 if Path(recording).is_file() else 1
    runner.check = finish
    print("CASE",directory,flush=True)
    try:
        return runner.main(["five","--root",args.folder,"--no-build"] + options)
    finally:
        service.shutdown()
        service.server_close()


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("skill", choices=READS+PAGES)
    p.add_argument("number", type=int, choices=range(10))
    p.add_argument("--interrupt",action="store_true")
    p.add_argument("--switches", action="store_true")
    p.add_argument("--folder", required=True)
    raise SystemExit(run(*p.parse_known_args()))
