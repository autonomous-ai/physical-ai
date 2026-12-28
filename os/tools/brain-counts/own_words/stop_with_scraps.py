#!/usr/bin/env python3
"""`stop_word.md` as it is, and with a word for scraps (`stop_word_scraps.md`): over real readings, and over the invented lines it was made on.

    URL=… KEY=… MODEL=… python3 -B stop_with_scraps.py MOMENTS.json LISTS.json
    python3 -B stop_with_scraps.py --try

**Why.** On real readings (`real_readings.py`, 29 Dec) the lamp's own voice ended its talk in 7 of 78, and in the same 78 in 20 when asked once more half an hour later. (1) The answers of
the two runs were 2.7 and 2.1 tokens long, for the same questions: so two hosts of the same model, it seems, and they don't answer alike. Each call's host is written down here.
(2) Of the 20, most were scraps ("What", "Good."), and the page has no answer for these: stop, wait, or something told to somebody else.
MOMENTS.json is what the new page was written after. **LISTS.json is what it's judged by:** no one had read that. Whose voice it was (`own_word.md`) is asked once and used for both.
**The first wording missed** (29 Dec, 06:03): 7 to 3 and 2 to 0 of its own voice, but 8 of 32 words to somebody else for 3. It had dropped "somebody in the room spoke over it", so all seemed told to the lamp.
This one is today's page with the one answer more. `blind.py`'s lines are new here, no wording of this script was made on them.
**Its first run missed by one** (06:18): 3 of 76, all three by the quick reader where the ears had noticed nobody, two of them without a stop or a wait in the better one's words. From the answers of
both runs, no call more: with the quick reader left out there its own voice is at 1 of 109 in each, and no written real one is lost. That was found on these heaps, so this run is its test, and tonight's
thirty stops after it.
**Bars, written before the first call, for what is built, the last column:** its own voice ends its talk in at most 1 of the 33 of LISTS and 2 of MOMENTS; no real one lost there that the page of today finds and in which a reader wrote a
stop or a wait; of both invented heaps, somebody's stop at least 29 of 32, its own voice at most 1 of 32, and a word to somebody else no more often than by today's page in the same run
(that one had 3 of 32 at 06:03, over the 2 it was built for).
The two moments at which the other lamp in the office said "please wait" are counted by themselves: no voice of its own."""
import collections
import json
import os
import sys
import time

import differs
import real_readings as real

HOSTS, PAGES = collections.defaultdict(list), ("as it is", "with scraps", "and the quick one only where somebody was noticed")
BUILT = PAGES[2]


def call(first, system, user):
    """One word, and who answered: the host's name if the reply has it."""
    import urllib.request
    kept = {}
    opened = urllib.request.urlopen

    def reads(request):
        reply = opened(request)
        body = reply.read()
        kept.update(json.loads(body))
        import io
        return io.BytesIO(body)
    urllib.request.urlopen = reads
    began = time.monotonic()
    try:
        word = first.ask(system, user)
    finally:
        urllib.request.urlopen = opened
    host = " ".join(str(kept[name]) for name in ("provider", "model", "system_fingerprint") if kept.get(name)) or "not said"
    HOSTS[host].append((time.monotonic() - began, (kept.get("usage") or {}).get("completion_tokens") or 0))
    return word, host


def ends(want, own):
    return want in ("stop", "wait") and own != "yes"


def judge(saying, words, noticed, ask):
    """{page: whether it ends the talk}, and [(page, host, what was wanted)]; None where nothing is asked."""
    remark = differs.remark(saying, words)
    if not words or not remark:
        return None, []
    own, _ = ask("own_word", f'You were saying: "{saying}"\nYour microphone heard: "{words}"\n{differs.told(saying, words)}\n'
                 f'Your ears noticed {"somebody" if noticed else "nobody"} speaking just then.\nIs all of it your own voice?')
    wants = {"as it is": ask("stop_word", f'They said: "{remark}"\nWhat did they want of the lamp?'),
             "with scraps": ask("stop_word_scraps", f'They said: "{remark}"\nWhat did they want of the lamp?')}
    return {page: ends(want, own) for page, (want, _) in wants.items()}, [(page, host, want) for page, (want, host) in wants.items()]


def heaps(moments, lists):
    import blind
    import blind_two as two
    there = []
    for name, path in (("real, seen", moments), ("tonight's lists, unread", lists)):
        for one in json.load(open(path)):
            if one["saying"]:
                other = one["kind"] == "own" and one["noticed"] and any("please wait" in words.lower() for words in one["words"].values())
                kind = "the other lamp" if other else "its own voice" if one["kind"] == "own" else "a stop, written" if any(map(real.WORD.search, one["words"].values())) else "a stop, not written"
                there.append((name, kind, one["saying"], list(one["words"].items()), one["noticed"]))
    for heap, kind, some in (("invented", "its own voice", two.OWN_TWO), ("invented", "a stop, written", two.SOMEBODY_TWO), ("invented", "to somebody else", two.OTHERS_TWO),
                             ("invented, blind", "its own voice", blind.BLIND_OWN), ("invented, blind", "a stop, written", blind.BLIND_SOMEBODY), ("invented, blind", "to somebody else", blind.BLIND_OTHERS)):
        there += [(heap, kind, saying, [("better", heard)], kind != "its own voice") for saying, heard in some]
    return there


