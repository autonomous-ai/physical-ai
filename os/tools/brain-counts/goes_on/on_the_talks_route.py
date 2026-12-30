#!/usr/bin/env python3
"""Does the line go on with the one before it: is the talk's own model as right at it as the one that is asked today, and how soon?

    URL=… KEY=… MODEL=… [EXTRA='{"thinking": {"type": "disabled"}}'] on_the_talks_route.py        256 one-word questions, three at a time
    on_the_talks_route.py test                                                                    against a stand-in, no model

An answer or a call waits for this question (`goes_on` in `mind/src/for_me.rs`), and it stands in the queue of the thinking's model: 30 Dec,
`among-30`, 0.7 s to the first letter in the middle and 4.6 s nine in ten. By the PM's sentence (#13196, 8210338391) it goes to the talk's
route, but only counted there first. The question is the program's file, to the letter (`goes_on_joined.md`, checked by the test against
`mind/src/goes_on.md`); the lines are those of `goes_on.py`, all invented, the new ones and the first ones, each twice. The body is the
program's: two messages, streamed, temperature 0. The word counts as soon as it is there, as in the program.

URL is the whole address of the chat, KEY and MODEL the route's, EXTRA what that route is sent beside (its thinking off). None is printed.
Asked at 0, as the judge asks it, and not at the 0.3 of a reply. Python 3.12 or newer, as `goes_on.py`.

Bars, set before any call. The model of today had 40 of 40 and 0 of 80 on the new lines:
 - `rest`: a yes in 39 of 40 of the new lines, and in 76 of 80 of all
 - `neighbour`: a yes in at most 1 of 80 of the new lines, and in at most 3 of 160 of all
 - the word within 0.6 s in nine of ten
More than one call in twenty without an answer, and there is no verdict."""
import concurrent.futures
import http.server
import json
import os
import pathlib
import re
import sys
import threading
import time
import urllib.request

HERE = pathlib.Path(__file__).parent
sys.path.insert(0, str(HERE))
import goes_on  # noqa: E402

QUESTION = (HERE / "goes_on_joined.md").read_text(encoding="utf-8").rstrip()
AT_ONCE = 3
WITHIN_S = 15


def lines():
    for new, kinds in ((True, goes_on.NEW), (False, goes_on.KINDS)):
        for kind, some in kinds.items():
            for first, then in some:
                yield new, kind, first, then


def in_one_go(first, then):
    """As the program joins them: only a word "I" of its own keeps its capital ("I'll" too)."""
    first, then = (words.lstrip().rstrip(" .?!") for words in (first, then))
    return f"{first} {then if re.match(r'I(?![^\W_])', then) else then[:1].lower() + then[1:]}"


def body(first, then):
    said = f'First: "{first}"\nRight behind it: "{then}"\nIn one go: "{in_one_go(first, then)}"'
    told = [{"role": "system", "content": QUESTION}, {"role": "user", "content": said}]
    extra = json.loads(os.environ.get("EXTRA") or "{}")
    return {**extra, "model": os.environ["MODEL"], "messages": told, "stream": True, "temperature": 0, "max_tokens": 4100}


def ask(one):
    """Its first whole word, yes or no, and when that was there; or why there is none."""
    new, kind, first, then = one
    head = {"Content-Type": "application/json", "User-Agent": "goes-on-count", "Authorization": f"Bearer {os.environ['KEY']}"}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body(first, then)).encode(), head)
    began, text = time.monotonic(), ""
    try:
        with urllib.request.urlopen(request, timeout=WITHIN_S) as reply:
            for line in reply:
                line = line.decode("utf-8", "replace").strip()
                if not line.startswith("data:") or line == "data: [DONE]":
                    continue
                for choice in json.loads(line[5:]).get("choices") or []:
                    text += (choice.get("delta") or {}).get("content") or ""
                word = re.match(r"\W*(yes|no)\b", text, re.I)
                if word:
                    return new, kind, first, then, word[1].lower(), time.monotonic() - began
    except (OSError, ValueError) as error:
        return new, kind, first, then, None, type(error).__name__ + str(getattr(error, "code", ""))
    return new, kind, first, then, "another word", time.monotonic() - began


