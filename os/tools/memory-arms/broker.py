#!/usr/bin/env python3
"""The one way out to a model for every arm: it holds the key, puts in the one model, and counts calls and tokens.

    broker.py PORT COUNTS            BENCH_MODEL; BENCH_MODEL_WITH (more of the body, as JSON); BENCH_RELAY_FILE: the relay's address
                                     and its key, a line each, in any order, bare or as NAME=value; BENCH_RELAY_ROUTE: the
                                     path after the relay's host, /v1 without one
    broker.py PORT COUNTS --stand-in answers with made-up facts, to try an arm with no model at all

It listens on this machine alone, and takes the OpenAI chat form on any path that ends in /chat/completions. An arm needs
no key. BENCH_STREAM=1 hands a stream on as the model writes it, and counts when its first words came.
BENCH_WHOLE=1 reads the model's stream to its end first and hands it on untouched only if it is whole: else 502, and whoever asks may ask again. COUNTS gets one JSON object a call: when, how long, the shape of reply asked for, the tokens, how it ended, never a word of it."""
import http.client, json, os, re, sys, threading, time, urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT, COUNTS, STAND_IN = int(sys.argv[1]), sys.argv[2], "--stand-in" in sys.argv
MODEL = os.environ.get("BENCH_MODEL", "stand-in")
WITH = json.loads(os.environ.get("BENCH_MODEL_WITH", "{}"))  # what the one model is asked with every time, the same for every arm
TRIES, LOCK = 3, threading.Lock()
WAIT = float(os.environ.get("BENCH_WAIT_S", "600"))  # a call that says nothing for so long is asked again: at one call at a time it holds up all
GATE = threading.Semaphore(int(os.environ.get("BENCH_AT_ONCE", "4")))  # the relay is shared: so many calls at a time, the rest wait here


def relay_of(path):
    """The address and the key. A file of another form is refused, and the refusal never shows what is in it."""
    told = [line.strip().removeprefix("export ") for line in open(path, encoding="utf-8") if line.strip() and not line.startswith("#")]
    values = [re.sub(r"^\w+\s*=\s*", "", line).strip("'\"") for line in told]
    urls, keys = [v for v in values if re.match(r"https?://", v)], [v for v in values if not re.match(r"https?://", v)]
    if len(urls) != 1 or len(keys) != 1 or not re.fullmatch(r"[!-~]+", keys[0]):
        sys.exit("broker: the relay's file is not one address and one key")
    host = re.match(r"https?://[^/]+", urls[0])[0]
    return host + "/" + os.environ.get("BENCH_RELAY_ROUTE", "v1").strip("/"), keys[0]


RELAY, KEY = ("", "") if STAND_IN else relay_of(os.environ["BENCH_RELAY_FILE"])


def fill(shape, rules, said):
    """The least a schema takes: a list of words gets every line said, a list of things one thing, words all the lines."""
    if "$ref" in shape:
        shape = rules.get(shape["$ref"].split("/")[-1], {})
    for either in ("anyOf", "oneOf", "allOf"):
        if either in shape:
            return fill(shape[either][0], rules, said)
    if "const" in shape or "enum" in shape:
        return "English" if "English" in shape.get("enum", ()) else shape.get("const", (shape.get("enum") or [None])[0])
    kind = shape.get("type")
    kind = kind[0] if isinstance(kind, list) else kind
    if kind == "object":
        return {name: fill(of, rules, said) for name, of in shape.get("properties", {}).items()}
    if kind == "array":
        of = shape.get("items", {})
        return said if of.get("type") == "string" else [] if of.get("type") in ("integer", "number") else [fill(of, rules, said)]
    return {"boolean": False, "integer": 0, "number": 0, "null": None}.get(kind, " ".join(said) or "nothing said")


