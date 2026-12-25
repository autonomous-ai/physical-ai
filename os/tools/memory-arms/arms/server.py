#!/usr/bin/env python3
"""Our memory server (os/tools/memory-server), asked over HTTP as a lamp would. It should find what `search.py` finds.

    server.py FOLDER        PG_BIN, EMBED_URL, EMBED_MODEL as for search.py; SEARCH_TOLD (200) lines are told"""
import hashlib, http.client, json, os, secrets, subprocess, sys, time
from datetime import datetime
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
TOLD = int(os.environ.get("SEARCH_TOLD", "200"))


def main(folder):
    key, keys = secrets.token_hex(16), os.path.join(folder, "keys.json")
    with open(keys, "w", encoding="utf-8") as file:
        json.dump({hashlib.sha256(key.encode()).hexdigest(): "bench"}, file)
    program = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../memory-server/memory_server.py")
    server = subprocess.Popen([sys.executable, "-B", program, "0", os.path.join(folder, "memory"), keys], stdout=subprocess.PIPE, text=True)
    port = int(server.stdout.readline().rsplit(":", 1)[1])
    door = http.client.HTTPConnection("127.0.0.1", port, timeout=900)

    def call(path, **asked):
        door.request("POST", "/v1/" + path, json.dumps(asked), {"authorization": "Bearer " + key, "content-type": "application/json"})
        answer = door.getresponse()
        said = json.loads(answer.read())
        if answer.status != 200:
            raise RuntimeError(f"{path}: {answer.status} {said}")
        return said

    def settle():
        while call("find", texts=["settled"], most=1)["waiting"]:
            time.sleep(0.2)

    try:
        for asked in map(json.loads, sys.stdin):
            op, answer = asked["op"], {"ok": True}
            if op == "load":
                for at in range(0, len(asked["lines"]), 500):
                    call("keep", lines=[{name: line[name] for name in ("id", "at_ms", "who", "text")} for line in asked["lines"][at:at + 500]])
            elif op == "settle":
                settle()
            elif op == "ask":
                lines = call("find", texts=[asked["text"]], most=TOLD)["lines"]
                answer = {"ids": [line["id"] for line in lines], "found": "\n".join(
                    f"[{datetime.fromtimestamp(line['at_ms'] / 1000, ZONE):%Y-%m-%d %H:%M}] {line['who']}: {line['text']}" for line in lines)}
            elif op == "forget":
                if asked["ids"]:
                    call("forget", ids=asked["ids"])
            elif op == "about":
                answer = {"name": "server", "version": "1", "settings": {"told": TOLD, "meaning": os.environ["EMBED_MODEL"]}}
            else:
                answer = {"cannot": f"no op {op}"}
            print(json.dumps(answer), flush=True)
    finally:
        server.terminate()
        server.wait()


main(sys.argv[1])
