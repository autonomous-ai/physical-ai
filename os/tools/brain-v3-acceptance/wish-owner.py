"""Two fixture models with the production page writer, installer and opening service."""
import json,os,socket,subprocess,sys,threading,time
from pathlib import Path

lamp=Path(sys.argv[1]).absolute()
bus=Path(sys.argv[2]).absolute()
program=bus.with_name("pai-skills")
sim=bus.with_name("pai-sim")
case=json.loads((lamp/"cases.json").read_text())["cases"][0]
name,words=case["skill"],case["wish"]
env=dict(os.environ,PAI_BUS_ROOT=str(lamp/"bus"),LAMPOS_CONTAINER="1")
for sub in ["work","skills","skills-state"]:
    (lamp/sub).mkdir(exist_ok=True)
(lamp/"wish.txt").write_text(words)
(lamp/"candidate.md").write_text(f"""---
name: {name}
description: Show {case['colour']} for the {name.replace('-', ' ')} signal when requested.
when: When asked for {name.replace('-', ' ')}.
---
Set the light to {case['colour']} at level {case['level']} for {case['seconds']} seconds.
""")
listener=socket.socket(socket.AF_UNIX)
listener.bind(str(lamp/"pages-manage.sock"))
listener.listen()

def manage():
    while True:
        conn,_=listener.accept()
        with conn:
            raw=conn.makefile("rb").readline()
            p=subprocess.run([program,"fixture","manage"],env=env,cwd=lamp,input=raw,stdout=subprocess.PIPE)
            op="remove_skill" if "remove_page" in json.loads(raw) else "make_skill"
            print(op,p.stdout,flush=True)
            (lamp/(op+".json")).write_bytes(p.stdout)
            conn.sendall(p.stdout)
threading.Thread(target=manage,daemon=True).start()

def app(body):
    with socket.socket(socket.AF_UNIX) as client:
        client.connect(str(lamp/"app.sock.page"))
        client.sendall((json.dumps(body)+"\n").encode())
        return json.loads(client.makefile("rb").readline())

server=subprocess.Popen([program,"fixture","serve"],cwd=lamp,env=env,stdin=subprocess.DEVNULL)
if sim.exists():
    subprocess.run([sim,"units","started",lamp/"bus",str(server.pid),"pai-tasks"],env=env,check=True)
while not (lamp/"app.sock.page").exists():
    assert server.poll() is None
    time.sleep(.05)
if case["part"]=="app":
    reply=app({"make":{"words":words,"request_id":"page1"}})
    assert reply["making"],reply
    status=app({"made":{"request_id":"page1"}})
    (lamp/"app.json").write_text(json.dumps(status))
    print(status,flush=True)
if len(sys.argv)>3:
    server.terminate()
    server.wait()
    sys.exit()
while not (lamp/"page-call.txt").exists():
    assert server.poll() is None
    time.sleep(.05)
# The fixture serving tasks has no right to act. Send the model's tool
# call through the simulated agent's door, as in skill-moves.py.
result=(lamp/"page-call.txt").read_text()
print(result,flush=True)
if "given" not in result:
    ask={"id":"door-effect","at_us":time.monotonic_ns()//1000,"from":"agent","task":7,
         "action":{"kind":"call","what":"light","args":{"light":{"on":True,"colour":case["colour"],"level":case["level"]}}}}
    reply=subprocess.run([bus,"--root",lamp/"bus","call","act/ask","pai_msgs/ActAsk",json.dumps(ask),"--private","on"],capture_output=True,text=True)
    print(reply,flush=True)
server.wait()
