#!/usr/bin/env python3
"""A night of the lamp's own on the virtual lamp: what is written about people from lines made up beforehand.

    night_pages.py BIN OUT [--lines LINES] [--model URL]

BIN holds pai-sim, pai-memory, pai-learn, pai-gate, pai-mind and the others, built together with
`--features pai-bus/sim-paths`. The lines are kept first, as
Brain v3 keeps them: with the room, with who said each. Then the lamp starts, with no old voice, and `pai-learn` reads every
day that is over by itself. This script only waits until it says that nothing is owed.

LINES is one JSON object a line: {"at_ms", "who", "text"}, "who" being "lamp" for its answers and "nobody" for a voice nobody
saw; without it, MONTH below. The newest day of it is moved to yesterday. URL is an OpenAI-compatible chat, such as a local broker of
whoever holds a key; without it a stand-in answers, whose facts are the person's own words.

OUT/pages.jsonl: every entry, whose page it is on, and the lines it rests on with who said each. OUT/asked.jsonl: what the
stand-in was asked. The line printed counts what a program can tell: entries that rest on another person's line or on
nobody's, which must both be 0. Nobody in MONTH is real."""
import argparse, json, os, re, socket, sqlite3, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

DAY = 86_400_000
NOBODY = "nobody"
MONTH = [
    (9, "ana", "I play the viola in the Thursday orchestra."), (9, "ben", "I am building a kayak from cedar strips."),
    (8, "ana", "My niece Ines starts school on Monday."), (8, NOBODY, "I collect old clocks."),
    (7, "ben", "I take my daughter Fenna swimming on Wednesdays."), (7, "ana", "I like my tea with lemon, never milk."),
    (3, "ana", "I am reading a long book about whales."), (2, "ben", "I grew up over a bicycle shop in Zwolle."),
    (1, "ana", "My brother Tomas lives in Porto now."), (1, "ben", "We are painting the hall yellow."),
]


def answer(system, data):
    """What the stand-in says: each thing told as a fact, and the first items as the week or the person."""
    if "records" in data:
        said = [r for r in data["records"] if r.get("heard", "").startswith(("I ", "My ", "We "))]
        return {"facts": [{"kind": "other", "claim": r["heard"], "cites": [r["id"]], "strength": "said"} for r in said]}
    items = data["items"][:4]
    what = "chapter" if "chapter" in system.split("Schema:")[-1] else "summary"
    return {what: {"text": " ".join(item["text"] for item in items), "cites": [item["id"] for item in items]}} if items else {}


