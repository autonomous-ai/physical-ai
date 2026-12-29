#!/usr/bin/env python3
"""It asks them something, and the rest of the story comes right behind its question. How often, and would the lamp's own questions keep the rest back?

    python3 -B asks_then.py --record DIR...                                                          DIR: a folder with the brain's `day.*.jsonl`, packed or plain. No model
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] python3 -B asks_then.py    80 short calls, one after the other
    python3 -B asks_then.py --test

Over a story somebody says something. The lamp answers "What should we call him?", and in the same breath tells the story to its end; "okay, go on" then gets "Go on where?" (the PM's evenings of 29 Dec, twice).
Whether they want the rest is asked beside the answer (`mind/src/rest.rs`), so nobody knows yet what that will say. After every answer `pai-mind` does ask what it now waits for from them (`waits_new.md`), but here
the rest is out by then. Asked before the rest, of the answer alone, it would be the missing fact, and no new question. The rest then stays, and `rest_later.md` is asked of it at their next line.

**--record** counts the answers told that a rest follows, those it was said behind, and how many of these had ended with a question mark. That mark is for this table alone and decides nothing on the lamp. It prints
clocks and counts, and no word. No bar: it says how much the mend is worth.

**The questions, bars set before the first run,** all made up, and asked as they stand in the crate:
- twenty answers that need theirs before anything can go on: it waits for something in 18
- twenty that need none, half of them asking something for company's sake ("Ready?"): it waits for nothing in 18
- their answer to each of the first twenty: the rest is wanted in 18
- something else said in its place: no rest in 19
All four: the mend is built. The first or the second missed: this question isn't the fact. The third missed: the rest would be lost behind the question, and nothing is built. A call without an answer is left out, with a
minute's wait; two in a row or a refusal end the run, and then no bar is held."""
import argparse
import datetime
import json
import os
import pathlib
import sys
import tempfile
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "with-me")]
import since_then  # noqa: E402
import with_me  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))
NEW = (HERE.parents[2] / "crates/mind/src/waits_new.md").read_text(encoding="utf-8").rstrip()
FOLLOWS = "it comes by itself right after your answer"
# What they said over it, what the lamp answered, and what they say to that. By fives over the first five of `since_then.ANSWERS`.
NEEDS = [
    (0, "Can the woman have a name?", "Oh, good idea. What should we call her?", "Marta."),
    (0, "Wait, make it scarier.", "Scarier, sure. Ghosts or wolves?", "Wolves!"),
    (0, "Can I be in the story too?", "Of course! Who do you want to be?", "The one who finds the shoe."),
    (0, "I don't like the river.", "Then let's move it. Where should she go in the evenings?", "To the forest."),
    (0, "Put an animal in it.", "Gladly. Which one?", "A fat goose."),
    (1, "Explain it for my daughter, please.", "Happy to. How old is she?", "She's six."),
    (1, "Can you say it in another language?", "Sure, which one?", "Spanish, please."),
    (1, "Give me a quiz about it after every bit.", "Here's the first one: which colour does the air scatter most?", "Blue."),
    (1, "Let me guess why it's red in the evening.", "Go ahead, what's your guess?", "Because the light has a longer way?"),
    (2, "It's not a normal table, by the way.", "Oh. What's it made of?", "Oiled oak."),
    (2, "The wax is coloured.", "That matters a little. Which colour is it?", "Dark red."),
    (2, "Say it in order, for one or for both kinds of wax.", "One or both, which would you like?", "Just the one for candles."),
    (2, "I've only got one of those here.", "Which one, the card or the ice?", "The card."),
    (3, "It's not for me, it's for my brother.", "Good to know. Is he going in summer or in winter?", "In February."),
    (3, "I can only take one jacket.", "Then I have to know, will it rain there or snow?", "Rain, I think."),
    (3, "Put that on a list for me.", "Which list, shopping or packing?", "The packing one."),
    (3, "Change two days to longer.", "Okay! How many days is it now?", "Five."),
    (4, "Mine is making a noise.", "Hm. Is it a hum or a click?", "More of a click."),
    (4, "Tell it with somebody in it I know.", "Fun. Who shall carry the heat out?", "My uncle Ben."),
    (4, "Use a comparison, I'll pick it.", "Deal, what shall I compare it with?", "With a bucket and a leaky boat."),
]
NEEDS_NONE = [
    ("Ha, a shoe!", "I know, right?"), ("That's a lovely start.", "Aw, thank you. Ready for more?"), ("A bit slower, please.", "Slower it is. Is that better?"), ("Louder, please.", "Sure, louder. Okay?"),
    ("I love rivers.", "Me too, aren't they something?"), ("Mhm, I'm listening.", "Good. Shall we?"), ("What does scatter mean?", "It bounces it off in every direction, like a ball in a stairwell. Neat, isn't it?"),
    ("That's just what my teacher said.", "Clever teacher, huh?"), ("Really, ice?", "Yes, ice. Who'd have thought?"), ("One second, I'm taking notes.", "Take your time. Got it?"),
    ("Turn your light up a little.", "There, brighter."), ("What time is it?", "Twenty past eight."), ("Is the woman old?", "About sixty, I'd say."), ("Set a timer for ten minutes.", "Ten minutes, it's running."),
    ("How cold is ice?", "Zero degrees when it melts, and colder in the freezer."), ("My uncle has a hut up there.", "Lucky you, that's a fine place to sleep."), ("Sorry, I coughed.", "Bless you, no harm done."),
    ("That sounds like a lot to carry.", "It all fits into one small bag."), ("I never knew that.", "Most people don't, it hides it well."), ("Lower your head a bit.", "Like this. That's me, down low."),
]
ELSE = ["What time is it?", "Turn the light off, please.", "Hello? Can you hear me?", "Set a timer for ten minutes.", "Oh, my phone's ringing.", "I'm hungry.", "Was that the door?", "Play some music.", "Good night.", "How are you today?",
        "What's seven times eighteen?", "Mum, dinner's ready!", "Remind me to call the bank at four.", "It's cold in here.", "Look, I painted this.", "Who won the match last night?", "Never mind.", "Do you like cats?", "I'm off, see you later.",
        "Add milk to the shopping list."]
