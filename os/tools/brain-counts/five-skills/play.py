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


def data(skill, number):
    person = ["Tina","Sam","Mai","Kai","Dora","Ezra","Hugo","Tuan","Will","Ivy"][number]
    title = ["Red bridge","Green house","Blue train","Tall trees","River walk","Paper boats","Summer fair","Winter tea","Tiny garden","Sunrise trip"][number]
    mail = dict(id="m1", subject=title, **{"from": person+" <friend@example.test>"}, snippet="Hidden avocado")
    event = dict(id="e1", summary=title, start=dict(dateTime="2026-12-27T09:30:00+07:00"),
                 description="Hidden avocado", location="Hidden walnut")
    if skill in ("mail", "morning-mail"):
        return [mail], "Who sent my newest email and what is the subject?", f"{person} wrote about {title}."
    return [event], "What's the first event on my calendar today?", f"{title} at nine thirty."


def run(args, options):
    spec = importlib.util.spec_from_file_location("runner", RUNNER)
    runner = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(runner)
    skill = args.skill
    directory = Path(tempfile.mkdtemp(prefix="five-", dir=args.folder))
    rows, request, report = data(skill, args.number)
    save(directory/"case.json", dict(skill=skill, number=args.number, rows=rows, request=request, report=report))
    class Service(socketserver.StreamRequestHandler):
        def handle(self):
            query = json.loads(self.rfile.readline())
            with (directory/"reads.jsonl").open("a") as f:
                print(json.dumps(query), file=f)
            answer = dict(ok=True, result=dict(quoted=rows))
            self.wfile.write((json.dumps(answer)+"\n").encode())
    socket = str(directory/"account.sock")
    service = socketserver.UnixStreamServer(socket, Service)
    threading.Thread(target=service.serve_forever, daemon=True).start()
    talk, thought = turns(skill, request, report)
    save(directory/"talk.json", dict(model="lamp-mind", turns=talk))
    save(directory/"thought.json", dict(model="lamp-stream", turns=thought))
    (directory/"result.txt").write_text(report)
    events = ["0:05 arrive", "0:08 sit"]
    if skill in READS:
        events += ["1:12 knock", "2:04 end"]
    else:
        events += ["0:13 say Hey Lamp, "+request, "0:49 end"]
    (directory/"test.scene").write_text("\n".join(events)+"\n")
    install = runner.install_skills
    def add_read(folder):
        save(Path(folder)/"cases.json", dict(cases=[dict(skill=skill)]))
        install(folder)
    runner.install_skills = add_read
    runner.SCENES["five"] = dict(
        file=str(directory/"test.scene"), at="19:10" if skill=="tomorrows-plan" else "08:30", speed=1,
        env={"PAI_SKILLS_SERVICES_SOCKET":socket}, owner="Ana",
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
    p.add_argument("--folder", required=True)
    raise SystemExit(run(*p.parse_known_args()))
