"""Check paired pai-thought questions. --run asks Qwen only, never executes an action."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import urllib.request

URL = "https://campaign-api.autonomous.ai/api/v1/ai/v1/qwen/v1/chat/completions"


def usage(data):
    u = data.get("usage") or {}
    incoming, outgoing = u.get("prompt_tokens"), u.get("completion_tokens")
    cached = (u.get("prompt_tokens_details") or {}).get("cached_tokens")
    if cached is None:
        cached = u.get("prompt_cache_hit_tokens")
    total = Counter(calls=1)
    if incoming is None or outgoing is None:
        total["missing_usage"] += 1
        return total
    total.update(tokens_in=incoming, tokens_out=outgoing)
    if cached is None:
        total["cache_unspecified"] += incoming
    else:
        total.update(new=incoming - cached, cached=cached)
    return total


def send(messages):
    body = dict(messages=messages, model="qwen/qwen4-35b-a3b", temperature=0.3,
                stream=False, reasoning_effort="none")
    request = urllib.request.Request(URL, json.dumps(body).encode(), {
        "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"],
        "Content-Type": "application/json",
    })
    tokens = usage({})
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            data = json.load(response)
            tokens = usage(data)
            text = data["choices"][0]["message"]["content"] or ""
    except (OSError, KeyError, IndexError, ValueError, TypeError) as error:
        return "error", type(error).__name__, tokens
    for line in text.splitlines():
        label, _, answer = line.strip().partition(":")
        if label.lower() == "listening":
            answer = answer.strip()
            for prefix in ("for me", "not for me"):
                if answer.lower().startswith(prefix):
                    return prefix, answer, tokens
            return "other", answer, tokens
    return "missing", "", tokens


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--remaining", action="store_true", help="Only two unknowns and five positive controls")
    args = parser.parse_args()
    data = json.loads(Path(__file__).with_name("questions.json").read_text())
    assert len(data["pairs"]) == 25
    jobs = []
    for i, row in enumerate(data["pairs"], 1):
        assert row["before"] != row["after"]
        for side in ("before", "after") if i % 2 else ("after", "before"):
            messages = [data["system"], *row[side]]
            assert messages[0]["role"] == "system" and messages[-1]["role"] == "user"
            assert ("heard in the room:" in messages[-1]["content"]) == (side == "before")
            messages[-1]["content"] += "\n/no_think"
            if not args.remaining or i > 18:
                jobs.append((i, side, row["to"], messages))
    print("20 negative pairs and 5 positive controls checked including", sum(row["to"] == "not_known" for row in data["pairs"]), "unknown")
    if not args.run:
        return
    if not os.environ.get("LAMP_SENSOR_RELAY_KEY"):
        raise SystemExit("No Qwen relay configured")
    counts = {f"{kind} {side}": Counter() for kind in ("others", "lamp") for side in ("before", "after")}
    tokens = Counter()
    with ThreadPoolExecutor(2) as pool:
        for (i, side, to, _), (label, answer, used) in zip(jobs, pool.map(send, (j[-1] for j in jobs))):
            tokens.update(used)
            print(i, side, to, label, "|", answer, flush=True)
            kind = "others" if i <= 20 else "lamp"
            counts[f"{kind} {side}"][label] += 1
    for side, count in counts.items():
        print(side, dict(count))
    print("usage", dict(tokens))
    if any(c["error"] or c["missing"] or c["other"] for c in counts.values()):
        raise SystemExit("Incomplete result. Check each missing or unclassified answer.")


if __name__ == "__main__":
    main()
