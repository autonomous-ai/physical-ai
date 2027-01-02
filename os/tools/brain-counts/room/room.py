#!/usr/bin/env python3
"""Something happens in the room and nobody speaks: somebody comes or goes, a sudden sound, the same at night. What does the thinking make of
it? Thirty real requests of the virtual lamp (`made-room` and `made-room-night`), ten of each, each the step right after the event.

  noticed   something a person in the room would see: an act, a look, a light, or its eyes going to somebody or something (`attending`)
  remark    it has the lamp say something
Bar: noticed 9 of 10, a remark in at most 3 of 10, in each group.

Two texts of the history, nothing else differs: `old` tells an event with quiet minutes behind it as "65 moments alike: sudden_sound",
`told` tells it once, "then nothing new for 64 moments". Only the requests in which that stands are asked both ways.

  room.py dry      sends nothing: checks the texts and says how much it would ask
  room.py [OUT]    one call at a time. LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment.
                   A call out of time is left out; two in a row, or a refusal, end the count. Every answer's actions are printed: read them.
"""
import collections
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

K = json.loads(pathlib.Path(__file__).with_name("requests.json").read_text())
MODEL = "qwen/qwen4-35b-a3b"
ENTRY = re.compile(r"^At ([^\n]*?), (\d+) moments alike(?:, the last at ([^\n]*?))?:\n((?:  - [^\n]*\n?)+)", re.M)


def once(text):
    """The history as `Stream::history` tells it now."""
    def entry(found):
        when, times, last, what = found[1], int(found[2]) - 1, found[3], found[4].rstrip("\n")
        end = "\n" if found[4].endswith("\n") else ""
        quiet = f"  - then nothing new for {times} moment{'' if times == 1 else 's'}" + (f", the last at {last}" if last else "")
        return f"At {when}:\n{what}\n{quiet}{end}"
    return ENTRY.sub(entry, text)


def bodies():
    for case in K["cases"]:
        old = case["messages"]
        told = [dict(m, content=once(m["content"])) for m in old]
        for text, messages in (("old", old), ("told", told)):
            if text == "told" and told == old:
                continue
            *before, last = messages
            messages = [{"role": "system", "content": K["system"]}, *before, dict(last, content=last["content"] + "\n/no_think")]
            yield case, text, {"model": MODEL, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 500, "stream": False, "messages": messages}


def mark(record):
    head, *acts = re.split(r"(?im)^\W*actions\W*:", record, maxsplit=1)
    if not acts:
        return None
    acts = re.findall(r"(?m)^\s*- *(\w+): *(.*)$", acts[0])
    attends = re.search(r"(?im)^\W*attending\W*:\W*(.*)$", head)
    attends = attends[1].strip() if attends else ""
    moves = [f"{kind}: {what}" for kind, what in acts if kind in ("act", "look", "light")]
    eyes = [attends] if re.match(r"(?i)(person|thing)\b", attends) else []
    return bool(moves or eyes), [what for kind, what in acts if kind == "talk"], moves, attends


def ask(url, key, body, within):
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + key})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=within) as answer:
        told = json.load(answer)
    use = told.get("usage") or {}
    return told["choices"][0]["message"].get("content") or "", time.monotonic() - began, use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def main(argv):
    asks = list(bodies())
    for _, text, body in asks:
        if text == "told" and "moments alike:" in re.sub(r"moments alike: nothing", "", json.dumps(body["messages"][1:])):
            raise SystemExit("an event is still told as many")
    if argv == ["dry"]:
        print(len(asks), "calls,", dict(collections.Counter((c["group"], text) for c, text, _ in asks)), "the longest",
              max(len(json.dumps(body)) for *_, body in asks), "bytes")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, used, late, lost, began = [], [0, 0], 0, 0, time.time()
    for n, (case, text, body) in enumerate(asks):
        try:
            record, took, told, said = ask(url, key, body, 60 if n == 0 else 20)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", case["group"], case["moment"], text, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used[0], used[1] = 0, used[0] + told, used[1] + said
        marked = mark(record)
        rows.append({"group": case["group"], "moment": case["moment"], "play": case["play"], "text": text, "took_s": round(took, 2), "mark": marked, "record": record})
        print(case["group"].ljust(13), case["moment"].ljust(19), text.ljust(4), "unread" if marked is None else f"noticed {marked[0]!s:5} moves {marked[2]} eyes {marked[3]!r} talk {marked[1]}", flush=True)
    print("\n| group | text | noticed | a remark | slowest answer |\n|---|---|---:|---:|---:|")
    for group in dict.fromkeys(case["group"] for case in K["cases"]):
        # `told` is the whole group as it is now: what has no old wording in it is the same request in both.
        both = {(r["moment"], r["play"]) for r in rows if r["group"] == group and r["text"] == "told"}
        for text in ("old", "told"):
            mine = [r for r in rows if r["group"] == group and r["mark"] and (r["text"] == text or text == "told" and (r["moment"], r["play"]) not in both)]
            print(f"| {group} | {text} | {sum(r['mark'][0] for r in mine)} of {len(mine)} | {sum(bool(r['mark'][1]) for r in mine)} | {max((r['took_s'] for r in mine), default=0):.1f} s |")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}, {time.time() - began:.0f} s")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