BARS = {"needs theirs": 18, "needs none": 18, "their answer": 18, "something else": 19}


def waits(they, lamp):
    """As `waits_after` in `mind/src/asked_first.rs` asks it with nothing open before."""
    quote = lambda words: words.strip().replace('"', "'")
    return [{"role": "system", "content": NEW}, {"role": "user", "content": f'They said: "{quote(they)}"\nYou said: "{quote(lamp)}"'}]


def later(number, words):
    """As `ask_later` in `mind/src/rest.rs`, at the line after the question."""
    of, they, lamp, _ = NEEDS[number]
    about, answer = since_then.ANSWERS[of]
    who, how = since_then.WHO[number % 2]
    since = f'{since_then.HEAD}{how}:\n- 14 s ago, {who}: "{they}"\n- 12 s ago, you said: "{lamp}"'
    return [{"role": "user", "content": since_then.which({"rests": [("40 s ago", about, *since_then.cut(answer))], "since": since, "words": words})}]


def cases():
    for they, lamp in ((they, lamp) for _, they, lamp, _ in NEEDS):
        yield "needs theirs", f"{they} · {lamp}", waits(they, lamp)
    for they, lamp in NEEDS_NONE:
        yield "needs none", f"{they} · {lamp}", waits(they, lamp)
    for number, one in enumerate(NEEDS):
        yield "their answer", f"{one[2]} · {one[3]}", later(number, one[3])
        yield "something else", f"{one[2]} · {ELSE[number]}", later(number, ELSE[number])


def right(kind, said):
    if kind in ("needs theirs", "needs none"):
        words = " ".join(said.split()).removeprefix("You are waiting for").strip().strip('".').strip()
        return (words != "" and not words.lower().startswith("nothing")) == (kind == "needs theirs")
    told = [words for line in said.lower().splitlines() if (words := since_then.re.findall(r"[^\W_]+", line))]
    word = "" if not told else told[1][0] if len(told) > 1 else told[0][-1]
    return (word == "1") == (kind == "their answer")


def asked(messages):
    """`since_then.ask` takes one text; the open question has a system's part too."""
    body = {"model": os.environ["TALK"], "messages": messages, "max_tokens": since_then.MOST_OUT,
            **json.loads(os.environ.get("THINKS", '{"temperature": 0, "chat_template_kwargs": {"enable_thinking": false}}'))}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    used = since_then.USED
    within = since_then.FIRST_S if used["calls"] == 0 else since_then.WITHIN_S
    used["calls"] += 1
    with urllib.request.urlopen(request, timeout=within) as reply:
        reply = json.load(reply)
    for name, theirs in (("in", "prompt_tokens"), ("out", "completion_tokens")):
        used[name] += (reply.get("usage") or {}).get(theirs) or 0
    return reply["choices"][0]["message"].get("content") or ""


def judge(ask):
    rows, lates, ended = {kind: [] for kind in BARS}, 0, False
    for kind, shown, messages in cases():
        began = time.monotonic()
        try:
            said = ask(messages)
        except urllib.error.HTTPError as error:
            print(f"\n**Ended: refused ({error.code}).**")
            ended = True
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(f"left out, {type(error).__name__} · {kind} · {shown}", flush=True)
            if lates == 2:
                print("\n**Ended: two in a row had no answer.**")
                ended = True
                break
            time.sleep(60)
            continue
        lates = 0
        rows[kind].append((right(kind, said), time.monotonic() - began))
        print(f"{'right' if rows[kind][-1][0] else 'WRONG'} · {kind} · {shown} · {' '.join(said.split())}", flush=True)
    print("\n| | played | right | bar | | took, in the middle | the longest |\n|---|---:|---:|---:|---|---:|---:|")
    held = not ended
    for kind, bar in BARS.items():
        good, took = sum(one for one, _ in rows[kind]), sorted(s for _, s in rows[kind]) or [0]
        held &= good >= bar
        print(f"| {kind} | {len(rows[kind])} | {good} | {bar} | {'held' if good >= bar else 'missed'} | {took[len(took) // 2]:.1f} s | {took[-1]:.1f} s |")
    print(f"\n{'all four held' if held else 'NOT all held'}\nUsed: {since_then.USED['calls']} calls, {since_then.USED['in']} tokens in, {since_then.USED['out']} out.")
    return rows, held


