"""Does the model see the picture a robot tool answers with? What Hermes sends it after a `look`. Always the made-up model.
  picture.py none     our settings as they are        picture.py vision   the model told to Hermes as one that sees"""
import json, os, signal, sys

signal.signal(signal.SIGALRM, lambda *_: sys.exit("too long")); signal.alarm(90)
HERE = os.path.dirname(os.path.abspath(__file__)); os.environ["DRY"] = "1"; sys.path.insert(0, HERE)
import hermes_side

seen = []


def model(messages, tools):
    last = max(i for i, m in enumerate(messages) if m["role"] == "user" and "Look left" in str(m["content"])) if "Look left" in str(messages) else None
    if last is None:
        return {"content": "Hello."}
    if any(m["role"] == "tool" for m in messages[last:]):
        seen.append(messages[last + 1 :])
        return {"content": "A picture."}
    return {"content": None, "tool_calls": [{"index": 0, "id": "c1", "type": "function", "function": {"name": "mcp__robot__look", "arguments": '{"at": "left"}'}}]}


hermes_side.pretend = model


class Told(hermes_side.Hermes):
    def start(self):
        if sys.argv[1] == "vision":
            config = json.load(open(self.home + "/config.yaml"))
            config["model"]["supports_vision"] = True
            json.dump(config, open(self.home + "/config.yaml", "w"))
        return super().start()


hermes = Told(lambda kind, what: None, others=False, tools=("robot",), eager=True, server=HERE + "/picture_server.py")
try:
    print(hermes.events(hermes.run("Look left and tell me what you see.", hermes.session("p")))["event"])
    cut = lambda x: {k: cut(v) for k, v in x.items()} if isinstance(x, dict) else [cut(v) for v in x] if isinstance(x, list) else x[:330] if isinstance(x, str) else x
    for message in seen[0] if seen else []:
        if message["role"] != "assistant":
            print(message["role"], json.dumps(cut(message["content"]))[:900])
    print("the picture itself is in the ask:", "data:image" in json.dumps(seen))
finally:
    hermes.close()
