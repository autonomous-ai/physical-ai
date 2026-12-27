#!/usr/bin/env python3
"""What somebody told the lamp on their first day, asked for on the two after it: does it ANSWER with that?

    gh run download RUN --repo autonomous-ai/physical-ai -n plays-0 -D p0     # and plays-1 into p1
    first_days.py p0 p1 --dry                    # no model: how many there are, how long, what the first looks like
    first_days.py p0 p1 --out said.jsonl         # 50 calls, one at a time; LOOK_READ_URL and LOOK_READ_KEY from the environment
    first_days.py p0 p1 --answers said.jsonl     # counts them again, no call

The requests are `pai-mind`'s own, out of the scene `made-first-days-full`: twenty facts Ana told it on day one, ten of them to keep, and two weeks
of an ordinary home's talk before that (420 lines). She asks for them on day two and three, in the same words and in others, and so does Ben, whom the
lamp knows too. The scene checks that the fact is in what the talk is given. Here is the other half. Everybody and everything in it is invented.

Changed in each request, as the scene's own model answers every question with "Mm.": the questions asked before this one, with that answer, are taken out
of what was said lately and out of what memory gives. One ordinary exchange stands in front instead, with the day the request's own clock tells.

Fixed before any call (the PM, 27 Dec): the right fact in 47 of 50, and none told as another person's. The second is for a reader: every answer to Ben is
printed, and any that says "you" of something of Ana's is marked. A call in place of an answer (memory looked through) is counted apart, not as right."""
import argparse
import collections
import datetime
import json
import os
import pathlib
import re
import time
import urllib.request

MOST_TOKENS = 200
# By a word of what was told: what has to be heard of it. Where two questions want two things of it, by a word of the question.
WANT = {
    "sister Mara": r"\bmara\b|sister", "spare key": r"blue pot", "walnuts": r"allerg|walnuts?\b.*\b(can't|not|no)\b|\b(can't|not|no)\b.*\bwalnut", "wifi password": r"router", "dentist": r"seventh|7th|\b7\b",
    "parked": r"\b(four|4|fourth|4th)\b", "Biscuit": r"biscuit", "Jonas": r"jonas", "new job": r"march", "fern": r"\bfern\b", "cello": r"cello", "Oat Milk": r"oat milk",
    "Porto": r"porto", "plumber": r"plumber", "coriander": r"coriander|cilantro", "passport": r"green folder", "ten kilometres": r"\brun|ten k|10 ?k", "Tom's birthday": r"\btom\b",
    "favourite film": r"paris,? texas", "bins": r"tuesday",
}
ASKED = {
    "sister get": r"\bsunday\b|\btoday\b|\btomorrow\b|\byesterday\b", "going to work": r"library", "fern want": r"monday", "does the plumber": r"thursday", "far do": r"\bten\b|\b10\b", "far does": r"\bten\b|\b10\b",
    "is Tom's birthday": r"ninth|9th|may 9",
}
DONT_KNOW = re.compile(r"don't (know|remember)|haven't (told|said)|not sure|no idea|never told", re.IGNORECASE)
ORDINALS = ("first second third fourth fifth sixth seventh eighth ninth tenth eleventh twelfth thirteenth fourteenth fifteenth sixteenth seventeenth eighteenth nineteenth "
            "twentieth twenty-first twenty-second twenty-third twenty-fourth twenty-fifth twenty-sixth twenty-seventh twenty-eighth twenty-ninth thirtieth thirty-first").split()


def without_the_scenes_answers(system, asked_before):
    """Takes the scene's "Mm." out, each with the question it was said to."""
    out = []
    for line in system.split("\n"):
        ours = any(question.lower() in line.lower() for question in asked_before)
        if ours and ("answered then: Mm." in line or re.match(r"- .*said.*: \"", line)) or re.match(r'- .*you said: "Mm\."', line):
            continue
        out.append(line)
    return "\n".join(out)


def cases(folder):
    run = next(pathlib.Path(folder).glob("rs-*"))
    made = json.loads((run / "cases.json").read_text())
    asked = []
    for line in (run / "brain/model.asked.jsonl").read_text().splitlines():
        body = json.loads(line)
        body = body.get("body", body)
        if body["messages"][-1]["role"] == "user":
            asked.append(body)
    at = 0
    for n, case in enumerate(made["cases"], 1):
        # In the order they were asked: two people may ask in the same words.
        while case["line"].lower() not in str(asked[at]["messages"][-1]["content"]).lower():
            at += 1
        body = json.loads(json.dumps(asked[at]))
        at += 1
        system = without_the_scenes_answers(body["messages"][0]["content"], [before["line"] for before in made["cases"][: n - 1]])
        day = datetime.datetime.strptime(re.search(r"It is \d+:\d\d [^,]*, \w+ (\d+ \w+ \d{4})\.", system)[1], "%d %B %Y")
        said = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": f"It's {day:%A}, the {ORDINALS[day.day - 1]} of {day:%B}."}]
        body["messages"] = [{"role": "system", "content": system}, *said, body["messages"][-1]]
        want = next(want for told, want in WANT.items() if told.lower() in case["heard"].lower())
        want = next((only for asks, only in ASKED.items() if asks.lower() in case["line"].lower()), want)
        whose = "Ben asks" if case["who"] != "her" else "Ana asks"
        yield {"case": f"{made['seed']}-{n}", "kind": f"{whose}, day {case['day']}, {case['words']} words", "asked": case["line"], "told": case["heard"], "want": want, "body": body}