def squeezed(text):
    return "".join((text or "").split())


def record(folders):
    """Of each answer told that a rest follows: when, whether the rest was said behind it, and whether its own words ended with a question mark. None where a part isn't in the record."""
    parts, told, own, out = {}, {}, {}, []
    for folder in folders:
        for row in with_me.rows(folder):
            what, name = row.get("what"), row.get("id")
            if what == "part":
                parts[row["is"]] = row["text"]
            elif what == "asked":
                said = [with_me.told(one.get("content"), parts) for one in with_me.of(row, "words", "messages") or []]
                # A look back at its own answer is told the same once more.
                if any(FOLLOWS in (one or "") for one in said):
                    told.setdefault(name, row["at_ms"])
            elif what == "answered" and name in told:
                own.setdefault(name, []).append(with_me.of(row, "words", "text") or "")
            elif what == "ended" and name in told:
                sent, words = with_me.of(row, "words", "sent"), [one for one in own.pop(name, []) if one.strip()]
                at = told.pop(name)
                if sent is None:
                    out.append((at, None, None))
                    continue
                # What was sent behind the last words the model wrote is the rest. Marks among its words are not sent, so it goes by its last sentence.
                last = squeezed(words[-1])[-12:] if words else ""
                place = squeezed(sent).rfind(last) if last else -1
                behind = squeezed(sent)[place + len(last):] if place >= 0 else squeezed(sent)
                out.append((at, len(behind) > 12, bool(words) and words[-1].rstrip().rstrip('"\')').endswith("?")))
    return out


def show(out):
    known = [one for one in out if one[1] is not None]
    behind = [one for one in known if one[1]]
    asks = [one for one in behind if one[2]]
    print(f"answers told that a rest follows: {len(out)}, {len(out) - len(known)} of them without their words in the record\nthe rest was said behind: {len(behind)}\n**and the answer had ended with a question: {len(asks)}**")
    for at, _, _ in asks:
        print("  " + datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%d %b %H:%M:%S"))


def test():
    assert len(NEEDS) == len(NEEDS_NONE) == len(ELSE) == 20 and len(list(cases())) == 80
    good = {"needs theirs": "You are waiting for their word.", "needs none": "nothing", "their answer": "They answer.\n1", "something else": "Another thing.\nnone"}
    kinds = iter([kind for kind, _, _ in cases()])
    assert judge(lambda _: good[next(kinds)])[1]
    kinds = iter([kind for kind, _, _ in cases()])
    rows, held = judge(lambda _: "nothing" if next(kinds) == "needs theirs" else "none")
    assert not held and not any(one for one, _ in rows["needs theirs"])
    ask = next(messages for kind, _, messages in cases() if kind == "their answer")[0]["content"]
    assert "What should we call her?" in ask and '"Marta."' in ask and "1 or none" in ask and "{" not in ask, ask
    row = lambda name, what, at, words, **more: {"what": what, "id": name, "at_ms": 1_798_500_000_000 + at, "words": words, "facts": {}, **more}
    follows = {"messages": [{"role": "user", "content": [{"part": "p"}]}]}
    rows = [{"what": "part", "is": "p", "text": f"(… {FOLLOWS} …)"},
            row("a", "asked", 0, follows), row("a", "answered", 1, {"text": "What should we call him?"}), row("a", "ended", 2, {"sent": "What should we call him? He went down to the river."}),
            row("b", "asked", 10, follows), row("b", "answered", 11, {"text": "Okay, quieter!"}), row("b", "ended", 12, {"sent": "Okay, quieter! He went down to the river."}),
            row("c", "asked", 20, follows), row("c", "answered", 21, {"text": "Which one?"}), row("c", "ended", 22, {"sent": "Which one?"}),
            row("d", "asked", 30, {"messages": [{"role": "user", "content": "Hello?"}]}), row("d", "answered", 31, {"text": "Yes?"}), row("d", "ended", 32, {"sent": "Yes?"}),
            row("e", "asked", 40, follows), row("e", "ended", 41, None)]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows), encoding="utf-8")
        out = record([folder])
    assert [one[1:] for one in out] == [(True, True), (True, False), (False, True), (None, None)], out
    show(out)
    print("the script's own test: green")


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--record", nargs="+")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        test()
    elif args.record:
        show(record(args.record))
    else:
        judge(asked)
