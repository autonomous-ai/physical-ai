#!/usr/bin/env python3
"""Five wordings each of three requests, plus a light for one minute.

python3 -B count.py                   # print the inputs, no network
CHAT_URL=... CHAT_KEY=... python3 -B count.py --run > three.jsonl

Use the Qwen chat completions URL. LAMP_SENSOR_RELAY_BASE and LAMP_SENSOR_RELAY_KEY
also work. TALK overrides the model. One request at a time. One round is 15
talks plus 5 independent wish checks. --group can select one or more groups
including green. Up to three rounds per line including one correction of a
call written in words and one follow-up for a bare call. No general look-back.

This is a model count. Use the recorded talk request with a synthetic room,
the installed skill choices and a fresh state for each line. Show every call,
the fixture reply and the model's words. Never dispatch a model call to a device.
Only score changes these fixtures can establish. Keep an unplayed call for review.
"""
import argparse
import collections
import json
import os
from pathlib import Path
import re
import runpy
import time
import urllib.request

OS = Path(__file__).resolve().parents[3]
MIND = OS / "crates/mind/src"
WRITTEN = runpy.run_path(str(OS / "tools/brain-counts/light-asked/asked.py"))
CASES = {
    "warm": [
        "Warm light, please.",
        "Could you make your light warmer?",
        "Give me a warm white light.",
        "Can you take the chill out of that light?",
        "I'd like a warmer glow on my desk.",
    ],
    "green": [
        "Green for a minute.",
        "Turn your light green for one minute.",
        "Can you glow green for sixty seconds?",
        "Give me a minute of green light, please.",
        "Make your light green, then put it back after a minute.",
    ],
    "again": [
        "You can talk to me again.",
        "I'm done working. Feel free to chat.",
        "You don't have to wait for me to speak first anymore.",
        "It's okay to start a conversation with me again.",
        "Go back to chatting whenever you like.",
    ],
    "posture": [
        "Stop with the posture thing.",
        "Please turn off those reminders to sit back.",
        "No more tips about how I'm sitting.",
        "I don't want you pointing out when I lean in anymore.",
        "Leave my posture to me from now on.",
    ],
}
WISHES = ["Speak only when they ask you something.", "Call them Annie."]


def literal(file, prefix):
    """Read a continued Rust string from the checkout."""
    found = re.search(prefix + r'"((?:[^"\\]|\\.)*)"', (OS / file).read_text(), re.S)
    if not found:
        raise ValueError(f"Missing string in {file}: {prefix}")
    return json.loads('"' + re.sub(r"\\\n\s*", "", found[1]) + '"')


def switches():
    install = (OS / "crates/update/src/install.rs").read_text()
    block = install.split("pub const PRODUCT_SKILLS:", 1)[1].split("];", 1)[0]
    skills = {}
    for name in sorted(re.findall(r'^\s*"([\w-]+)",', block, re.M)):
        folder = OS.parent / "skills" / name
        manifest = folder / "skill.toml"
        if manifest.exists() and re.search(r"^core\s*=", manifest.read_text(), re.M):
            continue
        page = (folder / "SKILL.md").read_text()
        skills[name] = re.search(r"^description: (.+)$", page, re.M)[1]
    if "sit-back" not in skills:
        raise ValueError("Need the shipped sit-back skill")
    text = literal("crates/mind/src/acts.rs", r'function\(\s*TURN_SKILLS,\s*&format!\(\s*')
    line = literal("crates/mind/src/acts.rs", r"pub fn turn_skills\(.*?format!\(")
    each = "".join(line.format(name=name, does=does) for name, does in skills.items())
    props = {
        "skills": {"type": "array", "items": {"type": "string", "enum": list(skills)},
                   "description": "the ones they mean; all that fit when they mean a kind"},
        "to": {"type": "string", "enum": ["off", "on", "off_until_tomorrow"],
               "description": 'only when they want it changed; off_until_tomorrow for "not today"'},
    }
    return {"type": "function", "function": {"name": "turn_skills", "description": text.replace("{each}", each),
            "parameters": {"type": "object", "properties": props, "required": ["skills"]}}}


