#!/usr/bin/env python3
"""How much does our Qwen write for one lamp, by kind of question, and how much of it is thinking aloud? (Reviewer 6, 8254090004 on #13331: the server's own time hangs on what's read anew and what's written, not on the wait.) From the journals; no model, no word printed.

    python3 -B -I written_by_kind.py JOURNAL_FOLDER --from "YYYY-MM-DD HH:MM" --to "YYYY-MM-DD HH:MM" [--speed 235]
    python3 -B -I written_by_kind.py --test

JOURNAL_FOLDER: `pai-mind.txt` and `pai-thought.txt`, as `journalctl -o short-unix` gives them. The record alone can't say it: it keeps a skill question's answer and not its thinking.
**Tokens written:** what the server itself says in the answer. An ask given up has none told: *what it wrote till then is reckoned, its time behind the first piece at the pace of the whole ones of its kind, and stands apart.*
**Minutes at --speed:** tokens a second of one question; 235 is Backend's 870 letters a second at 3.7 letters a token (8254199863). *Reading isn't in it.*
**Pace at the lamp:** tokens a second between the first piece and the end, as the lamp saw it."""
import argparse, collections, os, re, sys, tempfile, time  # noqa: E401

ASK = re.compile(r"an ask( was given up at (\d+) ms(?:, without a word yet)?)?: (.+?), told \d+ bytes, functions \d+, lines \d+(.*)")


def number(pattern, rest):
    found = re.search(pattern, rest)
    return int(found[1]) if found else 0


def count(folder, since, until):
    kinds = collections.defaultdict(collections.Counter)
    for name in ("pai-mind.txt", "pai-thought.txt"):
        with open(os.path.join(folder, name), errors="replace") as lines:
            for line in lines:
                m = ASK.search(line)
                if not m:
                    continue
                rest = m[4]
                took, first = int(m[2] or number(r"whole at (\d+) ms", rest)), number(r"first piece at (\d+) ms", rest)
                if not since <= float(line.split(" ", 1)[0]) - took / 1000 < until:
                    continue
                it, by = kinds[m[3]], re.search(r"\bby (\S+)", rest)
                if m[1]:
                    it["given up"] += 1
                    it["lost ms"] += took - first if first else 0
                elif by and "qwen" in by[1].lower():
                    it["whole"] += 1
                    it["written"] += number(r"(\d+) in the answer", rest)
                    it["thinking"] += number(r"(\d+) of it thinking", rest)
                    it["ms"] += took - first
    return {kind: it for kind, it in kinds.items() if it["whole"]}


def show(kinds, speed):
    pace = lambda it: it["written"] / (it["ms"] / 1000) if it["ms"] else 0  # noqa: E731
    lost = lambda it: it["lost ms"] / 1000 * pace(it) if it["whole"] >= it["given up"] else 0  # noqa: E731
    all_ = sum(it["written"] for it in kinds.values())
    print(f"| the question | whole | tokens written | of it thinking aloud | of all | min at {speed} a second | pace at the lamp | given up | *min they may have cost* |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for kind, it in sorted(kinds.items(), key=lambda x: -x[1]["written"]):
        print(f"| {kind} | {it['whole']} | {it['written']} | {it['thinking']} | {100 * it['written'] / all_:.0f} % | {it['written'] / speed / 60:.1f} | {pace(it):.0f} | {it['given up']} | {lost(it) / speed / 60:.1f} |")
    print(f"| **all** | {sum(it['whole'] for it in kinds.values())} | **{all_}** | {sum(it['thinking'] for it in kinds.values())} | | **{all_ / speed / 60:.1f}** | | | {sum(lost(it) for it in kinds.values()) / speed / 60:.1f} |")


def test():
    import contextlib, io  # noqa: E401
    q = "told 9 bytes, functions 0, lines 9"
    rows = [f"1010.0 l pai-thought[1]: pai-mind: an ask: whether a skill fits, {q}; 50 tokens, 0 known from before, 470 in the answer; headers at 1 ms, begun at 2 ms, whole at 3000 ms; by qwen/x (llm); first piece at 1000 ms; 400 of it thinking",
            f"1012.0 l pai-thought[1]: pai-mind: an ask was given up at 3000 ms, without a word yet: whether a skill fits, {q}; first piece at 1000 ms",
            f"1013.0 l pai-thought[1]: pai-mind: an ask: the talk, {q}; 5 tokens, 0 known from before, 99 in the answer; whole at 10 ms; by deepseek-flash (y); first piece at 1 ms; 0 of it thinking",
            f"9000.0 l pai-thought[1]: pai-mind: an ask: a thought, {q}; 5 tokens, 0 known from before, 99 in the answer; whole at 10 ms; by qwen/x (y); first piece at 1 ms"]
    with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
        for name, some in (("pai-thought.txt", rows), ("pai-mind.txt", [])):
            with open(os.path.join(folder, name), "w") as f:
                f.write("\n".join(some))
        show(count(folder, 1000, 2000), 235)
    said = out.getvalue()
    assert "| whether a skill fits | 1 | 470 | 400 | 100 % | 0.0 | 235 | 1 | 0.0 |" in said and "talk" not in said and "a thought" not in said, said
    print("test: green")


def main():
    a = argparse.ArgumentParser()
    a.add_argument("folder"); a.add_argument("--from", dest="since", required=True); a.add_argument("--to", required=True); a.add_argument("--speed", type=float, default=235)  # noqa: E702
    a = a.parse_args()
    clock = lambda s: time.mktime(time.strptime(s, "%Y-%m-%d %H:%M"))  # noqa: E731
    show(count(a.folder, clock(a.since), clock(a.to)), a.speed)


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
