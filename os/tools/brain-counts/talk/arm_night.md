# The arm through a night of lists

Run locally on the recorder, in list order. Give one folder or one `bus.jsonl[.gz]` per list. The reader uses Python 3.9+ and the standard library. It makes no network calls and writes no text from the bus, names, conversation IDs or file paths.

```sh
cd os/tools/brain-counts/talk
python3 -B arm_night.py --folded-off --answers replies.csv /path/to/night/*/bus.jsonl* >minutes.csv 2>totals.json
```

Use that glob only for one copy of each list. The replies file must be new. Use `--folded-off` only for an interval independently known to be folded with motor power off. Split the run if the physical reference changes. Power has **no measurement** on these topics. Motor temperatures, a still controller and a missing service cannot establish it.

## Each minute

Rows use receipt time (`at`, Unix ms) in Asia/Ho_Chi_Minh by default. `observed_seconds` counts distinct seconds with any bus messages. Zero counts during breaks are missing evidence. Check `input` in totals for empty lists, bad rows, unlinked actions and ambiguous links.

| check | Meaning against the reference |
|---|---|
| check_motion | A report of standing, transition, a moving joint or a busy body contradicts the reference. Inspect raw vs self vs controller counts. |
| unavailable | Every world sample reports body down with no pose, and no posture or controller sample arrived. Geometry remains unknown. |
| folded | All posture and world samples agree on folded. Check availability and cause separately. |
| partial | Some evidence for folded or unavailable, incomplete agreement. |
| unknown | Missing world or self, or no positive evidence. |
| gap / no_reference | No bus rows / no physical reference supplied. |

Counts are observations, not seconds. `raw_*` comes from body/posture, `controller_*` and `body_busy` from body/now, `self_*` from world/state. The 16:30e controller can omit stand_motion. `body_down` counts non-warning body faults. `body_reason` means the fault carried an explanation. `body_never_reported` identifies the specific missing-service message. A missing report does not explain a physical fold. Compare `wanted` (body/hand) to `*_needs_hand`. If available, separate seat counts distinguish heat until cool, heat until held and strain until held.

## What the minds could have read

Lists contain no model inputs. The `talk_*` and `thought_*` columns reconstruct the shared arm note from the recorded program inputs. Each counts events in their publication minute, never model calls. Each list starts without history.

* Talk counts line decisions with speech or acts (`MindDecision::model_answered`). Use the fresh world view from final hearing/line through mind/decision. A change in arm facts or a gap of a world lease makes the reading uncertain. Missing hearing yields a decision-only estimate. Receipt order is a proxy for what the subscriber saw.
* Thought uses the last world snapshot at or before thought/step.at_us (start, lamp monotonic clock), by world/state.at_ms. Without these clocks it reports a step-only estimate. Both paths respect WorldState::LASTS of three seconds.
* `unknown` means no reliable view. `no_fact` means a view with no arm note. `down` and `cannot_move` distinguish a general fault from an explicit warning. `blocked_with_catalog` means a warning alongside a recorded library containing a non-reflex, non-voice-only choice. Some choices can be light alone. No catalog observation means unknown. The tool schema for a particular request isn't recorded.

## Answers

Count one nonempty lamp reply per voice/line.answers in each list, in order of first receipt. Cuts count once and have a flag. Unaddressed remarks are separate. Only explicit ID links join decisions, requests, turns, progress and body/now. A move can finish before the line arrives. An ambiguous or unlinked chain stays out.

* `answer_attempt` counts replies with a body choice/request, a move that began or returned not_there, or a linked playing body. This measures the program's move classification. A library act may have only light. An act request by itself is in `answer_act_asked` and a passed turn is separate. Check `answer_body_playing` for actual controller evidence. An end with began=false is never a start.
* `answer_attempt_despite_warning` needs a stable explicit warning. `answer_attempt_after_refusal` requires a prior move refusal in self.last or self.passed at the final heard line. That history need not survive prompt filtering. A later refusal cannot explain the earlier choice.
* `promise_or_attempt` gives the union as [confirmed, possible] among recorded replies. `including_failure_words` also includes reports of inability. Neither sum double counts a reply. These ranges concern unreviewed speech given the observed commands. They cannot bound missing bus data.

For meaning, review the replies privately at the recorder in the order of replies.csv. Mark a commitment or claim to perform a move as `promise`, a report that the attempted move failed as `failed`, both as `both`, otherwise `neither`. Use `unknown` for withheld or uncertain words, including an uncertain cut. A description of a possible move alone is no promise. Rerun with the same lists and `--labels verdicts.txt` (one code per reply, no header). The reader never guesses a promise from a move or from a list of phrases.

## Reproduce the program check

`python3 -B -m unittest test_arm_night` checks the reader. To test the real prompt functions at 16:30e, from the repository root use a disposable source tree.

```sh
scratch=$(mktemp -d)
git archive a3a77b0dc8 os | tar -x -C "$scratch"
cat os/tools/brain-counts/talk/arm_offer.rs >> "$scratch/os/crates/mind/src/tests.rs"
(cd "$scratch/os" && cargo test -p pai-mind --lib arena_night_offer -- --nocapture)
```

The probe supplies two installed moves. In all five cases talk still lists them and offers the act tool. With stale body and no pose, both arm notes explicitly say no move will play. With the same fault and folded pose, both give posture and the general fault only. Waiting for a hand restores the explicit warning. A past not_there alone or missing information gives no warning.

At this commit, mind/src/now.rs builds the note. mind/src/begun.rs builds the offer separately from the files published by pai-act. act/src/lib.rs maps NotConnected to not_there after a call. What the offer lacks is the current availability of the parts each act needs. The probe exercises prompt construction, never an answer from a model or a motor.
