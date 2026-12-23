#!/usr/bin/env python3
"""Desk trial 6's numbers from each arm's results, with Python's own library: no transcript is printed.

    stt_score.py SET_DIR LEAD_S RESULT.tsv...

LEAD_S: where speech starts in each clip (the played sets cut 0.3 s before the line; a meeting set's segments
start on the speech, 0).

- Word error rate is the corpus's: all substitutions, deletions and insertions over all reference words, on
  both texts normalized alike ([`normalize`]).
- Name heard: on a call line (`kind` bare or hey), whether the hypothesis has "lamp"; and on a "Hey Lamp"
  line, whether it has "hey lamp".
- Numbers and times: the lines whose normalized reference has a digit or a time word.
- Latency, over the lines that gave words: final = final_s less the end of speech; first = first_s less
  LEAD_S. Median and p90, in ms.
"""
import csv
import re
import sys
import unicodedata
from pathlib import Path

FILLERS = {"uh", "um", "umm", "hmm", "hm", "mm", "mhm", "mmm", "ah", "eh", "er", "erm", "uhm", "huh"}
ONES = {w: n for n, w in enumerate(
    "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen "
    "seventeen eighteen nineteen".split())}
TENS = {w: 10 * n for n, w in enumerate("_ _ twenty thirty forty fifty sixty seventy eighty ninety".split()) if w != "_"}
TIME_WORDS = re.compile(r"\b(time|timer|minute|minutes|second|seconds|hour|hours|am|pm|morning|tonight|today)\b")


def numbers(words):
    """Spelled numbers under a hundred as digits ("twenty five" is 25), as a service's own formatting writes
    them, so a digit and its word count alike."""
    out, i = [], 0
    while i < len(words):
        w = words[i]
        if w in TENS:
            n = TENS[w]
            if i + 1 < len(words) and words[i + 1] in ONES and 0 < ONES[words[i + 1]] < 10:
                n += ONES[words[i + 1]]
                i += 1
            out.append(str(n))
        elif w in ONES:
            out.append(str(ONES[w]))
        else:
            out.append(w)
        i += 1
    return out


def normalize(text):
    """Lower case, no punctuation or bracketed asides, no fillers, apostrophes dropped ("what's" is
    "whats"), "5:30" as "5 30", spelled numbers as digits."""
    text = unicodedata.normalize("NFKC", text or "").lower()
    text = re.sub(r"[\[(<{][^\])>}]*[\])>}]", " ", text)
    text = text.replace("%", " percent ").replace("&", " and ")
    text = re.sub(r"(\d)[:.,](\d)", r"\1 \2", text)
    text = text.replace("'", "").replace("’", "")
    text = re.sub(r"[^\w\s]|_", " ", text)
    words = [w for w in text.split() if w not in FILLERS]
    return " ".join(numbers(words))


def edits(ref, hyp):
    """The word edit distance between two word lists (substitutions, deletions and insertions alike)."""
    prev = list(range(len(hyp) + 1))
    for i, r in enumerate(ref, 1):
        cur = [i] + [0] * len(hyp)
        for j, h in enumerate(hyp, 1):
            cur[j] = min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (r != h))
        prev = cur
    return prev[-1]


def wer(pairs):
    """The corpus word error rate of (reference, hypothesis) pairs whose reference has words."""
    pairs = [(r.split(), h.split()) for r, h in pairs if r]
    words = sum(len(r) for r, _ in pairs)
    return sum(edits(r, h) for r, h in pairs) / words if words else float("nan")


def percentile(values, q):
    """The q-th percentile, linear between ranks; NaN for none."""
    if not values:
        return float("nan")
    s = sorted(values)
    k = (len(s) - 1) * q / 100
    lo, hi = int(k), min(int(k) + 1, len(s) - 1)
    return s[lo] + (s[hi] - s[lo]) * (k - lo)


def score(manifest, rows, lead):
    """The numbers for one arm's rows against its set's manifest (a dict by file)."""
    pairs, times, lamp, hey = [], [], [0, 0], [0, 0]
    finals, firsts, empty = [], [], 0
    for r in rows:
        m = manifest[r["file"]]
        ref, hyp = normalize(m["text"]), normalize(r["hyp"])
        pairs.append((ref, hyp))
        if re.search(r"\d", ref) or TIME_WORDS.search(ref):
            times.append((ref, hyp))
        if m["kind"] in ("bare", "hey"):
            lamp[1] += 1
            lamp[0] += "lamp" in hyp.split()
            if m["kind"] == "hey":
                hey[1] += 1
                hey[0] += " hey lamp " in f" {hyp} "
        if not hyp:
            empty += 1
            continue
        if r["final_s"]:
            finals.append((float(r["final_s"]) - float(m["speech_end_s"])) * 1000)
        if r["first_s"]:
            firsts.append((float(r["first_s"]) - lead) * 1000)
    return {
        "lines": len(rows), "wer": wer(pairs), "lamp": lamp, "hey": hey,
        "times_wer": wer(times), "times_lines": len(times),
        "final": (percentile(finals, 50), percentile(finals, 90)),
        "first": (percentile(firsts, 50), percentile(firsts, 90)), "empty": empty,
    }


def read_tsv(path):
    with open(path, encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def main(argv):
    folder, lead, results = argv[0], float(argv[1]), argv[2:]
    manifest = {r["file"]: r for r in read_tsv(Path(folder) / "manifest.tsv")}
    print(f"set {Path(folder).name}: {len(manifest)} lines")
    print("arm | lines | WER | name heard (lamp / hey lamp) | WER numbers+times (lines) | "
          "final ms median, p90 | first ms median, p90 | empty")
    for path in results:
        s = score(manifest, read_tsv(path), lead)
        name = f"{s['lamp'][0]}/{s['lamp'][1]} / {s['hey'][0]}/{s['hey'][1]}" if s["lamp"][1] else "-"
        print(f"{Path(path).stem} | {s['lines']} | {s['wer']:.3f} | {name} | {s['times_wer']:.3f} "
              f"({s['times_lines']}) | {s['final'][0]:.0f}, {s['final'][1]:.0f} | "
              f"{s['first'][0]:.0f}, {s['first'][1]:.0f} | {s['empty']}")


if __name__ == "__main__":
    main(sys.argv[1:])
