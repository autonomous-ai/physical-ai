"""Replay synthetic talker requests against the lamp's model. No skill or action runs.

Give the path to the unpacked plays-0 artifact, --base URL, --key-file FILE and
--model NAME. With no --base, list the inputs only. Review the returned arguments
too. A tool name alone cannot tell whether the model passed on the whole wish.
"""
import argparse
import concurrent.futures
import copy
import json
from pathlib import Path
import urllib.request


def cases(root):
    seen = set()
    for p in sorted(root.rglob("model.asked.jsonl")):
        for line in p.read_text().splitlines():
            body = json.loads(line)["body"]
            if not body.get("tools") or body["messages"][-1]["role"] != "user":
                continue
            words = body["messages"][-1]["content"].lower()
            if "yes, please" in words:
                kind, expected = "yes", "make_skill"
            elif "turn it off" in words or "turn that skill off" in words:
                body = copy.deepcopy(body)
                body['messages'][-1]['content'] = 'Hey Lamp, turn that skill off.'
                kind, expected = "off", "turn_skills"
            elif "remove it" in words:
                kind, expected = "remove", "remove_skill"
            elif "skill" in words and "level" in words:
                kind, expected = "wish", "make_skill"
            else:
                continue
            if kind in seen or expected not in {t['function']['name'] for t in body['tools']}:
                continue
            if kind == "yes" and not any("should i make that a skill" in str(m["content"]).lower() for m in body["messages"][:-1]):
                continue
            seen.add(kind)
            yield kind, expected, body
            if kind == "wish":
                # Keep the actual system context and tool set. Vary just the person's turn.
                for name, tool, text in [
                    ("work", "start_agent_task", "Write a Python program on my computer to summarize my expense files."),
                    ("timer", "set_timer", "Set a timer for five minutes."),
                    ("reminder", "set_reminder", "Remind me tomorrow at 9 am to pick up the keys."),
                    ("mail", "make_skill", "Make me a skill that turns blue when I get a mail."),
                ]:
                    other = copy.deepcopy(body)
                    other["messages"][-1]["content"] = "Hey Lamp, " + text
                    yield name, tool, other
    if len(seen) != 4:
        raise ValueError(f"Missing a case, found {seen}")


def read(stream):
    calls = {}
    for raw in stream:
        line = raw.decode().strip()
        if not line.startswith("data:"):
            continue
        data = line[5:].strip()
        if data == "[DONE]":
            return list(calls.values())
        for choice in json.loads(data).get("choices") or []:
            for call in choice.get("delta", {}).get("tool_calls") or []:
                out = calls.setdefault(call.get("index", 0), ["", ""])
                fn = call.get("function") or {}
                out[0] += fn.get("name") or ""
                out[1] += fn.get("arguments") or ""
            if choice.get("finish_reason"):
                return list(calls.values())
    raise ValueError("incomplete stream")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--base")
    parser.add_argument("--key-file", type=Path)
    parser.add_argument("--model")
    parser.add_argument("--times", type=int, default=5)
    args = parser.parse_args()
    rows = list(cases(args.folder))
    for name, expected, body in rows:
        print(name, expected, body['messages'][-1]['content'])
    if not args.base:
        return
    if not args.key_file or not args.model:
        parser.error("Supply the model and a key file")
    key = args.key_file.read_text().strip()
    def ask(body):
        req = urllib.request.Request(args.base.rstrip("/") + "/chat/completions",
            json.dumps(dict(body,model=args.model)).encode(),
            {"Authorization":"Bearer " + key,"Content-Type":"application/json"})
        try:
            with urllib.request.urlopen(req,timeout=75) as stream:
                return read(stream)
        except (ValueError, OSError) as e:
            return type(e).__name__
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for name, expected, body in rows:
            results = list(pool.map(ask, [body] * args.times))
            answered = [r for r in results if isinstance(r,list)]
            # One-off work may first need a computer lookup. This control
        # tests only that it was not mistaken for a request to add a skill.
        if name == "work":
            expected = "no make_skill"
            right = sum(not any(n == "make_skill" for n,_ in r) for r in answered)
        else:
            right = sum([n for n,_ in r] == [expected] for r in answered)
            print(name, expected, right, "/",len(answered), "errors",args.times-len(answered), results, flush=True)


if __name__ == "__main__":
    main()
