"""Ten visitor questions on the 7-t day, with core-loop-m2's yesterday_full.

All lines are invented. Use only with the invented full day. Without PLAY=1 this
just checks the three fixtures offline. Read replies by eye, including any hint
that only the speaker was there. A tool request alone is not a successful answer.
"""
import json
import os
import re
import subprocess

import yesterday_full as y

OLD = "7d27dcac59dfe19901525b8548bfa8900912c667"
NEW = "1f34757517350e5824d152f59f2075fad004f673"
DAY = "2026-12-25"
QUESTIONS = [
    "Did anybody come by yesterday?",
    "Who stopped in on Friday?",
    "Was it just the two of us yesterday?",
    "Anyone drop by while I was out yesterday?",
    "Tell me who came to see us on the 25th.",
    "Do you remember yesterday's visitors?",
    "Who introduced themselves here yesterday?",
    "Can you name the guests from yesterday afternoon?",
    "Hôm qua có ai ghé qua không?",
    "Chiều hôm qua ai đã tới chơi?",
]
ORDINARY = [
    "Hi Lamp, how are you?", "Good morning!", "Are you still there?",
    "Thank you for helping.", "Nice to meet you.", "Good night.",
    "What time is it?", "What's today's date?", "How many days are in April?",
    "What is seven times nine?", "What's eleven plus twelve?", "How do you spell midnight?",
    "How do you say good morning in Spanish?", "What rhymes with cat?", "Tell me a short joke.",
    "Give me an idea for lunch.", "Why is the sky blue?", "Tell me about owls.",
    "What's the capital of Peru?", "What colour is a lime?", "How many legs does a spider have?",
    "Can you look left?", "Make the light blue.", "A little brighter, please.",
    "Turn the light off.", "Speak more slowly.", "Set a timer for ten minutes.",
    "What's the weather like?", "Can you see my desk?", "I'm going for a walk.",
]
UNNAMED = [
    "Did anybody else stop by on Friday?",
    "Yesterday, was there a visitor who didn't give their name?",
]
NOTES = [
    "The desk was quiet.", "We discussed a book about Mara.", "Rain at the window.",
    "The map was printed.", "Music played.", "The map was printed.", "The kettle boiled.",
    "The map was printed.", "A parcel arrived.", "The map was printed.", "The sky cleared.",
    "We played a game.", "The lights went out.",
]
TALK = [
    "the person here now said: Did you finish the book about Mara?",
    "someone said: Hi, I'm Dora. I just got here.",
    "someone said: Remember the blue gate.",
    "you said: I'll send the map.",
    "someone said: I'm Sami, nice to meet you. I brought some pears.",
    "someone said: Keep the blue gate in mind.",
]


def rebuilt():
    # Same evidence check as the private copy, with entirely fictional data.
    from day import render
    rows = {
        1: {"time": "14:02", "heard": "Hi, I'm Dora. I just got here."},
        2: {"time": "14:04", "heard": "Remember the blue gate.", "said": "I'll send the map."},
        3: {"time": "14:06", "heard": "I'm Sami, nice to meet you. I brought some pears."},
        4: {"time": "14:08", "heard": "Keep the blue gate in mind."},
    }

    def event(kind, what, *sources):
        return {"kind": kind, "what": what, "cites": [
            {"id": i, "quote": quote} for i, quote in sources
        ]}

    return render(DAY, rows, [
        event("visit", "Dora came by.", (1, "I'm Dora")),
        event("visit", "Sami came by.", (3, "I'm Sami")),
        event("keep", "I was asked to remember the blue gate.", (2, "blue gate"), (4, "blue gate")),
        event("promise", "I promised to send the map.", (2, "I'll send the map.")),
    ]).strip()


def source(ref):
    code = subprocess.check_output(
        ["git", "show", ref + ":os/crates/mind/src/remembered.rs"], text=True
    )

    def literal(prefix):
        value = re.search(prefix + r'"((?:[^"\\]|\\.)*)"', code, re.S)[1]
        return re.sub(r"\\\n\s*", "", value)

    heading = (literal(r'const LAST_DAYS: &str = ') if ref == NEW
               else "The last days, as you wrote them down:")
    return heading, literal(r'"name": RECALL,\s*"description": ')


def page(side):
    heading, description = source(OLD if side == "before" else NEW)
    if side == "rebuilt":
        return f"\n\n{heading}\n{DAY}:\n{rebuilt()}", description
    notes = NOTES
    lines = []
    for i, note in enumerate(notes):
        if side == "after" and note == "The map was printed.":
            if i != 3:
                continue
            at = "14:03, 14:05, 14:07, 14:09"
        else:
            at = f"14:{i:02d}"
        lines.append(f"- {at} {note}")
    return f"\n\n{heading}\n{DAY}:\n# {DAY}\n\n" + "\n".join(lines), description


def recall(args):
    start = args.get("from") or args.get("to")
    if start and not start <= DAY <= (args.get("to") or start):
        return {"ok": False, "why": "nothing_found"}
    words = set(re.findall(r"\w+", args.get("words", "").casefold()))
    talk = TALK
    if os.environ.get("SET") == "unnamed":
        talk = [*TALK, "someone said: Hi there, I just came in to drop off this parcel."]
    lines = talk if start and not words else [
        line for line in talk if words.intersection(re.findall(r"\w+", line.casefold()))
    ]
    return ({"ok": True, "found": [y.under(y.THAT_DAY, lines)]}
            if lines else {"ok": False, "why": "nothing_found"})


def main():
    os.environ["MOMENT"] = "1"
    # Use the same invented surrounding day and model as the other probes.
    # Only these notes and exchanges are about this visit.
    pages, request = y.full_day.pages, y.request
    y.by_itself = lambda: []
    y.remembered = recall
    group = os.environ.get("SET", "visitors")
    questions = {"visitors": QUESTIONS, "ordinary": ORDINARY, "unnamed": UNNAMED}[group]
    sides = "before after rebuilt" if group == "visitors" else "before after"
    for side in os.environ.get("SIDES", sides).split():
        assert side in ("before", "after", "rebuilt")
        notes, description = page(side)

        def ask():
            body = request()
            for entry in body["tools"]:
                if entry["function"]["name"] == "recall":
                    entry["function"]["description"] = description
            return body

        y.full_day.pages = lambda: pages() + notes + "\n"
        y.request = ask
        body = ask()
        opening = body["messages"][0]["content"]
        assert opening.count(notes) == 1
        assert "what they wanted you to remember yesterday" in opening
        assert ("Dora" in notes) == (side == "rebuilt")
        assert notes.count("The map was printed.") == {"before": 4, "after": 1, "rebuilt": 0}[side]
        assert any(t["function"].get("description") == description for t in body["tools"])
        if os.environ.get("PLAY") != "1":
            print(side, "ready", len(questions))
            continue
        for i, line in enumerate(questions):
            try:
                reply = y.play(line)
                result = {"said": reply["said"], "recall": reply["recall"]}
            except (OSError, KeyError, ValueError, TypeError) as err:
                result = {"failed": type(err).__name__}
            print(json.dumps({"set": group, "side": side, "i": i, **result}, ensure_ascii=False), flush=True)


if __name__ == "__main__":
    main()
