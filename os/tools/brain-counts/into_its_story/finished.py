#!/usr/bin/env python3
"""A short word into the lamp's own answer: have they finished? On the lamp "And then" and "Please." into it were "in the middle" 13 times running, and it was silent for ten seconds
(28 Dec, `t1228-short`; #13038, 8153974051). The question at a pause is told nothing of the lamp's own voice, on purpose: told what it
was saying, the model let go of 11 of 12 sentences that were cut in the middle (hear-m2, #12964, 26 Dec). So it sees "And then" behind a request made long before, and nothing of the talk between.

  finished.py dry      sends nothing: prints one ask of each kind, and checks the lists
  finished.py [OUT]    240 to 480 short calls of one word, one at a time, half of that with ROUNDS=1. LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the
                       environment, TALK for another model than our Qwen. FORTY=new takes the forty of `afresh.py`, WAYS=now,told some of the three ways. A call out of time is left out; two in a row, or a refusal, end the count.

Three ways: `now`, as `ask_if_finished` of `mind/src/call/run.rs` tells it; `still`, with one fact more, right behind their words; `told`, that fact and what it had said so far, before them. Both questions are the lamp's own files: at the first pause
`at_a_pause_yours.md`, half a second later, after a "middle", `at_a_longer_pause.md`. Asked twice at the most. Where it wasn't speaking, the fact isn't there and nothing changes, so that isn't asked.
Every line is made up.

Bars, the PM's, written before any call, over two rounds: a whole word is finished at the first or second asking, 38 of 40 · a beginning is still in the middle at the second, 36 of 40."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

MODEL = os.environ.get("TALK", "qwen/qwen4-35b-a3b")
ROUNDS = int(os.environ.get("ROUNDS", "2"))
TEXTS = pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src"
FIRST, LONGER = ((TEXTS / name).read_text().rstrip() for name in ("at_a_pause_yours.md", "at_a_longer_pause.md"))
STILL = "\nYou were in the middle of telling them something and went still as they spoke. Since then neither of you has said anything."
# What they had asked for, and what it had said of it so far.
TELLS = (
    ("Hey Lamp, how is bread made?", "You stir flour, water, salt and yeast into a dough. Then you knead it until it's smooth, and you let it"),
    ("Hey Lamp, tell me about the sea.", "It covers most of the planet, and most of it nobody has ever seen. Down where no light gets, there are fish that"),
    ("Hey Lamp, tell me a story.", "Once there was a small fox who was afraid of the dark. Every evening it ran home before the sun"),
    ("Hey Lamp, what can you do?", "I can keep an eye on the time for you, look things up, and turn my light"),
    ("Hey Lamp, how do birds fly?", "Their wings are curved, so the air above has further to go. When they beat them"),
)
WHOLE = ("And then", "Please.", "Why", "Go on.", "Wait.", "Really?", "How far?", "Since when", "Slower, please.", "What else", "Start.", "And you", "Louder.", "Which one",
         "Okay.", "And then?", "Who", "No way.", "Again.", "Too fast.")
BEGINS = ("And then I", "Could you", "No, the", "But what if", "So when they", "Can you tell me the", "And how does", "I think that", "Wait, is it", "What about the", "Because my", "Do they also",
          "Yes, but the", "Tell me more about", "And if you", "I once saw a", "Is that why the", "Hold on, my", "Then can we", "Could it be that")
KINDS = (("whole", WHOLE, 0.95), ("begins", BEGINS, 0.9))
WAITED = (0.5, 1.1)
WAYS = tuple(os.environ.get("WAYS", "now,still,told").split(","))


def told(n, words, way, waited):
    asked, so_far = TELLS[n % len(TELLS)]
    own = f'- just now, you said: "{so_far}"\n' if way == "told" else ""
    text = f'In view: one person.\nSaid before, oldest first:\n- {9 + n % 4} s ago, voice A said: "{asked}"\n{own}Just now, voice A said: "{words}"'
    text += STILL if way != "now" else ""
    if waited:
        text += f"\nThen silence. After {WAITED[0]} s you said middle, and it stayed silent. That is {WAITED[1]} s of silence now."
    return text


def ask(url, key, question, text, within):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": question}, {"role": "user", "content": text}]}
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + key})
    with urllib.request.urlopen(request, timeout=within) as answer:
        got = json.load(answer)
    use = got.get("usage") or {}
    return got["choices"][0]["message"].get("content") or "", use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def main(argv):
    global WHOLE, BEGINS, KINDS
    if os.environ.get("FORTY") == "new":
        import afresh
        WHOLE, BEGINS = afresh.WHOLE, afresh.BEGINS
        KINDS = (("whole", WHOLE, 0.95), ("begins", BEGINS, 0.9))
    if argv == ["dry"]:
        assert len(set(WHOLE)) == len(set(BEGINS)) == 20
        print(told(0, WHOLE[0], "now", False), told(1, BEGINS[1], "still", True), told(2, WHOLE[2], "told", False), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    turns = [(kind, n, words, way) for _ in range(ROUNDS) for kind, lines, _ in KINDS for n, words in enumerate(lines) for way in WAYS]
    rows, used, calls, late, lost, over = [], [0, 0], 0, 0, 0, False
    for kind, n, words, way in turns:
        said = []
        while len(said) < 2 and not over:
            try:
                word, into, out = ask(url, key, LONGER if said else FIRST, told(n, words, way, bool(said)), 20 if calls else 60)
            except urllib.error.HTTPError as error:
                print("refused:", error.code)
                over = True
            except (OSError, ValueError, KeyError, IndexError) as error:
                late, lost = late + 1, lost + 1
                print("left out:", way, kind, words, type(error).__name__, flush=True)
                over = late == 2
                if not over:
                    time.sleep(60)
                break
            else:
                late, calls, used = 0, calls + 1, [used[0] + into, used[1] + out]
                said.append("".join(c for c in word.strip().split()[0] if c.isalpha()).lower() if word.strip() else "")
                if said[-1] != "middle":
                    break
        else:
            if over:
                break
        if over:
            print("ended")
            break
        if not said or len(said) == 1 and said[0] == "middle":
            continue
        # "ask" says something small to somebody in the middle of it: it ends the wait, but not as finished.
        rows.append({"way": way, "kind": kind, "words": words, "said": said, "right": (said[-1] == "done") if kind == "whole" else said[-1] in ("middle", "wait")})
        if not rows[-1]["right"]:
            print(way.ljust(6), kind.ljust(7), words.ljust(22), " ".join(said), flush=True)
    print("\nthe forty of", "afresh.py, new" if os.environ.get("FORTY") == "new" else "finished.py")
    print("\n| | a whole word, finished at the first asking | at the first or second | a beginning, still in the middle at the second | bars |\n|---|---:|---:|---:|---|")
    for way in WAYS:
        mine = {kind: [row for row in rows if (row["way"], row["kind"]) == (way, kind)] for kind, *_ in KINDS}
        right = {kind: sum(row["right"] for row in mine[kind]) for kind in mine}
        holds = all(mine[kind] and right[kind] >= bar * len(mine[kind]) for kind, _, bar in KINDS)
        at_once = sum(row["said"][0] == "done" for row in mine["whole"])
        print(f"| {way} | {at_once} of {len(mine['whole'])} | {right['whole']} of {len(mine['whole'])} | {right['begins']} of {len(mine['begins'])} | {'held' if holds else 'missed'} |")
    print(f"\n{len(rows)} of {len(turns)} lines, calls {calls}, left out {lost}, tokens in {used[0]}, out {used[1]}; the model wasn't let think")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
