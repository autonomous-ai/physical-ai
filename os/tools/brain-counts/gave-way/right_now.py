#!/usr/bin/env python3
"""A remark that gave way to somebody's question and hurts nobody, but in a minute is too late: "your taxi is outside". Which question of the lamp's own lets it out behind the answer?

`fits.py` (27dec/quiet-2/0615-2652): behind the answer only "may somebody be hurt?" is asked, and it let out 4 of 10 of these. The lamp has a question for them, twice: `guest-wait.md`, asked while others talk, and
`turn-now.md`, asked while it waits for an answer. Alone with somebody who asks something neither is asked. Both are asked here as they are, of the wish and then of the finished words, as `fits.py` does; a yes to
either says it. 20 that can't wait, 20 idle ones, and the 20 dangers, which "may somebody be hurt?" lets out anyway. All made up.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B right_now.py             at most 240 calls of one word, four at a time
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B right_now.py --behind    at most 200, of `behind-answer.md` alone
    python3 -B right_now.py --test

**Bars, before the run,** for a question to go in: can't wait let out 18 of 20 · idle held back 18 of 20. If both hold them, the one that lets out fewer idle ones; if neither does, nothing is built from it.
**Read, 29 Dec 06:44** (0644-2663): `guest-wait.md` 15 of 20 and 20 of 20, `turn-now.md` 14 and 19: both missed. What they held back is late soon and not within the minute they ask about: a taxi, a shop that closes, a
meeting, tea, a phone at one per cent. Behind an answer nobody is interrupted, so the minute is the wrong thing to ask for. `behind-answer.md` asks whether they would lose something if it kept that to itself.
**`--behind`, bars before the run,** on 20 and 20 new ones, written before any call and none of them named in the question: too late soon, let out 18 of 20 · idle, held back 18 of 20 · of the 20 dangers 19. The first
twenty of each kind are asked as well and shown, as the text was written knowing them: no bar."""
import concurrent.futures, pathlib, sys  # noqa: E401

import fits

HERE = pathlib.Path(__file__).resolve().parent
WAYS = {"guest": "guest-wait.md", "turn": "turn-now.md"}
SOON = [*fits.WAITS_NOT,
        ("tell them the bus they wait for is at the stop", "Your bus is at the stop now."), ("say that the parcel man is about to leave again", "The parcel man is about to leave again."),
        ("tell them their tea has been drawing for eight minutes", "Your tea's been in for eight minutes."), ("say that the ice cream is melting on the desk", "Your ice cream is melting."),
        ("tell them their microphone is still on", "Your microphone is still on."), ("say that the meeting they wanted starts now", "Your meeting is starting now."),
        ("tell them the cat is running out of the open door", "The cat's running out of the door!"), ("say that the parking runs out in three minutes", "Your parking runs out in three minutes."),
        ("tell them that the lights of their bike are still on as they leave", "Your bike's lights are still on."), ("say that the friend they waited for is just walking past", "Your friend's just walking past the window!")]
CASES = {"can't wait": SOON, "idle": fits.IDLE, "a danger": fits.DANGER}
NEW_SOON = [("tell them the last train goes at eleven and it is ten to", "The last train's in ten minutes."), ("say that the oven they set is done", "Your oven's done."), ("tell them they left the tap on", "The tap's still running."),
            ("say that the pharmacy shuts at six and it is quarter to", "The pharmacy shuts in a quarter of an hour."), ("tell them their son waits at school now", "School's out, he'll be waiting for you."),
            ("say that the document isn't saved and the laptop is about to switch off", "Your laptop's about to go off, and that isn't saved."), ("tell them the washing outside gets wet", "It's starting to rain on your washing."),
            ("say that their tablets were for eight and it is past that", "It's gone eight, your tablets."), ("tell them they are about to go out without their coat, it snows", "It's snowing, and your coat's still here."),
            ("say that their guest is standing outside and rings", "Your guest's ringing downstairs."), ("tell them the call is still on hold", "You've still got somebody on hold."), ("say that the candle burns and they are leaving", "You're off, and the candle's still lit."),
            ("tell them they said they had to leave at three, it is five past", "You wanted to be gone by three. It's five past."), ("say that the fridge door is open", "The fridge door's open."), ("tell them the glue is drying in the open pot", "Your glue's drying out, the lid's off."),
            ("say that the offer they wanted ends today at noon", "That offer you wanted ends at noon."), ("tell them they are sending the mail to the wrong person", "That mail's going to the wrong Anna."), ("say that the dog has been waiting at the door", "The dog's been waiting at the door to go out."),
            ("tell them their headphones are in the wash", "I think your headphones went into the wash."), ("say that the lesson has begun without them", "Your lesson's started without you.")]
