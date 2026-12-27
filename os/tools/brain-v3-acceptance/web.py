"""The web for a scene: `pai-search` itself, and in place of `pai-cloud`'s proxy a page that comes after 0.8 s, as on the lamp."""
import http.server
import json
import os
import subprocess
import sys
import tempfile
import time

folder, pai_bus = sys.argv[1:3]
programs, bus = os.path.dirname(pai_bus), os.path.join(folder, "bus")


class Web(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        time.sleep(0.8)
        page = {"title": "Weather in Hue", "url": "https://weather.invalid/hue", "content": "Rain until six, then dry. 22 degrees.", "publishedDate": "2026-12-28"}
        body = json.dumps({"results": [page]}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


web = http.server.ThreadingHTTPServer(("127.0.0.1", 7741), Web)
own = tempfile.mkdtemp()
with open(os.path.join(own, "search-token"), "w") as token:
    token.write("invented")
search = subprocess.Popen([os.path.join(programs, "pai-search"), "--bus-root", bus], env={**os.environ, "CREDENTIALS_DIRECTORY": own})
subprocess.run([os.path.join(programs, "pai-sim"), "units", "started", bus, str(search.pid), "pai-search"], check=True)
print("web: serving", flush=True)
try:
    web.serve_forever()
finally:
    search.terminate()
