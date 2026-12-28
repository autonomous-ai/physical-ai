"""python3 -I how_sure_test.py: the count against a stand-in for speech to text. Every word is invented, nothing leaves this machine."""
import http.server, json, os, subprocess, sys, tempfile, threading
HERE = os.path.dirname(os.path.abspath(__file__))
READ = {b"1": [("Hey", 0.2), ("Lamp,", 0.2), ("never", 0.99), ("mind", 0.98), ("the", 0.9), ("plans.", 0.46)], b"2": [("Make", 0.97), ("it", 0.99), ("12.", 0.95)],
        b"3": [("Stop", 0.6), ("the", 0.9), ("tea", 0.8), ("tummer.", 0.7)], b"4": [("Something", 0.1), ("else", 0.1)]}
SAID = ["Hey Lamp, never mind the plants.", "Make it twelve.", "Stop the tea timer.", "What time is it in Lisbon?"]
class Reader(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_POST(self):
        assert self.path.endswith("smart_format=true&keyterm=Lamp&keyterm=Hey%20Lamp"), self.path
        words = [{"word": w.lower(), "punctuated_word": w, "confidence": c} for w, c in READ[self.rfile.read(int(self.headers["Content-Length"]))]]
        told = json.dumps({"results": {"channels": [{"alternatives": [{"words": words}]}]}}).encode()
        self.send_response(200); self.send_header("Content-Length", str(len(told))); self.end_headers(); self.wfile.write(told)
reader = http.server.HTTPServer(("127.0.0.1", 0), Reader); threading.Thread(target=reader.serve_forever, daemon=True).start()
with tempfile.TemporaryDirectory() as at:
    for n in READ: open(os.path.join(at, f"{n.decode()}.wav"), "wb").write(n)
    with open(os.path.join(at, "lines.tsv"), "w") as file: file.writelines(f"{n + 1}.wav\t{said}\n" for n, said in enumerate(SAID))
    env = {**os.environ, "LISTEN": f"http://127.0.0.1:{reader.server_port}/listen", "KEY": "x"}
    out = subprocess.run([sys.executable, "-I", os.path.join(HERE, "how_sure.py"), os.path.join(at, "lines.tsv")], env=env, capture_output=True, text=True, check=True).stdout
for row in ("3 lines placed, 2 with a wrong word", "| words read rightly | 9 |", "| words read wrongly | 2 |", "is a wrong one: 1 of 2", "| 0.5 | 1 of 2 | 0 of 1 |", "a wrong one: 100 of 100 pairs"):
    assert row in out, f"{row}\n{out}"
assert "plans" not in out and "tummer" not in out
print("ok")
