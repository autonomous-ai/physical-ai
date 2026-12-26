# An answer that was broken off and should go on (read on 7-u5, 27 Dec)

## 1. What happens today

Read at `first/build-7-u5` · `f1a42b69b5`. Paths below start at `os/crates/<program>/src/`. This is a code trace, without playing the lamp.

**The important distinction is between speech that is temporarily silent and speech that has ended.** The first can continue by itself. The second needs the talk to decide whether to continue, and today only an explicit pause reliably gives it that action.

| What the person says | What happens to the answer today | What the talk knows | Can it go on? | Where |
|---|---|---|---|---|
| **“Louder.”** | Speech falls silent while the line is judged. Once accepted as addressed to the lamp, the old answer ends with `user_interrupted`. The new turn can raise the volume through `volume/call`. | The interrupted words, how much was heard and the unwritten or unheard remainder, when available. The volume change has its own result. | **No exact continuation.** It can say something louder or reconstruct the answer. The old answer's remaining words are not kept as a playable continuation. | `speak/desk.rs:358–375,411–445`, `act/lib.rs:2943–2947`, `mind/held.rs:941–964,1009–1016` |
| **“A little slower.”** | Same interruption. The talk can call `set_setting` with `speech_speed`, which travels through `voice/set`. Subsequent speech uses the new speed. | The cut and the setting result. The voice supports slow, normal and fast, with slow at 0.8 of normal speed. | **No exact continuation.** Changing the speed does not recover the answer. Replaying already synthesized audio would also retain the old speed. | `msgs/setting.rs:132–139,260–273`, `act/settings.rs:72–84`, `speak/setting.rs:190–195`, `mind/held.rs:1021–1024` |
| **“What was that word?”** | The old answer ends. The talk gets a new question about its own words. | The estimated last whole word heard and the following words, if the receipt arrived. It knows approximately where the interruption happened. It does not know which word the person found unfamiliar. | **It can explain or repeat a word.** It cannot then reliably resume the interrupted answer. The ordinary cut note is consumed by this clarification turn. | `speak/talk.rs:381–401`, `mind/aloud.rs:642–670`, `mind/held.rs:1065–1077,1141–1151`, `mind/begun.rs:609–632` |
| **“Wait a second.” Then “Go on.”** | A `pause` verdict causes an actual wait. The gate ends the earlier work. The voice reports `user_interrupted`. The next addressed line gets the pause note. | What was heard, what remains and, when the complete answer was written, that the exact rest is available through `[go_on]`. | **Yes, with two limitations.** Generation must have finished and a usable hearing position must exist. It restarts at the preceding phrase boundary, which can be a comma, colon or semicolon. | `act/lib.rs:1937–1950`, `speak/desk.rs:238–247`, `mind/held.rs:244–278,312–319,842–852,954–964`, `mind/lib.rs:2825–2849` |
| **A laugh.** | If hearing reports a wordless sound, the ordinary requested answer can carry on. If it is temporarily uncertain, the voice can wait. A sound ultimately judged a real interruption takes the cut path. | For a wordless sound, the talk usually needs no new turn. If called with no words, it can receive duration, sound level, confidence that a person spoke, whether they faced it and whether recognition failed. | **Usually continues without an action.** If judged an addressed interruption, the same missing continuation applies. There is no dependable fact that the sound was laughter expressing encouragement. | `hear/line.rs:280–314,373`, `speak/desk.rs:302–338,426–445`, `mind/held.rs:1192–1243` |
| **“Mhm.”** | A recognized word can produce a genuine addressed line even when the person means “I'm listening.” In that case the old answer ends. If judged otherwise, it continues. | Whether the line was addressed to it, the words and the current cut. Addressing the lamp and wanting the lamp to surrender the conversation are different facts. | **Unreliable.** The model can understand the encouragement, yet have no exact continuation to choose. It may acknowledge the acknowledgment. | `speak/desk.rs:358–375,411–445`, `mind/aloud.rs:120–147`, `mind/held.rs:968–1017`, `mind/begun.rs:942–954` |
| **A word to somebody else.** | The voice may fall silent briefly. `call/pause.to_others = true` lets a requested answer continue beside the other conversation. A settled verdict addressed elsewhere leaves the answer intact. Unsolicited speech waits. | The provisional destination and final verdict. A speculative cut can be discarded when the line proves to belong elsewhere. | **Yes, automatically, when judged correctly.** The original speech remains alive. Starting it again would duplicate words. | `speak/desk.rs:343–353,411–445`, `mind/aloud.rs:642–670`, `mind/begun.rs:660–685`, contract `0.389` |
| **“Is it raining?”** | A genuine new question ends the old speech. The talk answers the weather question using the available facts or lookup. | That its previous answer was interrupted, together with the heard and unheard words when available. | **It should answer the new question first.** Today it can lose the old answer even if the person next says “Anyway, carry on.” An explicitly paused answer can survive a question in between. | `mind/held.rs:941–964,976–1017,1028–1033`, `mind/lately.rs:276–301`, `mind/begun.rs:609–632,948–954` |

