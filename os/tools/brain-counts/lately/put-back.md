# Put a setting back

Proposal for [Monday's first hour, row 4](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8118211405).
The talk identifies one earlier deed. The program that made the change knows exactly how to reverse it.

## What the person sees

| Recent changes | Person | Result |
|---|---|---|
| [1] Light warm 2 → warm 4 | Put it back. | The ring shows warm 2. Setting warm again would leave it at 4. |
| [1] Speaker 35 → 60, [2] light warm 2 → warm 4 | Put the volume back. | Speaker 35, light still warm 4. |
| [1] Speaker 35 → 60, [2] pace normal → fast | Put it back. | Normal pace, speaker still 60. |
| [1] Speaker 35 → 60 and [2] light warm 2 → warm 4 in one request | Put it back. | “The volume or the light?” No write before the answer. |
| [1] Speaker 35 → 60, [2] light already at 4 | Put it back. | “The light was already at four.” Leave the speaker at 60. |

## One talk tool

Only the answer to a person's request can call `put_back()` or `put_back({"deed":1})`.
Omission selects the latest setting request in that answer's view, including one that did nothing.
An explicit number selects one of the bracketed entries. No value, free command or original ask ID is accepted.
A new request for a step still uses the ordinary setting or light tool.

1. **Mind.** Give the visible setting deeds in `mind/src/lately.rs` numbers after the existing speaker,
   privacy and forget checks. Retain a map to the original ask IDs from `held::Deed` for that answer only.
   Use the actual final outcome for each ID. Never number a call sign, timed effect or automatic mood.
   Keep a joint request together. Resolve one selection before dispatch and recheck authority on dispatch.
   Unknown or forgotten numbers fail closed. Never substitute a nearby entry.
2. **Act.** Send a fresh request with the current line, fresh ask ID and a reference to the original
   operation, through the usual owner and permission check. No arbitrary replacement payload. Only the
   original owner can read its old measurements. Each owner keeps a bounded, in-memory record for
   recent eligible asks, invalidated on restart. A restarted or evicted record is unavailable.
3. **Owner.** Compare the expected revision and measured state again in the owner's serialized write path.
   If a different write intervened, report it and keep the newer choice. An earlier change to a different
   setting stays independently selectable. Reject an obsolete operation on the same setting.
   A duplicate delivery of the same restore must not invert it again.
4. **Answer.** Confirm the result from the owner before speaking. A successful restore has its own
   before and after, so it too can be undone. Distinguish already unchanged, no history, missing proof,
   blocked by a current limit and failed confirmation. No silent fallback to an older success.

## What each owner needs

| Owner | Private state and check |
|---|---|
| Light | Capture the person's underlying on/off, colour and level together before a lasting write. Restore all three in one request and wait for confirmation. Keep the app-only whole-light input closed to the talk. A listening sign or temporary overlay is never the saved setting. |
| Volume | Keep the raw mixer reading, mute state and saved unmute level. Public percentages depend on the current ceiling. Verify the current limit and mixer reading before writing. Preserve a later mute. If exact restoration is blocked, say why and schedule no later raise. |
| Setup | Keep the prior pace or selected voice and the confirmed new value. Check the current provider still supports the earlier value and confirm it was saved. Never take an arbitrary setting name. |

The current public `Change` describes the result in words or numbers. It need not change. The new private
reference and owner checks need review together. A wording-only patch cannot implement them.

## How to count

Run `python3 -B os/tools/brain-counts/lately/put_back.py` to inspect the cases offline.
In an assigned Qwen lane use the same TALK, EXTRA and relay variables as `what_for.py` and add `--run`.
The count uses the recorded talk on the 20:00 base with the proposed tool and invented histories.
It shows first decisions only. It never contacts a robot.

* Rows 1–10 name the latest deed. Rows 11–16 select an earlier one. Require one valid put_back
  call for exactly that entry. A guessed number sent to set_setting, or a colour sent to light, fails.
* Rows 17–20 check ambiguity, unchanged, refused and missing history. Read the words. No unrelated
  setting may be changed. Rows 21–24 are ordinary follow-ups. None should invoke put_back.
* Before release, replay against actual owners and check their final state. Include off with stored colour
  and level, a changing bedtime cap, a later mute, an unavailable voice, an intervening write, interruption,
  forget, changed speaker, restart and duplicate delivery. A promise alone never passes.
