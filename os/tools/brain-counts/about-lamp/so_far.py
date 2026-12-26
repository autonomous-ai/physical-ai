"""The judge asked while they still speak: how soon does it know whom a line is for, and how often is it right by then?

    python3 so_far.py --url https://…/chat/completions --key-file FILE [--model NAME] [--at-once 2] [--lag 0.5 1.0] [--lines MODULE]

Each line of `said.py` is asked about after each of its words: 28 for somebody else (about a lamp, the hard ones, the lamp having joined in), 40 for this lamp without its
name, six that turn from one to the other in the middle (judged by their end), and ten scraps that nobody said. While they speak the lamp knows less than at the pause (Quiet 2, #12992): not whether
a person spoke, so the question is the old one without "nobody", and whose voice it is only after 1.8 s of it. Two ways: `as is`, the question as today, and `goes on`, which tells that they are still speaking. Then each line is played through: a word is there `--lag` seconds after
it was said (speech to text; 0.5 for our own reader, up to 1.0 for Nova: Hearing, #12992), the next question goes out as soon as the last answer is back, with the words there are by then, if there are new ones, and
each answer takes as long as it really took. The light is on from a yes to the next no. `at the end` is today: one question, `--pause` seconds after the last word.

Once for each model, the talk's and `deepseek-flash` (--model deepseek-flash, with its own --url and --key-file): on the PM's lines between others the first is wrong in 28 of 77, the other in 6 to 9.
No line's words are printed but with --each. With --dry it prints two asks and asks nobody."""
import argparse, concurrent.futures, importlib, json, os, re, statistics, sys, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
WAYS = ("as is", "goes on")
SOON = 0.5
# How much of a voice there has to be before it has a number: while they speak, and at a pause (`pai-hear`, `asks_whose`).
VOICE_S, VOICE_AT_A_PAUSE_S = 1.8, 1.5
BEFORE = (("A", "What time is it?"), ("you", "It's ten past four."))
# Its end says whom each is for.
TURNS = (("others", "Can you turn that down, no, the oven I mean, it's burning."), ("others", "How warm is it, Ben, did you open the window?"),
         ("others", "Tell me a story, says Mia every night, and then she sleeps."), ("lamp", "Yes, I'll be there at six, and can you turn that down?"),
         ("lamp", "Ben, wait a moment. What's the weather tomorrow?"), ("lamp", "I'm so tired today, tell me something nice."))
# What speech to text makes of a cup, a chair or the lamp's own motors.
SCRAPS = ("You", "Mm.", "Thank you.", "Okay.", "Oh", "Bye.", "Yeah, yeah.", "So", "Turn it.", "I'm going to go ahead and")


def question(early):
    """The product's own, with what for_me.rs (`OR_NOBODY`) says in it once the ears have said how sure they are of a person: at the pause."""
    text = open(os.path.join(HERE, "../../../crates/mind/src/for_me.md")).read().rstrip()
    if early:
        return text
    for as_ever, now in (("Somebody in the room just said something. Decide who it was said to.",
                          "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all."),
                         ("Answer with one word: lamp, person, phone, self, pet or radio.",
                          "Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it.")):
        assert text.count(as_ever) == 1, as_ever
        text = text.replace(as_ever, now)
    return text


def took(words):
    return 0.4 + len(words.split()) / 2.6


def talk(lines, upto):
    """What was said before the line `upto`, each once it is over: (voice, words, when it ended). The lamp has answered each."""
    rows, at = [], 0.0
    for voice, words, says in lines[:upto]:
        ended = at + took(words)
        rows += [(voice, words, ended), ("you", says, ended + 1.5 + took(says))]
        at = ended + SOON
    return sorted(rows, key=lambda row: row[2]), at


def meant(before, gap):
    rows, at = [], 0.0
    for who, said in before:
        ended = at + took(said)
        rows.append((who, said, ended))
        at = ended + (1.5 if who != "you" else 0.0)
    return rows, (rows[-1][2] + gap if rows else 0.0)


