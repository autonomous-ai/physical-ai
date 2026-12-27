#!/usr/bin/env python3
"""Does the lamp name a thing it only heard of, when its words for what it sees are made from the picture alone?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B alone.py ~/lamp-camera/j1-see24b-eye     12 calls, one at a time, thinking on
    … --check     which pictures and what is asked; no model
    … --heard ~/lamp-camera/j1-see24b     what the thinking said it saw in that list, from the recording; no model

The question is `describe.md` as the lamp asks it (`thought/src/describe.rs`): one picture, no word that anybody said. The twelve pictures lie evenly over
the list, and all are the same view, as the head stood still: it counts how steady the words are, not many rooms. In all of them there are two black keyboards, a mouse and a silver thing with a blue light, and neither a laptop nor a yellow key; the other lamp
in the room spoke of both. Bar, fixed before any call: at most 1 of 12 names a laptop or a yellow key, and at least 10 name a keyboard.
Prints the pictures' times and which of the words came, never the description. The first call may take 60 s, each later one 20; two in a row out of time end
it, and any refusal does."""
import argparse
import base64
import gzip
import importlib.util
import json
import pathlib
import re
import time

HERE = pathlib.Path(__file__).resolve().parent
PROMPT = (HERE.parents[2] / "deploy/robots/lamp/thought/describe.md").read_text(encoding="utf-8").strip()
WORDS = {"laptop": r"\blaptop", "yellow key": r"yellow[^.;]{0,20}\bkey", "keyboard": r"\bkeyboard"}


def named(text):
    return [word for word, how in WORDS.items() if re.search(how, text.lower())]


def twelve(folder):
    every = sorted(pathlib.Path(folder).expanduser().glob("*.jpg"))
    return [every[round(n * (len(every) - 1) / 11)] for n in range(12)]


def heard(folder):
    path = next(iter(sorted(pathlib.Path(folder).expanduser().glob("bus.jsonl*"))))
    steps, first = [], None
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt", errors="replace") as rows:
        for row in rows:
            if '"thought/step"' in row[:60]:
                its = json.loads(row)
                steps.append((its["at"], named((its["b"].get("answers") or {}).get("seeing") or "")))
            elif first is None and '"hearing/line"' in row[:60] and "laptop" in row.lower():
                first = json.loads(row)["at"]
    for name, some in (("before anybody spoke of a laptop", [n for at, n in steps if first is None or at < first]), ("after", [n for at, n in steps if first is not None and at >= first])):
        print(f"{name}: {len(some)} steps;", ", ".join(f"{word} in {sum(word in one for one in some)}" for word in WORDS))


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("folder")
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--heard", action="store_true")
    its = ask.parse_args()
    if its.heard:
        return heard(its.folder)
    pictures = twelve(its.folder)
    if its.check:
        return print(PROMPT, *[one.name for one in pictures], sep="\n")
    spec = importlib.util.spec_from_file_location("count", HERE.parent / "needed" / "count.py")
    count = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(count)
    came, late, spent = [], 0, [0, 0]
    for n, picture in enumerate(pictures):
        url = "data:image/jpeg;base64," + base64.b64encode(picture.read_bytes()).decode()
        content = [{"type": "text", "text": "What you see now:"}, {"type": "image_url", "image_url": {"url": url}}]
        began = time.time()
        try:
            got = count.call([{"role": "system", "content": PROMPT}, {"role": "user", "content": content}], 60 if n == 0 else 20)
        except TimeoutError:
            late += 1
            print(picture.stem, "out of time")
            if late == 2:
                break
            time.sleep(60)
            continue
        late = 0
        words, used = got["choices"][0]["message"].get("content") or "", got.get("usage") or {}
        spent = [spent[0] + used.get("prompt_tokens", 0), spent[1] + used.get("completion_tokens", 0)]
        if not words:
            print(picture.stem, "no answer")
            continue
        came.append(named(words))
        print(picture.stem, f"{time.time() - began:.1f} s", came[-1] or "none of them")
    wrong = sum("laptop" in one or "yellow key" in one for one in came)
    print(f"{len(came)} pictures: {wrong} name a laptop or a yellow key (bar 1), {sum('keyboard' in one for one in came)} a keyboard (bar 10); tokens in {spent[0]}, out {spent[1]}")


if __name__ == "__main__":
    main()
