"""The talk's model on loopback: it answers every chat with one word. For the rehearsal's guest alone."""
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT = 18990


class Answers(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def _send(self, body, kind):
        self.send_response(200)
        self.send_header("content-type", kind)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        self._send(b"{}", "application/json")

    def do_POST(self):
        asked = self.rfile.read(int(self.headers.get("content-length") or 0))
        try:
            stream = json.loads(asked).get("stream") is True
        except (ValueError, AttributeError):
            stream = False
        base = {"id": "standin", "model": "standin", "created": 0}
        if stream:
            parts = [{**base, "choices": [{"index": 0, "delta": {"role": "assistant", "content": "OK."}, "finish_reason": None}]},
                     {**base, "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]}]
            body = "".join("data: %s\n\n" % json.dumps(p) for p in parts) + "data: [DONE]\n\n"
            self._send(body.encode(), "text/event-stream")
        else:
            whole = {**base, "choices": [{"index": 0, "message": {"role": "assistant", "content": "OK."}, "finish_reason": "stop"}]}
            self._send(json.dumps(whole).encode(), "application/json")

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", PORT), Answers).serve_forever()
