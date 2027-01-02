#!/usr/bin/env python3
"""gone-stand.py PORT FOLDER: fixed answers for the lamp's talk and thinking, behind a switch, for gone-play.py. No model, no key, and nothing
leaves the computer. FOLDER/switch holds one word: `open`; `silent`, as a dead line: it takes the ask and says nothing, lines already open fall
silent too, and what was sent is answered once it opens again if the lamp still holds the line, as the network sends again; `refuse`: it closes
at once. FOLDER/script.json holds the answers. Each ask is one line of FOLDER/asked.jsonl."""

import http.server
import json
import os
import re
import sys
import threading
import time

PORT, FOLDER = int(sys.argv[1]), sys.argv[2]
OUT, LOCK = open(os.path.join(FOLDER, "asked.jsonl"), "a", buffering=1), threading.Lock()
RECORD = ("seeing: someone at the desk\nlistening: nothing\nthe people: one, alone\nthe mood: calm\nawareness: the quiet room\nthought: I am watching\n"
          "attending: nothing\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: nothing\nactions: none")
SAID_AFTER = {"remember": "I'll remember that.", "set_timer": "Okay, it is set."}


def switch():
    try:
        with open(os.path.join(FOLDER, "switch")) as handle:
            return handle.read().strip() or "open"
    except OSError:
        return "open"


def clock():
    try:
        with open(os.path.join(FOLDER, "scene-clock")) as handle:
            return int(handle.read().split()[0])
    except (OSError, ValueError, IndexError):
        return 0


def answer(route, messages):
    """(words, call): the fixed answer to the newest thing asked."""
    with open(os.path.join(FOLDER, "script.json")) as handle:
        script = json.load(handle)
    last, text = messages[-1], str(messages[-1].get("content"))
    low = text.lower()
    if text.strip() == "Say ok.":
        return "ok", None
    if "Heard of the lamp's words" in text:   # whether they have had a timer: yes only with its own telling among the words they heard
        due, heard = text.split("Heard of the lamp's words", 1)
        return "yes" if any(f'"{name}"' in due and ("timer is done" in heard or "You have a reminder" in heard) and name in heard for name in script["timers"]) else "no", None
    if "A new moment" in text:
        return RECORD, None
    if "somebody said" in low:
        return "lamp", None
    if route == "q":
        return RECORD, None
    if last["role"] == "tool":
        name = next((c["function"]["name"] for m in reversed(messages) for c in m.get("tool_calls") or []), "")
        return (SAID_AFTER.get(name, "Okay.") if '"ok":false' not in text.replace(" ", "") else "I couldn't do that."), None
    for name in script["timers"]:
        if '"kind":"timer"' in text and f'"text":"{name}"' in text:
            return f"Your {name} timer is done.", None
        if f"seconds for the {name}" in low:
            return "", ("set_timer", {"text": name, "seconds": script["timers"][name]})
    if "remember that " in low:
        return "", ("remember", {"text": text[low.index("remember that ") + 14:]})
    for fact in script["facts"]:
        if fact["ask"].lower() in low:   # it knows only what the lamp hands it with the question
            return (fact["answer"] if fact["word"] in json.dumps(messages[:-1], ensure_ascii=False) else "I don't know that one."), None
    if "dance for me" in low:
        return "[dance_529] Here I go!", None   # a mark: the body dances while it says so
    if "tell me a story" in low:
        return script["story"], None
    return next((said for asked, said in script["questions"].items() if asked.lower() in low), "Okay."), None


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"

    def log_message(self, *_):
        pass

    def open_now(self):
        """Waits while the line is silent. False: refused, or the lamp hung up."""
        while (now := switch()) == "silent":
            time.sleep(0.1)
            self.connection.setblocking(False)
            try:
                if self.connection.recv(1, 2) == b"":   # 2: a look, nothing taken
                    return False
            except BlockingIOError:
                pass
            except OSError:
                return False
            finally:
                self.connection.setblocking(True)
        return now == "open"

    def do_GET(self):
        if self.open_now():
            self.send_response(404)
            self.send_header("content-length", "0")
            self.end_headers()

    def do_POST(self):
        came = time.time()
        body = json.loads(self.rfile.read(int(self.headers.get("content-length") or 0)))
        route, messages = self.path.split("/")[1], body["messages"]
        row = {"at_us": clock(), "route": route, "role": messages[-1]["role"], "last": str(messages[-1].get("content"))[-1200:], "switch": switch()}
        end = "gone"
        try:
            if self.open_now():
                words, call = answer(route, messages)
                row["answer"] = call[0] if call else words[:80]
                time.sleep(1.4 if words == RECORD else 0.4)
                self.send_response(200)
                self.send_header("content-type", "text/event-stream")
                self.end_headers()
                self.piece({"role": "assistant", "content": ""})
                if call:
                    self.piece({"tool_calls": [{"index": 0, "id": f"call_{int(came * 1000)}", "type": "function",
                                                "function": {"name": call[0], "arguments": json.dumps(call[1])}}]})
                else:
                    slow = len(words) > 150 and route == "d"
                    for part in re.findall(r"\S+\s*", words) if slow else [words]:
                        self.piece({"content": part})
                        time.sleep(0.12 if slow else 0)
                self.piece({}, "tool_calls" if call else "stop")
                self.wfile.write(b"data: [DONE]\n\n")
                end = "whole"
        except OSError:
            end = "broken"
        row.update(end=end, took_s=round(time.time() - came, 2), ended_us=clock())
        with LOCK:
            OUT.write(json.dumps(row, ensure_ascii=False) + "\n")

    def piece(self, delta, why=None):
        if not self.open_now():
            raise BrokenPipeError
        chunk = {"id": "fixed", "object": "chat.completion.chunk", "model": "fixed", "choices": [{"index": 0, "delta": delta, "finish_reason": why}]}
        self.wfile.write(("data: " + json.dumps(chunk) + "\n\n").encode())
        self.wfile.flush()


if __name__ == "__main__":
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    server.daemon_threads = True
    print("ready", flush=True)
    server.serve_forever()