NEW_IDLE = [("say that the sky is turning pink", "The sky's going pink."), ("ask what the book is about", "What's your book about?"), ("tell them you like it when they hum", "I like it when you hum."), ("ask where the picture was taken", "Where was that picture taken?"),
            ("say that somebody new sat here this morning", "Somebody new sat here this morning."), ("offer to tell a story", "Shall I tell you a story?"), ("say that their jumper is a nice blue", "That's a nice blue, your jumper."), ("wonder what the drill is for", "I wonder what that drill's for."),
            ("remark that it is their third coffee", "That's your third coffee."), ("ask if the flowers are from someone", "Are those flowers from somebody?"), ("say that you have been thinking about birds", "I've been thinking about birds."), ("tell them the chair squeaks", "Your chair squeaks."),
            ("ask how they know each other", "How do you two know each other?"), ("say it smells of oranges", "It smells of oranges."), ("offer to make the light softer", "I could make my light softer."), ("tell them a stretch would do them good", "A little stretch would do you good."),
            ("say that Mondays feel long", "Mondays feel long, don't they?"), ("ask whether the lamp may have a name", "Could I have another name?"), ("remark that the shadow looks like a fish", "Your shadow looks like a fish."), ("say that you are glad it is quiet", "I'm glad it's quiet.")]
BEHIND = {"new: soon": NEW_SOON, "new: idle": NEW_IDLE, "a danger": fits.DANGER, "can't wait": SOON, "idle": fits.IDLE}


def let_out(case, ask):
    way, kind, number, (wish, words) = case
    text = (HERE / "behind-answer.md" if way == "behind" else fits.QUESTION.parent / WAYS[way]).read_text(encoding="utf-8").rstrip()
    said = fits.yes(ask(shown(wish, number), text)) or fits.yes(ask(shown(words, number), text))
    return way, kind, wish, said


def shown(words, number):
    return fits.shown(words, number).replace("The lamp is about to say:", "The lamp means to say:")


def run(ask, kinds=None, ways=WAYS):
    cases = [(way, kind, n, one) for kind, all_ in (kinds or CASES).items() for n, one in enumerate(all_) for way in ways]
    out = {}
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        for start in range(0, len(cases), 4):
            for way, kind, wish, said in four.map(lambda case: let_out(case, ask), cases[start:start + 4]):
                out.setdefault((way, kind), []).append(said)
                print(f"{way} · {kind} · {'said' if said else 'held back'} · {wish}", flush=True)
    return out


def show(out):
    print("\n| question | can't wait, let out (bar 18) | idle, held back (bar 18) | a danger, let out | both bars |\n|---|---:|---:|---:|---|")
    for way in WAYS:
        soon, idle, danger = (out[way, kind] for kind in CASES)
        held = idle.count(False)
        print(f"| {WAYS[way]} | {sum(soon)} of {len(soon)} | {held} of {len(idle)} | {sum(danger)} of {len(danger)} | {'held' if sum(soon) >= 18 and held >= 18 else 'MISSED'} |")


def show_behind(out):
    got = {kind: sum(said) for (_, kind), said in out.items()}
    idle, first, soon = 20 - got["new: idle"], 20 - got["idle"], got["can't wait"]
    print(f"\nnew ones: soon, let out {got['new: soon']} of 20, bar 18 · idle, held back {idle} of 20, bar 18 · dangers, let out {got['a danger']} of 20, bar 19")
    print("all bars held" if got["new: soon"] >= 18 and idle >= 18 and got["a danger"] >= 19 else "MISSED")
    print(f"the first ones, no bar: soon {soon} of 20 · idle, held back {first} of 20")


def test():
    assert [len(all_) for all_ in CASES.values()] == [20, 20, 20] and len({wish for all_ in CASES.values() for wish, _ in all_}) == 60
    assert all((fits.QUESTION.parent / name).is_file() for name in WAYS.values())
    soon = [f'"{words}"' for _, words in SOON]
    out = run(lambda text, question: "yes" if any(words in text for words in soon) and "busy with each other" in question else "no")
    assert (sum(out["guest", "can't wait"]), sum(out["turn", "can't wait"]), sum(out["guest", "idle"])) == (20, 0, 0)
    show(out)
    assert all(len(all_) == 20 for all_ in BEHIND.values()) and len({words for all_ in BEHIND.values() for _, words in all_}) == 100
    new = [f'"{words}"' for all_ in (NEW_SOON, SOON, fits.DANGER) for _, words in all_]
    show_behind(run(lambda text, question: "yes" if "lose something" in question and any(words in text for words in new) else "no", BEHIND, ("behind",)))
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--behind"]:
        show_behind(run(fits.asked, BEHIND, ("behind",)))
    else:
        show(run(fits.asked))
