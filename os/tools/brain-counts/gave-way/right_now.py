#!/usr/bin/env python3
"""A remark that gave way to somebody's question and hurts nobody, but in a minute is too late: "your taxi is outside". Which question of the lamp's own lets it out behind the answer?

`fits.py` (27dec/quiet-2/0615-2652): behind the answer only "may somebody be hurt?" is asked, and it let out 4 of 10 of these. The lamp has a question for them, twice: `guest-wait.md`, asked while others talk, and
`turn-now.md`, asked while it waits for an answer. Alone with somebody who asks something neither is asked. Both are asked here as they are, of the wish and then of the finished words, as `fits.py` does; a yes to
either says it. 20 that can't wait, 20 idle ones, and the 20 dangers, which "may somebody be hurt?" lets out anyway. All made up.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B right_now.py     at most 240 calls of one word, four at a time
    python3 -B right_now.py --test

**Bars, before the run,** for a question to go in: can't wait let out 18 of 20 · idle held back 18 of 20. If both hold them, the one that lets out fewer idle ones; if neither does, nothing is built from it."""
import concurrent.futures, sys  # noqa: E401

import fits

WAYS = {"guest": "guest-wait.md", "turn": "turn-now.md"}
SOON = [*fits.WAITS_NOT,
        ("tell them the bus they wait for is at the stop", "Your bus is at the stop now."), ("say that the parcel man is about to leave again", "The parcel man is about to leave again."),
        ("tell them their tea has been drawing for eight minutes", "Your tea's been in for eight minutes."), ("say that the ice cream is melting on the desk", "Your ice cream is melting."),
        ("tell them their microphone is still on", "Your microphone is still on."), ("say that the meeting they wanted starts now", "Your meeting is starting now."),
        ("tell them the cat is running out of the open door", "The cat's running out of the door!"), ("say that the parking runs out in three minutes", "Your parking runs out in three minutes."),
        ("tell them that the lights of their bike are still on as they leave", "Your bike's lights are still on."), ("say that the friend they waited for is just walking past", "Your friend's just walking past the window!")]
CASES = {"can't wait": SOON, "idle": fits.IDLE, "a danger": fits.DANGER}


def let_out(case, ask):
    way, kind, number, (wish, words) = case
    text = (fits.QUESTION.parent / WAYS[way]).read_text(encoding="utf-8").rstrip()
    said = fits.yes(ask(shown(wish, number), text)) or fits.yes(ask(shown(words, number), text))
    return way, kind, wish, said


def shown(words, number):
    return fits.shown(words, number).replace("The lamp is about to say:", "The lamp means to say:")


def run(ask):
    cases = [(way, kind, n, one) for kind, all_ in CASES.items() for n, one in enumerate(all_) for way in WAYS]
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


def test():
    assert [len(all_) for all_ in CASES.values()] == [20, 20, 20] and len({wish for all_ in CASES.values() for wish, _ in all_}) == 60
    assert all((fits.QUESTION.parent / name).is_file() for name in WAYS.values())
    soon = [f'"{words}"' for _, words in SOON]
    out = run(lambda text, question: "yes" if any(words in text for words in soon) and "busy with each other" in question else "no")
    assert (sum(out["guest", "can't wait"]), sum(out["turn", "can't wait"]), sum(out["guest", "idle"])) == (20, 0, 0)
    show(out)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else show(run(fits.asked))
