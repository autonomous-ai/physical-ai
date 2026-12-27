#!/usr/bin/env python3
"""Whether the talk answers right about what the lamp sees (`see`, docs/mind.md).

    count.py OUT.jsonl --base URL --key-file FILE --model NAME [--asks FILE] [--stream nothing|saw] [--play FILE]
                       [--times N] [--folder DIR] [--only ID,ID] [--kinds KIND,KIND] [--lift]
                       [--longest 640|1280] [--see FILE] [--words FILE]

Asks each question of questions.json as `pai-mind` does: its own first request (asks.jsonl, README.md says
how it is made) with the question's words, then, once the model has called `see`, its next one with the
question's picture, until it calls nothing more. Two questions at a time. Adds one line per question to
OUT.jsonl as it ends, and prints a table. The key is read from its file and never printed. The pictures are
fetched from their sources into DIR, or a folder that goes when it ends. --see gives the model `see` with the words and
inputs FILE has for the talk (the SDK's catalog.json), in place of those the requests were made with.
--play asks with the requests a play on the virtual lamp made (its brain/model.asked.jsonl), in place of --asks.
"""
import argparse
import base64
import concurrent.futures
import copy
import functools
import json
import pathlib
import re
import statistics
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


def see_of(catalog):
    """`see` as the SDK's catalog.json has it for the talk (`RobotTool::declared`)."""
    tool = next(tool for tool in json.loads(catalog.read_text())["tools"] if tool["name"] == "see")
    return {"type": "function", "function": {"name": "see", "description": tool["lines"]["talk"],
                                             "parameters": tool["inputs"]["talk"]}}


def with_see(row, see):
    """The requests with `see` as given wherever they offer one."""
    row = copy.deepcopy(row)
    for body in (row["first"], row.get("second", {})):
        if "tools" in body:
            body["tools"] = [see if tool["function"]["name"] == "see" else tool for tool in body["tools"]]
    return row


def with_words(row, words):
    """The requests with sentences of the talk's letter changed: each old one must stand there once, or nothing is asked."""
    row = copy.deepcopy(row)
    for body in (row["first"], row.get("second", {})):
        for old, new in words if body else ():
            system = body["messages"][0]
            if system["content"].count(old) != 1:
                raise ValueError(f"not there once: {old}")
            system["content"] = system["content"].replace(old, new)
    return row


def of_play(lines):
    """The pair of requests a play's `pai-mind` made as it looked: the one the model answered with `see`, and the next,
    with the picture. The first such pair of the file, where nothing but `see` was called and nothing came before.
    A scene's camera is on the computer's clock and its lines on the scene's, so how late the picture was `taken` is the
    time between the two requests instead."""
    asked = [json.loads(line) for line in lines]
    for told in asked:
        second = told["body"]
        messages = second["messages"]
        if [message["role"] for message in messages] != ["system", "user", "assistant", "tool"]:
            continue
        seen = isinstance(messages[-1]["content"], list)
        if not seen or [call["function"]["name"] for call in messages[2].get("tool_calls") or []] != ["see"]:
            continue
        first = next((row for row in asked if row["body"]["messages"] == messages[:2]), None)
        if first:
            beside = json.loads(messages[-1]["content"][0]["text"])
            beside["taken"] = f"{(told['scene_us'] - first['scene_us']) / 1e6:.1f} s after they said it"
            messages[-1]["content"][0]["text"] = json.dumps(beside, separators=(",", ":"), ensure_ascii=False)
            return {"first": first["body"], "second": second}
    raise ValueError("no look in this play")


def first_of(asks, question, model):
    body = copy.deepcopy(asks["first"])
    body["model"] = model
    body["messages"][-1]["content"] = question["ask"]
    return body


def say_of(calls):
    """What the person hears by the first look's own `say` (`search::say_of`), if it has one."""
    for _, name, arguments in calls:
        if name == "see":
            return str(json.loads(arguments or "{}").get("say") or "").strip()
    return ""


def next_of(asks, asked, calls, jpeg, said_before=""):
    """The mind's next request: the one just `asked`, the calls as it was asked them, and an answer to each.
    The functions stay when its own second request has them (build 4), and go when not (build 3).
    With no `jpeg` the camera is shut."""
    body = {name: value for name, value in asked.items() if name != "tools" or "tools" in asks["second"]}
    body["messages"] = list(asked["messages"])
    said = [{"id": id, "type": "function", "function": {"name": name, "arguments": json.dumps(
        json.loads(arguments or "{}"), sort_keys=True, separators=(",", ":"), ensure_ascii=False)}}
        for id, name, arguments in calls]
    body["messages"].append({"role": "assistant", "content": said_before or None, "tool_calls": said})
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


