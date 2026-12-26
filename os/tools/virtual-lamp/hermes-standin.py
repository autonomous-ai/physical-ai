#!/usr/bin/env python3
"""A stand-in for the lamp's own Hermes gateway, for a virtual lamp: not ready until a moment you choose.

It answers 503 until then, afterwards says it is ready and takes a run (202). It runs nothing: enough to see
whether and when pai-tasks hands work over. Start it, then start pai-tasks with the two variables it prints.
"""
import argparse, http.server, json, os, time

FEATURES = ("run_submission", "run_status", "run_events_sse", "run_stop", "run_approval_response", "approval_events")


def main():
    args = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    args.add_argument("--port", type=int, default=0, help="loopback port; 0 picks a free one")
    args.add_argument("--ready-after", type=float, help="seconds from now; left out, never ready")
    args.add_argument("--key-file", default="hermes-standin.key", help="written here, for pai-tasks to read")
    opts = args.parse_args()
    ready_at = None if opts.ready_after is None else time.time() + opts.ready_after

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def answer(self, code, body):
            data = json.dumps(body).encode()
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def handle_any(self):
            self.rfile.read(int(self.headers.get("Content-Length") or 0))
            ready = ready_at is not None and time.time() >= ready_at
            print(time.strftime("%H:%M:%S"), self.command, self.path, "ready" if ready else "not ready", flush=True)
            if not ready:
                return self.answer(503, {"error": {"message": "starting", "code": "down"}})
            if self.path == "/health":
                return self.answer(200, {"status": "ok", "platform": "hermes-agent", "version": "0.22.2"})
            if self.path == "/v1/capabilities":
                return self.answer(200, {"features": {name: True for name in FEATURES}})
            if self.path == "/v1/runs" and self.command == "POST":
                return self.answer(202, {"run_id": "run-1"})
            return self.answer(404, {"error": {"message": "not served by the stand-in", "code": "not_found"}})

        do_GET = do_POST = do_DELETE = handle_any

    server = http.server.ThreadingHTTPServer(("127.0.0.1", opts.port), Handler)
    with os.fdopen(os.open(opts.key_file, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as key:
        key.write("standin-key\n")
    print(f"PAI_TASKS_DESK_HERMES_URL=http://127.0.0.1:{server.server_address[1]}")
    print(f"PAI_TASKS_DESK_HERMES_KEY_FILE={os.path.abspath(opts.key_file)}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