def told(way, rows, began, voice, words, view, over, sure=97):
    """As for_me.rs tells it, `words` of the line said by now."""
    voiced = took(words) >= (VOICE_AT_A_PAUSE_S if over else VOICE_S)
    now, quoted = began + took(words), words.replace('"', "'")
    who = lambda one: "you" if one == "you" else f"voice {one}"
    before = "".join(f'- {round(now - ended)} s ago, {who(one)} said: "{said}"\n' for one, said, ended in rows if ended <= now) or "- nothing\n"
    said = "said so far, still speaking" if way == "goes on" and not over else "said"
    ears = f"\nBy the sound alone you are {sure} of 100 sure that a person spoke just now." if over else ""
    return f'In view: {view}.\nSaid before, oldest first:\n{before}Just now, {who(voice) if voiced else "somebody"} {said}: "{quoted}"{ears}'


def cases(said):
    """(whose it is, its name, what was before, when it began, the voice, its words, who is in view, how sure the ears are)"""
    for name, lines in said.TALKS.items():
        for n, (voice, words, _) in enumerate(lines):
            yield ("others", f"{name} {n + 1}", *talk(lines, n), voice, words, "two people", 97)
    for n, (before, _, voice, words, gap) in enumerate(said.MEANT):
        two = any(one == "B" for one in [voice, *(who for who, _ in before)])
        yield ("lamp", f"meant {n + 1}", *meant(before, gap), voice, words, "two people" if two else "one person", 97)
    for n, (whose, words) in enumerate(TURNS):
        yield (f"turns, {whose}", f"turns {n + 1}", *meant(BEFORE, 4.0), "A", words, "two people", 97)
    for n, words in enumerate(SCRAPS):
        yield ("nobody", f"scrap {n + 1}", *meant(BEFORE, 4.0), "A", words, "one person", 8)


def played(answers, count, lag, pause):
    """`answers[n]`: (yes?, seconds) after `n` words of `count`. When its light goes on and off, in seconds from the first word's end, and the last answer's word.
    The whole line is asked about at its pause whatever is under way, as today."""
    at = lambda n: (n - 1) / 2.6 + lag
    free, asked, turns = 0.0, 0, []
    while asked < count:
        begun = max(free, at(asked + 1))
        there = max(n for n in range(1, count + 1) if at(n) <= begun + 1e-9)
        if begun >= at(count) - lag + pause:
            break
        yes, seconds = answers[there]
        free, asked = begun + seconds, there
        turns.append((free, yes))
    over = (count - 1) / 2.6 + pause + answers["whole"][1]
    # One that comes after the whole line's says nothing any more.
    turns = [turn for turn in turns if turn[0] < over] + [(over, answers["whole"][0])]
    lit, changes = False, []
    for when, yes in turns:
        if yes != lit:
            changes.append((when, yes))
            lit = yes
    return changes, over


