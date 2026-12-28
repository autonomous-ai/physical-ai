"""python3 -I spoke_on_test.py: the count against a stand-in that answers by rote. Every word is invented, nothing leaves this machine."""
import http.server, json, os, subprocess, sys, tempfile, threading
HERE = os.path.dirname(os.path.abspath(__file__))
SAID = "Hey Lamp, set a timer for ten minutes."
LINES = [SAID + " It was cloudy all day", "and so on Hey Lamp, set a timer for ten minutes. Yes dear", SAID]
class Rote(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers["Content-Length"])))["messages"]
        new = "somebody else spoke on" in asked[0]["content"]
        told = {"theirs": SAID.upper() if "and so on" not in asked[1]["content"] else "set a timer for ten minutes."} if new else {"theirs": "", "finished": False}
        said = json.dumps({"choices": [{"message": {"content": "```json\n" + json.dumps(told) + "\n```"}}], "usage": {"prompt_tokens": 1, "completion_tokens": 1}}).encode()
        self.send_response(200); self.send_header("Content-Length", str(len(said))); self.end_headers(); self.wfile.write(said)
rote = http.server.HTTPServer(("127.0.0.1", 0), Rote); threading.Thread(target=rote.serve_forever, daemon=True).start()
with tempfile.TemporaryDirectory() as at:
    with open(os.path.join(at, "bus.jsonl"), "w") as bus:
        tell = lambda t, b: print(json.dumps({"t": t, "at": 1, "b": b}), file=bus)
        for n, words in enumerate(LINES):
            tell("hearing/line", {"line": f"l-{n}", "until_us": 5, "words": words, "final": False})
            tell("call/pause", {"line": f"l-{n}", "until_us": 5, "finished": "no", "others_follow": True})
            tell("call/verdict", {"line": f"l-{n}", "called": {"open": True, "why": "name"}, "settled": True})
    with open(os.path.join(at, "lines.tsv"), "w") as file: print(SAID, file=file)
    env = {**os.environ, "URL": f"http://127.0.0.1:{rote.server_port}/", "KEY": "x", "MODEL": "rote", "WORDS": ""}
    out = subprocess.run([sys.executable, "-I", os.path.join(HERE, "spoke_on.py"), at], env=env, capture_output=True, text=True, check=True).stdout
for row in ("| another's words behind | spoke on | 2 | 1 | 1 | 0 | 0 |", "| another's words behind | today | 2 | 0 | 0 | 2 | 0 |",
            "| the caller's alone, or before them | spoke on | 1 | 0 | 0 | 1 | 0 |", "Used: 6 calls"): assert row in out, f"{row}\n{out}"
assert "cloudy" not in out
print("ok")
