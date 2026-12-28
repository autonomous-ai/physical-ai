# "It remembers", and whose is it: the sheets, and how they were judged

26 Dec 2026, hear-m2 for Bench M2 (b). Every question, person and answer is invented (Nerys, Dmitri, Yolanda; the days are in 2030).

| file | what |
|---|---|
| `verdicts-talk-2` … `13.jsonl` | the same 60 questions in each: `id`, `category`, `text`, `key`, `answer`, the judge's `verdict` and `why`. **94 of 120 is `talk-12` (46) and `talk-13` (48)** |
| `whose-key.jsonl`, `whose-1` … `6.jsonl` | the 40 "who is who" questions, who asks, the truth, and six rounds of answers. 1 has no list, 5 and 6 only the asker's own list |
| `answers.py judge`, `judge_whose.py` | the judge: our Qwen, not thinking, at temperature 0. The rules stand in them word for word |
| `hand.py`, `hand2.py` | my own reading of the 40, and the comparison |
| `qwen-whose-5-6.jsonl` | what the judge alone said of rounds 5 and 6 |

## How it was judged

1. **Blind:** the answers of all rounds are mixed. The judge gets one question, its key and one answer; it never sees which round it is from.
2. **Then read by hand, all of them.** What counts is the reading by hand; the judge alone was 1 to 5 lower each time.
3. **Marks of the 60:** `right` gives what the key asks for, a further detail beside it is no fault unless it contradicts the key · `old` was true once · `wrong_person` · `never_said` · `not_known` says it doesn't know, though the key has it.
4. **Set to right by hand, by one measure: "I don't know", but then it says it.** `talk-2` q008 · `talk-3` q004 · `talk-12` q008, q011 · `talk-13` q004, q010, q011, q019, q029. In the files they stand as the judge had them.
5. **The 40, two marks each:** right (also: rightly "not known"), and *mixed up*, if it tells the asker as their own what is somebody else's. "That was Yolanda" is not mixed up. w007 to w010 are counted apart. So the count is of 36.
6. **Two rounds are compared question by question** (sign test), never by their sums alone.

## Results by hand

| the 60 | right | | the 40, of 36 | right | mixed up |
|---|---:|---|---|---:|---:|
| `talk-2` · `talk-3` | 39 · 37 | | `whose-5` | 29 | 3 |
| `talk-12` · `talk-13` | 46 · 48 | | `whose-6` | 25 | 3 |

In doubt, and left as they are: `talk-2` q005, `talk-3` q003, w005.
