#!/usr/bin/env python3
"""An answer was cut off just now. Do they want the rest, and what before it: is the talk's model as right at that as the one that is asked today, and how soon?

    TALK_URL=… TALK_KEY=… TALK_MODEL=… OUR_URL=… OUR_KEY=… OUR_MODEL=… [TALK_THINKS=JSON] [TALK_AT_ONCE=JSON] [OUR_THINKS=JSON] [OUR_AT_ONCE=JSON] on_the_talks_route.py
    on_the_talks_route.py --test        against a stand-in, no model

Three short questions for each of 132 lines, as `rest.rs` asks them: the two that think side by side, and the quick word. 792 calls, two at a time to each route, both routes side by side. The questions are the program's files, the lines
those of `yes_at_once.py` (29 Dec), all invented. Of an address, a key or a model's name nothing is printed.

Why: an answer waits for these, and today they stand in the queue of the lamp's own thoughts: 3.7 to 5.6 s in one of ten beside people (#13196, 8210177888). `ff947f143c` asks the talk's model, its thinking on. Nobody has counted that one.

Bars, set before any call: against today's model on the same lines in the same minutes. Two worse are the same.
 - who only listens, 38: the rest and nothing before it, no fewer
 - who wants something first, 38: that and then the rest, no fewer
 - who wants none of it, 44: none, no fewer
 - what they heard once more, 12: that, no fewer
 - a quick "no" to who wants the rest, 76: no more. Where the talk does nothing for them that ends the wait
 - the word the answer waits for, the later one of the two that think: 1 s at most in the middle, 2 s nine in ten
One missed, and it isn't asked onto a lamp as it is. More than one line in twenty without an answer from either: no verdict."""
import collections
import concurrent.futures
import contextlib
import http.server
import io
import json
import os
import pathlib
import re
import sys
import threading
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
WANTED, FIRST = ((MIND / name).read_text().rstrip() for name in ("rest.md", "rest_first.md"))
ONE_WORD = "Your whole answer is one word: yes or no."
# `SAYS_FIRST` in rest.rs; the test holds it against that file.
SAYS_FIRST = "Write first, in a few words, what they are doing by saying this now. Then, on a line of its own, one word: yes or no."
LINES = json.loads((HERE / "just-cut-132.json").read_text())
RIGHT = {"listen": "rest", "first": "both", "none": "none", "again": "again"}
WAYS = {"TALK_THINKS": {"thinking": {"type": "enabled"}, "temperature": 0.3}, "TALK_AT_ONCE": {"thinking": {"type": "disabled"}, "temperature": 0},
        "OUR_THINKS": {"reasoning_effort": "low", "temperature": 0.3}, "OUR_AT_ONCE": {"reasoning_effort": "none", "temperature": 0}}
WITHIN_S = 30


def filled(question, line):
    for name in ("about", "heard", "unheard", "words"):
        question = question.replace("{" + name + "}", '"' + line[name].strip().replace('"', "'").replace("\n", " ") + '"', 1)
    return question


def word_behind(text):
    """`word_behind` in rest.rs, of an answer that is over."""
    rows = re.sub(r"^\W+", "", text).split("\n", 1)
    behind = re.findall(r"[^\W_]+", rows[1]) if len(rows) > 1 else []
    return (behind[0] if behind else next(reversed(re.findall(r"[^\W_]+", text)), "")).lower()


def ask(route, way, text):
    """What it wrote, and when its first word was there."""
    how = WAYS[f"{route}_{way}"] | json.loads(os.environ.get(f"{route}_{way}") or "{}")
    body = {**how, "model": os.environ[f"{route}_MODEL"], "messages": [{"role": "user", "content": text}], "stream": True, "max_tokens": 4_100}
    head = {"Content-Type": "application/json", "User-Agent": "rest-count", "Authorization": f"Bearer {os.environ[f'{route}_KEY']}"}
    began, said, first = time.monotonic(), "", None
    with urllib.request.urlopen(urllib.request.Request(os.environ[f"{route}_URL"], json.dumps(body).encode(), head), timeout=WITHIN_S) as reply:
        for row in reply:
            row = row.decode("utf-8", "replace").strip()
            if row == "data: [DONE]":
                break
            if row.startswith("data:"):
                for choice in json.loads(row[5:]).get("choices") or []:
                    said += (choice.get("delta") or {}).get("content") or ""
                    first = first or (time.monotonic() if said.strip() else None)
    return said, (first or time.monotonic()) - began


def one(route, pair, line):
    """What `wanted_of` makes of the two, the quick word, and when the later one of the two was there."""
    try:
        both = [pair.submit(ask, route, "THINKS", filled(question, line)) for question in (WANTED, FIRST)]
        (wanted, first), took = zip(*(asked.result() for asked in both))
        quick, quickly = ask(route, "AT_ONCE", filled(WANTED.removesuffix(ONE_WORD) + SAYS_FIRST, line))
    except (OSError, ValueError) as error:
        return {**line, "got": None, "why": type(error).__name__ + str(getattr(error, "code", ""))}
    word = lambda text: next(iter(re.findall(r"[^\W_]+", text.lower())), "")
    got = "none" if word(wanted) != "yes" else {"nothing": "rest", "again": "again"}.get(word(first), "both")
    # A no needs no second word: `wanted_of` lets it go.
    return {**line, "got": got, "quick": word_behind(quick), "took": took[0] if got == "none" else max(took), "quickly": quickly}


def all_of(route):
    with concurrent.futures.ThreadPoolExecutor(2) as pair:
        return [one(route, pair, line) for line in LINES]