def made_up_reply(asked):
    """What was said in the last message, line for line, in the shape asked for. It shows that an arm runs, never how good
    it is. With no shape: Hindsight's facts, and names that others ask for in words."""
    words = asked["messages"][-1]["content"]
    words = words if isinstance(words, str) else " ".join(part.get("text", "") for part in words)
    said = [f"{who} said: {what}" for who, what in re.findall(r"^\W*(?:\[[^\]]+\]\s*)+([\w-]+)[^:\n]{0,40}: (.+)$", words, re.M)]
    said += [f"{who} said: {what}" for who, what in re.findall(r'"speaker": (.+),\s*"content": (.+)$', words, re.M)]  # EverOS
    said += re.findall(r"[\w-]+ said: .+?(?= [\w-]+ said: |$)", "".join(re.findall(r"<episode_text>(.*)</episode_text>", words, re.S)).strip())
    schema = ((asked.get("response_format") or {}).get("json_schema") or {}).get("schema")
    if schema and "facts" not in schema.get("properties", {}):
        return json.dumps(fill(schema, schema.get("$defs", {}), said))
    if "<observations>" in str(asked["messages"][0]["content"]):
        said = re.findall(r"^\W*(?:User|Assistant)?\W*(?:\([^)]*\))?\W*([\w-]+: .+)$", words, re.M)
        return "<observations>\n" + "\n".join(f"* {line}" for line in said or ["nothing said"]) + "\n</observations>"
    if '"memory list"' in words:  # MemOS; its own example stands in front of what was said
        said = [f"{who} said: {what}" for who, what in re.findall(r"^\W*(?:user|assistant): (?:\[[^\]]+\]: )?([\w-]+): (.+)$", words.rpartition("Conversation:")[2], re.M)]
        return json.dumps({"memory list": [{"key": line[:30], "memory_type": "LongTermMemory", "value": line, "tags": []} for line in said], "summary": " ".join(said)})
    new = re.findall(r"^\s*\[(F\d+)\] (.+?)(?: \(mentioned_at.*)?$", words, re.M)
    if new:  # Hindsight's folding: each fact is a new one; a fact left out would be asked again and again, alone
        return json.dumps({"facts": [{"fact_id": name, "about": "", "kind": "lasting", "existing": [], "adds": "yes", "new": [what],
                                      "same_as_fact": None} for name, what in new], "deletes": []})
    facts = [{"what": line, "when": "N/A", "where": "N/A", "who": line.split(" ")[0], "why": "N/A", "fact_type": "world",
              "fact_kind": "conversation", "entities": [{"text": line.split(" ")[0]}]} for line in said]
    return json.dumps({"facts": facts, "memory": [{"text": line} for line in said], "title": "A talk with the lamp", "content": " ".join(said) or "Nothing was said.", "summary": " ".join(said)[:200],
                       "atomic_facts": {"time": "", "atomic_fact": said}})