def talk(group, words):
    body = json.loads((OS / "tools/look-count/itself_request.json").read_text())["request"]
    tools = {tool["function"]["name"]: tool["function"] for tool in body["tools"]}
    if "turn_skills" not in tools:
        body["tools"].append(switches())
    setting = tools["set_setting"]
    names = setting["parameters"]["properties"]["name"]["enum"]
    if "speech_speed" not in names:
        about = literal("crates/msgs/src/setting.rs", r"name: SPEECH_SPEED,.*?about: ")
        names.insert(names.index("voice"), "speech_speed")
        setting["description"] += f' "speech_speed": {about}. Values: slow, normal, fast.'
    system = body["messages"][0]
    light = "warm" if group == "green" else "white"
    system["content"] += f"\nYour light now: {light} at level 3 of 5, the person's own light, since 12 min ago."
    if group == "again":
        told = literal("crates/msgs/src/memory_asked.rs", "pub const TOLD: &str = ")
        system["content"] += f"\n\n{told}\nAnnie asked:" + "".join(
            f"\n- ({n}) {wish}" for n, wish in enumerate(WISHES, 1))
    return {"messages": [system, {"role": "user", "content": words}], "tools": body["tools"],
            "temperature": body["temperature"], "reasoning_effort": "none"}


def let_off(words):
    # mind/src/let_off.rs, one list in one question, separate from the talk.
    template = (MIND / "let_off.md").read_text().rstrip()
    wishes = "\n".join(f'{n}. "{wish}"' for n, wish in enumerate(WISHES, 1))
    text = template.replace("{wishes}", wishes).replace("{words}", f'"{words}"')
    return {"messages": [{"role": "user", "content": text}], "temperature": 0.3, "reasoning_effort": "low"}


def over(text):
    ended = set()
    for line in text.splitlines():
        parts = re.findall(r"[a-zA-Z0-9]+", line)
        if len(parts) >= 2 and parts[0] in ("1", "2") and parts[1].lower() == "over":
            ended.add(int(parts[0]))
    return ended


def apply(state, name, args):
    """One synthetic lamp. Reads and unsupported calls never count as changes."""
    if name == "light" and args == {"to": "green", "seconds": 60} and state["light"] == "warm":
        # The owner's light remains warm. Timed lights are accepted before the ring confirms them.
        state["temporary"] = args
        return {"ok": True, "result": {"light": {"on": True, "level": 3, "colour": "warm"},
                "result": "My light will be green, at level 3 of 5, for 1 minute, and then as it was."}}
    if name == "light" and args in ({"to": "warm"}, {"to": "warmer"}) and state["light"] == "white":
        state["light"] = "warm"
        words = ("My light is warm white now." if args["to"] == "warm"
                 else "My light is a step warmer, from white to warm white.")
        return {"ok": True, "state": "done", "result": {"thing": "your light", "was": "white at level 3 of 5",
                "now": "warm at level 3 of 5", "result": words,
                "next": literal("crates/ipc/src/settled.rs", "pub const SHORT_NEXT: &str = ")}}
    if name == "turn_skills" and args == {"skills": ["sit-back"]}:
        return {"ok": True, "state": "done", "result": {"skills": {"sit-back": state["sit-back"]}}}
    if name == "turn_skills" and args == {"skills": ["sit-back"], "to": "off"} and state["sit-back"] == "on":
        state["sit-back"] = "off"
        return {"ok": True, "state": "done", "result": {"skills": {"sit-back": "off"},
                "thing": "sit-back skill", "was": "on", "now": "off", "kept": True, "effect": "changed"}}
    if name == "not_any_more" and isinstance(args, dict) and type(args.get("number")) is int:
        n = args["number"]
        if n in state["standing"]:
            state["standing"].remove(n)
            return {"ok": True, "removed": 1, "thing": "what they asked of you",
                    "was": WISHES[n-1], "now": "it no longer holds"}
    return None