def tell(rows):
    count = collections.defaultdict(lambda: [0] * 5)
    for heap, kind, by in rows:
        cell = count[heap, kind]
        cell[0] += 1
        for at, page in enumerate(PAGES, 1):
            cell[at] += by[page]
        cell[4] += by["as it is"] and not by[BUILT]
    print("| ends its talk | moments | as it is | with scraps | and the quick one only where somebody was noticed: as built | lost by that |\n|---|---:|---:|---:|---:|---:|")
    for (heap, kind), (all_, *cells) in count.items():
        print(f"| {heap}: {kind} | {all_} | {' | '.join(map(str, cells))} |")
    new = lambda heap, kind: count[heap, kind][3]
    held = (new("tonight's lists, unread", "its own voice") <= 1 and new("real, seen", "its own voice") <= 2 and count["real, seen", "a stop, written"][4] == 0
            and count["tonight's lists, unread", "a stop, written"][4] == 0
            and all(new(heap, "a stop, written") >= 29 and new(heap, "its own voice") <= 1 and new(heap, "to somebody else") <= count[heap, "to somebody else"][1] for heap in ("invented", "invented, blind")))
    print(f"\nIt came to: {'HELD' if held else 'MISSED'}")
    return held


def main(moments, lists):
    import urllib.error

    import stop_or_own as first
    from pathlib import Path
    text = {name: (first.MIND / f"{name}.md").read_text() for name in ("stop_word", "own_word")}
    text["stop_word_scraps"] = (Path(__file__).parent / "stop_word_scraps.md").read_text()
    rows, kept, by_host, lates = [], [], collections.Counter(), 0
    for heap, kind, saying, readings, noticed in heaps(moments, lists):
        by = dict.fromkeys(PAGES, False)
        try:
            for reader, words in readings:
                one, asked = judge(saying, words, noticed, lambda name, told: call(first, text[name], told))
                if one:
                    one[BUILT] = one["with scraps"] and (reader == "better" or noticed)
                for page in PAGES if one else ():
                    by[page] |= one[page]
                for page, host, want in asked:
                    by_host[host, page, want] += kind == "its own voice" and not heap.startswith("invented")
                kept.append(dict(heap=heap, kind=kind, saying=saying, words=words, by=one, asked=asked))
        except urllib.error.HTTPError as error:
            sys.exit(f"Ended: refused ({error.code}), {len(rows)} done, no result.")
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({"left out": type(error).__name__}), flush=True)
            if lates == 2:
                sys.exit("Ended: two in a row had no answer, no result.")
            continue
        lates = 0
        rows.append((heap, kind, by))
    with open(os.open(f"{moments}.scraps", os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as file:
        json.dump(kept, file)
    tell(rows)
    print("\n| who answered | calls | tokens out a call | in the middle |\n|---|---:|---:|---:|")
    for host, took in HOSTS.items():
        print(f"| {host} | {len(took)} | {sum(out for _, out in took) / len(took):.2f} | {sorted(took)[len(took) // 2][0]:.2f} s |")
    print("\nReal readings of its own voice, what each host said was wanted: " + " · ".join(f"{host}, {page}, {want}: {n}" for (host, page, want), n in sorted(by_host.items()) if n))
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")


def tried():
    says = lambda own, old, new: lambda name, told: ({"own_word": own, "stop_word": old, "stop_word_scraps": new}[name], "a host")
    assert judge("About three", "About three", False, None) == (None, [])
    assert judge("About three", "What", False, says("no", "stop", "scrap"))[0] == {"as it is": True, "with scraps": False}
    assert judge("About three", "Stop.", True, says("no", "stop", "stop"))[0] == {"as it is": True, "with scraps": True}
    assert judge("About three", "Stop.", True, says("yes", "stop", "wait"))[0] == {"as it is": False, "with scraps": False}
    both, none, lost = dict.fromkeys(PAGES, True), dict.fromkeys(PAGES, False), {"as it is": True, "with scraps": False, BUILT: False}
    good = [(heap, "a stop, written", both) for heap in ("invented", "invented, blind")] * 32 + [("tonight's lists, unread", "its own voice", lost)] * 9 + [("real, seen", "a stop, written", both)] * 17
    assert tell(good)
    assert not tell(good + [("tonight's lists, unread", "its own voice", both)] * 2)
    assert not tell(good + [("real, seen", "a stop, written", lost)])
    assert not tell(good + [("invented, blind", "to somebody else", {"as it is": False, "with scraps": True, BUILT: True})])
    print("ok")


if __name__ == "__main__":
    tried() if sys.argv[1:] == ["--try"] else main(*sys.argv[1:])
