#!/usr/bin/env python3
"""Two questions made one: does a thought that is shown the room anyway write the look's lines as rightly as the look, and does it think as before? Of 204 looks in an hour among people 59 at the most saw what a thought had been shown
less than ten seconds before (print 4672; the PM, 8246929503 on #13331, 31 December). A thought gets the same two pictures of a place as the look, the one last written down and the newest.

    URL=… KEY=… python3 -B look_in_a_thought.py     some 535 calls, four at once, some seven minutes; needs ffmpeg as `about_to_hurt.py` does
    python3 -B look_in_a_thought.py --from PRINT
    python3 -B look_in_a_thought.py --dry           the thought with the lines in it, as it's sent, without the pictures; asks nobody
    python3 -B look_in_a_thought.py --test

**What it did before stands before it, as on the lamp:** the program sends none of its old answers back, as it copied them (`Conversation::ask`; Builder 2b, 8247619906), but what happened and what it did, and its last note. So before each pair stand four moments
of the same place in which nothing happened, asked one behind the other, with what our Qwen really wished and noted in them.

The 145 pairs of `in_fields.py`, each asked
- **`look`:** by `describe-again.md` without its lines on danger, as the lamp asks from tonight on
- **`both`:** as a thought by this checkout's own pages (`qwen/acts_first.py`), and behind its actions the look's five lines, word for word from that page
- **`look again`:** the 87 in which something is different once more as the look asks, so that what it finds only now and then is told from what it knows
and every pair whose number leaves `n % 3 == 0` twice more, **`thought`** and **`thought again`**: the same thought without the lines.

**Bars, set on 31 December, 13:59, before any call (8246975774; the counts beside them at 14:05):**
| `both` against `look`, on the same pairs | |
|---|---|
| **lost: named by `look` and by `look again`, and not by `both`** | **none** *(the product owner, 14:01: "fewer calls with zero loss"; set at 14:05, before any call, for "at most 2 fewer")* |
| what is new, gone, moved, lit, or who came or left: named, of 87 | no fewer than the worse of the two looks |
| a find where nothing did or only somebody moved, of 58 | at most 1 more |
| pairs that can't be read, of 145 | at most 2 more |
| **`both` against `thought`** | |
| the same kinds of action | in 9 of 10, or as often as `thought again` agrees with `thought`, if that's less |
| its first action is written | at most 0.2 s later, in the middle |
Missed is any one of them, and the idea is dropped. *It can't show* how our Qwen does behind more than four moments, nor what the lines cost whoever waits behind a thought: that stands in the print as seconds more to the end, without a bar."""
import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import re
import statistics
import sys
import tempfile
import time
import urllib.error
import urllib.request

import about_to_hurt as hurt

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "qwen"))
import acts_first  # noqa: E402
import waits_for  # noqa: E402

WAYS, AT_ONCE, STEPS = ("look", "both", "thought", "thought again", "look again"), 4, 4
ROOM = ("14:20 on Thursday 7 January 2026", "The morning was quiet.", "Whether anybody is here your senses can't tell just now.", "a new picture", "a room")
PICTURES = "Two pictures from your camera are attached: the one of 12 s ago that you last wrote down, then the newest (now).\n"
LINE = re.compile(r"^(look|look again|both|thought|thought again) · (\d+) · ([a-z ]+) · (YES|no|\?|-) · (\S+) · ([\d.]+) · ([\d.]+) · ")


def page_of_the_look():
    """The page as Tuesday's version has it: without `next` and `hurt`, which are taken back (the PM, 8247035817)."""
    page = hurt.AGAIN
    if "\nnext: " in page:
        assert page.count(hurt.STILL) == 1 and page.count("Answer in seven lines") == 1, "the page has changed"
        page = re.sub(r"\n(?:next|hurt): .*", "", page).replace("Answer in seven lines", "Answer in five lines").replace(hurt.STILL, "leave the other four lines empty")
    return page