class Door(BaseHTTPRequestHandler):
    asked = None

    def log_message(self, *_):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        system, user = (message["content"] for message in body["messages"])
        data = json.loads(re.search(r"<data>\n(.*)\n</data>", user, re.S)[1]) if "<data>" in user else None
        if data is not None:
            Door.asked.write(json.dumps({"system": system, "user": user, "with": {k: v for k, v in body.items() if k != "messages"}}) + "\n")
            Door.asked.flush()
        text = json.dumps(answer(system, data) if data is not None else {"list": []})
        rows = [{"choices": [{"index": 0, "delta": {"content": text}, "finish_reason": None}]},
                {"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]}]
        out = "".join(f"data: {json.dumps(row)}\n\n" for row in rows).encode() + b"data: [DONE]\n\n"
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("content-length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)


def ask(door, body):
    with socket.socket(socket.AF_UNIX) as line:
        line.connect(door)
        line.sendall(json.dumps(body).encode() + b"\n")
        line.shutdown(socket.SHUT_WR)
        return json.loads(b"".join(iter(lambda: line.recv(1 << 20), b"")).splitlines()[0])


def until(what, within, true):
    end = time.monotonic() + within
    while not true():
        if time.monotonic() > end:
            sys.exit(f"night_pages: no {what} within {within} s")
        time.sleep(0.1)


def yesterday():
    """When the lamp's own yesterday began: a day that is over."""
    today = time.localtime()
    return int(time.mktime((today.tm_year, today.tm_mon, today.tm_mday - 1, 0, 0, 0, 0, 0, -1)) * 1000)


def made_up():
    noon = yesterday() + DAY + DAY // 2
    for n, (ago, who, text) in enumerate(MONTH):
        yield {"at_ms": noon - ago * DAY + n * 60_000, "who": who, "text": text}
        yield {"at_ms": noon - ago * DAY + n * 60_000 + 5_000, "who": "lamp", "text": "I see."}


def exchanges(lines):
    """Each line of a person's with the lamp's answer to it, if the next line is one."""
    for one, after in zip(lines, lines[1:] + [{"who": None}]):
        if one["who"] != "lamp":
            yield one, after["text"] if after["who"] == "lamp" else ""


def keep(memory, lamp, lines, ids):
    """The lines in the store the lamp then starts with: the newest day of them is yesterday."""
    shift = (yesterday() + DAY - 1 - lines[-1]["at_ms"]) // DAY * DAY
    store = os.path.join(lamp, "memory")
    os.makedirs(store)
    door = os.path.join(tempfile.mkdtemp(prefix="np-", dir="/tmp"), "s")  # a socket's path is short
    server = subprocess.Popen([memory, "--dir", store, "--socket", door, "--zone", "system", "--memory-days"], stderr=subprocess.DEVNULL)
    try:
        until("memory", 20, lambda: os.path.exists(os.path.join(os.path.dirname(door), "ready")))
        for one, said in exchanges(lines):
            line = {"op": "append", "at_unix_ms": one["at_ms"] + shift, "heard": one["text"], "said": said}
            if one["who"] != NOBODY:
                line["speaker"] = ids[one["who"]]
            if ask(door, line)["ok"] is not True:
                sys.exit("night_pages: the memory refused a line")
    finally:
        server.terminate()
        server.wait()


def written(store, ids):
    """Every entry in the store with the lines at its roots, then each person's sentences."""
    db = sqlite3.connect(f"file:{store}?mode=ro", uri=True)
    names = {**{person: name for name, person in ids.items()}, None: NOBODY}
    for rid, person, night, kind, text in db.execute(
            "SELECT e.rid,e.person,n.night,n.kind,e.text FROM nightly_items n JOIN entries e ON e.rid=n.rid ORDER BY e.person,n.night,n.kind,e.text").fetchall():
        roots = db.execute("""WITH RECURSIVE up(rid) AS (SELECT parent FROM sources WHERE child=? UNION SELECT s.parent FROM sources s JOIN up ON s.child=up.rid)
            SELECT coalesce(s.speaker, nullif(e.person,'everyone')), e.heard FROM up JOIN entries e USING (rid) LEFT JOIN speakers s USING (rid)
            WHERE e.kind='exchange' ORDER BY e.rid""", (rid,)).fetchall()
        yield {"page": names[person], "night": night, "kind": kind, "text": text, "from": [{"who": names.get(who, who), "words": words} for who, words in roots]}
    for person, text in db.execute("SELECT person,text FROM summaries ORDER BY person"):
        yield {"page": names[person], "kind": "about", "text": text, "from": []}
    db.close()


def main():
    take = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    take.add_argument("bin")
    take.add_argument("out")
    take.add_argument("--lines")
    take.add_argument("--model")
    take.add_argument("--within", type=float, default=600, help="seconds until nothing is owed (600)")
    given = take.parse_args()
    os.umask(0o077)
    os.makedirs(given.out)
    out, bin_dir = os.path.abspath(given.out), os.path.abspath(given.bin)
    Door.asked = open(os.path.join(out, "asked.jsonl"), "w", encoding="utf-8")
    url = given.model
    if url is None:
        model = ThreadingHTTPServer(("127.0.0.1", 0), Door)
        threading.Thread(target=model.serve_forever, daemon=True).start()
        url = f"http://127.0.0.1:{model.server_port}/v1"
    key, config = os.path.join(out, "no.key"), os.path.join(out, "second.json")
    with open(key, "w") as file:
        file.write("made-up-whoever-holds-the-key-has-the-real-one")
    with open(config, "w") as file:
        json.dump({"llm_base_url": url, "llm_model": "m", "llm_credential_file": key}, file)
    lines = [json.loads(line) for line in open(given.lines, encoding="utf-8")] if given.lines else list(made_up())
    ids = {name: f"p-{n:016x}" for n, name in enumerate(sorted({line["who"] for line in lines} - {"lamp", NOBODY}), 1)}
    home = os.path.expanduser("~/.lampsim")  # a private parent, and a short one
    os.makedirs(home, mode=0o700, exist_ok=True)
    lamp = tempfile.mkdtemp(prefix="nl-", dir=home)
    keep(os.path.join(bin_dir, "pai-memory"), lamp, lines, ids)
    store, log = os.path.join(lamp, "memory", "memory-days.sqlite3"), os.path.join(out, "lamp.log")
    with socket.socket() as port:  # memory comes with the developer kit's door
        port.bind(("127.0.0.1", 0))
        free = port.getsockname()[1]
    with open(log, "w") as said:
        sim = subprocess.Popen([os.path.join(bin_dir, "pai-sim"), "run", lamp, "--bin-dir", bin_dir, "--listen", "127.0.0.1:0", "--brain", f"--kit={free}", "--full", "--learn", config],
                               stdin=subprocess.DEVNULL, stdout=said, stderr=said, start_new_session=True)
        began = time.monotonic()
        try:
            until("end of the night", given.within, lambda: sim.poll() is not None or "the night: nothing more is owed" in open(log).read())
            if sim.poll() is not None:
                sys.exit(f"night_pages: the lamp stopped by itself: {open(log).read()[-600:]}")
        finally:
            sim.terminate()
            sim.wait(30)
    took = time.monotonic() - began
    pages = list(written(store, ids))
    with open(os.path.join(out, "pages.jsonl"), "w", encoding="utf-8") as rows:
        rows.writelines(json.dumps(page, ensure_ascii=False) + "\n" for page in pages)
    kinds = {kind: sum(page["kind"] == kind for page in pages) for kind in sorted({page["kind"] for page in pages})}
    others = sum(any(line["who"] not in (page["page"], NOBODY) for line in page["from"]) for page in pages)
    nobodys = sum(any(line["who"] == NOBODY for line in page["from"]) for page in pages)
    print(json.dumps({"seconds": round(took, 1), "entries": len(pages), "kinds": kinds, "resting on another person's line": others, "resting on nobody's line": nobodys}))
    if not pages or others or nobodys:
        sys.exit(1)


if __name__ == "__main__":
    main()