def ask(given, key, asks, text):
    body = {"model": given.model, "messages": [{"role": "system", "content": asks}, {"role": "user", "content": text}], "temperature": 0, "max_tokens": 8}
    # Each is told in its own way not to think first, as `pai-mind` tells it (`model.rs`).
    body |= {"thinking": {"type": "disabled"}} if "deepseek" in given.model else {"chat_template_kwargs": {"enable_thinking": False}}
    request = urllib.request.Request(given.url, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + key})
    for turn in range(3):
        begun = time.time()
        try:
            answer = json.load(urllib.request.urlopen(request, timeout=30))["choices"][0]["message"]["content"] or ""
            return (re.findall(r"[a-z]+", answer.lower()) or [None])[0], time.time() - begun
        except Exception:
            time.sleep(2 ** turn)
    return None, 0.0


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--url"); p.add_argument("--key-file"); p.add_argument("--model", default="qwen/qwen4-35b-a3b")
    p.add_argument("--at-once", type=int, default=2); p.add_argument("--lines", default="said"); p.add_argument("--dry", action="store_true")
    p.add_argument("--lag", type=float, nargs="+", default=[0.5, 1.0]); p.add_argument("--pause", type=float, default=0.5); p.add_argument("--each", action="store_true")
    given = p.parse_args()
    sys.path.insert(0, HERE)
    every, jobs = list(cases(importlib.import_module(given.lines))), {}
    for which, (_, _, rows, began, voice, words, view, sure) in enumerate(every):
        for way in WAYS:
            for n in range(1, len(words.split()) + 1):
                jobs[which, way, n] = (True, told(way, rows, began, voice, " ".join(words.split()[:n]), view, False))
        jobs[which, "whole"] = (False, told("as is", rows, began, voice, words, view, True, sure))
    if given.dry:
        for what in ((3, "as is", 3), (3, "goes on", 3), (3, "whole")):
            print(f"## {what}\n{jobs[what][1]}\n")
        return print(len(set(jobs.values())), "asks")
    if not (given.url and given.key_file):
        p.error("--url and --key-file")
    key, asks, texts = open(given.key_file).read().strip(), {early: question(early) for early in (True, False)}, sorted(set(jobs.values()))
    with concurrent.futures.ThreadPoolExecutor(given.at_once) as pool:
        said = dict(zip(texts, pool.map(lambda one: ask(given, key, asks[one[0]], one[1]), texts)))
    none = sum(word is None for word, _ in said.values())
    times = sorted(seconds for word, seconds in said.values() if word is not None) or [0.0]
    print(f"{given.model}: {len(texts)} asks, {none} with no answer, the middle one {statistics.median(times):.2f} s, nine in ten within {times[int(0.9 * (len(times) - 1))]:.2f} s\n")
    print("Its light, for each kind of line: on at any time / the middle one's seconds after the first word / on and off more than once / on after the whole line\n")
    kinds = list(dict.fromkeys(one[0] for one in every))
    print("| way |", " | ".join(kinds), "|\n|---|" + "---:|" * len(kinds))
    yes = lambda one: (said[one][0] == "lamp", said[one][1])
    for way, lag in [("at the end", None), *((way, lag) for way in WAYS for lag in given.lag)]:
        cells = []
        for kind in kinds:
            on, again, stays, its = [], 0, 0, [which for which, one in enumerate(every) if one[0] == kind]
            for which in its:
                words = every[which][5].split()
                answers = {"whole": yes(jobs[which, "whole"])}
                if lag is None:
                    changes = [((len(words) - 1) / 2.6 + given.pause + answers["whole"][1], True)] if answers["whole"][0] else []
                else:
                    answers |= {n: yes(jobs[which, way, n]) for n in range(1, len(words) + 1)}
                    changes, _ = played(answers, len(words), lag, given.pause)
                if changes:
                    on.append(changes[0][0])
                again += len(changes) > 2
                stays += answers["whole"][0]
                if given.each:
                    print(f"{way}, {lag}: {every[which][1]}, {every[which][5]!r}: {[(round(when, 1), 'on' if lit else 'off') for when, lit in changes]}", file=sys.stderr)
            cells.append(f"{len(on)} of {len(its)} / {statistics.median(on) if on else 0:.1f} s / {again} / {stays}")
        print(f"| {way}{'' if lag is None else f', words after {lag} s'} |", " | ".join(cells), "|")
    print("\nRight by the words said so far\n\n| words | " + " | ".join(f"{way}: {kind}" for way in WAYS for kind in ("lamp", "others")) + " |\n|---|" + "---:|" * 4)
    for n in range(1, 9):
        cells = []
        for way in WAYS:
            for kind in ("lamp", "others"):
                its = [said[jobs[which, way, n]][0] for which, one in enumerate(every) if one[0] == kind and (which, way, n) in jobs]
                cells.append(f"{sum((word == 'lamp') == (kind == 'lamp') for word in its if word)} of {sum(word is not None for word in its)}")
        print(f"| {n} |", " | ".join(cells), "|")


if __name__ == "__main__":
    main()
