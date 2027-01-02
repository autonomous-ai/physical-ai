#!/usr/bin/env python3
"""Lets one call at a time through to the broker, only in the hours given and while no STOP file lies in GATE_AT. Whoever waits is kept waiting, not refused.

    gate.py PORT BROKER_PORT FROM TO     hours of the day in Viet Nam as 00:45 07:00

Waiting, it sends a byte a minute that means nothing in either form (white space before JSON, a comment line in a stream), so that no client gives up."""
import http.client, json, os, select, sys, threading, time
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT, BROKER, FROM, TO = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3], sys.argv[4]
HERE, ONE = os.environ.get("GATE_AT") or os.path.dirname(os.path.abspath(__file__)), threading.Lock()
LAST_S = 180  # a call may take this long: none begins later than that before the end
REST_S = float(os.environ.get("GATE_REST_S", "30"))
TICK = float(os.environ.get("GATE_TICK_S", "60"))


def is_open():
    now = datetime.now(timezone(timedelta(hours=7)))
    until = now + timedelta(seconds=LAST_S)
    return FROM <= now.strftime("%H:%M") < TO and FROM <= until.strftime("%H:%M") < TO and not os.path.exists(os.path.join(HERE, "STOP"))


class Door(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def do_POST(self):
        body = self.rfile.read(int(self.headers["content-length"]))
        stream, told, next_at = bool(json.loads(body).get("stream")), False, time.monotonic() + TICK
        self.close_connection = True

        def wait():
            nonlocal told, next_at
            if time.monotonic() < next_at:
                return
            next_at = time.monotonic() + TICK
            if not told:
                self.head(200, "text/event-stream" if stream else "application/json")
                told = True
            self.wfile.write(b": wait\n\n" if stream else b" ")
            self.wfile.flush()
        mine, tries = False, 0
        try:
            while True:
                while not mine:
                    if is_open() and ONE.acquire(timeout=0.2):
                        mine = is_open()
                        if not mine:
                            ONE.release()
                    if not mine:
                        wait()
                        time.sleep(0.2)
                line = http.client.HTTPConnection("127.0.0.1", BROKER, timeout=900)
                line.request("POST", self.path, body, {"content-type": "application/json"})
                while not select.select([line.sock], [], [], 0.5)[0]:
                    wait()  # the broker reads the answer to its end first: meanwhile the arm is kept waiting too
                answer = line.getresponse()
                if answer.status not in (429, 500, 502, 503, 504, 524) or tries == 40:
                    break
                # The model's server has a fault: it gets a rest, and the same question again.
                tries, mine = tries + 1, False
                print(f"{time.time():.0f} {self.path.split('/')[1]} ended with {answer.status}, again in {REST_S:.0f} s ({tries})", flush=True)
                line.close()
                ONE.release()
                rest = time.monotonic() + REST_S
                while time.monotonic() < rest:
                    wait()
                    time.sleep(0.2)
            if told and answer.status != 200:
                print(f"{time.time():.0f} a call that had waited ended with {answer.status}", flush=True)
                return  # cut short: the client sees a broken answer and not an empty one
            if not told:
                self.head(answer.status, answer.getheader("content-type", "application/json"))
            while piece := answer.read1(65536):
                self.wfile.write(piece)
                self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError):
            print(f"{time.time():.0f} the arm hung up", flush=True)
        finally:
            if mine:
                ONE.release()

    def head(self, status, kind):
        self.send_response(status)
        self.send_header("content-type", kind)
        self.send_header("connection", "close")
        self.end_headers()


ThreadingHTTPServer(("127.0.0.1", PORT), Door).serve_forever()
