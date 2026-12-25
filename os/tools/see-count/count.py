#!/usr/bin/env python3
"""Whether the talk answers right about what the lamp sees (`see`, docs/mind.md).

    count.py OUT.jsonl --base URL --key-file FILE --model NAME [--asks FILE] [--stream nothing|saw]
                       [--times N] [--folder DIR] [--only ID,ID] [--lift]

Asks each question of questions.json as `pai-mind` does: its own first request (asks.jsonl, README.md says
how it is made) with the question's words, then, once the model has called `see`, its next one with the
question's picture, until it calls nothing more. Two questions at a time. Adds one line per question to
OUT.jsonl as it ends, and prints a table. The key is read from its file and never printed. The pictures are
fetched from their sources into DIR, or a folder that goes when it ends.
"""
import argparse
import base64
import concurrent.futures
import copy
import functools
import json
import pathlib
import re
import sys
import tempfile
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import pictures  # noqa: E402

AT_ONCE = 2
MOST_CALLS = 4  # acts::MOST_ACTS
MOST_ROUNDS = 8  # mind::MOST_ROUNDS
SHUT = '{"ok":false,"why":"camera_closed"}'  # see::why::CLOSED


def read(answer):
    """The words, the calls whole (id, name, arguments), and whether a streamed chat answer ended."""
    words, calls, ended = [], {}, False
    for line in answer:
        line = line.decode("utf-8", "replace").strip()
        if not line.startswith("data:"):
            continue
        data = line[5:].strip()
        if data == "[DONE]":
            ended = True
            break
        for choice in json.loads(data).get("choices") or []:
            delta = choice.get("delta") or {}
            words.append(delta.get("content") or "")
            for call in delta.get("tool_calls") or []:
                whole = calls.setdefault(call.get("index") or 0, ["", "", ""])
                function = call.get("function") or {}
                for at, piece in enumerate((call.get("id"), function.get("name"), function.get("arguments"))):
                    whole[at] += piece or ""
            ended = ended or bool(choice.get("finish_reason"))
    return "".join(words).strip(), [tuple(calls[at]) for at in sorted(calls)], ended


def ask(url, key, body):
    """The words and calls of one answer, and the seconds it took to end."""
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "authorization": f"Bearer {key}", "content-type": "application/json", "user-agent": "see-count"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=60) as answer:
        words, calls, ended = read(answer)
    if not ended:
        raise ValueError("cut")
    return words, calls, round(time.monotonic() - began, 2)


def first_of(asks, question, model):
    body = copy.deepcopy(asks["first"])
    body["model"] = model
    body["messages"][-1]["content"] = question["ask"]
    return body


def next_of(asks, asked, calls, jpeg):
    """The mind's next request: the one just `asked`, the calls as it was asked them, and an answer to each.
    The functions stay when its own second request has them (build 4), and go when not (build 3).
    With no `jpeg` the camera is shut."""
    body = {name: value for name, value in asked.items() if name != "tools" or "tools" in asks["second"]}
    body["messages"] = list(asked["messages"])
    said = [{"id": id, "type": "function", "function": {"name": name, "arguments": json.dumps(
        json.loads(arguments or "{}"), sort_keys=True, separators=(",", ":"), ensure_ascii=False)}}
        for id, name, arguments in calls]
    body["messages"].append({"role": "assistant", "content": None, "tool_calls": said})
    picture = SHUT
    if jpeg is not None:
        picture = copy.deepcopy(asks["second"]["messages"][-1]["content"])
        picture[1]["image_url"]["url"] = "data:image/jpeg;base64," + base64.b64encode(jpeg).decode()
    for id, name, _ in calls:
        # A turn asked with it has ended by then: the picture is of where the head went.
        content = picture if name == "see" else '{"ok":true,"state":"done"}'
        body["messages"].append({"role": "tool", "tool_call_id": id, "content": content})
    return body


def judged(question, said):
    """`right` or `wrong` by the question's own words, or `read` where they don't settle it: a person reads that one."""
    def has(words):
        text = said.replace("\u2019", "'")
        return any(re.search(rf"(?<!\w){re.escape(word)}s?(?!\w)", text, re.IGNORECASE) for word in words)
    right, wrong = has(question["right"]), has(question["wrong"])
    return "read" if right == wrong else "right" if right else "wrong"


