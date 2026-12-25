#!/usr/bin/env python3
"""Whether the talk answers right about right now: who is here, what was just said and done, and why.

    count.py --told [--asks FILE]
    count.py --first-word N --base URL --key-file FILE --model NAME
    count.py OUT.jsonl --base URL --key-file FILE --model NAME [--asks FILE] [--times N] [--only ID,ID]

The first asks no model: it says which of the sixty facts are in the request `pai-mind` sends at all. The second
says how long the first word takes with the list of what happened as it is on a page, and filled to the 64 things it
can hold, N times each, in turn. The third asks each question of questions.json with that request (README.md says how it is made), two at a time, and adds a
line for each to OUT.jsonl. A call of `see` is answered with a free picture, as see-count does it. Whether an
answer is right a person reads: the true one stands beside it. The key is read from its file and never printed.
"""
import argparse
import concurrent.futures
import copy
import functools
import importlib.util
import json
import pathlib
import re
import statistics
import sys
import tempfile
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
SEE = HERE.parent / "see-count"
spec = importlib.util.spec_from_file_location("see_count", SEE / "count.py")
see_count = importlib.util.module_from_spec(spec)
spec.loader.exec_module(see_count)

# What `see` shows on a page, by see-count's question: one at a desk, two people, one in the dark.
PICTURES = {"two people": "doing-left", "gone dark": "dark-write"}
AT_A_DESK = "doing-phone"
FULL = 64  # the most `world/state` keeps in `happened`
NAME = "Hey Lamp, "


def read_json(path):
    return json.loads(path.read_text())


def asks_of(path):
    rows = map(json.loads, path.read_text().splitlines())
    return {row["page"]: row["body"] for row in rows}


def is_told(question, body):
    """Whether the fact stands in what the mind tells of the moment, before the question itself."""
    told = "\n".join(message["content"] for message in body["messages"][:-1])
    told = told[told.index("The moment, from the lamp"):]
    return all(re.search(fact, told) for fact in question["told"])


def request_for(question, body, model):
    body = copy.deepcopy(body)
    body["model"] = model
    ask = question["ask"]
    body["messages"][-1]["content"] = NAME + (ask if ask.startswith("I ") else ask[0].lower() + ask[1:])
    return body


def filled(body, things=FULL):
    """`body` with its list of what happened filled to `things` lines, older ones of its own kind in front."""
    body = copy.deepcopy(body)
    system = body["messages"][0]
    start = system["content"].index("\n- ", system["content"].index("What was said and what happened lately"))
    end = system["content"].index("\n\n", start)
    lines = system["content"][start + 1:end].split("\n")
    older = [f"- {things - at} h ago, {lines[at % len(lines)].split(', ', 1)[1]}" for at in range(things - len(lines))]
    system["content"] = system["content"][:start + 1] + "\n".join(older + lines) + system["content"][end:]
    return body


def first_word(url, key, body):
    """The seconds until the first words, or the first call, of a streamed answer."""
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "authorization": f"Bearer {key}", "content-type": "application/json", "user-agent": "now-count"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=60) as answer:
        for line in answer:
            line = line.decode("utf-8", "replace").strip()
            if line.startswith("data:") and line[5:].strip() != "[DONE]":
                choices = json.loads(line[5:]).get("choices") or []
                if any(choice["delta"].get("content") or choice["delta"].get("tool_calls") for choice in choices):
                    return time.monotonic() - began
    raise ValueError("no words")


def first_words(url, key, model, question, body, times):
    """The middle and the slowest of `times` first words for each length, asked in turn."""
    short = request_for(question, body, model)
    bodies = {"as it is": short, f"filled to {FULL}": filled(short)}
    took = {name: [] for name in bodies}
    for _ in range(times):
        for name, one in bodies.items():
            took[name].append(first_word(url, key, one))
    for name, one in bodies.items():
        size, each = len(json.dumps(one)), took[name]
        print(f"{name}: {size} bytes, first word after {statistics.median(each):.2f} s, slowest {max(each):.2f} s")


