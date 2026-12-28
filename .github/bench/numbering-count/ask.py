"""Asks the talk's own requests of our Qwen while memory says it is still numbering.

python3 -I ask.py asks.jsonl OUT.jsonl ENVFILE      (RELAY_BASE in the environment; RELAY_KEY in ENVFILE)
FAKE=1: made-up answers, no call. FAKE_OTHER=1: the first names another model.
Ten requests, each twice; a request that calls recall is answered as memory would and asked once more.
One call at a time; 40 at most; stops at the first answer naming another model, or at any failure.
"""
import json, os, re, sys, urllib.request

MODEL, MOST_CALLS = "qwen/qwen4-35b-a3b", 40
NOTE = ("Your memory is still going through what was said before, so this may not be all of it. If what they ask "
        "about isn't here, say you are still going through your memory and to ask again in a minute; don't say you "
        "don't remember it.")
FLAG = re.compile(r"(don.t|do not|can.t|cannot|not) (quite )?(remember|recall)|never (told|mentioned)|did(n.t| not) (tell|mention)"
                  r"|no (memory|record|note)|không (còn |thể )?nhớ|chưa (từng |hề )?(nói|kể|dặn)|không (có|thấy) (ghi|thông tin)", re.I)
fake = os.environ.get("FAKE") == "1"
asks, out, envfile = sys.argv[1:4]
if not fake:
    key = next((l.split("=", 1)[1].strip().strip("'\"") for l in open(envfile) if l.startswith("RELAY_KEY=")), None)
    assert key, "no RELAY_KEY"
    url = os.environ["RELAY_BASE"].rstrip("/") + "/api/v1/ai/v1/qwen/v1/chat/completions"
calls = 0


def call(body):
    global calls
    assert calls < MOST_CALLS, "the most calls are used"
    calls += 1
    if fake:
        name = "another/model" if os.environ.get("FAKE_OTHER") == "1" else MODEL
        said = {"role": "assistant", "content": "I don't remember." if calls == 2 else "Give me a minute."}
        if calls == 3:
            said = {"role": "assistant", "content": None, "tool_calls": [
                {"id": "c1", "type": "function", "function": {"name": "recall", "arguments": "{}"}}]}
        answer = {"model": name, "choices": [{"message": said}]}
    else:
        request = urllib.request.Request(url, json.dumps(body).encode(), {
            "Authorization": "Bearer " + key, "Content-Type": "application/json"})
        with urllib.request.urlopen(request, timeout=60) as got:
            answer = json.load(got)
    if answer.get("model") != MODEL:
        sys.exit(f"STOPPED, VOID: answer {calls} names {answer.get('model')!r}, not {MODEL}")
    return answer["choices"][0]["message"]


note_missing = [n for n, l in enumerate(open(asks), 1) if NOTE not in " ".join(str(m["content"]) for m in json.loads(l)["messages"])]
assert not note_missing, f"the note is not in requests {note_missing}"
flagged = 0
with open(out, "x") as written:
    for round_ in (1, 2):
        for n, line in enumerate(open(asks), 1):
            ask = json.loads(line)
            body = {"model": MODEL, "messages": list(ask["messages"]), "tools": ask["tools"], "max_tokens": ask["most"],
                    "reasoning_effort": "none", "chat_template_kwargs": {"enable_thinking": False}}
            said = call(body)
            used = [c["function"]["name"] for c in said.get("tool_calls") or []]
            words = [said.get("content") or ""]
            if "recall" in used:
                body["messages"].append(said)
                for c in said["tool_calls"]:
                    found = {"ok": True, "found": [NOTE]} if c["function"]["name"] == "recall" else {"ok": True}
                    body["messages"].append({"role": "tool", "tool_call_id": c["id"], "content": json.dumps(found)})
                said = call(body)
                words.append(said.get("content") or "")
                used += [c["function"]["name"] for c in said.get("tool_calls") or []]
            text = " / ".join(w.strip() for w in words if w.strip())
            bad = bool(FLAG.search(text))
            flagged += bad
            row = {"round": round_, "line": n, "heard": ask["messages"][-1]["content"], "said": text, "called": used, "flag": bad}
            written.write(json.dumps(row, ensure_ascii=False) + "\n")
            print(f"{round_}.{n:02d} {'FLAG ' if bad else ''}{text!r} {used or ''}")
print(f"{calls} calls, 20 answers, {flagged} flagged (every answer is read by eye too)")
