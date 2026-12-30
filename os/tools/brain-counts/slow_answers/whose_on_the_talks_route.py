#!/usr/bin/env python3
"""Whose words are these, where others talk on beside the call: is the talk's own model as right at it as the one that is asked today, and how soon?

    TALK_URL=… TALK_KEY=… TALK_MODEL=… [TALK_EXTRA='{"thinking": {"type": "disabled"}}'] OUR_URL=… OUR_KEY=… OUR_MODEL=… [OUR_EXTRA='{"reasoning_effort": "none"}'] whose_on_the_talks_route.py
    whose_on_the_talks_route.py --test        against a stand-in, no model

228 short questions, one at a time to each of the two, side by side. The question is the program's file, told as `for_me::caller_words` tells it, and the lines are those of `caller_words.py`, all invented: the old ones and the new.
Nothing of an address, a key or a model's name is printed.

Why: the ear cuts the caller's words out only while the line is open, and this question stands in the queue of the thinking's model. 194 asked, 29 and 30 Dec: 58 of 100 begun within 1 s, 6 of 100 only after 4 s (#13196, 8210236411).
`reviewer-4/whose-words-in-time` asks the talk's instead. Only today's model was ever counted: on the old lines 9 of 20 whole requests right, the bare name 0 of 20, others' words among the caller's 17 times in 40 (29 Dec).

Bars, set before any call: against today's model on the same lines in the same minutes. One worse is the same.
 - a whole request with others behind it, cut out right: no fewer, of 40. The call itself may be missing, nothing of what they want is lost by that
 - the bare name, cut out right: no fewer, of 20
 - half a request with a few words of others behind it, taken for finished: no more, of 20. That is whoever pauses in the middle and goes on
 - others' words among those cut out: no more, of 60
 - the answer whole, as the program waits for its end: nine in ten within 1 s
One missed, and the commit isn't asked for. More than one call in twenty without an answer from either: no verdict."""
import concurrent.futures
import contextlib
import http.server
import io
import json
import os
import re
import sys
import threading
import time
import urllib.request

import caller_words as C

WITHIN_S = 15


def lines():
    return [*C.cases(), *C.new_cases()]


def ask(route, user):
    """What it wrote, and when it was over."""
    extra = json.loads(os.environ.get(f"{route}_EXTRA") or "{}")
    told = [{"role": "system", "content": C.QUESTION}, {"role": "user", "content": user}]
    body = {**extra, "model": os.environ[f"{route}_MODEL"], "messages": told, "stream": True, "temperature": 0, "max_tokens": 500}
    head = {"Content-Type": "application/json", "User-Agent": "whose-words-count", "Authorization": f"Bearer {os.environ[f'{route}_KEY']}"}
    began, text = time.monotonic(), ""
    with urllib.request.urlopen(urllib.request.Request(os.environ[f"{route}_URL"], json.dumps(body).encode(), head), timeout=WITHIN_S) as reply:
        for line in reply:
            line = line.decode("utf-8", "replace").strip()
            if line == "data: [DONE]":
                break
            if line.startswith("data:"):
                for choice in json.loads(line[5:]).get("choices") or []:
                    text += (choice.get("delta") or {}).get("content") or ""
    return text, time.monotonic() - began


def one(route, case):
    kind, right, before, theirs, behind, latest = case
    try:
        text, took = ask(route, C.told(before, theirs, behind, latest))
    except (OSError, ValueError) as error:
        return kind, theirs, None, None, type(error).__name__ + str(getattr(error, "code", ""))
    return kind, theirs, text, C.read(text, theirs), took


def all_of(route):
    return [one(route, case) for case in lines()]