def count():
    every = [one for one in lines() for _ in range(2)]
    # Each line's two asks stand half the run apart.
    every = every[::2] + every[1::2]
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as pool:
        rows = list(pool.map(ask, every))
    print("| lines | kind | asked | yes | no | neither | no answer |\n|---|---|---:|---:|---:|---:|---:|")
    yes = {}
    for new in (True, False):
        for kind in goes_on.NEW if new else goes_on.KINDS:
            words = [row[4] for row in rows if (row[0], row[1]) == (new, kind)]
            yes[new, kind] = words.count("yes")
            tell = [len(words), words.count("yes"), words.count("no"), words.count("another word"), words.count(None)]
            print(f"| {'new' if new else 'first'} | {kind} | " + " | ".join(map(str, tell)) + " |")
    took = sorted(row[5] for row in rows if row[4])
    lost = [row for row in rows if row[4] is None]
    if lost:
        print(f"\nNo answer {len(lost)} times: {sorted({row[5] for row in lost})}")
    if len(lost) * 20 > len(rows):
        return print("NO VERDICT: too many without an answer")
    ninth = took[len(took) * 9 // 10]
    print(f"\nThe word there: {took[len(took) // 2]:.2f} s in the middle, {ninth:.2f} nine in ten, {took[-1]:.2f} the longest\n")
    rest, all_rest = yes[True, "rest"], yes[True, "rest"] + yes[False, "rest"]
    other, all_other = yes[True, "neighbour"], yes[True, "neighbour"] + yes[False, "neighbour"]
    bars = [(f"rest, new lines: {rest} of 40, 39 wanted", rest >= 39), (f"rest, all: {all_rest} of 80, 76 wanted", all_rest >= 76),
            (f"neighbour, new lines: {other} of 80, 1 allowed", other <= 1), (f"neighbour, all: {all_other} of 160, 3 allowed", all_other <= 3),
            (f"the word within 0.6 s: nine in ten in {ninth:.2f} s", ninth <= 0.6)]
    for told, held in bars:
        print(("held    " if held else "MISSED  ") + told)
    for wants, kind in (("yes", "rest"), ("no", "neighbour")):
        wrong = {}
        for row in rows:
            if row[1] == kind and row[4] not in (wants, None):
                wrong[row[2], row[3]] = wrong.get((row[2], row[3]), 0) + 1
        for (first, then), times in wrong.items():
            print(f"{kind}, wrong {times} of 2: {first} | {then}")
    print("HELD" if all(held for _, held in bars) else "MISSED")
    return None


class StandIn(http.server.BaseHTTPRequestHandler):
    """Knows the rests; `says` turns some of its answers round."""
    says, seen = "right", []

    def do_POST(self):
        told = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.seen.append(told)
        user = told["messages"][1]["content"]
        rest = any(f'"{first}"\nRight behind it: "{then}"' in user for _, kind, first, then in lines() if kind == "rest")
        if self.says == "refused":
            return self.send_error(500)
        word = "Yes" if rest or self.says == "all yes" else "No"
        self.send_response(200)
        self.end_headers()
        for piece in ("", word[:1], word[1:] + "."):
            self.wfile.write(f"data: {json.dumps({'choices': [{'delta': {'content': piece}}]})}\n\n".encode())
        self.wfile.write(b"data: [DONE]\n\n")
        return None

    def log_message(self, *_):
        pass


def test():
    import contextlib
    import io
    shipped = HERE.parents[3] / "os/crates/mind/src/goes_on.md"
    assert not shipped.exists() or shipped.read_text(encoding="utf-8").rstrip() == QUESTION, "the program asks it otherwise by now"
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), StandIn)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    os.environ.update(URL=f"http://127.0.0.1:{server.server_port}/", KEY="k", MODEL="m", EXTRA='{"thinking": {"type": "disabled"}}')
    for says, ends in (("right", "HELD"), ("all yes", "MISSED"), ("refused", "NO VERDICT: too many without an answer")):
        StandIn.says, out = says, io.StringIO()
        with contextlib.redirect_stdout(out):
            count()
        assert out.getvalue().strip().split("\n")[-1] == ends, out.getvalue()
        assert os.environ["URL"] not in out.getvalue()
    one = StandIn.seen[0]
    assert in_one_go("Is it?", "I'll go.") == "Is it I'll go" and in_one_go("Is it.", "In May?") == "Is it in May"
    assert one["thinking"] == {"type": "disabled"} and one["stream"] and one["temperature"] == 0
    assert len(StandIn.seen) == 3 * 256, len(StandIn.seen)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["test"] else count()
