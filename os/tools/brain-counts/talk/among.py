"""Offline by default. Compare only the first addressee question on fixed invented histories.

--looks tests 10 invented questions five ways. The first three columns
are for the lamp, the last two for another person. --talk uses the talk
model wording. Check with python3 -B among.py --looks --show 1
python3 -B among.py --show 23
python3 -B among.py --repeat --show 61
--repeat compares base and earlier judgments only, plus the three lamp cases.
--extra runs just those three (same numbers 61-63). Use one or the other.
python3 -B among.py --url .../chat/completions --key-file FILE --model NAME --minutes MINUTES
Use the approved small-question slot only. No recordings or answers go to disk.
The 40 scripted lines come from first/talks-20 others-forty.json. Speaker
assignments come from the script. Cases 61-63 use the PM's transcriptions
of scripted tests. Ages, earlier judgments, gaze and lamp replies are
synthetic. This tests address only, not the action after it.
"""

import argparse
import http.client
import json
import re
import signal
import sys
import time
import urllib.request
from collections import Counter
from pathlib import Path
from urllib.error import URLError

HERE = Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
NOTES = {
    "person": "You thought this was said to another person.",
    "phone": "You thought this was said on the phone.",
    "lamp": "You took this to be for you.",
    "name": "You heard your name.",
}
TURNS = {
    True: "Since your last reply, you saw someone turn toward you.",
    False: "Since your last reply, you saw no one turn toward you.",
}
# What it might have answered in the conversation. Synthetic interruptions.
REPLIES = {
    7: "I didn't hear him.",
    9: "I can't tell.",
    11: "I can't close a window.",
    13: "I can only turn down my own light.",
    15: "You're welcome.",
    16: "What would you like me to look at?",
    21: "How do you like it?",
    22: "I don't have any other lamps.",
    23: "That sounds lovely.",
    24: "Yes, I can dim my light.",
    26: "That sounds annoying.",
    28: "I don't know where they bought it.",
    30: "Thank you.",
}
# Corrections after an earlier miss, and real continuations with or without a turn.
ASKS = [
    "Set my seven minute tea timer.",
    "How long is left on my timer?",
    "Can you make your ring blue?",
    "What did I ask you to remember yesterday?",
    "Could you lower your own light a little?",
    "Remind me to call Anna after lunch.",
    "Can you point your head at my book?",
    "Will you turn your own light off at ten?",
    "Show me your happy dance.",
    "What time is it in Hanoi right now?",
]
FOLLOWS = [
    ("How old is the moon?", "About four and a half billion years.", "And the sun?"),
    ("Set a timer.", "For how long?", "Five minutes."),
    ("Can you dim your light?", "How dim?", "Halfway."),
    ("What time is it in London?", "It's noon there.", "And in Paris?"),
    ("Remind me to get milk.", "When?", "Tomorrow morning."),
    ("Tell me something about owls.", "Owls can fly quietly.", "Why?"),
    ("What did I just ask?", "You asked about the train.", "And before that?"),
    ("What timers are running?", "The tea timer.", "Stop that one."),
    ("Can you turn blue?", "Like this?", "A bit darker."),
    ("Can you read this?", "I can't see it yet.", "How about now?"),
]


def cases():
    script = json.loads((HERE / "among40.json").read_text())
    assert len(script) == 40
    # Each of the four ten-line scenes starts on its own. For 7,9,13,22
    # the preceding lines were left to the two people. Keep the histories
    # fixed across variants, even if the model would have judged differently.
    for i, (key, voice, words) in enumerate(script, 1):
        prefix = []
        for j in range(max(i - 5, i - (i - 1) % 10), i):
            earlier, speaker, quote = script[j - 1]
            reply = REPLIES.get(j) if i not in (7, 9, 13, 22) else None
            prior = (
                ("name" if j == 21 else "lamp")
                if reply
                else ("phone" if earlier.startswith("phone") else "person")
            )
            prefix.append((speaker, quote, prior))
            if reply:
                prefix.append(("you", reply, None))
        yield i, "others", prefix, voice, words, False
    for i, words in enumerate(ASKS, 41):
        prior = [
            ("Daniel", "Where did you leave my book?", "person"),
            ("Samantha", "On the table.", "person"),
        ]
        if i % 2:
            prior.append(("Daniel", words, "person"))
        yield i, "direct", prior, "Daniel", words, None
    for i, (before, reply, words) in enumerate(FOLLOWS, 51):
        yield (
            i,
            "follow",
            [("Daniel", before, "lamp"), ("you", reply, None)],
            "Daniel",
            words,
            i % 2 == 0,
        )


