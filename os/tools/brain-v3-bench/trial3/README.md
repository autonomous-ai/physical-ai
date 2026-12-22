# Desk trial 3's answers (22 Dec)

The 160 nine-line records from desk trial 3 (#11876, the result and Reviewer 1's check of it), for replaying a record parser. All synthetic: forty made-up desk cases, no person's words, no lamp.

One JSON object per line:

| Field | Meaning |
|---|---|
| `arm` | `qwen-off` (Qwen 4, thinking off), `qwen-low` (reasoning low), `deepseek` (DeepSeek flash), `sonnet` (Sonnet 5.5, the reference) |
| `case` | the case's id, `A01` to `D10` |
| `family` | `A` is this line for me, `B` is it a good moment, `C` say only what was shown, `D` take the opening |
| `form_ok` | the trial's own form check: nine lines, labelled in order (seeing, listening, the people, the mood, awareness, thought, habits, action selection, learning), each under twelve words after its label |
| `text` | the model's answer, exactly as it came |

136 of the 160 pass `form_ok`. The other 24 are the slips a parser should take or refuse: extra lines, labels out of order, long lines. The trial asked for a plain-text action selection line, not today's action syntax.