## 2. What the programs already know

| Fact or action | Existing implementation | What is missing |
|---|---|---|
| Somebody has begun speaking. | `hearing/turn` carries the line and its state. `speak/desk.rs:302–338` keeps the unsettled lines. | Nothing for temporarily yielding the floor. |
| Somebody is speaking to somebody else. | `call/pause.to_others`, followed by settled `call/verdict`. `speak/desk.rs:343–375`. | Nothing for an ordinary side conversation. |
| The answer has fallen silent but still exists. | `voice/now {answers, owed, silent, heard}`. `msgs/phrase.rs:189–237`, `speak/serve.rs:774–795`. | The start of the sentence currently being spoken. |
| How much reached the speaker. | `speaker/played` advances actual playback. `speak/talk.rs:381–401` estimates the last whole word from the samples played, in characters excluding whitespace. | The hearing position is an estimate within a synthesized part. It is not an exact word timestamp or evidence of comprehension. |
| The answer ended. | `voice/line.cut`, `robot/outcome.heard` and `act/progress.heard`. `speak/serve.rs:868–917`, `ipc/act_ends.rs:230–244`, `msgs/act_progress.rs:92,207,228`. | A final receipt containing the restart position in the same coordinates. |
| Several speech asks belong to one answer. | `act/talks.rs:191–230` finds the first unfinished part and combines hearing counts across the preceding parts. | Combining sentence positions across parts, including a sentence that spans them. |
| What the model wrote. | `mind/held.rs:210–225,788–836` keeps the answer's words, original line, recipient, decision, marks and whether writing finished. `mind/lib.rs:2983–2990` appends text before sending it. | Keeping this record for an ordinary interruption as well as a pause. |
| What was heard and what remains. | `mind/aloud.rs:642–670,1141–1165`, `mind/bus_door.rs:458–466,621–640`, `mind/held.rs:1065–1096,1246–1258`. | A durable relationship between that remainder and the next suitable turn. |
| What the model sees. | `mind/begun.rs:948–954` supplies the specific cut note or the generic fallback. `mind/lately.rs:289–301,330–332` separately quotes recent speech. | The fallback in `mind/repair.rs:28` says “Repeat what was cut only if they ask for it, and then briefly.” That works against resuming a long answer after a delivery adjustment. Recent history is also limited to 300 characters per quoted portion. |
| Where a sentence ends. | `speak/cut.rs:30–45` recognizes sentence-ending punctuation. `speak/talk.rs:243–255` finds a sentence's sample boundary. `speak/desk.rs:476–505` already uses one to let a timer speak between sentences. | The existing calculation looks forward to the next sentence end. Resume needs the beginning of the unfinished sentence. The initial four-word synthesis fragment is not a sentence. |
| The action to go on. | `[go_on]` in `mind/marks.rs:19,170`; `mind/held.rs:842–852` supplies the words; `mind/lib.rs:2814–2849` inserts them and ignores further generated text. | Ordinary cuts cannot offer the action. The existing action can also restart a paused physical act, so the speech continuation must identify its own target. |
| Ownership and lifetime. | `mind/held.rs:35,272–274,910–916,941–964,1028–1033` already handles the recipient, forgetting, stop, replacement and a ten-minute lifetime. | Extending those protections to ordinary cuts and retiring a continuation on confirmed delivery. |

## 3. One design for all eight

**Keep one unfinished answer. Give the talk one fact and one action.**

### The fact both programs need

For each answer, the voice knows how far playback got. The talk knows which words and actions it produced. Join them by the existing answer and ask IDs.

The missing fact is **the position immediately after the last complete sentence the person heard**.

An illustrative internal record would be:

```json
{
  "answers": "line-17",
  "ask": "say-42",
  "heard": 68,
  "sentence_start": 43,
  "state": "cut"
}
```

`heard` and `sentence_start` use the existing count of non-whitespace characters. `sentence_start` is zero when the first sentence was interrupted. It advances only when the sentence's final sound has been played.

Example:

> Take the first turning on your left. After the bridge, follow the narrow road until you reach the square. The entrance is opposite the fountain.

The person interrupts after “narrow road.”

The talk receives:

> You were explaining the way. They heard the first sentence and the next one as far as “follow the narrow road”. You still have the rest of that answer. `[go_on]` continues from “After the bridge”, including what follows.

The person says “Louder.” The talk changes the volume, receives the result and can write `[go_on]`. The lamp starts at “After the bridge”.

The model chooses whether the new line changes the subject, asks for an explanation, changes how the answer should sound, or leaves the previous answer unfinished. No interruption vocabulary is needed.

### The action

Keep **`[go_on]`**.

| When the model uses it | What happens |
|---|---|
| After a volume or speed change | Complete the setting call first. Synthesize the saved sentence and remainder under the resulting settings. |
| After explaining an unfamiliar word | Say the explanation, then continue from the interrupted sentence if appropriate. |
| After an encouraging acknowledgment | Continue without an unnecessary acknowledgment of its own. |
| On a later request to continue | Resume the retained answer belonging to that person. |
| While the original answer is merely silent | Let the original speech continue. Start no second copy. |
| With no saved continuation | Do not restart an unrelated answer or a physical act. |

The saved answer supplies its original text. The model does not regenerate facts, numbers or instructions already written.

### Who keeps the rest

| Program | Responsibility |
|---|---|
| **`pai-speak`** | Keep sentence boundaries alongside the spoken parts and samples. Publish the provisional position during silence and the final position when cut. Release the old sound after the cut. |
| **`pai-act`** | Preserve the answer's identity and translate positions across its speech asks. Continue to report one terminal outcome for the talk. |
| **`pai-mind`** | Keep the original written answer, recipient, decision, sentence position and remaining marks. Offer `[go_on]` to the appropriate person. Send continued speech through the ordinary speech path. |
| **The model** | Decide whether the conversation still calls for that answer. It may answer an interruption first, continue, wait, or leave the previous subject behind. |

There are two important differences from the current implementation.

1. **Keep the answer until delivery.** `held.rs:842–843` currently takes the paused record when the mark is consumed. If the new speech is refused, interrupted before its first word or fails to start, the record can disappear prematurely. Keep it until the new outcome establishes what was heard. A second interruption advances the original position.
2. **Distinguish complete writing from incomplete writing.** `held.rs:245` requires `whole`, while `mind/lib.rs:2228–2229` sets it only when writing finishes normally. When the original generation was interrupted, retain the words that actually exist and the original question. Let the model finish what was unwritten, with the boundary made explicit. Never claim to possess an exact remainder that was never generated.

### What ends it

- The remaining answer was actually heard.
- The person stops it or withdraws the request.
- The person moves on and the talk settles that the previous answer is no longer wanted.
- A newer interrupted answer takes its place.
- Forgetting removes the originating conversation.
- The existing ten-minute lifetime expires.

A clarification, a change of volume, a change of pace or an intervening person does not by itself erase it. Keep the existing recipient and care protections. A different person must not acquire the original person's answer by saying “Go on.”

**Do not replay completed deeds.** The original answer may have set a timer, changed a setting or started work before the interruption. Resume its words. Preserve expressive marks where appropriate, with the old positions translated to the new start. Do not replay function calls, completed physical actions or other effects merely because the sentence containing them was repeated.

### Contract and bus names

| Existing contract | Reuse |
|---|---|
| `0.346` | Explicit wait, `call/verdict.kind = pause`, `act/request` with `what = wait`, `gate/hold.told_to_wait` and the distinction from stop. |
| `0.389` | `call/pause.to_others` and automatic continuation beside an unrelated conversation. |
| `0.401` | Sentence-aware playback, `speaker/played`, the distinction between a synthesis fragment and a complete sentence, and playing another ask between sentences. |
| `0.405` | `voice/now.answers`, `silent` and `heard`, including the provisional observation before a verdict settles. |
| `robot/outcome`, `act/progress` | Final hearing position and answer identity. Extend these consistently with an optional restart position. |
| `voice/line` | The speech record, including that it was cut. Keep it distinct from the complete private text held by the talk. |
| `act/ask` → `speak/say` | Ordinary delivery of the continued answer, with the current voice settings. |
| `[go_on]` | Existing model action. No second resume function or new public topic is necessary. |

I could not identify a speech contract named `p143` in this commit. `os/docs/contract/0.143.md` concerns attention, `thought/attends` and `body/gaze_command.let_go`. The speech contracts above are the ones I verified in this head.

**For Builder #2, the smallest coherent change is to extend `Telling` and `Paused` to retain an ordinary cut, have the voice supply the last completed sentence boundary, and let the existing `[go_on]` consume that continuation only as its words are heard.**