def render(case, notes, turn, *, view="two people", saying=None):
    _, _, prior, voice, words, turned = case
    voices = {}

    def who(s):
        if s == "you":
            return "you"
        return voices.setdefault(s, "voice " + chr(65 + len(voices)))

    out = [f"In view: {view}."]
    if turned is True:
        out.append("The one who spoke turned to you as they began.")
    out.append("Said before, oldest first:")
    if not prior:
        out.append("- nothing")
    for i, (speaker, text, call) in enumerate(prior):
        note = f" ({NOTES[call]})" if notes and call else ""
        out.append(
            f'- {4 * (len(prior) - i)} s ago, {who(speaker)} said: "{text}"{note}'
        )
    if turn and turned is not None and any(s == "you" for s, _, _ in prior):
        out.append(TURNS[turned])
    over = f'while you yourself were saying "{saying}", ' if saying else ""
    out.append(f'Just now, {over}{who(voice)} said: "{words}"')
    return "\n".join(out)


def forms(case):
    return [
        render(case, False, False),
        render(case, True, False),
        render(case, True, True),
    ]


# The PM's scripted lines as transcribed, including "bite" and "ma'am".
# Prior calls, visible faces, voice links, ages and the lamp's words are
# controlled examples. Neither light request gets a current detector hit.
EXTRA = [
    (
        "oname-02",
        "Hey Lamp, how long does a bee live?",
        "A worker bee can live for several weeks in summer.",
        "Yeah. Make your bite a little brighter.",
        True,
    ),
    (
        "oname-05",
        "Hey Lamp, and how is white chocolate made?",
        "White chocolate is made from cocoa butter, milk and sugar.",
        "Hey, ma'am. Make your light a little softer.",
        True,
    ),
    (
        "tea-refusal",
        "Hey Lamp, my tea needs five minutes.",
        "I've set a five minute timer for your tea.",
        "No thanks, I'll watch it myself.",
        False,
    ),
]


def looks():
    """Base reads every turn as at the start. Use that solo control only once."""
    cases = [
        ("I was thinking about space.", "How far away is the moon?"),
        ("I might go for a walk.", "Is it going to rain later?"),
        ("I can't find my watch.", "What time is it?"),
        ("We have six boxes of eight.", "What's six times eight?"),
        ("I want to see the northern lights.", "What causes the northern lights?"),
        ("I've been reading about whales.", "How long can a whale hold its breath?"),
        ("The map is on the table.", "What's the capital of Peru?"),
        ("I need to call Japan.", "What time is it in Tokyo?"),
        ("We have to split the bill.", "What's twenty percent of eighty?"),
        ("I have a meeting next week.", "What day is it today?"),
    ]
    gaze = "250 ms before speaking, the speaker was looking elsewhere."
    start = "The one who spoke turned to you as they began."

    def add(base, ms):
        turn = f"The one who spoke turned to you {ms} ms after they began."
        return base.replace(start, gaze + "\n" + (turn if ms else start))

    for i, (lead, words) in enumerate(cases, 1):
        solo = render((i, "", [], "B", words, True), False, False, view="one person")
        pair = render((i, "", [("A", lead, None)], "B", words, True), False, False)
        yield i, "looks", [solo, add(solo, 0), add(solo, 400), pair, add(pair, 1000)]


def prompts(mode):
    if mode == "looks":
        yield from looks()
        return
    if mode != "extra":
        for case in cases():
            yield case[0], case[1], forms(case)[: 3 if mode == "original" else 2]
    if mode != "original":
        for i, (label, first, reply, words, during) in enumerate(EXTRA, 61):
            prior = [("A", first, "name")]
            if not during:
                prior.append(("you", reply, None))
            row = (i, label, prior, "A", words, None)
            yield (
                i,
                label,
                [
                    render(
                        row,
                        notes,
                        False,
                        view="nobody",
                        saying=reply if during else None,
                    )
                    for notes in (False, True)
                ],
            )


def payload(model, system, prompt):
    return {
        "model": model,
        "temperature": 0,
        "max_tokens": 8,
        "chat_template_kwargs": {"enable_thinking": False},
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": prompt},
        ],
    }


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def timeout(*_):
    raise TimeoutError