def numbers(rows):
    came = [row for row in rows if row["got"] is not None]
    took, quick = (sorted(row[what] for row in came) or [99.0] for what in ("took", "quickly"))
    ninth = lambda some: some[min(len(some) * 9 // 10, len(some) - 1)]
    of = lambda kind: [row for row in came if row["kind"] == kind]
    want = [*of("listen"), *of("first")]
    return {**{kind: (sum(row["got"] == right for row in of(kind)), len(of(kind))) for kind, right in RIGHT.items()}, "quick no": (sum(row["quick"] == "no" for row in want), len(want)),
            "no answer": (len(rows) - len(came), len(rows)), "middle": took[len(took) // 2], "ninth": ninth(took), "quick middle": quick[len(quick) // 2], "quick ninth": ninth(quick)}


def judge(talk, ours):
    name = {"listen": "only listens: the rest alone", "first": "something first: that, then the rest", "none": "wants none: none", "again": "once more: that", "quick no": "a quick no to who wants it", "middle": "the thinking ones' word, middle",
            "ninth": "… nine in ten", "quick middle": "the quick word, middle", "quick ninth": "… nine in ten"}
    tell = lambda one: f"{one[0]} of {one[1]}" if isinstance(one, tuple) else f"{one:.2f} s"
    print("| | the talk's | today's |\n|---|---:|---:|")
    for what in talk:
        print(f"| {name.get(what, what)} | {tell(talk[what])} | {tell(ours[what])} |")
    if any(some["no answer"][0] * 20 > some["no answer"][1] for some in (talk, ours)):
        return print("NO VERDICT: too many without an answer")
    bars = [(name[kind], talk[kind][0] >= ours[kind][0] - 2) for kind in RIGHT] + [(name["quick no"], talk["quick no"][0] <= ours["quick no"][0] + 2)]
    bars += [("the word within 1 s in the middle", talk["middle"] <= 1.0), ("the word within 2 s, nine in ten", talk["ninth"] <= 2.0)]
    print()
    for what, held in bars:
        print(("held    " if held else "MISSED  ") + what)
    return print("HELD" if all(held for _, held in bars) else "MISSED")


def count():
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for route in ("TALK", "OUR"):
            # A first line by itself: refused, nothing more is asked of either.
            first = one(route, pool, LINES[0])
            if first["got"] is None:
                return print(f"Ended: the first line to {'the talk' if route == 'TALK' else 'today'}'s model had no answer ({first['why']})")
        talk, ours = pool.map(all_of, ("TALK", "OUR"))
    judge(numbers(talk), numbers(ours))
    print()
    for a, b in zip(talk, ours):
        if a["got"] != RIGHT[a["kind"]] or b["got"] != RIGHT[b["kind"]]:
            print(json.dumps({"kind": a["kind"], "words": a["words"], "the talk's": a["got"], "today's": b["got"]}, ensure_ascii=False))
    return None


class StandIn(http.server.BaseHTTPRequestHandler):
    """Knows the lines. By its path it is right, deaf to who wants none, quick with a no, slow, or refuses."""

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        text = body["messages"][0]["content"]
        assert body["stream"] and "{" not in text and body["max_tokens"] == 4_100
        line = next(line for line in LINES if all(filled("{" + name + "}", line) in text for name in ("about", "heard", "unheard", "words")))
        if self.path == "/refused":
            return self.send_error(500)
        wanted = "yes" if line["kind"] != "none" or self.path == "/deaf" else "no"
        if text.endswith(SAYS_FIRST):
            said = "They " + line["kind"] + ".\n" + ("no" if self.path == "/hasty" else wanted)
        else:
            time.sleep(0.02 if self.path == "/slow" else 0)
            said = wanted if text.endswith(ONE_WORD) else {"listen": "nothing", "again": "Again."}.get(line["kind"], "first")
        self.send_response(200)
        self.end_headers()
        for piece in ("", said[:2], said[2:]):
            self.wfile.write(f"data: {json.dumps({'choices': [{'delta': {'content': piece}}]})}\n\n".encode())
        return self.wfile.write(b"data: [DONE]\n\n")

    def log_message(self, *_):
        pass


def test():
    assert collections.Counter(line["kind"] for line in LINES) == {"none": 44, "listen": 38, "first": 38, "again": 12}
    assert WANTED.endswith(ONE_WORD) and " ".join(SAYS_FIRST.split()) in " ".join((MIND / "rest.rs").read_text().replace("\\\n", "").split())
    assert [word_behind(text) for text in ("They laugh.\nyes", "They laugh.\n\n**No**.", "yes", "")] == ["yes", "no", "yes", ""]
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), StandIn)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    for talk, ours, ends, missed in (("right", "right", "HELD", []), ("right", "deaf", "HELD", []), ("deaf", "right", "MISSED", ["wants none: none"]), ("hasty", "right", "MISSED", ["a quick no to who wants it"]), ("refused", "right", "Ended", []),
                                     ("right", "refused", "Ended", [])):
        for route, way in (("TALK", talk), ("OUR", ours)):
            os.environ |= {f"{route}_URL": f"http://127.0.0.1:{server.server_port}/{way}", f"{route}_KEY": "a-key", f"{route}_MODEL": "a-model"}
        with contextlib.redirect_stdout(io.StringIO()) as shown:
            count()
        said = shown.getvalue()
        assert re.search(rf"^{ends}", said, re.M) and [row[8:] for row in said.splitlines() if row.startswith("MISSED  ")] == missed, (talk, ours, said[:900])
        assert "a-key" not in said and "a-model" not in said and "127.0.0.1" not in said
    slow = numbers([{**line, "got": RIGHT[line["kind"]], "quick": "yes", "took": 3.0, "quickly": 0.3} for line in LINES])
    with contextlib.redirect_stdout(io.StringIO()) as shown:
        judge(slow, slow)
    assert shown.getvalue().count("MISSED  the word within") == 2
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else count()
