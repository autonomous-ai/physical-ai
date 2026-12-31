#!/usr/bin/env python3
"""Whose words are they, beside others? Two answers running say "nobody's who called", and the line has grown between them. May the asking end there till its name sounds in the line again? (Builder 4 and Hear 2, #13331, 8246881464, 4) What has to be
shown: of the callers whose words were found in the end, or whose line was the lamp's, how many had begun just so.

    python3 -B -I nobodys_twice.py JOURNAL...      `pai-mind`'s journal of a build with `07665ce287` in it, plain, gzip or xz, or a folder of such; no model, no word, no id printed
    python3 -B -I nobodys_twice.py --test

By the journal: "whose words they are: nobody's who called, by the model" stands right before its own "line …, N words in the line beside others: they may go on". Another program's row may come between; another such ask of this one makes it nobody's for
sure, so then it isn't counted as said. A line is a caller's where it ever says "N are theirs" or "they called, and no more yet", or "line … settled: called".
**Bar, set before any run:** of the callers' lines at most one in twenty had two "nobody's" running with more words in the second, before their words were found or the line was settled; and at least a quarter of all asks lie behind such two. Both
held: it's built. Under 20 callers' lines: no verdict."""
import collections, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed

NOBODYS = "pai-call: whose words they are: nobody's who called, by the model"
ASKED = re.compile(r"pai-call: line (\S+), (\d+) words in the line beside others: (.*?)[,(]")
SETTLED = re.compile(r"pai-call: line (\S+) settled: called\b")


def rows(lines):
    """(line, what, words): "nobody", "open", "theirs", "none" or "called"."""
    nobody = 0
    for text in lines:
        if NOBODYS in text:
            nobody += 1
            continue
        asked, settled = ASKED.search(text), SETTLED.search(text)
        if asked:
            said = asked[3].strip()
            what = "theirs" if said.endswith("are theirs") or said.startswith("they called") else "none" if said.startswith("no answer") else "nobody" if nobody == 1 else "open"
            nobody = 0
            yield asked[1], what, int(asked[2])
        elif settled:
            yield settled[1], "called", 0


def lay_out(some):
    lines = collections.defaultdict(list)
    for line, what, words in some:
        lines[line].append((what, words))
    out = []
    for told in lines.values():
        asks = [(what, words) for what, words in told if what != "called"]
        if not asks:
            continue
        twice = next((n for n in range(1, len(asks)) if asks[n][0] == asks[n - 1][0] == "nobody" and asks[n][1] > asks[n - 1][1]), None)
        found = next((n for n, (what, _) in enumerate(asks) if what == "theirs"), None)
        ours = found is not None or any(what == "called" for what, _ in told)
        out.append({"asks": len(asks), "behind": 0 if twice is None else len(asks) - twice - 1, "caller": ours, "lost": ours and twice is not None and (found is None or found > twice), "nobody": sum(what == "nobody" for what, _ in asks)})
    return out


def report(lines, out=print):
    if not lines or not any(one["nobody"] for one in lines):
        return out("no \"nobody's who called\" in it: is it a build with that row? NOT COUNTED")
    asks, behind = sum(one["asks"] for one in lines), sum(one["behind"] for one in lines)
    callers = [one for one in lines if one["caller"]]
    lost = sum(one["lost"] for one in callers)
    out(f"{asks} asks in {len(lines)} lines, {sum(one['nobody'] for one in lines)} of them answered \"nobody's\"\n")
    out("| lines | of them | asks | \"nobody's\" twice running, and more words | asks behind that |\n|---|---:|---:|---:|---:|")
    for name, its in (("a caller's in the end", callers), ("nobody's", [one for one in lines if not one["caller"]])):
        out(f"| {name} | {len(its)} | {sum(one['asks'] for one in its)} | {sum(one['lost'] if one['caller'] else one['behind'] > 0 for one in its)} | {sum(one['behind'] for one in its)} |")
    out(f"\nasks that would fall away: {behind} of {asks}, **{100 * behind / asks:.0f} of 100** · callers it would lose: **{lost} of {len(callers)}**")
    helps, safe = 4 * behind >= asks, 20 * lost <= len(callers)
    out("\n**" + (f"under 20 callers' lines: no verdict ({len(callers)})" if len(callers) < 20 else "held: it's built" if helps and safe else "missed: " + " and ".join(name for name, held in (("it saves too little", helps), ("it loses callers", safe)) if not held)) + "**")


def test():
    ask = lambda line, words, said: f"x pai-mind[7]: pai-call: line {line}, {words} words in the line beside others: {said} (asked, 400 ms)\n"
    nobody = f"x pai-mind[7]: {NOBODYS}\n"
    go = "they may go on"
    journal = [nobody, ask("a", 5, go), nobody, "x pai-mind[7]: a secret\n", ask("a", 6, go), *[ask("a", 6 + n, go) for n in range(1, 5)],
               nobody, ask("b", 4, go), nobody, ask("b", 9, go), ask("b", 11, "3 are theirs"), nobody, ask("c", 4, go), ask("c", 7, "4 are theirs"),
               nobody, nobody, ask("d", 3, go), ask("d", 5, "no answer (cut)"), "x pai-mind[7]: pai-call: line d settled: called by Name after 3 ms\n", nobody, ask("e", 5, go), nobody, ask("e", 5, go),
               nobody, ask("f", 4, go), nobody, ask("f", 6, go), ask("f", 6, "they called, and no more yet")]
    a, b, c, d, e, f = lay_out(rows(journal))
    assert f["caller"] and f["lost"], f
    assert (a["behind"], a["caller"]) == (4, False) and b["lost"] and b["behind"] == 1 and c["caller"] and not c["lost"] and d["caller"] and d["nobody"] == 0 and e["behind"] == 0 and not e["lost"], (a, b, c, d, e)
    said = []
    report([a, b, c, d, e], said.append)
    assert "no verdict (3)" in said[-1] and "secret" not in "\n".join(said) and "callers it would lose: **1 of 3**" in "\n".join(said), said
    report([a] * 20 + [c] * 20, said.append)
    assert said[-1] == "\n**held: it's built**", said[-1]
    report([a] * 20 + [b] * 5 + [c] * 20, said.append)
    assert "it loses callers" in said[-1] and "saves" not in said[-1], said[-1]
    said.clear()
    report([c, d][1:], said.append)
    assert "NOT COUNTED" in said[0]
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    every = []
    for name in (path for given in sys.argv[1:] for path in (sorted(os.path.join(given, one) for one in os.listdir(given)) if os.path.isdir(given) else [given])):
        with changed.opened(name) as file:
            every += lay_out(rows(file))
    report(every)


if __name__ == "__main__":
    main()
