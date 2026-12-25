"""Requests for every act, written by the model from the act's NAME alone (it never sees a line), so that nobody who wrote the lines wrote the requests. Prints JSON {act: [two requests]}."""
import json, os, re, urllib.request
os.environ["MIND"] = "talk"
import pick16 as K, acts_test as A
names = [n for n in A.LINES if n not in ("kf_07", "idle", "listening", "acknowledge")]  # no name to go by, and three that nobody would ask for
words = "A small desk lamp with a head, an arm and a light can do these movements, by name:\n" + "\n".join(names) + "\n\nFor each one write two different short things a person might say to the lamp to get exactly that movement and no other from the list. Say it as people talk, and don't use the name itself in either. Answer with JSON alone: {\"name\": [\"...\", \"...\"]}."
a = K.stream({"model": "deepseek-flash", "messages": [{"role": "user", "content": words}], "temperature": .7, "thinking": {"type": "disabled"}, "stream": True})
d = json.loads(re.search(r"\{.*\}", a[0], re.S)[0]); d = {k: v[:2] for k, v in d.items() if k in names}; json.dump(d, open(os.environ["OUT"], "w"), indent=0, ensure_ascii=False); print(len(d), "of", len(names))