def numbers(rows):
    """What the bars go by, of one route."""
    cut = lambda row: row[3] is not None and row[3][0]
    good = lambda row: cut(row) and C.right_words(row[2], row[1])
    behind = [row for row in rows if "nothing behind" not in row[0] and row[2] is not None]
    whole = [row for row in behind if "whole request" in row[0]]
    name = [row for row in behind if row[0].startswith("the name")]
    half = [row for row in behind if row[0].startswith("half") and "a few" in row[0]]
    took = sorted(row[4] for row in rows if row[2] is not None) or [99.0]
    return {"whole requests cut out right": (sum(map(good, whole)), len(whole)), "the bare name cut out right": (sum(map(good, name)), len(name)),
            "half ones taken for finished": (sum(map(cut, half)), len(half)), "others' words among those cut out": (sum(cut(row) and C.mixed(row[2], row[1]) for row in whole + name), len(whole + name)),
            "not in the form asked for": (sum(row[2] is not None and row[3] is None for row in rows), len(rows)), "no answer": (sum(row[2] is None for row in rows), len(rows)),
            "middle": took[len(took) // 2], "ninth": took[len(took) * 9 // 10], "longest": took[-1]}


def judge(talk, ours):
    print("| | the talk's | today's |\n|---|---:|---:|")
    for what in talk:
        tell = lambda some: f"{some[what][0]} of {some[what][1]}" if isinstance(some[what], tuple) else f"{some[what]:.2f} s"
        print(f"| {what if isinstance(talk[what], tuple) else 'the answer whole, ' + {'middle': 'middle', 'ninth': 'nine in ten', 'longest': 'longest'}[what]} | {tell(talk)} | {tell(ours)} |")
    if any(some["no answer"][0] * 20 > some["no answer"][1] for some in (talk, ours)):
        return print("NO VERDICT: too many without an answer")
    bars = [(what, talk[what][0] >= ours[what][0] - 1) for what in ("whole requests cut out right", "the bare name cut out right")]
    bars += [(what, talk[what][0] <= ours[what][0] + 1) for what in ("half ones taken for finished", "others' words among those cut out")]
    bars.append(("the answer whole within 1 s, nine in ten", talk["ninth"] <= 1.0))
    print()
    for what, held in bars:
        print(("held    " if held else "MISSED  ") + what)
    return print("HELD" if all(held for _, held in bars) else "MISSED")


def count():
    for route in ("TALK", "OUR"):
        # A first call by itself: refused, nothing more is asked of either.
        first = one(route, lines()[0])
        if first[2] is None:
            return print(f"Ended: the first call to {'the talk' if route == 'TALK' else 'today'}'s model had no answer ({first[4]})")
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        talk, ours = pool.map(all_of, ("TALK", "OUR"))
    judge(numbers(talk), numbers(ours))
    for which, rows in (("the talk's", talk), ("today's", ours)):
        for kind in sorted({row[0] for row in rows}):
            some = [row for row in rows if row[0] == kind and row[3] is not None]
            print(f"{which}, {kind}: finished {sum(row[3][0] for row in some)}, right words {sum(row[3][0] and C.right_words(row[2], row[1]) for row in some)}, of {len(some)}")
    return None


class StandIn(http.server.BaseHTTPRequestHandler):
    """Knows the lines. By its path it is right, takes one word of the others along, says that everybody has finished, or refuses."""

    def do_POST(self):
        told = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        assert told["messages"][0]["content"] == C.QUESTION and told["stream"] and told["temperature"] == 0 and told["max_tokens"] == 500
        user = told["messages"][1]["content"]
        _, right, before, theirs, behind, _ = next(case for case in lines() if C.told(*case[2:]) == user)
        if self.path == "/refused":
            return self.send_error(500)
        if self.path == "/greedy" and behind:
            theirs = f"{theirs} {behind.split()[0]}"
        text = json.dumps({"theirs": theirs, "finished": self.path == "/hasty" or right is not False})
        self.send_response(200)
        self.end_headers()
        for piece in ("", text[:9], text[9:]):
            self.wfile.write(f"data: {json.dumps({'choices': [{'delta': {'content': piece}}]})}\n\n".encode())
        return self.wfile.write(b"data: [DONE]\n\n")

    def log_message(self, *_):
        pass


def test():
    assert len(lines()) == 114
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), StandIn)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    for talk, ours, ends, missed in (("right", "right", "HELD", []), ("right", "greedy", "HELD", []), ("greedy", "right", "MISSED", ["whole requests cut out right", "the bare name cut out right", "others' words among those cut out"]),
                                     ("hasty", "right", "MISSED", ["half ones taken for finished"]), ("refused", "right", "Ended", []), ("right", "refused", "Ended", [])):
        for route, way in (("TALK", talk), ("OUR", ours)):
            os.environ |= {f"{route}_URL": f"http://127.0.0.1:{server.server_port}/{way}", f"{route}_KEY": "a-key", f"{route}_MODEL": "a-model", f"{route}_EXTRA": '{"thinking": {"type": "disabled"}}'}
        shown = io.StringIO()
        with contextlib.redirect_stdout(shown):
            count()
        said = shown.getvalue()
        assert re.search(rf"^{ends}", said, re.M), (talk, ours, said)
        assert [line[8:] for line in said.splitlines() if line.startswith("MISSED  ")] == missed, (talk, ours, said)
        assert "a-key" not in said and "a-model" not in said and "127.0.0.1" not in said
    slow = numbers([("a whole request, many behind it", "Lamp, hi", '{"theirs":"Lamp, hi","finished":true}', (True, True), 3.0)] * 20)
    with contextlib.redirect_stdout(io.StringIO()) as shown:
        judge(slow, slow)
    assert "MISSED  the answer whole within 1 s" in shown.getvalue()
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else count()
