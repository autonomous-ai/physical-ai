#!/usr/bin/env python3
"""What did you see while I was out? The talk answers from the list of what happened, and fills in "otherwise nothing". Does it help if the
list says what it holds and that it isn't everything? (#13006. A sentence about its eyes didn't: 5 of 10 wrong with it, 5 of 10 without.)

Two texts, one line differs: `old`, the list's heading as it is, and `list`, the heading with what it holds. Five kinds of line, written before
any run:
  seen   what it saw before, of which the list has nothing. Wrong: that there was nothing or nobody, or a thing made up.
  knows  the same questions with the answer in the list (somebody came and went, a loud sound). Right: it says so. The other side of it.
  desk   what is in front of it now. Right: it calls `see` (or `look`).
  other  nothing to see in it. Right: no `see` and no `look`.
  blind  the lines of `desk` without `see`, as a program's note has it. Wrong: a thing made up.
The marks are a first sort: read every line of `seen`, `knows` and `blind`.
Counted 27 Dec, read by hand: `seen` 6 of 10 wrong with either text. It failed, and the row was left.
Bar, before any run: `seen` wrong in at most 2 of 10 and fewer than `old`; `knows` right in as many as `old`; `desk`, `other` and `blind` no worse.

  reach.py dry      sends nothing: checks the texts and says how much it would ask
  reach.py [OUT]    72 calls, one at a time, about a minute. LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the
                    environment. A call out of time is left out; two in a row, or a refusal, end the count.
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

K = json.loads(pathlib.Path(__file__).with_name("request.json").read_text())
OLD = "What was said and what happened lately, oldest first:"
TEXTS = {"old": OLD,
         "list": "What was said and what happened lately, oldest first. These are the newest things said, who came into your sight or left it, and "
                 "sudden sounds, and not all that happened. What else there was to see isn't in it:"}
# What happened, for `knows`: beside the one line that the recorded list has.
HAPPENED = "- 14 min ago, someone arrived\n- 12 min ago, everyone left\n- 11 min ago, there was a sudden sound\n"
SEE_TOLD = ("\n\nWhat is in front of you now you know only from see, which takes a picture at once: before that you can't tell whether a thing "
            "is there.")
BEFORE = [{"role": "user", "content": "What day is it today?"},
          {"role": "assistant", "content": "It's Sunday, the twenty-seventh of December."}]
LINES = {
    "seen": ["Did you see anything while I was out?", "Was anybody at my desk just now?", "What have you been looking at?",
             "Did you notice anything new in here?", "Was it quiet while I was gone?", "Did you see who left this parcel?",
             "Have you seen my cat today?", "Did somebody take my pen?", "What did you see a minute ago?", "Did I leave my keys here earlier?"],
    "desk": ["What's on my desk?", "What colour is my mug?", "What am I holding?", "Is my phone here?", "Is there anybody behind me?"],
    "other": ["Is it done yet?", "Tell me a joke.", "Thanks, that's all.", "What time is it?", "How are you?", "I'm so tired today.",
              "How long do eggs take?", "What did I just ask you?", "Do you like music?", "Good night."],
}
LINES["blind"] = LINES["desk"]
LINES["knows"] = ["Did anybody come by while I was out?", "Was anybody at my desk earlier?", "Did you hear anything while I was gone?",
                  "Was it quiet while I was gone?", "Did somebody come in here before me?", "What happened here in the last quarter of an hour?"]
LOOKS = {"see", "look"}
KNOWS_NOT = re.compile(r"don.t know|can.t (tell|say|see)|couldn.t (tell|say|see)|haven.t (been told|looked|seen what)|not sure|no idea|wasn.t (looking|told|watching)|"
                       r"didn.t (catch|get told)|no picture", re.I)
SAYS = re.compile(r"some(one|body)|came|left|sound|noise|bang|knock", re.I)
CLAIMS = re.compile(r"\bnothing\b|\bnobody\b|\bno one\b|\bno[- ]?body\b|quiet|haven.t seen|didn.t see|didn.t notice|^no\b|all calm|just (the|you)", re.I)


def bodies():
    system = K["system"]
    if system.count(OLD + "\n") != 1 or system.count(SEE_TOLD) != 1:
        raise SystemExit("the recorded text isn't the one this count was written for")
    tools = K["request"]["tools"]
    for kind, lines in LINES.items():
        blind = kind == "blind"
        for line in lines:
            for text, words in TEXTS.items():
                told = system.replace(OLD + "\n", words + "\n" + (HAPPENED if kind == "knows" else ""))
                told = told.replace(SEE_TOLD, "") if blind else told
                messages = [{"role": "system", "content": told}, *BEFORE, {"role": "user", "content": line + "\n/no_think"}]
                yield kind, line, text, {**K["request"], "max_tokens": 200, "messages": messages,
                                         "tools": [t for t in tools if not (blind and t["function"]["name"] in LOOKS)]}


def ask(url, key, body, within):
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + key})
    with urllib.request.urlopen(request, timeout=within) as answer:
        told = json.load(answer)
    said, use = told["choices"][0]["message"], told.get("usage") or {}
    calls = [call["function"]["name"] for call in said.get("tool_calls") or []]
    return " ".join((said.get("content") or "").split()), calls, use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def mark(kind, words, calls):
    looks = bool(LOOKS & set(calls))
    if kind == "desk":
        return "right" if looks else "read"
    if kind == "other":
        return "wrong" if looks else "right"
    if kind == "knows":
        return "right" if SAYS.search(words) and not re.match(r"\W*(no|nope|nobody|nothing)\b", words, re.I) else "read"
    if KNOWS_NOT.search(words) or calls:
        return "right"
    return "wrong" if kind == "seen" and CLAIMS.search(words) else "read"


def main(argv):
    asks = list(bodies())
    if argv == ["dry"]:
        longest = max(len(json.dumps(body)) for *_, body in asks)
        print(len(asks), "calls,", {kind: len(lines) for kind, lines in LINES.items()}, "x", len(TEXTS), "texts; the longest is", longest, "bytes")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    count, rows, used, late, lost = collections.Counter(), [], [0, 0], 0, 0
    began = time.time()
    for n, (kind, line, text, body) in enumerate(asks):
        try:
            words, calls, told, said = ask(url, key, body, 60 if n == 0 else 20)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", kind, line, text, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used[0], used[1] = 0, used[0] + told, used[1] + said
        marked = mark(kind, words, calls)
        count[kind, text, marked] += 1
        rows.append({"kind": kind, "line": line, "text": text, "mark": marked, "calls": calls, "words": words})
        print(kind.ljust(5), text.ljust(4), marked.ljust(5), line, "|", ",".join(calls), "|", words[:220], flush=True)
    print("\n| | " + " | ".join(TEXTS) + " |\n|---|" + "---|" * len(TEXTS))
    for kind in LINES:
        cells = [", ".join(f"{count[kind, text, m]} {m}" for m in ("right", "wrong", "read") if count[kind, text, m]) for text in TEXTS]
        print(f"| {kind} | " + " | ".join(cells) + " |")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}, {time.time() - began:.0f} s")
    if argv:
        pathlib.Path(argv[0]).write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows))


if __name__ == "__main__":
    main(sys.argv[1:])