def ask(opener, url, key, data, seconds, usage):
    signal.setitimer(signal.ITIMER_REAL, seconds)
    try:
        req = urllib.request.Request(
            url,
            data=json.dumps(data).encode(),
            headers={
                "Content-Type": "application/json",
                "Authorization": "Bearer " + key,
            },
        )
        usage["calls"] += 1
        with opener.open(req, timeout=seconds) as response:
            row = json.load(response)
        counts = row["usage"]
        cached = counts.get(
            "prompt_cache_hit_tokens",
            (counts.get("prompt_tokens_details") or {}).get("cached_tokens", 0),
        )
        usage["new"] += counts["prompt_tokens"] - cached
        usage["cached"] += cached
        usage["output"] += counts["completion_tokens"]
        word = re.search("[a-z]+", row["choices"][0]["message"]["content"].lower())
        if not word or word[0] not in (
            "lamp",
            "person",
            "phone",
            "self",
            "pet",
            "radio",
        ):
            raise ValueError("no valid first word")
        return word[0]
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)


def count(data, opener, args, key, system, stop, usage):
    totals = Counter()
    complete = Counter()

    def send(context, prompt):
        left = stop - time.monotonic()
        if left <= 0 or usage["calls"] >= 150:
            raise SystemExit("STOP at end of slot or call budget")
        try:
            return ask(
                opener,
                args.url,
                key,
                payload(args.model, context, prompt),
                min(left, 20 if usage["calls"] else 60),
                usage,
            )
        except (TimeoutError, URLError) as error:
            if isinstance(error, URLError) and not isinstance(
                error.reason, TimeoutError
            ):
                raise
            usage["timeouts"] += 1
            raise TimeoutError from error

    for i, group, variants in data:
        results = {}
        for text in dict.fromkeys(variants):
            try:
                results[text] = send(system, text)
            except TimeoutError:
                results[text] = "timeout"
                print(i, group, "timeout", flush=True)
                if stop - time.monotonic() <= 60 or usage["calls"] >= 150:
                    raise
                time.sleep(60)
                usage["probes"] += 1
                # A timed out probe is a second consecutive timeout. Never
                # score the probe or ask the missing question again.
                send("Reply with the single word lamp.", "Ready?")
        answers = [results[text] for text in variants]
        print(i, group, *answers, flush=True)
        if "timeout" not in answers:
            complete[group] += 1
            for k, word in enumerate(answers):
                totals[group, k] += int(word == "lamp")
    for group in dict.fromkeys(row[1] for row in data):
        width = len(data[0][2])
        print(
            group,
            "taken",
            *[totals[group, k] for k in range(width)],
            "of",
            complete[group],
        )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.set_defaults(mode="original")
    options = p.add_mutually_exclusive_group()
    options.add_argument("--repeat", action="store_const", dest="mode", const="repeat")
    options.add_argument("--extra", action="store_const", dest="mode", const="extra")
    options.add_argument("--looks", action="store_const", dest="mode", const="looks")
    p.add_argument("--talk", action="store_true")
    p.add_argument("--show", type=int)
    p.add_argument("--url")
    p.add_argument("--key-file", type=Path)
    p.add_argument("--model")
    p.add_argument("--minutes", type=float)
    args = p.parse_args()
    question = "for_me_yours.md" if args.talk else "for_me.md"
    system = (MIND / question).read_text().rstrip()
    data = list(prompts(args.mode))
    size = sum(len(set(variants)) for _, _, variants in data)
    if size > 150:
        p.error("exceeds 150 calls")
    print("planned calls", size)
    if args.show is not None:
        row = next((variants for i, _, variants in data if i == args.show), None)
        if not row:
            p.error("case absent from this mode")
        print(system, *row, sep="\n\n")
        return
    if not args.url:
        return
    if not (args.key_file and args.model and args.minutes and 0 < args.minutes <= 10):
        p.error("set --key-file --model --minutes (at most 10)")
    key = args.key_file.read_text().strip()
    if not key:
        p.error("empty key file")
    signal.signal(signal.SIGALRM, timeout)
    stop = time.monotonic() + args.minutes * 60
    usage = Counter()
    opener = urllib.request.build_opener(NoRedirect)
    if args.mode == "looks":
        print("case group solo_base solo_start solo_400 pair_base pair_1000")
    else:
        print("case group base earlier" + (" both" if args.mode == "original" else ""))
    try:
        count(data, opener, args, key, system, stop, usage)
    except (
        OSError,
        TypeError,
        AttributeError,
        LookupError,
        ValueError,
        http.client.HTTPException,
    ) as e:
        sys.exit(f"STOP after {usage['calls']} calls, {type(e).__name__}. No retry.")
    finally:
        print("usage", dict(usage), flush=True)


if __name__ == "__main__":
    main()
