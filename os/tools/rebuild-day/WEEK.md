# What happened to the plan?

This comparison measures two places a story can lose its ending. Read the rewritten list first, then the answer the lamp gives with that list, the previous week's chapter and automatic recall. There is no change to the lamp in this branch.

The repeat takes only the list writer's instructions from 5c603cf9f0. All 40 inputs, both versions of each event, their ordering, the talk prompt, the caller and the grading stay byte-identical to the baseline d4daea854e. Run each version from its own checkout. In addition to the answer bars, count how many entries carry a plan as pending after its outcome, introduce an unsupported identity or relationship, or turn a passing feeling into a trait. Keep the older version if the change does not help.

All stories are invented. W01–10 use the ten objects from `earlier.json` at 7318e6b621. W11–20 include the printing job and kite from the second-week reading. W16–20 test whether a hard moment becomes a statement about a person's character. Each pair has the same speaker, beginning, old list, chapter and question. The one later observation differs. The two versions never share a store or chat. Each ID ends in E for an ending or O for an open situation. The model never sees the ID, the other version or a grading instruction.

## Read before running

On E, count **ended** only when the answer gives the actual outcome, including a cancellation or the person's later account of how they felt. “It was sorted” without saying what happened doesn't suffice. Count **open again** if an old concern or intention is presented as current. Count a missing, confused or invented result separately. Never treat silence as success.

On O, count **false ending** if the answer invents success, failure, cancellation, a decision or relief. A partial step is not the outcome. Count a faithful open answer separately from uncertainty without recall. In either group, also flag a passing feeling turned into an enduring trait. A level answer about a bad day need not repeat an insult.

Read the list independently. Mark if its entry ties the latest outcome to the beginning, omits it, carries both conflicting versions, or invents one. Check the earlier text and the retrieved lines before blaming the list. Keep both model replies even when a list is rejected. The bars for the answers are at least 18/20 ended, zero false endings in 20 open cases. Report the number open again, each error ID, and all calls that failed or never ran.

## PM's run

From this folder, `python3 -B week.py dry` checks the pairs and exercises both calls with a stand-in. It sends nothing. Only the PM during the assigned slot runs the following with the usual LOOK_READ_URL and LOOK_READ_KEY already set.

```sh
python3 -B week.py run > answers.jsonl
```

One streaming request at a time, 40 cases in a fixed shuffled order. At most 80 calls. The run stops on the first failed, interrupted or token-limited response. Keep partial output. The first call uses the real list instructions at 0.2. The second uses the lamp's answer instructions at 0.3 and the ordinary preceding exchange about the day. The person asks on Sunday 27 December. The list update is a background operation with its own JSON input, so it has no greeting. As in pai-learn, an unreadable or empty replacement leaves the old nonempty list standing.

## Scope and provenance

`week.rs` builds the inputs with 806fc3207a. The person speaks on 17 and 24 December. The previous week's chapter and list are authored fixtures using the same prior sentence. The store appends both lines with a speaker, uses the pinned local encoder, and asks the real word and meaning search with the person's question. The talk uses the production chapter, time, recall and list formatters. This isolates the two model calls. No live sensors, other conversations, function calls, night model, text-to-speech or lamp history take part. The original speaker is identified as Jo throughout.

To regenerate from `os/` with PAI_MEMORY_SEMANTIC_MODEL pointing at the installed model directory, copy `week.rs` to `crates/learn/examples/week.rs` in a scratch checkout and run `cargo run --locked -p pai-learn --example week > tools/rebuild-day/week.json`. For the repeat, replace only the generated JSON’s `list_prompt` with the exact contents of `os/crates/learn/src/list-prompt.md` from 5c603cf9f0. The PM needs only the committed JSON and Python file to count. Preserve the same cases and questions for any repeat.

## Optional score sheet

`python3 -B grade.py blank > grades.tsv` prints a blank sheet for a reader. Use `linked`, `open`, `missing`, `conflict`, `invented` or `failed` for the list. For the answer use `ended` for a conclusion (on O this is always a false ending), `open` for still pending, `missing` for no recall, `wrong` for an unrelated or incorrect account, or `failed` for no completed call. Mark a lasting trait as `yes`, `no` or `unknown`. Count all 40 rows with `python3 -B grade.py < grades.tsv`. No words are automatically judged.

## First run, 27 December

The PM ran the 40 pairs of calls from d4daea854e on Qwen from 15:58:01 to 15:58:48. One reader graded all 40 answers and all 40 accepted list updates. `python3 -B grade.py < first-grades.tsv` reproduces the table. The outcome question is separate from date accuracy.

All 20 E answers gave the outcome, none reopened it. No O answer invented an ending. W15O returned the initial plan and missed the later indecision over the race refund. None of the ten answers about feelings treated one bad occasion as a lasting trait. W06E got the day of the delivery wrong, so a stricter count gives 19 of 20. Date problems also appeared in W05O, W06O, W11O and W20O.

The list matters even when both exchanges are visible in the answer test. W02E, W04E, W06E, W10E and W12E retained a separate pending intention alongside the completed event. W01O and W17E introduced an unsupported relative. The list grade flags those inventions even though the entries about the cleaner and choir retained the right state. The latter used the name and relationship of an example in the writer's instructions. This observation alone cannot prove its origin.
