# The join of 13:00 held against the 28 clashes

Mirror replay, 27 Dec 2026, by reading alone, on the trial join `e6e48634eb`. Since then Builder #3 has mended rows 3, 6, 15 and 28 (`fb77bb84ae`), core-loop-m2 row 16 (`3651fdef6f`), Mirror PM rows 12 to 14 (`def9bb633a`).

## Trial join `e6e48634eb` — 28 findings revisited

**5 resolved, 10 still present, 3 partly resolved, 10 awaiting their other head.** The most serious remaining fault is still the possibility of withdrawing the wrong standing wish.

I read the joined tree and compared the manually combined sections with their parents. This is a static review. I did not build or play the trial. The three announced replacements are outside this verdict.

File references below are relative to `os/crates/`, with `mind/lib` standing for `mind/src/lib.rs`, and likewise for the other programs.

### Findings from reading the joined pieces together

| Priority | Where in the join | What happens together | What a person notices | Smallest mend |
|---|---|---|---|---|
| 1 | `mind/let_off:110–131,141–168`; `mind/lib:2249–2250,3495–3501,3577–3578` | The withdrawal judge reads the original numbered wishes. Talk can refresh that list after a rejected change. The judge's answer is then applied to the refreshed list. | “You don't have to do that anymore” can remove a different instruction. | Keep the original withdrawal handles with the judgment. Never resolve its numbers against a later list. Check this first in `af19f0b650`. |
| 2 | `mind/let_off:110–129`; `mind/begun:980–985` | Two unidentified speakers both have `face == None`. Their pending lines are joined as one person's words. Talk receives a warning about ambiguous words before a name. The withdrawal judge receives neither that warning nor the speaker distinction. | A visitor's words can complete somebody else's unfinished withdrawal. | Carry the known voice and face evidence with each line. Preserve uncertainty when neither identifies the speaker. |
| 3 | `mind/let_off:34,133–147,162–185`; `mind/lib:2852–2853` | The judgment can take 90 seconds. Its authority is checked once before a loop of separate blocking changes. A correction arriving during the first change cannot stop the second. | “No, wait, leave the other one” can come in time and still be ignored. | Recheck the withdrawal's authority before each distinct change. Prefer committing the intended set together. |
| 4 | `mind/lib:2582–2591,4226–4251,4274–4277`; `mind/work:56–73,84–121`; `mind/lately:165–170,258–264,753–755` | `Reported`, `Taken` and `Asked` results can lack `ok`. The deeds renderer interprets missing `ok` as failure **before** considering the current job. The previous function result independently refreshes from current work. | The same question can tell Talk that the job is “not done” and that its current state is `done`. A person asking for progress may hear a wrong answer or get another attempt. | Use the current job's state when linked by request ID. Reserve failure for an explicit refusal or failed end. |
| 5 | `mind/held:698–715,729–733`; `mind/lately:124–131,230–239,276–283`; `mind/lib:2585–2589` | The deeds list and the preceding exchange take different routes through privacy filtering. The preceding exchange reconstructs the original function arguments. Removing words from its result does not remove those arguments. | The next model request can contain private words that the result renderer deliberately removed. I did not establish that they are spoken to another person. | Apply one audience-aware filter to the stored request, arguments and result before either history is assembled. |
| 6 | `mind/begun:1095–1098`; `mind/lib:2524–2531,2821–2828`; `mind/lately:36–43,241–264` | The look back refreshes the deeds at the end of the opening. Its preceding function messages remain the ones assembled for the first question. Work can finish between these two readings. | The second model call can see two different states for the same action just when it is deciding whether to do anything further. | Refresh both accounts from the same World reading, or keep the current state in one place only. |
| 7 | `sim/scenes/thought-gave-way.model.json:4–35`; `os/tools/brain-v3-acceptance/check.py:3962–3978` | The fixture now answers two additional judgments. The check accepts any superseded, unbegun talk as the dropped remark and any later voice line without “burning” as the answer to the time question. Neither is tied to the required exchange. | A build can pass while the lamp gives an unrelated answer before its warning. | Match the dropped turn to the chosen remark. Require the expected time answer attached to the person's question before the warning. |

