"""The robot's door: a question stands until /tmp/answer is there; each call is written to /tmp/door.jsonl."""
import json, os, sys, threading, time
sys.path.insert(0, "/usr/local/lib/pai/sdk-python")
from websockets.sync.server import unix_serve
PIC = "/9j/4AAQSkZJRgABAQEASABIAAD/2wBDAP//////////////////////////////////////////////////////////////////////////////////////wAALCAABAAEBAREA/8QAFAABAAAAAAAAAAAAAAAAAAAAA//EABQQAQAAAAAAAAAAAAAAAAAAAAD/2gAIAQEAAD8AN//Z"
def one(ws):
    def tell(f):
        if f["op"] == "hello": ws.send(json.dumps({"re": f["id"], "ok": True})); return
        open("/tmp/door.jsonl", "a").write(json.dumps({"job": f["task"], "name": f["name"]}) + "\n")
        while f["name"] == "ask_person" and not os.path.exists("/tmp/answer"): time.sleep(.05)
        a = {"ok": True, "result": {"task": f["task"]}}
        if f["name"] == "see": a["pictures"] = [PIC]
        try: ws.send(json.dumps({"re": f["id"], "ok": True, "answer": a}))
        except Exception: pass
    for line in ws: threading.Thread(target=tell, args=(json.loads(line),), daemon=True).start()
with unix_serve(one, "/run/pai-control/control.sock", max_size=None) as server: server.serve_forever()