def row_of(url, key, model, asks, seconds, pictures, folder, question):
    row = {name: question[name] for name in ("id", "page", "ask", "answer")}
    row["told"] = is_told(question, asks[question["page"]])
    try:
        body = request_for(question, asks[question["page"]], model)
        shown = pictures[PICTURES.get(question["page"], AT_A_DESK)]
        as_asked = {"first": body, "second": seconds[shown["people"]]}
        heard, called, took = [], [], []
        for _ in range(see_count.MOST_ROUNDS):
            words, calls, seconds_taken = see_count.ask(url, key, body)
            calls = calls[:see_count.MOST_CALLS]
            took.append(seconds_taken)
            heard += [words] if words else []
            called += [name for _, name, _ in calls]
            # Another function needs the lamp to answer it.
            if not calls or not {name for _, name, _ in calls} <= {"see", "look"}:
                break
            # Its own folder: two questions at once make the same picture.
            own = folder / question["id"]
            own.mkdir(exist_ok=True)
            jpeg, _ = see_count.pictures.as_the_lamp_sees(shown, own, False)
            body = see_count.next_of(as_asked, body, calls, jpeg)
        return dict(row, said=" / ".join(heard), called=called, seconds=took)
    except Exception as error:  # noqa: BLE001 - one question's trouble is told in its line, and the rest go on
        code = getattr(error, "code", None)
        return dict(row, failed=f"status {code}" if code else f"{type(error).__name__}: {error}"[:200])


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", type=pathlib.Path, nargs="?")
    parser.add_argument("--told", action="store_true", help="ask no model: which facts the request has")
    parser.add_argument("--first-word", type=int, default=0, metavar="N", help="time the first word, N times each")
    parser.add_argument("--base", help="the model's OpenAI-compatible base")
    parser.add_argument("--key-file", type=pathlib.Path)
    parser.add_argument("--model")
    parser.add_argument("--asks", type=pathlib.Path, default=HERE / "asks.jsonl", help="another wording")
    parser.add_argument("--times", type=int, default=1)
    parser.add_argument("--only", default="", help="these questions alone, by id")
    args = parser.parse_args(argv)
    questions, asks = read_json(HERE / "questions.json"), asks_of(args.asks)
    only = set(filter(None, args.only.split(",")))
    if only - {question["id"] for question in questions}:
        parser.error("--only names a question that isn't there")
    questions = [question for question in questions if not only or question["id"] in only]
    if args.told:
        told = [is_told(question, asks[question["page"]]) for question in questions]
        for question, is_there in zip(questions, told):
            if not is_there:
                print(f"not told: {question['id']} | {question['ask']} | {question['answer']}")
        print(f"{sum(told)} of {len(told)} told")
        return 0
    if not ((args.out or args.first_word) and args.base and args.key_file and args.model):
        parser.error("OUT.jsonl or --first-word, --base, --key-file and --model, or --told")
    key, url = args.key_file.read_text().strip(), args.base.rstrip("/") + "/chat/completions"
    if args.first_word:
        first_words(url, key, args.model, questions[0], asks[questions[0]["page"]], args.first_word)
        return 0
    rows = map(json.loads, (SEE / "asks.jsonl").read_text().splitlines())
    seconds = {row["people"]: row["second"] for row in rows if row.get("second") and row["stream"] == "nothing"}
    pictures = {question["id"]: question for question in read_json(SEE / "questions.json")}
    failed = 0
    with tempfile.TemporaryDirectory(prefix="now-count-") as folder, args.out.open("a") as out:
        one = functools.partial(row_of, url, key, args.model, asks, seconds, pictures, pathlib.Path(folder).resolve())
        with concurrent.futures.ProcessPoolExecutor(see_count.AT_ONCE) as pool:
            for row in pool.map(one, questions * args.times):
                failed += "failed" in row
                out.write(json.dumps(dict(row, asks=args.asks.name), ensure_ascii=False) + "\n")
                out.flush()
                what = f"failed: {row['failed']}" if "failed" in row else f"{row['said']} {row['called'] or ''}"
                print(f"{row['id']} | {row['ask']}\n  true: {row['answer']}\n  said: {what}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