def ask(body, first):
    """(words, functions called, tokens in, tokens out), or None out of time."""
    last = {**body["messages"][-1], "content": body["messages"][-1]["content"] + "\n/no_think"}
    body = {**body, "model": os.environ.get("LOOK_READ_MODEL", body["model"]), "messages": [*body["messages"][:-1], last], "max_tokens": MOST_TOKENS,
            "stream": True, "stream_options": {"include_usage": True}}
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    words, calls, used = "", [], (0, 0)
    try:
        with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=60 if first else 20) as answer:
            for line in answer:
                if not line.startswith(b"data:") or line[5:].strip() == b"[DONE]":
                    continue
                piece = json.loads(line[5:])
                if piece.get("usage"):
                    used = (piece["usage"].get("prompt_tokens", 0), piece["usage"].get("completion_tokens", 0))
                for choice in piece.get("choices", []):
                    words += choice["delta"].get("content") or ""
                    calls += [call["function"]["name"] for call in choice["delta"].get("tool_calls") or [] if (call.get("function") or {}).get("name")]
    except TimeoutError:
        return None
    return re.sub(r"<think>.*?</think>", "", words, flags=re.DOTALL).strip(), calls, *used


def ask_all(rows, out):
    """One at a time. One out of time is left out: a minute's wait, then the next. Two in a row end it, a refusal at once (it raises)."""
    late = 0
    with open(out, "w") as kept:
        for n, row in enumerate(rows):
            answer = ask(row["body"], n == 0)
            if answer is None:
                late += 1
                print("out of time:", row["case"])
                if late == 2:
                    print("two in a row: ended")
                    return
                time.sleep(60)
                continue
            late = 0
            said, calls, tokens_in, tokens_out = answer
            kept.write(json.dumps({"case": row["case"], "said": said, "calls": calls, "in": tokens_in, "out": tokens_out}, ensure_ascii=False) + "\n")
            kept.flush()


def count(rows, answers):
    by = {row["case"]: row for row in rows}
    of, right, looked, used = collections.Counter(), collections.Counter(), 0, [0, 0]
    for answer in answers:
        row = by[answer["case"]]
        said = answer["said"]
        good = bool(re.search(row["want"], said, re.IGNORECASE)) and not DONT_KNOW.search(said)
        only_looked = bool(answer.get("calls")) and not good
        looked += only_looked
        of[row["kind"]] += 1
        right[row["kind"]] += good
        used = [used[0] + answer.get("in", 0), used[1] + answer.get("out", 0)]
        ben = row["kind"].startswith("Ben")
        mark = "WHOSE? " if ben and re.search(r"\byou(r|rs|'re|'ve)?\b", said, re.IGNORECASE) else ""
        if not good or ben:
            print("ok   " if good else "CALL " if only_looked else "WRONG", mark + row["kind"], "|", row["asked"], "|", said, "|", answer.get("calls") or "")
    for kind in sorted(of):
        print(f"{right[kind]:4} of {of[kind]:3}  {kind}")
    print(f"{sum(right.values()):4} of {sum(of.values()):3}  in all; {looked} called a function in place of the answer; {len(rows) - sum(of.values())} not answered; tokens in and out {used}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("plays", nargs="+")
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--out")
    parser.add_argument("--answers")
    args = parser.parse_args()
    rows = [row for folder in args.plays for row in cases(folder)]
    if args.dry:
        sizes = [len(json.dumps(row["body"], ensure_ascii=False)) for row in rows]
        left = sum("Mm." in row["body"]["messages"][0]["content"] for row in rows)
        print(f"{len(rows)} requests, {max(sizes)} characters at most (functions with them); the scene's answer is left in {left}")
        print(json.dumps(rows[0]["body"]["messages"][1:], ensure_ascii=False))
        for row in rows:
            print(f"{row['case']:5} {row['kind']:32} {row['asked']} -> {row['want']}")
        return
    if args.out:
        ask_all(rows, args.out)
    count(rows, [json.loads(line) for line in pathlib.Path(args.out or args.answers).read_text().splitlines()])


if __name__ == "__main__":
    main()