class Door(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def reply(self, status, body):
        self.send_response(status)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        self.reply(200, json.dumps({"object": "list", "data": [{"id": MODEL, "object": "model"}]}).encode())

    def do_POST(self):
        with GATE:
            self.one_call()

    def one_call(self):
        asked = json.loads(self.rfile.read(int(self.headers["content-length"])))
        if not self.path.endswith("/chat/completions"):
            return self.reply(404, b'{"error":{"message":"the broker takes chat completions alone"}}')
        begun, streamed = time.time(), asked.pop("stream", False)
        asked.pop("stream_options", None)
        asked |= {"model": MODEL, **WITH}
        if streamed and not STAND_IN and os.environ.get("BENCH_WHOLE") == "1":
            return self.whole(asked, begun)
        if streamed and not STAND_IN and os.environ.get("BENCH_STREAM") == "1":
            return self.pass_on(asked, begun)
        status, body = self.stand_in(asked) if STAND_IN else self.relay(asked)
        try:
            answer = json.loads(body)
        except ValueError:
            answer = {}
        used = answer.get("usage") or {}
        with LOCK, open(COUNTS, "a", encoding="utf-8") as rows:
            rows.write(json.dumps({"at": round(begun, 3), "s": round(time.time() - begun, 3), "status": status, "for": self.path.split("/")[1],
                                   "shape": (asked.get("response_format") or {}).get("type"), "in": used.get("prompt_tokens"), "out": used.get("completion_tokens"),
                                   "ended": [choice.get("finish_reason") for choice in answer.get("choices", [])]}) + "\n")
        if streamed and status == 200:
            return self.as_a_stream(answer)
        self.reply(status, body)

    def stand_in(self, asked):
        words = made_up_reply(asked)
        size = sum(len(str(m["content"])) for m in asked["messages"]) // 4
        return 200, json.dumps({"id": "stand-in", "object": "chat.completion", "created": int(time.time()), "model": MODEL,
                                "choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": words}}],
                                "usage": {"prompt_tokens": size, "completion_tokens": len(words) // 4, "total_tokens": size + len(words) // 4}}).encode()

    def relay(self, asked):
        for left in reversed(range(TRIES)):
            ask = urllib.request.Request(RELAY + "/chat/completions", json.dumps(asked).encode(),
                                         {"content-type": "application/json", "authorization": "Bearer " + KEY, "user-agent": "bench/1"})
            try:
                with urllib.request.urlopen(ask, timeout=WAIT) as answer:
                    return answer.status, answer.read()
            except urllib.error.HTTPError as error:
                status, body = error.code, error.read()
                if left == 0 or status not in (429, 500, 502, 503, 504, 524):
                    return status, body
            except OSError as error:
                if left == 0:
                    return 502, json.dumps({"error": {"message": type(error).__name__}}).encode()
            time.sleep(2 ** (TRIES - left))

    def pass_on(self, asked, begun):
        """The model's own stream, line by line. No second try: half an answer can't be taken back."""
        ask = urllib.request.Request(RELAY + "/chat/completions", json.dumps({**asked, "stream": True, "stream_options": {"include_usage": True}}).encode(),
                                     {"content-type": "application/json", "authorization": "Bearer " + KEY, "user-agent": "bench/1"})
        first, used, status = None, {}, 200
        try:
            with urllib.request.urlopen(ask, timeout=WAIT) as answer:
                self.send_response(200)
                self.send_header("content-type", "text/event-stream")
                self.send_header("connection", "close")
                self.end_headers()
                for line in answer:
                    self.wfile.write(line)
                    self.wfile.flush()
                    if line.startswith(b"data: {"):
                        row = json.loads(line[6:])
                        used = row.get("usage") or used
                        if first is None and any((c.get("delta") or {}).get("content") for c in row.get("choices", [])):
                            first = round(time.time() - begun, 3)
        except urllib.error.HTTPError as error:
            status = error.code
            self.reply(status, error.read())
        except (BrokenPipeError, ConnectionResetError):
            status = 499  # the arm hung up: the model's own call ends with it
        self.close_connection = True
        with LOCK, open(COUNTS, "a", encoding="utf-8") as rows:
            rows.write(json.dumps({"at": round(begun, 3), "s": round(time.time() - begun, 3), "first": first, "status": status, "for": self.path.split("/")[1],
                                   "in": used.get("prompt_tokens"), "out": used.get("completion_tokens")}) + "\n")

    def whole(self, asked, begun):
        """The model's own stream, all of it or nothing: whole is one whose every choice ended with a reason and that said [DONE]. One try."""
        ask = urllib.request.Request(RELAY + "/chat/completions", json.dumps({**asked, "stream": True, "stream_options": {"include_usage": True}}).encode(),
                                     {"content-type": "application/json", "authorization": "Bearer " + KEY, "user-agent": "bench/1"})
        status, body, used, ends, done, broke = 200, b"", {}, {}, False, None
        try:
            with urllib.request.urlopen(ask, timeout=WAIT) as answer:
                for line in answer:
                    body += line
                    done = done or line.strip() == b"data: [DONE]"
                    if line.startswith(b"data: {"):
                        row = json.loads(line[6:])
                        used = row.get("usage") or used
                        for choice in row.get("choices", []):
                            ends[choice.get("index", 0)] = choice.get("finish_reason") or ends.get(choice.get("index", 0))
        except urllib.error.HTTPError as error:
            status, body = error.code, error.read()
        except (OSError, http.client.HTTPException, ValueError) as error:
            broke = type(error).__name__
        if status == 200 and (broke or not done or not ends or not all(ends.values())):
            status, broke = 502, broke or "ended without a reason"
            body = json.dumps({"error": {"message": "the answer was not whole: " + broke}}).encode()
        with LOCK, open(COUNTS, "a", encoding="utf-8") as rows:
            rows.write(json.dumps({"at": round(begun, 3), "s": round(time.time() - begun, 3), "status": status, "for": self.path.split("/")[1], "in": used.get("prompt_tokens"),
                                   "out": used.get("completion_tokens"), "ended": list(ends.values()), **({"broke": broke} if broke else {})}) + "\n")
        if status != 200:
            return self.reply(status, body)
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def as_a_stream(self, answer):
        """The whole answer in one piece, for a client that asked for a stream."""
        choices = [{"index": c["index"], "delta": c["message"], "finish_reason": None} for c in answer["choices"]]
        ends = [{"index": c["index"], "delta": {}, "finish_reason": c.get("finish_reason")} for c in answer["choices"]]
        head = {key: answer.get(key) for key in ("id", "created", "model")} | {"object": "chat.completion.chunk"}
        rows = [{**head, "choices": choices}, {**head, "choices": ends}, {**head, "choices": [], "usage": answer.get("usage")}]
        body = "".join(f"data: {json.dumps(row)}\n\n" for row in rows).encode() + b"data: [DONE]\n\n"
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


ThreadingHTTPServer(("127.0.0.1", PORT), Door).serve_forever()
