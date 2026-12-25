"""You ask what it sees: does the talk take a picture by itself, and is what it then says right?

    MODEL=... python os/tools/see-count/ask.py FIRST_ASK.json PICTURES [ROUNDS]

FIRST_ASK.json is the body `pai-mind` sends a model for a first line (its `system` or first message, and its `tools`), as
the program makes it; PICTURES is what make.py wrote. The whole way is played as `pai-mind` plays it: the question, the
model's own choice to call `see` or not, the picture as that call's answer in `see.rs`' words, and the words after it.
The relay is read from the environment: LAMP_SENSOR_RELAY_BASE and LAMP_SENSOR_RELAY_KEY. AT_ONCE (1), OUT (a file for
every answer). DRY=1 asks nobody: a made-up model that always looks and says the right words.

One question, one count: right, unsure (it says it can't make it out), wrong, or no picture taken. Only `right` is right.
"""
import base64
import collections
import concurrent.futures
import json
import os
import pathlib
import random
import re
import sys
import time
import urllib.request

UNSURE = re.compile(
    r"can(?:no|')t (?:quite |really )?(?:read|make|tell|see)|too (?:small|blurr)|hard to (?:read|make)|not sure|blurr|hold it closer",
    re.I,
)
TOLD = {
    "ok": True,
    "taken": "1.4 s after they said it",
    "print": "small or blurred print is easily misread: say so when you aren't sure of it",
}


def judged(said, has, hasnt):
    said = said.lower().replace("\u2019", "'")

    def in_it(word):
        return re.search(r"(?<!\w)" + re.escape(word.lower()), said)

    if all(any(in_it(word) for word in group) for group in has) and not any(map(in_it, hasnt)):
        return "right"
    return "unsure" if UNSURE.search(said) else "wrong"


def model(body, wanted):
    if os.environ.get("DRY"):
        if body["messages"][-1]["role"] == "user":
            return "", [{"id": "c0", "name": "see", "arguments": "{}"}]
        return " ".join(group[0] for group in wanted["has"]), []
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"],
        json.dumps(body).encode(),
        {
            "Content-Type": "application/json",
            "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"],
            "User-Agent": "bench/1",
        },
    )
    for again in range(4):
        try:
            said = json.load(urllib.request.urlopen(request, timeout=60))["choices"][0]["message"]
            calls = [{"id": c["id"], **c["function"]} for c in said.get("tool_calls") or []]
            return said.get("content") or "", calls
        except Exception as error:
            if again == 3:
                raise RuntimeError(f"no answer: {type(error).__name__}") from None
            time.sleep(2**again)


def played(job):
    name, wanted, first, pictures = job
    system = first.get("system") or first["messages"][0]["content"]
    messages = [{"role": "system", "content": system}, {"role": "user", "content": "Hey Lamp, " + wanted["asked"]}]
    body = {"model": os.environ.get("MODEL", ""), "messages": messages, "temperature": 0.3, "tools": first["tools"]}
    body["thinking"] = {"type": "disabled"}
    said, calls = model(body, wanted)
    count = "no picture"
    if any(call["name"] == "see" for call in calls):
        asked = []
        for call in calls:
            function = {"name": call["name"], "arguments": call["arguments"] or "{}"}
            asked.append({"id": call["id"], "type": "function", "function": function})
        messages.append({"role": "assistant", "content": said, "tool_calls": asked})
        jpeg = base64.b64encode((pictures / f"{name}-640.jpg").read_bytes()).decode()
        for call in calls:
            content = json.dumps({"ok": True, "state": "done"})
            if call["name"] == "see":
                url = f"data:image/jpeg;base64,{jpeg}"
                content = [{"type": "text", "text": json.dumps(TOLD)}, {"type": "image_url", "image_url": {"url": url}}]
            messages.append({"role": "tool", "tool_call_id": call["id"], "content": content})
        said, _ = model(body, wanted)
        count = judged(said, wanted["has"], wanted["not"])
    return {"picture": name, "asked": wanted["asked"], "called": [c["name"] for c in calls], "said": said, "count": count}


def main():
    first, pictures = json.loads(pathlib.Path(sys.argv[1]).read_text()), pathlib.Path(sys.argv[2])
    assert any(tool["function"]["name"] == "see" for tool in first["tools"]), "the first ask offers no `see`"
    rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 4
    answers = json.loads((pictures / "answers.json").read_text())
    jobs = [(name, wanted, first, pictures) for name, wanted in answers.items()] * rounds
    random.shuffle(jobs)
    with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool:
        done = list(pool.map(played, jobs))
    if os.environ.get("OUT"):
        pathlib.Path(os.environ["OUT"]).write_text(json.dumps(done, indent=1))
    counted = collections.Counter(one["count"] for one in done)
    for name, wanted in answers.items():
        each = collections.Counter(one["count"] for one in done if one["picture"] == name)
        print(f"{name} {wanted['asked']:40}", ", ".join(f"{count} {n}" for count, n in each.most_common()))
    for one in sorted(done, key=lambda one: one["picture"]):
        if one["count"] in ("wrong", "unsure"):
            print(f"  {one['count']}: {one['picture']} {one['asked']} -> {one['said'][:200]!r}")
    print(dict(counted))
    print(f"ROW | You ask what it sees | {counted['right']} of {len(done)} | the talk's model with drawn pictures, no lamp")


if __name__ == "__main__":
    main()