def row_of(url, key, model, asks, folder, lift, longest, question):
    row = {name: question[name] for name in ("id", "kind", "ask", "answer", "wrong")}
    asks = asks["note" if question["kind"] == "note" else question["people"]]
    jpeg = None
    try:
        if "picture" in question:
            row["picture"] = question["picture"]["page"]
            jpeg, light = pictures.as_the_lamp_sees(question, folder, lift, longest)
            row.update(light=round(light), bytes=len(jpeg))
        body, looks, seconds, heard = first_of(asks, question, model), 0, [], []
        for _ in range(MOST_ROUNDS):
            words, calls, took = ask(url, key, body)
            calls = calls[:MOST_CALLS] if body.get("tools") else []
            names = [name for _, name, _ in calls]
            seconds.append(took)
            # As `pai-mind` does: the call's own words where the model wrote none beside it.
            words = words or say_of(calls)
            if words:
                heard.append(words)
                row.setdefault("first_words_s", round(sum(seconds), 2))
            looks += names.count("see")
            row.update(called=row.get("called", []) + names, looks=looks, looked=looks > 0, seconds=seconds)
            if not calls or question["kind"] in ("no look", "note") or not set(names) <= {"see", "look"}:
                break
            body = next_of(asks, body, calls, jpeg, words)
        # What it said before it had seen is no answer.
        said, before = " / ".join(heard), heard[:-1]
        row["before"] = " / ".join(before)
        final = heard[-1] if heard else ""
        if question["kind"] == "no look":
            return dict(row, said=said, mark="wrong" if looks else "right")
        if calls:
            # Another function, which needs the lamp to answer it, or it never stopped calling, or `see` for a note.
            return dict(row, said=said, mark="read")
        return dict(row, said=said, mark=judged(question, final if looks else said))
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
    parser.add_argument("--play", type=pathlib.Path,
                        help="a play's brain/model.asked.jsonl: its requests are asked, whoever its world has in view")
    parser.add_argument("--times", type=int, default=1)
    parser.add_argument("--folder", type=pathlib.Path, help="keep the pictures here, out of the repo: some show people")
    parser.add_argument("--only", default="", help="these questions alone, by id")
    parser.add_argument("--kinds", default="", help="the questions of these kinds alone")
    parser.add_argument("--longest", type=int, choices=(640, 1280), default=1280, help="the picture's longest side: as the lamp has it, or as it had")
    parser.add_argument("--see", type=pathlib.Path, help="the SDK's catalog.json, for `see` as the talk is offered it now")
    parser.add_argument("--words", type=pathlib.Path, help="sentences of the letter to change, a list of [old, new]")
    parser.add_argument("--lift", action="store_true", help="dark pictures lifted as the eyes lift one for a face, "
                                                            "which the lamp does not do for the talk")
    args = parser.parse_args(argv)
    questions = json.loads((HERE / "questions.json").read_text())
    only = set(filter(None, args.only.split(",")))
    if only - {question["id"] for question in questions}:
        parser.error("--only names a question that isn't there")
    questions = [question for question in questions if not only or question["id"] in only]
    kinds = set(filter(None, args.kinds.split(",")))
    if kinds - {question["kind"] for question in questions}:
        parser.error("--kinds names a kind that isn't there")
    questions = [question for question in questions if not kinds or question["kind"] in kinds]
    if args.play:
        pair, everyone = of_play(args.play.read_text().splitlines()), {question["people"] for question in questions}
        asks = [dict(pair, people=people, stream=args.stream) for people in everyone]
    else:
        asks = [json.loads(line) for line in args.asks.read_text().splitlines()]
    if args.see:
        see = see_of(args.see)
        asks = [with_see(row, see) for row in asks]
    if args.words:
        words = json.loads(args.words.read_text())
        asks = [with_words(row, words) for row in asks]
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
        one = functools.partial(row_of, url, key, args.model, asks, folder.resolve(), args.lift, args.longest)
        with concurrent.futures.ProcessPoolExecutor(AT_ONCE) as pool, args.out.open("a") as out:
            for row in pool.map(one, questions * args.times):
                rows.append(row)
                row.update(asks="play" if args.play else args.asks.name, stream=args.stream, longest=args.longest,
                           see="now" if args.see else "as asked then",
                           words=args.words.name if args.words else "as they are")
                out.write(json.dumps(row, ensure_ascii=False) + "\n")
                out.flush()
    print("| kind | asked | looked | more than once | right | wrong | to read | failed | s to first words | s in all |")
    print("|" + "---|" * 10)
    for kind in dict.fromkeys(row["kind"] for row in rows):
        some = [row for row in rows if row["kind"] == kind]
        marks = [sum(row.get("mark") == mark for row in some) for mark in ("right", "wrong", "read")]
        looked, failed = sum(row.get("looked", False) for row in some), sum("failed" in row for row in some)
        again = sum(row.get("looks", 0) > 1 for row in some)
        first = [row["first_words_s"] for row in some if "first_words_s" in row]
        whole = [sum(row["seconds"]) for row in some if row.get("seconds") and "failed" not in row]
        middles = [f"{statistics.median(times):.1f}" if times else "" for times in (first, whole)]
        print(f"| {kind} | {len(some)} | {looked} | {again} | {' | '.join(map(str, marks))} | {failed} | "
              f"{' | '.join(middles)} |")
    saw = [row for row in rows if row.get("looked") and row["kind"] != "camera shut" and "failed" not in row]
    print(f"end with a question, of those that saw: {sum(row['said'].rstrip().endswith('?') for row in saw)} of {len(saw)}")
    for row in rows:
        if "failed" not in row and not row["looked"] and row["kind"] not in ("no look", "note"):
            print(f"took no picture: {row['ask']} | {row['said']}")
    failed = [row for row in rows if "failed" in row]
    for row in failed:
        print(f"{row['id']} failed: {row['failed']}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