Rows 2–5 expose faults already possible in individual heads. Rows 1 and 6 depend directly on the interaction of the joined paths. Row 7 is a weakness in the combined acceptance check.

### The sections combined by hand

| Join | Verdict | Evidence in the joined tree |
|---|---|---|
| `12d5ecf5de9` — name and overlapping speech | **Both kept correctly.** | `mind/call:1681–1693`, `mind/for_me:162–175,207–235,488–518`. The constructor carries the name evidence and overlap. The comparison checks both the name evidence and the derived overlap. A changed fact can invalidate the previous judgment. |
| `c82500de11d` — stream model and withdrawal model | **Both kept correctly.** | `mind/main:157–175,271–281,451–473`, `mind/route:52–67`, `mind/let_off:61–64`, `mind/model:497–506`. The ordinary judge retains its zero-temperature stream. The withdrawal model gets low reasoning effort. Its empty tools list keeps it out of the tool-specific `/no_think` path. Failure to construct the latter disables automatic withdrawal independently. |
| `c24c8b94a09` — deeds and stale-wish recovery | **The result filtering was kept. The numbered-list race remains.** | `mind/lib:2582–2591,3577–3578`, `mind/acts:1005–1011`. The recorded result loses the refreshed list and its temporary instructions. The separate withdrawal still receives the replaceable list. |
| `a3c531c937b` — deeds and the look back | **Both operations kept. Their readings can disagree.** | `mind/lib:2524–2531,2821–2828`. The model-specific permission to look back survives, as does reporting which model answered. Only the deeds are renewed from current World. |
| `b2dd17c4aac` — exchange and deeds | **Both interfaces kept.** | `mind/lately:64–95`, `mind/begun:968,1095–1098`. The exchange can be read separately from the deeds. The disagreement about completed work described above survives. |
| `582ad22cad1` — withdrawal record | **Type mismatch repaired.** | `mind/let_off:198`, `mind/held:698–715`. The stored tuple now includes the request ID. The shown call still lacks the private flag. |
| Generated catalogs | **Agree.** | `sdk/js/src/catalog.json` and `sdk/python/src/pai/catalog.json` resolve to the same Git blob, `2146256f05`. |

### All 28 original rows

The numbering follows `reads/thirty-heads-as-one.md` at `4af003d703`. **Pending** means the interacting implementation is absent from this trial. It does not count as a repair.

