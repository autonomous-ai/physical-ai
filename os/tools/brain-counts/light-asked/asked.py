#!/usr/bin/env python3
"""Does the talk call `light` when somebody asks for a light, and does it still mark lights of its own?

    asked.py --request FILE --base URL --key-file FILE --model NAME [--day FOLDER] [--times 2] [--at-once 2] [--out FILE]

--request: a request of the talk's recorded on a lamp whose marks text is the old one (`{"messages": [...], "tools": [...]}`,
the person's line last). Each case is asked with the old text, with the new one, and with the new one as `told`: where the model wrote a
call as words, it is told so and answers again, as `pai-mind` does. They take turns; nothing else differs.
--day: the folder of hear-m2's `full_day.py`, whose day goes into both. The key is never printed.
"""
import argparse
import collections
import concurrent.futures
import copy
import json
import pathlib
import re
import sys
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
OLD = ("What you say your body or your light does, its mark does: \"[dim] I'll turn my light down for you.\"")
NEW = ("What you say your body does, its mark does. A light you mark is an idea of your own that goes with your words, and "
       "half a minute later it goes back by itself: \"[dim] Shh. Listen to the rain.\" The light somebody asks you for is "
       "made by your light function, and it stays.")
# What `pai-mind` tells the model when it wrote a call as words (`written_note` in `lib.rs`), where {each} is what it wrote.
TOLD = ("(For you to know, not said by anybody: you wrote {each} in your words. That is no call: nothing was called and "
        "nothing is done yet. They heard neither it nor what you wrote after it. Call the function, or tell them that it "
        "isn't done.)")
LIGHTS = re.compile(r"\[(warm|bright|dim)\]")


def ask(url, key, body):
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "authorization": f"Bearer {key}", "content-type": "application/json", "user-agent": "light-asked"})
    try:
        with urllib.request.urlopen(request, timeout=60) as answer:
            message = json.load(answer)["choices"][0]["message"]
    except (OSError, ValueError, KeyError, IndexError) as error:
        code = getattr(error, "code", None)
        return None, f"status {code}" if code else type(error).__name__
    calls = []
    for call in message.get("tool_calls") or []:
        try:
            calls.append([call["function"]["name"], json.loads(call["function"].get("arguments") or "{}")])
        except ValueError:
            calls.append([call["function"]["name"], None])
    return (message.get("content") or "", calls), None


def written(words, tools):
    """The calls an answer wrote as words: a bracket and the name of a function, up to its own closing bracket."""
    found = []
    for at in re.finditer(r"[\[<]([\w-]+)", words):
        if at[1] not in tools:
            continue
        opener, closer = (("[", "]") if words[at.start()] == "[" else ("<", ">"))
        depth = 0
        for end in range(at.start(), len(words)):
            depth += (words[end] == opener) - (words[end] == closer)
            if not depth:
                break
        found.append((at.start(), words[at.start():end + 1]))
    return found


def answer(url, key, text, body):
    """One answer, and with `told` the one after it when the first wrote a call: its words as they are heard."""
    got, why = ask(url, key, body)
    tools = {tool["function"]["name"] for tool in body.get("tools", [])}
    calls = written(got[0], tools) if got else []
    if got is None or not calls:
        return got, why, 0
    heard = got[0][:calls[0][0]].strip()
    if text != "told" or got[1]:
        return (got[0], got[1]), None, len(calls)
    again = copy.deepcopy(body)
    if heard:
        again["messages"].append({"role": "assistant", "content": heard})
    again["messages"].append({"role": "user", "content": TOLD.format(each=" ".join(call for _, call in calls))})
    then, why = ask(url, key, again)
    return ((f"{heard} {then[0]}".strip(), then[1]) if then else None), why, len(calls)


def judge(case, words, calls):
    """What became of it: for a light asked for `right`, `wrong setting`, `only marked` or `nothing`."""
    lights = [settings or {} for name, settings in calls if name in ("light", "light_scene")]
    scene = any(name == "light_scene" for name, _ in calls)
    if case["kind"] == "asked":
        fits = lambda one: any(all(one.get(k) == v for k, v in right.items()) for right in case["right"])
        if lights:
            return "right" if any(fits(one) for one in lights) or scene and case.get("scene") else "wrong setting"
        return "only marked" if LIGHTS.search(words) else "nothing"
    if case["kind"] == "not asked":
        return "light changed" if lights else "left alone"
    return "called light" if lights else "marked a light" if LIGHTS.search(words) else "no light"


def bodies(request, model, case, full):
    system = request["messages"][0]["content"]
    if system.count(OLD) != 1:
        raise SystemExit("the request's marks text isn't the old one")
    new = system.replace(OLD, NEW)
    for text, told in (("old", system), ("new", new), ("told", new)):
        body = copy.deepcopy(request)
        body["messages"][0]["content"] = full(told) if full else told
        body["messages"][-1] = {"role": "user", "content": case["words"]}
        yield text, dict(body, model=model, stream=False)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--request", type=pathlib.Path, required=True)
    parser.add_argument("--base", required=True)
    parser.add_argument("--key-file", type=pathlib.Path, required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--day", type=pathlib.Path)
    parser.add_argument("--times", type=int, default=2)
    parser.add_argument("--at-once", type=int, default=2)
    parser.add_argument("--out", type=pathlib.Path)
    args = parser.parse_args(argv)
    full = None
    if args.day:
        sys.path.insert(0, str(args.day))
        from full_day import full
    request = json.loads(args.request.read_text())
    request = request.get("request", request)
    key, url = args.key_file.read_text().strip(), args.base.rstrip("/") + "/chat/completions"
    cases = json.loads((HERE / "cases.json").read_text())
    jobs = [(case, text, body) for _ in range(args.times) for case in cases
            for text, body in bodies(request, args.model, case, full)]
    with concurrent.futures.ThreadPoolExecutor(args.at_once) as pool:
        answers = list(pool.map(lambda job: answer(url, key, job[1], job[2]), jobs))
    told, failed, out = collections.defaultdict(collections.Counter), collections.Counter(), []
    as_words = collections.Counter()
    for (case, text, _), (got, why, wrote) in zip(jobs, answers):
        as_words[text] += bool(wrote)
        if got is None:
            failed[why] += 1
            continue
        how = judge(case, *got)
        told[case["kind"], text][how] += 1
        out.append(dict(kind=case["kind"], words=case["words"], text=text, how=how, wrote=wrote, reply=got[0], calls=got[1]))
    if args.out:
        args.out.write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in out))
    for kind in ("asked", "not asked", "its own"):
        for text in ("old", "new", "told"):
            print(f"{kind}, {text}: {sum(told[kind, text].values())} answers, {dict(told[kind, text].most_common())}")
    for row in out:
        if row["how"] in ("wrong setting", "only marked", "nothing", "light changed", "called light"):
            print(f"  {row['text']} · {row['how']} · {row['words']} -> {json.dumps(row['calls'], ensure_ascii=False)} {row['reply']!r}")
    print("answers that wrote a call as words:", dict(as_words))
    if failed:
        print("failed, not counted:", dict(failed))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