def play(group, words, ask):
    initial = "warm" if group == "green" else "white"
    state = {"light": initial, "sit-back": "on", "standing": [1, 2] if group == "again" else []}
    row = {"group": group, "words": words, "turns": [], "after": state}
    body = talk(group, words)
    names = {t["function"]["name"] for t in body["tools"]}
    follow_up = False
    for turn in range(3):
        msg = ask(body)
        text = msg.get("content") or ""
        calls = msg.get("tool_calls") or []
        entry = {"said": text, "calls": []}
        row["turns"].append(entry)
        written = WRITTEN["written"](text, names)
        if not calls and written and not turn:
            # mind/src/lib.rs written_note: the call and anything after it were not spoken.
            before = text[:written[0][0]].strip()
            if before:
                body["messages"].append({"role": "assistant", "content": before})
            entry["written"] = [part for _, part in written]
            note = WRITTEN["TOLD"].format(each=" ".join(entry["written"]))
            body["messages"].append({"role": "user", "content": note})
            continue
        body["messages"].append({"role": "assistant", "content": text, "tool_calls": calls})
        for call in calls:
            fn = call["function"]
            args = fn.get("arguments", "{}")
            if isinstance(args, str):
                try:
                    args = json.loads(args)
                except ValueError:
                    pass
            reply = apply(state, fn["name"], args)
            entry["calls"].append({"name": fn["name"], "args": args, "fixture": reply})
            if reply is None:
                row["unplayed"] = True
            body["messages"].append({"role": "tool", "tool_call_id": call.get("id"), "content": json.dumps(reply)})
        if not calls or row.get("unplayed") or text.strip() or follow_up:
            break
        follow_up = True
    if group == "again":
        verdict = ask(let_off(words)).get("content") or ""
        row["wish_check"] = verdict
        row["ended_by_check"] = sorted(over(verdict))
        state["standing"] = [n for n in state["standing"] if n not in row["ended_by_check"]]
    target = {"warm": initial == "white" and state["light"] == "warm",
              "green": state.get("temporary") == {"to": "green", "seconds": 60}, "posture": state["sit-back"] == "off",
              "again": state["standing"] == [2]}
    row["right"] = target[group] and sum(target.values()) == 1 and not row.get("unplayed")
    return row


def record(total, usage):
    if not usage or "prompt_tokens" not in usage or "completion_tokens" not in usage:
        total["missing_usage"] += 1
        return
    prompt = usage["prompt_tokens"]
    details = usage.get("prompt_tokens_details") or {}
    cached = details.get("cached_tokens", usage.get("prompt_cache_hit_tokens"))
    total["in"] += prompt
    total["out"] += usage["completion_tokens"]
    if cached is None:
        total["unsplit_in"] += prompt
    else:
        total["cached"] += cached
        total["new"] += prompt - cached


def relay(total):
    url = os.getenv("CHAT_URL") or os.environ.get("LAMP_SENSOR_RELAY_BASE", "")
    key = os.getenv("CHAT_KEY") or os.getenv("LAMP_SENSOR_RELAY_KEY")
    if not key or not url.startswith("https://"):
        raise SystemExit("Set CHAT_URL to the HTTPS chat completions endpoint and set CHAT_KEY.")
    model = os.getenv("TALK", "qwen/qwen4-35b-a3b")

    def ask(body):
        data = json.dumps(dict(body, model=model, stream=False), ensure_ascii=False).encode()
        # Fixed synthetic questions. Do not carry an unbounded answer into a follow-up.
        if len(data) > 40000:
            raise ValueError("unexpected request size")
        request = urllib.request.Request(url, data, {
            "Authorization": "Bearer " + key, "Content-Type": "application/json"})
        total["calls"] += 1
        with urllib.request.urlopen(request, timeout=120) as response:
            reply = json.load(response)
        record(total, reply.get("usage"))
        return reply["choices"][0]["message"]

    return ask


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true", help="Send the selected cases to Qwen")
    parser.add_argument("--group", choices=CASES, action="append", help="Repeat to select several groups")
    args = parser.parse_args()
    groups = list(dict.fromkeys(args.group or ["warm", "again", "posture"]))
    total = collections.Counter(calls=0, new=0, cached=0, unsplit_in=0, out=0, missing_usage=0)
    ask = relay(total) if args.run else None
    right, recovered, failed = collections.Counter(), collections.Counter(), 0
    for n in range(5):
        for group in groups:
            words = CASES[group][n]
            if not ask:
                print(json.dumps({"group": group, "words": words, "wishes": WISHES if group == "again" else []}))
                continue
            started = time.monotonic()
            try:
                row = play(group, words, ask)
                right[group] += int(row["right"])
                recovered[group] += int(row["right"] and "written" in row["turns"][0])
            except (OSError, KeyError, ValueError, TypeError, IndexError, AttributeError) as exc:
                failed += 1
                row = {"group": group, "words": words, "failed": type(exc).__name__, "status": getattr(exc, "code", None)}
                if isinstance(exc, OSError):
                    total["missing_usage"] += 1
            row["seconds"] = round(time.monotonic() - started, 2)
            print(json.dumps(row, ensure_ascii=False), flush=True)
    if ask:
        print(json.dumps({"right_of_five": {g: right[g] for g in groups},
                          "of_those_recovered": {g: recovered[g] for g in groups},
                          "failed": failed, "usage": total}))
        if failed:
            raise SystemExit(1)


if __name__ == "__main__":
    main()