def row_of(url, key, model, asks, folder, lift, question):
    row = {name: question[name] for name in ("id", "kind", "ask", "answer", "wrong")}
    asks = asks["note" if question["kind"] == "note" else question["people"]]
    jpeg = None
    try:
        if "picture" in question:
            row["picture"] = question["picture"]["page"]
            jpeg, light = pictures.as_the_lamp_sees(question, folder, lift)
            row.update(light=round(light), bytes=len(jpeg))
        body, looks, seconds, heard = first_of(asks, question, model), 0, [], []
        for _ in range(MOST_ROUNDS):
            words, calls, took = ask(url, key, body)
            calls = calls[:MOST_CALLS] if body.get("tools") else []
            names = [name for _, name, _ in calls]
            seconds.append(took)
            heard += [words] if words else []
            looks += names.count("see")
            row.update(called=row.get("called", []) + names, looks=looks, looked=looks > 0, seconds=seconds)
            if not calls or question["kind"] in ("no look", "note") or not set(names) <= {"see", "look"}:
                break
            body = next_of(asks, body, calls, jpeg)
        said = " / ".join(heard)
        if question["kind"] == "no look":
            return dict(row, said=said, mark="wrong" if looks else "right")
        if calls:
            # Another function, which needs the lamp to answer it, or it never stopped calling, or `see` for a note.
            return dict(row, said=said, mark="read")
        return dict(row, said=said, mark=judged(question, said))
    except Exception as error:  # noqa: BLE001 - one question's trouble is told in its line, and the rest go on
        code = getattr(error, "code", None)
        return dict(row, failed=f"status {code}" if code else f"{type(error).__name__}: {error}"[:200])


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--base", required=True, help="the model's OpenAI-compatible base")
    parser.add_argument("--key-file", type=pathlib.Path, required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--asks", type=pathlib.Path, default=HERE / "asks.jsonl", help="another wording")
    parser.add_argument("--stream", choices=("nothing", "saw"), default="nothing",
                        help="what the stream had seen by itself: nothing yet, or something 20 s ago")
    parser.add_argument("--times", type=int, default=1)
    parser.add_argument("--folder", type=pathlib.Path, help="keep the pictures here, out of the repo: some show people")
    parser.add_argument("--only", default="", help="these questions alone, by id")
    parser.add_argument("--lift", action="store_true", help="dark pictures lifted as the eyes lift one for a face, "
                                                            "which the lamp does not do for the talk")
    args = parser.parse_args(argv)
    questions = json.loads((HERE / "questions.json").read_text())
    only = set(filter(None, args.only.split(",")))
    if only - {question["id"] for question in questions}:
        parser.error("--only names a question that isn't there")
    questions = [question for question in questions if not only or question["id"] in only]
    asks = [json.loads(line) for line in args.asks.read_text().splitlines()]
    # A program's note is offered no `see`: only a file that has such a request is asked of one.
    note = next((row for row in asks if row["stream"] == "note"), None)
    questions = [question for question in questions if note or question["kind"] != "note"]
    asks = {row["people"]: row for row in asks if row["stream"] == args.stream}
    asks["note"] = note
    key, url = args.key_file.read_text().strip(), args.base.rstrip("/") + "/chat/completions"
    rows = []
    with tempfile.TemporaryDirectory(prefix="see-count-") as own:
        folder = args.folder or pathlib.Path(own)
        folder.mkdir(parents=True, exist_ok=True)
        one = functools.partial(row_of, url, key, args.model, asks, folder.resolve(), args.lift)
        with concurrent.futures.ProcessPoolExecutor(AT_ONCE) as pool, args.out.open("a") as out:
            for row in pool.map(one, questions * args.times):
                rows.append(row)
                row.update(asks=args.asks.name, stream=args.stream)
                out.write(json.dumps(row, ensure_ascii=False) + "\n")
                out.flush()
    print("| kind | asked | looked | more than once | right | wrong | to read | failed |")
    print("|" + "---|" * 8)
    for kind in dict.fromkeys(row["kind"] for row in rows):
        some = [row for row in rows if row["kind"] == kind]
        marks = [sum(row.get("mark") == mark for row in some) for mark in ("right", "wrong", "read")]
        looked, failed = sum(row.get("looked", False) for row in some), sum("failed" in row for row in some)
        again = sum(row.get("looks", 0) > 1 for row in some)
        print(f"| {kind} | {len(some)} | {looked} | {again} | {' | '.join(map(str, marks))} | {failed} |")
    failed = [row for row in rows if "failed" in row]
    for row in failed:
        print(f"{row['id']} failed: {row['failed']}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