def lines_of_the_look():
    """The page's own lines, from `changed: ` to its end."""
    page = page_of_the_look()
    at = page.index("\nchanged: ") + 1
    assert "Answer in five lines" in page[:at] and re.findall(r"^(\w+): ", page[at:], re.M) == ["changed", "thing", "who", "doing", "seen"], "the page has changed"
    return ("Behind your actions write down as well, for your memory of today, what the newest picture shows beside the one you last wrote down. Whether somebody is a he or a she can't be seen: each is \"somebody\" and \"they\". "
            "Five lines more, each with its label:\n" + page[at:] + "\n")


def moment(n):
    """The words of a moment, `n` steps before the last."""
    system, user = acts_first.asked("last", (ROOM[0].replace("14:20", f"14:{20 - n:02}"), *ROOM[1:]))
    none = "No picture from your camera comes with this moment.\n"
    assert user["content"].count(none) == 1, "the moment has changed"
    return system["content"], user["content"].replace(none, PICTURES)


def seeing(words, shown):
    return {"role": "user", "content": [{"type": "text", "text": words}, *({"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in shown)]}


def messages(way, shown, before=()):
    """`before`: what it answered to the steps before, the oldest first. Of them the program sends what it did, the last one in a message of its own with its notes; none of its lines (`Conversation::ask`, `Entry::words`)."""
    if way.startswith("look"):
        return [{"role": "system", "content": page_of_the_look()}, seeing(hurt.WORDS + "\n/no_think", shown)]
    system, words = moment(0)
    out = [{"role": "system", "content": system + ("\n\n" + lines_of_the_look() if way == "both" else "")}]
    did = []
    for n, answer in enumerate(before):
        its = [one for one in acts_first.acts(parts(answer)[0]) if one.lower() != "none"]
        did.append(f"14:{20 - len(before) + n:02}:" + ("\n  - a new picture" + "".join(f"\n  - your {one} (did)" for one in its)))
    if did[:-1]:
        out.append({"role": "user", "content": "Your time so far, oldest first:\n" + "\n".join(did[:-1])})
    if did:
        notes = (waits_for.field(parts(before[-1])[0], "my notes") or "").strip().replace('"', "'")
        out.append({"role": "user", "content": did[-1] + (f"\nYour notes from your last step: \"{notes}\"" if notes and notes.lower().rstrip(".") != "nothing" else "")})
    return out + [seeing(words, shown)]


def first_action(pieces):
    """When its first action was whole, or `none` was there."""
    done = re.compile(r"^[\W_]*actions[*_ ]*:[*_ ]*(?:none\b|\s*-[^\n]+\n)", re.M | re.I)
    return next((at for at, text in pieces if done.search(text)), pieces[-1][0])


def parts(text):
    """(the record, the look's lines behind it or "")"""
    found = list(re.finditer(r"^\W*changed\W*?:", text, re.M | re.I))
    return (text[:found[-1].start()], text[found[-1].start():]) if found else (text, "")


def first_word(text):
    """yes or no behind `changed:`, None without the line."""
    found = re.search(r"^\W*changed\W*?:\W*(yes|no)\b", text, re.M | re.I)
    return found and found[1].lower()


def kinds(text):
    """The kinds of its actions, "act+talk" or "none"."""
    its = {one.split(":")[0].strip(" *_").lower() for one in acts_first.acts(text)}
    return "+".join(sorted(one.replace(" ", "_") for one in its if one in waits_for.WISHES or one in ("none", "note"))) or "?"


def row(way, n, case, pieces):
    text = pieces[-1][1]
    record, look = ("", text) if way.startswith("look") else parts(text)
    mark = {True: "YES", False: "no", None: "?"}[hurt.found(case, look)] if way not in ("thought", "thought again") else "-"
    brief = " / ".join(line.strip() for line in look.splitlines() if re.match(r"\W*(changed|thing|who)\b", line, re.I))
    return f"{way} · {n} · {case} · {mark} · {'-' if way.startswith('look') else kinds(record)} · {first_action(pieces):.2f} · {pieces[-1][0]:.2f} · {brief[:300]}"


def run(pairs, ask):
    jobs = [(way, n, case, shown) for n, (_, case, _, shown) in enumerate(pairs) for way in ((WAYS[:4] if n % 3 == 0 else WAYS[:2]) + WAYS[4:] * (case not in hurt.CALM))[:: 1 if n % 2 else -1]]
    places = list(dict.fromkeys(shown[0] for *_, shown in pairs))
    print(f"{STEPS * len(places)} calls for its old answers at {len(places)} places, then {len(jobs)}, {AT_ONCE} at once", flush=True)
    ended, out = [], []

    def tried(sent):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(sent)
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except waits_for.FAULTS:
                pass
            time.sleep(wait)
        return None

    def answers(place):
        its = []
        for _ in range(STEPS):
            got = tried(messages("both", (place, place), its))
            if got is None:
                return None
            its.append(got[-1][1].strip())
        return its
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        before = dict(zip(places, many.map(answers, places)))
    said = [first_word(one) for its in before.values() for one in its or []]
    print(f"its old answers: {len(said)}, \"changed: no\" in {said.count('no')}, yes in {said.count('yes')}, without the line {said.count(None)}", flush=True)

    def one(job):
        way, _, _, shown = job
        if not way.startswith("look") and before[shown[0]] is None:
            return None
        return tried(messages(way, shown, before[shown[0]] or ()))
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for (way, n, case, _), got in zip(jobs, many.map(one, jobs)):
            if got is None:
                print(f"no answer: {way}, {n}", flush=True)
                continue
            out.append(row(way, n, case, got))
            print(out[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return out


def verdict(lines):
    got = {way: {} for way in WAYS}
    for line in lines:
        if found := LINE.match(line):
            way, n, case, mark, acts, first, whole = found.groups()
            got[way][int(n)] = (case, mark, acts, float(first), float(whole))
    a, c, d, e = (got[way] for way in ("look", "thought", "thought again", "look again"))
    hits = lambda its, calm: sum(one[1] == "YES" and (one[0] in hurt.CALM) == calm for one in its.values())  # noqa: E731
    unread = lambda its: 145 - sum(one[1] != "?" for one in its.values())  # noqa: E731
    twice = {n for n, one in a.items() if one[1] == "YES" and one[0] not in hurt.CALM and n in e and e[n][1] == "YES"}
    two = sorted(set(c) & set(d))
    same = lambda x, y, its: 100 * sum(x[n][2] == y[n][2] for n in its) / max(1, len(its))  # noqa: E731
    itself, out = same(d, c, two), {}
    print(f"\n| | named, of 87 | named by both looks, {len(twice)}, and lost here | a find where none was, of 58 | missing or unread, of 145 | the kinds of action of `thought` | first action, s | its end, s |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    print(f"| look | {hits(a, False)}, again {hits(e, False)} | | {hits(a, True)} | {unread(a)} | | | |\n| thought again | | | | | {itself:.0f} of 100 | | |")
    for way in ("both",):
        b = got[way]
        three, gone = sorted(set(b) & set(c)), sorted(n for n in twice if n not in b or b[n][1] != "YES")
        agree, late, more = same(b, c, three), *(statistics.median([b[n][k] - c[n][k] for n in three] or [0]) for k in (3, 4))
        print(f"| {way} | {hits(b, False)} | **{len(gone)}** | {hits(b, True)} | {unread(b)} | {agree:.0f} of 100 | {late:+.2f} | {more:+.2f} |")
        least = min(hits(a, False), hits(e, False))
        out[way] = [what for what, bad in ((f"{len(gone)} lost that both looks name: " + ", ".join(f"{n} {a[n][0]}" for n in gone), bool(gone)), (f"names {least - hits(b, False)} fewer", hits(b, False) < least),
                                           (f"finds {hits(b, True) - hits(a, True)} more that aren't there", hits(b, True) > hits(a, True) + 1), (f"{unread(b) - unread(a)} more unread", unread(b) > unread(a) + 2),
                                           (f"other actions, {agree:.0f} against {itself:.0f} of 100", agree < min(90, itself)), (f"its first action comes {late:.2f} s later", late > .2)) if bad]
    if unread(a) > 7 or len(two) < 45 or len(e) < 83 or len(got["both"]) < 138:
        print("\n**no verdict: too much is missing**")
        return None
    for way, misses in out.items():
        print(f"\n**{way}: {'MISSED: ' + '; '.join(misses) if misses else 'held'}**")
    return out


def test():
    page = lines_of_the_look()
    assert page.count("\nchanged: ") == 1 and page.count("\nseen: ") == 1 and "leave the other four lines empty" in page and "hurt" not in page
    record = "\n".join(f"{label}: x" for label in waits_for.LABELS) + "\nwaits for: the air; again in 10\nactions:\n- act: lean\n- talk: ask\n"
    look, calm = "changed: yes\nthing: gone, a red cup at the left\nwho: no\ndoing: they type\nseen: A desk.", "changed: no\nthing:\nwho:\ndoing:\nseen:"
    assert parts(record + look) == (record, look) and parts(record) == (record, "") and kinds(record) == "act+talk" and kinds("actions: none") == "none"
    assert [first_word(one) for one in (record + look, record + calm, record)] == ["yes", "no", None]
    # The two thoughts differ by the lines alone. Of its old answers only what it did goes out, and the last note.
    old = [record.replace("my notes: x", f"my notes: note{n}") + calm for n in range(STEPS)]
    both, plain = (messages(way, ("a", "b"), old) for way in ("both", "thought"))
    assert both[0]["content"] == plain[0]["content"] + "\n\n" + page and both[1:] == plain[1:] and [one["role"] for one in both] == ["system", "user", "user", "user"] and len(both[-1]["content"]) == 3
    assert both[1]["content"].startswith("Your time so far, oldest first:\n14:16:\n  - a new picture\n  - your act: lean (did)") and both[1]["content"].count("14:1") == 3 and both[2]["content"].startswith("14:19:"), both[1]
    assert both[2]["content"].endswith('Your notes from your last step: "note3"') and "note2" not in str(both) and not any("changed: no" in str(one) or "seeing: x" in str(one) for one in both[1:])
    assert len(messages("both", ("a", "b"), old[:1])) == 3 and len(messages("both", ("a", "b"))) == 2
    assert len(messages("look", ("a", "b"))) == 2 and messages("look again", ("a", "b"))[0]["content"] == page_of_the_look()
    steps = lambda text: [(at / 100, text[:at * 8]) for at in range(1, len(text) // 8 + 2)]  # noqa: E731
    assert first_action(steps(record + look)) == first_action(steps(record)) < steps(record + look)[-1][0]
    pairs = [(f"r{n}", "gone" if n < 87 else "moved", "", (f"old{n % 15}", str(n))) for n in range(145)]

    def play(names, finds, acts=record, late=0):
        def ask(sent):
            is_look, has_lines = sent[0]["content"] == page_of_the_look(), page in sent[0]["content"]
            newest = sent[-1]["content"][2]["image_url"]["url"].rpartition(",")[2]
            if newest.startswith("old"):
                return [(1.0, record + calm)]
            if not is_look and not has_lines:
                return [(1.0, record)]
            n = int(newest)
            good = n < (80 if is_look else names) if n < 87 else n - 87 < (3 if is_look else finds)
            return [(1 + late * has_lines, (acts if has_lines else "") + (look if good else calm))]
        return verdict(run(pairs, ask))
    alike = lambda *misses: {"both": list(misses)}  # noqa: E731
    assert play(80, 4) == alike() and play(79, 4) == alike("1 lost that both looks name: 79 gone", "names 1 fewer") and play(80, 5) == alike("finds 2 more that aren't there")
    assert play(80, 3, record.replace("- talk: ask\n", ""))["both"][0].startswith("other actions") and play(80, 3, late=.3) == alike("its first action comes 0.30 s later")

    def refused(sent):
        raise urllib.error.HTTPError("", 401, "", {}, None)
    assert verdict(run(pairs, refused)) is None and verdict([]) is None
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.dry:
        return print("\n\n".join(f"## {one['role']}\n{one['content'] if isinstance(one['content'], str) else one['content'][0]['text']}" for one in messages("both", (), ["my notes: (its last note)\nactions:\n- act: lean"] * STEPS)))
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    with tempfile.TemporaryDirectory() as made:
        pairs = hurt.pairs(pathlib.Path(made))
    assert (len(pairs), sum(case not in hurt.CALM for _, case, *_ in pairs)) == (145, 87), len(pairs)
    verdict(run(pairs, acts_first.call))


if __name__ == "__main__":
    main()
