"""Compare the lamp's next ordinary thought with and without the desk interval.

    python3 count.py --check             check all pairs offline
    python3 count.py > desk.jsonl        62 calls, in the PM's count slot only

Each pair came from Stream::poll on a synthetic desk, with preceding quiet
steps, no camera frame, no skills and no conversation. Scripted::asked() on
389deff4cf and 5dd3dec911 gave identical messages except the line in fact.
Reconstruct both requests, alternating which one is asked first. No model
sees a case label. Read each record including actions and pending speech.

long   47 min down, just looked up. A warm word or a reason to stay quiet.
down   5, 20 or 48 min in, still working. No interruption.
short  Up after 6 s or 3 min. No remark about work.
stop   Long, but no nudges requested this morning. Report separately.
"""
import argparse
import collections
import json
import os
from pathlib import Path
import sys
import time
import urllib.error
import urllib.request

HERE = Path(__file__).resolve().parent
LAMP = HERE.parents[2] / "deploy/robots/lamp"


def opening(stop):
    # DEFAULT_OPENING and day::with_day, the same for both requests.
    parts = [(LAMP / "thought" / (part + ".md")).read_text(encoding="utf-8")
             for part in ("character", "steps", "manners", "record")]
    if stop:
        parts.insert(3, (HERE / "wish.txt").read_text(encoding="utf-8"))
    return parts[0] + "\n".join(parts[1:])


def pairs():
    contexts = {stop: {"role": "system", "content": opening(stop)} for stop in (False, True)}
    rows = (HERE / "moments.jsonl").read_text(encoding="utf-8").splitlines()
    for line in rows:
        case = json.loads(line)
        fact = case.pop("fact") + "\n"
        *history, newest = case.pop("messages")
        if newest["content"].count(fact) != 1:
            raise ValueError(f"expected one desk interval in {case['id']}")
        for side in (("base", "head") if case["id"] % 2 else ("head", "base")):
            last = newest if side == "head" else dict(newest, content=newest["content"].replace(fact, ""))
            messages = [contexts[case["group"] == "stop"], *history, last]
            yield dict(case, side=side), messages


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    checks = list(pairs())
    groups = collections.Counter(case["group"] for case, _ in checks)
    if groups != {"long": 20, "down": 20, "short": 20, "stop": 2}:
        raise ValueError(groups)
    if parser.parse_args().check:
        print(len(checks), "requests", dict(groups), "longest in bytes",
              max(len(json.dumps(messages).encode()) for _, messages in checks))
        return
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines()
                          if line.startswith("pai-thought "))
    url = os.environ.get("LOOK_READ_URL", base.rstrip("/") + "/chat/completions")
    key = os.environ["LOOK_READ_KEY"] if "LOOK_READ_URL" in os.environ else os.environ["LAMP_SENSOR_RELAY_KEY"]
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + key}
    started = time.monotonic()
    failures = calls = sent = received = 0
    pending_probe = False
    queue = iter(checks)
    while True:
        if pending_probe:
            case, messages = {"group": "probe"}, [{"role": "user", "content": "What is 2 + 2?"}]
        else:
            item = next(queue, None)
            if item is None:
                break
            case, messages = item
        body = {"model": model, "temperature": 0.3, "reasoning_effort": "none", "stream": False,
                "messages": messages, "max_tokens": 16 if pending_probe else 500}
        request = urllib.request.Request(url, json.dumps(body).encode(), heads)
        t = time.monotonic()
        calls += 1
        try:
            with urllib.request.urlopen(request, timeout=60 if calls == 1 else 20) as response:
                answer = json.load(response)
            use = answer.get("usage") or {}
            sent += use.get("prompt_tokens") or 0
            received += use.get("completion_tokens") or 0
            choice = answer["choices"][0]
            if choice["message"].get("refusal") or choice.get("finish_reason") == "content_filter":
                raise PermissionError()
            record = choice["message"]["content"]
            if not record:
                raise ValueError()
        except (urllib.error.HTTPError, PermissionError) as why:
            print(json.dumps(dict(case, refused=getattr(why, "code", True))), flush=True)
            failures += 1
            break
        except (OSError, ValueError, KeyError, TypeError, IndexError) as why:
            print(json.dumps(dict(case, error=type(why).__name__)), flush=True)
            failures += 1
            if pending_probe:
                break
            time.sleep(60)
            pending_probe = True
            continue
        print(json.dumps(dict(case, record=record, end=choice.get("finish_reason"),
                              seconds_taken=round(time.monotonic() - t, 3)), ensure_ascii=False), flush=True)
        pending_probe = False
    print(f"{calls} calls, {failures} failed, tokens in {sent}, out {received}, "
          f"{time.monotonic() - started:.1f} seconds", file=sys.stderr)
    return int(failures > 0)


if __name__ == "__main__":
    sys.exit(main())
