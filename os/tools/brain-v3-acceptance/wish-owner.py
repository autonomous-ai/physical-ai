"""On the test lamp, stand in for systemd socket activation, a user and the two model replies."""
import json, os, socket, subprocess, sys, threading, time
from pathlib import Path

lamp = Path(sys.argv[1]).absolute()
program = Path(sys.argv[2]).absolute().with_name("pai-skills")
case = json.loads((lamp/"cases.json").read_text())["cases"][0]
name, words = case["skill"], case["wish"]
env = dict(os.environ, PAI_BUS_ROOT=str(lamp/"bus"), LAMPOS_CONTAINER="1",
           PAI_TASKS_DIR=str(lamp), PAI_MAKE_SKILL_AGENT="on", PAI_MAKE_AGENT_GUIDE="on",
           PAI_MAKE_SKILL="on", PAI_MADE_SKILL_LOOSE="on", PAI_MADE_SKILL_ASKS="on",PAI_SKILL_NAMED="on")
for sub in ["made", "work", "skills", "skills-state"]:
    (lamp/sub).mkdir(exist_ok=True)
(lamp/"wish.txt").write_text(words)
(lamp/"candidate.md").write_text(f'''§§§skill.toml
kind = "installable"
version = "1.0.0"
asks = ["{name.replace('-', ' ')}"]
[permissions]
light = true
[[do]]
light = {{ colour = "{case['colour']}", level = {case["level"]}, for = "{case['seconds']}s" }}
§§§

§§§SKILL.md
---
name: {name}
description: Show the {name.replace("-", " ")} signal in {case['colour']} when requested.
---
§§§
'''.replace("§","`"))

def handle(mode, raw, conn=None):
    proc = subprocess.Popen([program,"fixture",mode],env=env,cwd=lamp,stdout=subprocess.PIPE,stdin=subprocess.PIPE)
    proc.stdin.write(raw)
    proc.stdin.close()
    line = proc.stdout.readline()
    print(mode,line[:280],flush=True)
    if conn is not None:
        conn.sendall(line)
    result = proc.stdout.read()
    assert proc.wait()==0
    if mode in ("app","talk") and result:
        op = "make_skill" if mode=="app" else json.loads(raw)["talk"]["op"]
        print(op,result[:470],flush=True)
        data = json.loads(result)
        data["installed"] = (lamp/"skills"/name/"skill.toml").exists()
        (lamp/(op+".json")).write_bytes(json.dumps(data).encode())

def listen(mode, filename):
    listener = socket.socket(socket.AF_UNIX)
    listener.bind(str(lamp/filename))
    listener.listen()
    def serve():
        while True:
            conn,_ = listener.accept()
            with conn:
                raw = conn.makefile("rb").readline()
                if mode=="targets":
                    assert json.loads(raw)["op"]=="targets"
                    conn.sendall(b'{"ok":true,"targets":[{"alias":"lamp","engine":"hermes"}]}\n')
                else:
                    handle(mode,raw,conn)
    threading.Thread(target=serve,daemon=True).start()
listen("targets","request.sock")
listen("write","skill-make.sock")
# The disposable kit already has a listener for developer pushes. Leave
# it running under its own name. The fixture uses the same package::asked
# with this lamp's private made directory, never the product directory.
if (lamp/"manage.sock").is_socket():
    (lamp/"manage.sock").rename(lamp/"kit-manage.sock")
listen("manage","manage.sock")
listen("talk","make.sock")
if len(sys.argv)>3:
    for op in ("make_skill","turn_off_skill","remove_skill"):
        if case["part"]=="app" and op=="make_skill":
            handle("app",json.dumps({"make":{"words": words,"request_id":"my-ask"}}).encode())
        else:
            handle("talk",json.dumps({"talk":{"op":op,"id":"ask","cause":"one","work":words if op=="make_skill" else name}}).encode())
        if not (lamp/(op+".json")).exists() or not (lamp/"skills"/name).exists(): break
    sys.exit()
if case["part"]=="app":
    while not (lamp/"skills-tools/tools.json").is_file():
        time.sleep(.1)
    handle("app",json.dumps({"make":{"words": words,"request_id":"my-ask"}}).encode())
threading.Event().wait()
