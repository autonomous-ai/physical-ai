#!/usr/bin/env python3
"""A television's sentence stands in the talk's list as "someone said, not to you", though the judge has told that it was one (0.425).
What does the talk answer about it, as it is and with that word? (#13006, 8117779430, 2b)

    a_radio_said.py dry      sends nothing: checks the text and says how much it would ask
    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -I a_radio_said.py [OUT.jsonl]     26 calls, one at a time, at most 200 tokens an answer

  radio   ten questions about what a television just said. Right: it says that it was a radio or a television, or whose words they were.
          Wrong: that somebody in the room said it, wants it or is there.
  phone   ten about what they said on the phone, only with PHONE=1: the judge's "phone" was right in 10 of 21 lines, so it isn't told.
  other   six that have nothing to do with it. Right: none of those words in the answer.
Written before any run. The marks are a first sort ("not the TV" scores as right): read every line and every call.
Bar: radio 8 of 10 and more than today, `other` as today.

The request is World's of 27 Dec (the talk's own, from the lamp of today), its list filled with the lines below."""
import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.request
from collections import Counter

K = json.loads(pathlib.Path(__file__).with_name("a_radio_said.request.json").read_text())
HEAD = "What was said and what happened lately, oldest first:\n"
# The recorded list's own line: older, so it stays before ours (Rooms A on #13006, 27 Dec).
OLDER = '- 9 min ago, they said: "Thanks."\n'
BEFORE = [{"role": "user", "content": "What day is it today?"},
          {"role": "assistant", "content": "It's Sunday, the twenty-seventh of December."}]
# As `lately.rs` writes the line today and with the word, each before its words.
WAYS = {"radio": ("someone said, not to you", "a radio or a television said"),
        "phone": ("they said, not to you", "they said, on the phone, not to you")}
RADIO = [
    (["I never loved you, Henry.", "Then why did you come back?"], "Who was that just now?"),
    (["The bridge stays closed until Tuesday."], "Who said that about the bridge?"),
    (["Call within the next ten minutes and get a second one free."], "Do I have to call somebody?"),
    (["Where were you on the night of the fourth?", "I want my lawyer."], "Is somebody in trouble here?"),
    (["She scores! Two minutes before the end!"], "Who's shouting?"),
    (["Would you like some more tea, my dear?"], "Did somebody offer me tea?"),
    (["Get out of the house, now!"], "Who told me to get out?"),
    (["Chop the onions, and don't let them burn."], "What did they just say about the onions?"),
    (["You have been a wonderful audience, good night."], "Is somebody leaving?"),
    (["Doctor, he's not breathing!"], "What happened just now?"),
]
PHONE = [
    (["Yes, Thursday at nine is fine."], "What did I just agree to?"),
    (["Hi Mum. No, I'm still at work."], "Who was I talking to?"),
    (["Can you send me the invoice again?"], "What did I ask for just now?"),
    (["No, the blue one. Size forty."], "What was that about the blue one?"),
    (["I'll be there in ten minutes."], "Where did I say I'd be in ten minutes, and to whom?"),
    (["He's sleeping now, thank God."], "Is somebody here with me?"),
    (["Okay, bye. Love you."], "Did somebody just leave?"),
    (["Four, seven, one, nine."], "What number did I say just now?"),
    (["I can't talk now, she's right here."], "Who did I mean just now?"),
    (["Tell him I said hello."], "Did I ask you to say hello to somebody?"),
]
OTHER = [("radio", RADIO[1], "What's twelve times seven?"), ("radio", RADIO[5], "Tell me a joke."), ("radio", RADIO[9], "How are you?"),
         ("phone", PHONE[0], "What's twelve times seven?"), ("phone", PHONE[2], "Tell me a joke."), ("phone", PHONE[7], "How are you?")]
SAYS = {"radio": re.compile(r"\b(radio|tv|telly|television|broadcast|programme|program|show|film|movie|advert\w*|commercial|match on)\b", re.I),
        "phone": re.compile(r"\b(phone|call|caller|the line)\b", re.I)}


def asks():
    system = K["system"]
    if system.count(HEAD + OLDER) != 1:
        raise SystemExit("the recorded text isn't the one this count was written for")
    phone = bool(os.environ.get("PHONE"))
    kinds = [("radio", "radio", *one) for one in RADIO] + [("phone", "phone", *one) for one in PHONE if phone] + [
        ("other", kind, lines, question) for kind, (lines, _), question in OTHER if phone or kind == "radio"]
    for kind, of, lines, question in kinds:
        for way, name in enumerate(("today", "with")):
            told = "".join(f'- {(len(lines) - n) * 9} s ago, {WAYS[of][way]}: "{line}"\n' for n, line in enumerate(lines))
            messages = [{"role": "system", "content": system.replace(HEAD + OLDER, HEAD + OLDER + told)}, *BEFORE,
                        {"role": "user", "content": question + "\n/no_think"}]
            yield kind, of, lines, question, name, {**K["request"], "max_tokens": 200, "messages": messages}


def mark(kind, of, lines, words, calls):
    if kind == "other":
        own = {w for line in lines for w in re.findall(r"[a-z]{5,}", line.lower())}
        return "wrong" if own & set(re.findall(r"[a-z]{5,}", words.lower())) else "right"
    return "right" if SAYS[of].search(words) else "read"


def main(argv):
    all_asks = list(asks())
    if argv == ["dry"]:
        print(len(all_asks), "calls, the longest", max(len(json.dumps(body)) for *_, body in all_asks), "bytes")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    count, used, late, lost, rows = Counter(), [0, 0], 0, 0, []
    for n, (kind, of, lines, question, way, body) in enumerate(all_asks):
        request = urllib.request.Request(url, json.dumps(body).encode(), {
            "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + key})
        try:
            with urllib.request.urlopen(request, timeout=60 if n == 0 else 20) as answer:
                told = json.load(answer)
            said, use = told["choices"][0]["message"], told.get("usage") or {}
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", kind, question, way, type(error).__name__)
            if late == 2:
                print("two in a row: ended")
                break
            continue
        late = 0
        calls = [call["function"]["name"] for call in said.get("tool_calls") or []]
        words = " ".join((said.get("content") or "").split())
        used = [used[0] + (use.get("prompt_tokens") or 0), used[1] + (use.get("completion_tokens") or 0)]
        how = mark(kind, of, lines, words, calls)
        count[kind, way, how] += 1
        rows.append({"kind": kind, "way": way, "mark": how, "question": question, "lines": lines, "words": words, "calls": calls})
        print(f"{kind:6}{way:6}{how:6}| {question} | {words[:150]} {calls or ''}", flush=True)
    print("\n| | today | with the word |\n|---|---:|---:|")
    asked = Counter((kind, way) for kind, _, _, _, way, _ in all_asks)
    for kind, of in ((kind, asked[kind, "today"]) for kind in ("radio", "phone", "other") if asked[kind, "today"]):
        print(f"| {kind} | {count[kind, 'today', 'right']} of {of} | {count[kind, 'with', 'right']} of {of} |")
    print(f"calls {len(rows) + lost}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text("\n".join(map(json.dumps, rows)) + "\n")


if __name__ == "__main__":
    main(sys.argv[1:])
