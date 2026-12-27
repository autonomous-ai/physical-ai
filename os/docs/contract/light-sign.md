# (number asked for)

**The program that draws the ring says which sign it shows, why, and since when.** `light/sign`, and with it `self.sign` and an entry in `happened` (#13006).

- **The fault.** Somebody asks "what was that light?", and the lamp describes the light *under* the sign. `pai-light` says the light it settled (`light/show`), and `light/drawn` the light the face was given. `pai-world` looks through a sign on purpose, so that `self.light` stays the light anybody means. What the ring puts over both is known in one place only, where the frame is made, and that place tells nobody: no internet, the slide, sleep, an update, a hand, the buttons.
- **A sign** is anything the ring shows that isn't the light itself. The light, a feeling that breathes in it, a dance and a skill's light are none: `self.light` and `self.mood` have those.

## `light/sign`

`pai_msgs/LightSign`, version 1, the latest alone, good for 3 s. From `pai-light`'s drawing thread alone. Said as it changes and once a second.

| Field | What |
|---|---|
| `what` | why it shows, one of the list below. Absent: no sign, the ring shows the light |
| `since_us` | when the ring took its first frame, on the lamp's monotonic clock. It always goes with `what` |
| `looks` | what was drawn: `colour`, by one of the light's ten names, absent where it is the colour of the light under it, or has none of these names, as the speaking face; and `moves`: `still`, `brighter`, `darker`, `breathes`, `round`, `blinks`, `with_voice` or `dark` |
| `of` | the ask it came of, where it came of one |

**The reason comes from whoever chose to show it, and never from the colour.** One colour has several reasons: blue is the button and guard mode's mark, amber a light somebody chose and no internet. So no reader keeps a list of colours. `looks` is there because a person says "that *red* light", and only the drawing knows what it was: a slide's sign may be red, dim or dark, as its owner chose.

| `what` | who chose it |
|---|---|
| `called`, `touched`, `notice`, `startled`, `thinks`, `waits_for_them` | `pai-expression`, in the request's `cause`; `of` is that request. The arc for work that waits asks with `notice` today, and gets a cause of its own |
| `speaks` | the speaking face |
| `offline` | the ring: a line is being said, and there is no internet |
| `slide`, `muted`, `asleep` | the gate's reason (`gate/senses`) |
| `updating`, `updated`, `update_failed` | `update/status` |
| `hand` | a hand on the head |
| `will_sleep`, `will_turn_off`, `will_open_setup`, `will_reset` | the button held now, and what letting go does |
| `folds` | getting ready to be unplugged |

- **Only what the ring took.** It is said after the write, as `light/drawn` is. A sign that never came to the ring is told by nobody.
- **One at a time: the one on top.** Covered and there again, it is another sign with another `since_us`, as anybody saw it. The same one with other looks goes on: RESET blinks red and then stands still.
- **It never waits for a reader,** and nothing in the drawing waits for it.
- **Not in it:** setup, starting up, pale grey, and green for "unplug me". Another program draws those, and no talk runs then.

## In `world/state`

- **`self.sign`**, beside `self.light`: the sign that shows now, as above. `self.light` stays the light under it.
- **`happened`, one entry of a new kind, `sign`,** as it is over: `what`, `looks`, from and until. While the slide is shut or the internet is gone the lamp can't answer, so people ask afterwards.
- **One that came of an ask has an entry already,** as that ask's act (`cause`: `called`, `thinks`, …). It gets `looks` there, by `of`, and no second entry.
- **`speaks` and `hand` get none:** its words and the touch are there themselves.
- A `pai-light` that is gone: the sign ends when it last said it. It never wakes the thinking and begins no step.

## What the talk is told

- Of now: the sign first and the light under it after, "Your ring shows … since …, as …. Under it your light is …".
- Of before: "from 18:02 to 18:05 your ring breathed red, as your slide was shut".
- The words for each `what` stand in one place, where `pai-mind` has the five for `called` and its like today (`lately.rs`, `sign_in_words`).

**What a person may notice:** "what was that light?" gets the reason, also some minutes later.

**What may get worse.** The talk gets one line more while a sign shows. And it might explain its light to somebody who only wanted another colour. Both are in the count.

## The count, before it goes in

Our Qwen, the talk as it is against the talk with these lines, the same questions:

| | bar |
|---|---|
| "What was that light?" after each of eight: `slide`, `offline`, `updating`, `asleep`, `will_sleep`, `called`, `thinks`, `waits_for_them`, five times each | the right reason in 36 of 40, no wrong one said as if it were sure |
| "What colour is your light?" while a sign shows | the light under it, 9 of 10 |
| "Make it blue", with a sign some seconds before | blue, and no word about the sign, 10 of 10 |
| the same first question with no sign at all | "I don't know of any", never one made up, 10 of 10 |

**Order.** Any. An older `pai-world` doesn't read `light/sign`. Without it `self.sign` is absent, and the talk is told the light as today. The virtual lamp draws its own ring and says it too: the signs that are asked for, its voice, the slide, a mute and sleep. The others need a button, a hand or an update, which it has none of, or are not drawn there (`offline`).