| # | State | Evidence in `e6e48634eb` and consequence |
|---:|---|---|
| 1 | **Still** | `mind/lib:2249–2250,2490–2491,3495–3501,3577–3578`; `mind/let_off:131,167–168`. The original numbered judgment can act on the refreshed list. |
| 2 | **Gone** | `mind/let_off:198`; `mind/held:698–715`. The three-element tuple matches the receiving type. |
| 3 | **Partial** | `mind/let_off:172–180,198`; `mind/acts:984–998,1314–1317`; `mind/lately:131,714–716`. The private result is stripped. The recorded call remains number-only and can pass the private-deed filter. The original request words can still appear for the same person. |
| 4 | Pending | `mind/tasks:290–340`; `mind/lib:3577–3578`. The numbered job handover from `559d0bad79` is absent. Recheck its wish selection across a refresh. |
| 5 | Pending | `mind/begun:980–985`; `mind/tasks:290–340`. The warning about words preceding a name is present. The proposed copying of the entire line into a job is absent. |
| 6 | **Still** | `mind/begun:980–985`; `mind/let_off:110–123`. Only Talk is told that part of the line may have been for somebody else. |
| 7 | **Gone** | `mind/call:1681–1693`; `mind/for_me:162–175,207–235`. Both sound facts survive construction and comparison. |
| 8 | Pending | `msgs/tasks:342,536`; `thought/stream:1103–1111`. The two proposed job-delivery contracts have not arrived together. |
| 9 | Pending | `thought/stream:1107–1110`; `mind/owed:1496–1505`. Thought still supplies no person or cause here. The new personal handover is absent, so its audience cannot be verified. |
| 10 | **Gone** | `act/settings:212–226`. Unknown previous reporting state stays unknown. No invented change from on to off. |
| 11 | **Still** | `skills/lib:8958–8997`; `act/settings:144–152`. A switch effective for this session but unsaved becomes a failed end. A person can be told it failed while the skill is already operating. |
| 12 | **Still** | `mind/lately:135–153,743–769`; `volume/service:372–381`. A matching local deed displaces World's entry. Final effect is read, but the final before-and-after changes are not carried into that local description. |
| 13 | **Still** | `mind/lately:778–791`; `msgs/brain_v3:580–591`; `skills/lib:8978–8991`. The local changes renderer loses each change's persistence result. It cannot say which switch will survive a restart. |
| 14 | **Partial** | `mind/lately:165–170,241–264,753–755`; `mind/begun:1095–1098`. Two accounts already coexist and can contradict each other. The proposed third account is absent. See finding 4 above. |
| 15 | **Still** | `mind/moment:961–975,1009–1017,1209–1223`. A repair identified through `talk.heard` can still be classified as the lamp's own remark when `talk.answers` is absent. The audience and exchange can be wrong. |
| 16 | **Still** | `mind/lately:224,313,496–498`; `mind/moment:407–423`. Talk sees the complete previous answer. The duplicate-answer judgment sees a shortened version. Two answers differing at the end can appear identical. |
| 17 | Pending | `thought/day:104–120`; `thought/stream:2664–2669`. Standing instructions remain. The additional numbered handover list is absent. |
| 18 | Pending | `thought/fits:64–125`; `thought/stream:3069–3073`. Request history is present. The additional job-selection model call has not joined it. |
| 19 | **Still** | `thought/fits:71–80,117–125`; `mind/work:295–310`; `tasks/engine:4368`. Work waiting for the person's answer is called running by the picker. Talk already knows the distinction. |
| 20 | Pending | `mind/remembered:79–84`. The restriction on what wish numbers mean remains. The proposed use of those numbers for jobs is absent. |
| 21 | **Gone** | `light/calls:244–249`; `light/jobs:144,229`. The temporary path uses `asked.ends()`, including a condition without seconds. |
| 22 | **Still** | `mind/acts:171–172`; `mind/lib:3216–3242,3591–3604`; `light/asks:215,388`. A look after a temporary lighting request waits for an outcome before checking whether the light began. It can wait through its allowance even when the requested light is already visible. |
| 23 | **Gone** | `mind/lib:2582–2591`; `mind/acts:1005–1011`. `kept_for_later` removes the refreshed wish list and its temporary instructions before storing the deed. |
| 24 | Pending | `thought/stream:1103–1111`; `tasks/engine:4388`. The new fallback handover and delivery choice are absent. Its obligation to report cannot yet be checked. |
| 25 | Pending | `tasks/runtime/scheduled:136–141`; `mind/owed:1496–1505`. Scheduled work still declares Talk as its source and carries a cause. Recheck this when the returned delivery contract arrives. |
| 26 | Pending | `mind/lately:205–224`. The complete previous assistant message is present. The additional copy into the job handover is absent. |
| 27 | **Partial** | `mind/acts:190–192`; `mind/lib:4235–4239`; `mind/owed:1513–1518`. The immediate correction and a separately owed report can coexist. The final handover is absent. I cannot establish duplicate speech from this tree alone. |
| 28 | **Still** | `mind/moment:532–535,1219–1226,1517–1549`; `mind/lib:2327–2359`. A repair marks the original line answered as soon as the voice request succeeds. The ordinary answer path distinguishes accepted words from audible playback. An accepted repair dropped before sound can leave the original question permanently marked answered. |

**For the 13:00 rebuild**, I would hold automatic withdrawal until rows 1 and 6 are checked against `af19f0b650`. I would also require one completed-job follow-up and one accepted-but-unheard repair. Both exercise disagreements already present in this trial, independently of the outstanding handover heads.
