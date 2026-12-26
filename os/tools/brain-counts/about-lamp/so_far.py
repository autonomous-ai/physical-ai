"""The judge asked while they still speak: how soon does it know whom a line is for, and how often is it right by then?

    python3 so_far.py --url https://…/chat/completions --key-file FILE [--model NAME] [--at-once 2] [--lag 0.3] [--lines MODULE]

Each line of `said.py` is asked about after each of its words: 28 for somebody else (about a lamp, the hard ones, the lamp having joined in) and 40 for this lamp without its
name. Two ways: `as is`, the question as today, and `goes on`, which tells that they are still speaking. Then each line is played through: a word is there `--lag` seconds after
it was said (speech to text; to be measured, 0.3 is a guess), the next question goes out as soon as the last answer is back, with the words there are by then, if there are new ones, and
each answer takes as long as it really took. The light is on from a yes to the next no. `at the end` is today: one question, `--pause` seconds after the last word.

No line's words are printed but with --each. With --dry it prints two asks and asks nobody."""
import argparse, concurrent.futures, importlib, json, os, re, statistics, sys, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
WAYS = ("as is", "goes on")
SOON = 0.5


def question():
    """The product's own, with what for_me.rs (`OR_NOBODY`) says in it once the ears are sure of a person."""
    text = open(os.path.join(HERE, "../../../crates/mind/src/for_me.md")).read().rstrip()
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


def told(way, rows, began, voice, words, view, over):
    """As for_me.rs tells it, `words` of the line said by now."""
    now, quoted = began + took(words), words.replace('"', "'")
    who = lambda one: "you" if one == "you" else f"voice {one}"
    before = "".join(f'- {round(now - ended)} s ago, {who(one)} said: "{said}"\n' for one, said, ended in rows if ended <= now) or "- nothing\n"
    said = "said so far, still speaking" if way == "goes on" and not over else "said"
    return f'In view: {view}.\nSaid before, oldest first:\n{before}Just now, {who(voice)} {said}: "{quoted}"\nBy the sound alone you are 97 of 100 sure that a person spoke just now.'


def cases(said):
    """(for the lamp?, its name, what was before, when it began, the voice, its words, who is in view)"""
    for name, lines in said.TALKS.items():
        for n, (voice, words, _) in enumerate(lines):
            yield (False, f"{name} {n + 1}", *talk(lines, n), voice, words, "two people")
    for n, (before, _, voice, words, gap) in enumerate(said.MEANT):
        two = any(one == "B" for one in [voice, *(who for who, _ in before)])
        yield (True, f"meant {n + 1}", *meant(before, gap), voice, words, "two people" if two else "one person")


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
    body = {"model": given.model, "messages": [{"role": "system", "content": asks}, {"role": "user", "content": text}], "temperature": 0, "max_tokens": 8,
            "chat_template_kwargs": {"enable_thinking": False}}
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
    p.add_argument("--lag", type=float, default=0.3); p.add_argument("--pause", type=float, default=0.5); p.add_argument("--each", action="store_true")
    given = p.parse_args()
    sys.path.insert(0, HERE)
    every, jobs = list(cases(importlib.import_module(given.lines))), {}
    for which, (_, _, rows, began, voice, words, view) in enumerate(every):
        count = len(words.split())
        for way in WAYS:
            for n in range(1, count + 1):
                jobs[which, way, n] = told(way, rows, began, voice, " ".join(words.split()[:n]), view, False)
        jobs[which, "as is", "whole"] = told("as is", rows, began, voice, words, view, True)
    if given.dry:
        for way in WAYS:
            print(f"## {way}\n{jobs[3, way, 3]}\n")
        return print(len(set(jobs.values())), "asks")
    if not (given.url and given.key_file):
        p.error("--url and --key-file")
    key, asks, texts = open(given.key_file).read().strip(), question(), sorted(set(jobs.values()))
    with concurrent.futures.ThreadPoolExecutor(given.at_once) as pool:
        said = dict(zip(texts, pool.map(lambda text: ask(given, key, asks, text), texts)))
    none = sum(word is None for word, _ in said.values())
    print(f"{len(texts)} asks, {none} with no answer, the middle one {statistics.median(s for _, s in said.values()):.2f} s\n")
    print("| way | for the lamp: light on | of those, after the first word | went off and on again | not for it: light on | and still on after the whole line |")
    print("|---|---:|---:|---:|---:|---:|")
    sooner = {}
    for way in ("at the end", *WAYS):
        on, first, again, wrong, stays = 0, [], 0, 0, 0
        for which, (ours, name, *_, words, _) in enumerate(every):
            count = len(words.split())
            answers = {n: said[jobs[which, way, n]] for n in range(1, count + 1)} if way != "at the end" else {}
            answers["whole"] = said[jobs[which, "as is", "whole"]]
            answers = {n: (word == "lamp", seconds) for n, (word, seconds) in answers.items()}
            if way == "at the end":
                over = (count - 1) / 2.6 + given.pause + answers["whole"][1]
                changes = [(over, True)] if answers["whole"][0] else []
            else:
                changes, over = played(answers, count, given.lag, given.pause)
            sooner[way, which] = changes[0][0] if changes else None
            if ours and changes:
                on, again = on + 1, again + (len(changes) > 1)
                first.append(changes[0][0])
            elif changes:
                wrong, stays = wrong + 1, stays + answers["whole"][0]
            if given.each:
                print(f"{way}: {name}, {words!r}: {[(round(when, 1), 'on' if yes else 'off') for when, yes in changes]}", file=sys.stderr)
        lamps = sum(ours for ours, *_ in every)
        print(f"| {way} | {on} of {lamps} | {statistics.median(first) if first else 0:.1f} s | {again} | {wrong} of {len(every) - lamps} | {stays} |")
    print("\n| words said | as is: right for the lamp | not for it | goes on: right for the lamp | not for it |\n|---|---:|---:|---:|---:|")
    for n in range(1, 9):
        cells = []
        for way in WAYS:
            for ours in (True, False):
                its = [said[jobs[which, way, n]][0] for which, one in enumerate(every) if one[0] == ours and (which, way, n) in jobs]
                cells.append(f"{sum((word == 'lamp') == ours for word in its if word)} of {sum(word is not None for word in its)}")
        print(f"| {n} |", " | ".join(cells), "|")


if __name__ == "__main__":
    main()
