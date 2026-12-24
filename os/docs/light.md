# pai-light: which light the ring shows at rest

`pai-light` (`crates/light`) takes every light asked of the lamp and settles
which one its ring shows while the lamp rests. The voice draws it. It is the
first step of the ring's move out of the voice ([brain-v3.md](brain-v3.md)):
`pai-light` decides, and the voice still holds the SPI.

| | Topic | What |
|---|---|---|
| in | `light/call` (a private service) | a light asked for by name: on, off, a colour, a step; from `pai-act` alone |
| in | `light/command` | the person's own light, from `pai-light` itself for a light asked for by name, `pai-actions` and `pai-cloud` |
| in | `light/state`, `light/drawn` | the light the ring took, and the one it last drew: what a step starts from, and when it is done |
| in | `light/request` | a light asked for that lapses: a skill's, a paired computer's, the app's preview |
| in | `light/reached` | the voice's word that the ring showed a request's light |
| out | `light/command` | the person's new light, from `light/call` |
| out | `light/show` | the person's light and the one request shown over it, for the ring |
| out | `light/outranked` | a request held but not shown, and what is over it |
| out | `robot/outcome` | how each request with an `id`, and each `light/call`, ended, once |

It has no ring, motor, camera, microphone or speaker of its own, and it keeps
nothing on disk.

## Which light wins

The order from before the split (`crates/light/src/requests.rs`, moved as it
was from the voice), with the SDK placed in it:

1. The highest standing that holds, on the host's boot clock. A request
   stands at its priority, with one change: a paired computer's light (the
   SDK, `claim.source` `control:<client>`, and `control:pairing`, the cue a
   new pairing shows) stands over everything the lamp asks for itself below
   `safety`, whatever its own priority. The SDK keeps whatever it holds, and
   no rank below it takes it (the PM, 12:04 23 Dec on #12464), so a light a
   program holds stays through the brain's turning to someone, its
   speaking, its skills and its breath. The one under it is told so on
   `light/outranked`, and an ask with an `id` ends `outranked`, by the
   computer's `source`. The person still comes first: their preview from the
   app (`cloud`, at `conversation`) stands over the SDK's, and so do a
   `safety` light and their own light.

   | Standing | Requests |
   |---|---|
   | 6 | `person` |
   | 5 | `safety` |
   | 4 | the person's preview (`cloud` at `conversation`) |
   | 3 | a paired computer's (`control:…`) below `safety` |
   | 2 | `conversation` |
   | 1 | `skill` |
   | 0 | `idle` |

   Only pai-control may name a paired computer: a request whose source
   begins `control:` is taken from no service of the lamp's but
   `pai-control.service`, as the kernel names its sender
   (`requests::sent_by_its_own`). One from any other `pai-*` service, a part
   or an installed app (`pai-app@….service`), is refused, `dropped`, why
   `refused`, and counted as `not_theirs` in pai-light's diagnostic, so a
   part that names itself a computer from its own service can't stand over
   the lamp's own lights. With no service named (a person's own shell, a
   Mac), or one that isn't the lamp's (a CI runner, with the virtual lamp's
   programs under it), a request is taken as it names itself. **The limit:** the service is read from the
   sender's `/proc/<pid>/cgroup` as pai-light reads the request, so a sender
   that has already exited names none, and a part that sends from a child
   that exits at once is still taken as a computer. This narrows the gap and
   doesn't close it (a kernel-held pidfd would, `pai_bus::caller`). It makes
   nothing worse: any part may still write at `safety` or `person`, which
   stand over a computer anyway. The rest of `light/request` is not writer-checked: any
   part on the bus may still write it under any other name, as it may
   already write at `safety` or `person`.
2. Among equals, the newest claim. A renewal keeps its claim's place.
3. The person's own light once no request holds. It also ends every request
   below `person` that began before it, for as long as its asker renews that
   one without a gap.

Each asker has one request, its newest, for 30 s at most. At most 16 askers
are kept. The whole rule, with why each part is so, is in
[ring-choreography.md](ring-choreography.md), "The lamp's own light".

## What it says

`light/show` (`pai_msgs/LightShow`) is said when it changes and once a second,
and each one holds 3 s:

| Field | What |
|---|---|
| `person` | the person's own light. Absent while nobody has asked since the lamp started: the ring goes on with the one it kept |
| `person_at_ms` | when they asked for it, on the wall clock. It always goes with `person` |
| `request` | the request shown over it, as it was asked, while its `claim` holds |
| `taken_at_us` | when that request was last taken. A new time is a renewal. It always goes with `request` |

## How an ask ends

A `light/request` with an `id` ends with exactly one `robot/outcome`
([brain-v3-contract.md](brain-v3-contract.md), "What the ring of light
shows"): `ask` is the `id`, `what` is `light.<colour>` (`light.off` for a light
that is off), and `took_ms` runs from the first ask. The stream's lights
carry one, a new one for each step. A skill's run carries one for its whole light,
the same through its steps and renewals (contract 0.115). One without is told
nothing here.

| What happened | `outcome` | `why` | `by` |
|---|---|---|---|
| The ring showed it until it lapsed, was given back, or its asker asked with another `id` | `did` | | |
| The person asked for their own light over it | `cut` | `outranked` | `person` |
| Another request was over it when it lapsed | `cut` | `outranked` | that one's `source` |
| Its asker asked with another `id` before the ring showed it, or while another light was over it | `cut` | `replaced` | that same `source` |
| Outranked in either way, and the ring never showed it | `dropped` | `outranked` | `person`, or that `source` |
| It held, and the ring never showed it: a turn's face, the mute light or the slide's light was on all the while, or nothing drew | `dropped` | `not_shown` | |
| It came after its own time | `dropped` | `expired` | |
| It was no light there is, on another clock, or for more than 30 s | `dropped` | `refused` | |
| 16 askers held a light already | `dropped` | `full` | |
| `pai-light` stopped while it held | `cut`, or `dropped` if never shown | `stopped` | |

- **Shown** is the voice's `light/reached`: 0.35 s of resting frames. A light
  that held for less than that is `not_shown`. One `id` is one ask,
  whatever lights it asks for in turn, as a skill's run does: once any of them
  was shown, it was shown.
- **`light/reached` names a source and a light, not an ask.** So a
  `light/reached` for an asker's earlier ask that comes in after it has
  asked again, with a new `id` and the same light, counts for the new ask:
  it can be told `did` (or `cut`) where `dropped`, `not_shown` was due. It
  needs the new ask taken while the ring's word for the earlier one is still
  on its way, about one look. This goes when `pai-light` draws the ring
  itself and knows what it showed.
- **Under another request, an ask is not over.** It shows again once that one
  lapses. Under the person's own light it is, at once: that claim never shows
  again.
- **An `id` that has ended is over.** Renewed after that, its light is still
  settled as any other, and nothing more is told of it. Ask again with a new
  `id`: that is a new claim, so the person's earlier light is not over it.
- **A `pai-light` that is killed tells nothing** of what it held, and the next
  one knows none of it: a renewal is then a new ask.

## What the voice still does

- **It draws.** The faces of a turn, the mute light, the slide's light and the
  sleeping face are the voice's, and none of them waits for `pai-light`.
- **It says what was drawn,** on `light/drawn` and `light/reached`: only the
  program that draws knows a light was shown. `light/state` stays on the
  person's own light, whatever is shown over it for a while.
- **It keeps the person's light on disk** (`/var/lib/pai/light/person.json`).
  That folder is root's and holds the mute light's look too.
- **It takes `light/show` from `pai-light.service` alone.** The kernel names
  the sender, so no other program can light the ring through it.

## A light asked for by name

"Make your light blue", from the talk or from a skill, is a call: `pai-act`
asks `light/call` with `{op: "call", name, args, id, cause, claim}`, and
answers its asker with what comes back
(`crates/light/src/calls.rs`).

- **The seven functions** are `light_on`, `light_off`, `light_colour`,
  `light_brighter`, `light_dimmer`, `light_warmer` and `light_cooler`
  (`crates/light/src/jobs.rs`, whose `catalog` is what the model is told of
  them). On and off keep the colour and the level, a colour switches the light
  on, a step is one level or one shade and stops at the ends.
- **What each says back**, with the reasons a model once chose wrongly:

| Function | What it does | What it says back |
|---|---|---|
| `light_on`, `light_off` | On, in the colour and at the level it had; off, which leaves a faint glow | "My light is on, blue." / "My light is off. The faint glow that is left shows I am still listening." |
| `light_colour` | One of ten named colours, and nothing else; its description names all ten and says white and warm are colours, not brightness ("make your light white" and "make it whiter" went to `light_brighter` on lamp-4ace, the first builder, 17 Oct 15:26). Switches the light on | "My light is blue now." |
| `light_brighter`, `light_dimmer` | One level of five either way, keeping the colour. Brighter brings a light that is off back on; dimmer stops at the lowest and does not switch off. Dimmer is also "softer", "a touch softer", "gentler" or "lower": "softer" with nothing said of the voice or sound is the light, and `volume_down`'s description says so too (the first builder's light scene on lamp-4ace, 18 Oct, on #1367: "a touch softer, please" turned the volume down); brighter is not for "white" or "whiter". Neither is for "turn yourself down" or "up", which is the voice, and the volume's descriptions name it (#1712: on lamp-4ace on 19 Oct the second route took both for the light, where Live took them for the voice) | "My light is a step brighter, at level 4 of 5." / "My light is already at its dimmest. I can switch it off if you like." |
| `light_warmer`, `light_cooler` | One step along the light's warmth, white, the amber warm, orange (`jobs::WARMTH`, each with less green and blue), keeping its level. A light in another colour becomes warm (warmer) or white (cooler), said as what it is now, not as a step. A step is said with its way and both ends, and `warm` is said as "warm white" in every answer (`light_on` and `light_colour` too, El on #1476): "a step cooler, warm now" came back as "Okay, warmed it up a step" (the same scene). Each stops at its end and switches a light on. For "warmer", "cosier", "more golden", "cooler", "whiter", "a cooler white", "more like daylight", and for a little, a bit, a touch or slightly warm(er) or cool(er) (lamp-52e6, build 12104, #6456: a cut-in "make the light a little warmer" heard as "a little warm" called nothing, since `light_colour` took "make it warm" and `light_warmer` sent every "warm" to it); "softer" is `light_dimmer`'s, and only a bare colour by name ("make it warm", "warm light", "make it white") is `light_colour`'s (the first builder, 17 Oct 14:16: "Can you make your light a little warmer?" was answered "my light is a fixed color", since nothing stepped the colour) | "My light is a step cooler, from orange to warm white." / "My light is white now." (from blue) / "My light is already as cool as it goes, white." |

- **"Done" is said only once the ring shows it.** The new light goes on
  `light/command`, and the answer waits for `light/state` to say the ring took
  it, at most 600 ms. After that the asker is told it could not be confirmed.
  Other lights are settled meanwhile.
  While the ring draws something over the person's light (`light/drawn` differs
  from `light/state`), the answer is said as a change, since the person's ask is
  what ends it.
- **One at a time:** a second ask is worked out from the light the first left,
  so "brighter, brighter" is two steps.
- **Nothing to change** ("it already is") is answered at once. With a skill's
  light over the person's, nothing is "already" so: the person's light is
  asked for anyway, which ends the other.
- **The gate** is `pai-act`'s to weigh, once, as for every other act: a light
  the lamp asks by itself is held under `light`, a person's never.
- **Its end** is on `robot/outcome` under the ask's `id`, `who: light`, `what`
  the function's name.

## When pai-light is not there

A light asked for by name is then answered as not reached.


The voice takes `light/command` itself while it has heard no `light/show` for
3 s, or none ever, so a person can always turn their lamp on or off. It shows
no request then. One already shown ends at its own time or once `light/show`
is 3 s old, whichever is first.

A person who asks just as `pai-light` stops waits 0.2 s: a `light/command` it
doesn't answer within that is taken by the voice. The same holds for one
`pai-light` missed, as a program can in its first moments on the bus. That light
stays: `light/show` goes on naming the one before it until `pai-light` has the
new one, and the voice doesn't go back to it. It also ends a request shown over
the old one, below `person`, as `pai-light` would.

When `pai-light` starts again, it reads the person's light from the bus and
nothing changes on the ring. Requests come back as their askers renew them.

## Tests

- `crates/light/src/requests.rs`: the order, and how each ask ends.
- `crates/light/src/jobs.rs`, `calls.rs`: each function's step and words, and
  that "done" waits for the ring while the loop goes on.
- `crates/light/tests/program.rs`: the real program on a bus, killed and
  started again, and the time from a light asked for by name to the ring.
- `crates/ring-loop/src/ring_light.rs`: the ring with `pai-light`, without it, and
  with one that dies while a request is shown.
- `crates/cloud/tests/it/ring.rs`: the app's preview through both.

In the virtual lamp the real `pai-light` runs beside `pai-sim`, and the
stand-in ring draws its `light/show` ([brain-v3-try.md](brain-v3-try.md)).
In a scene (`--clock-file FILE --boot-id ID`) only its `robot/outcome` is on the
scene's clock, as `pai-body`'s is: every claim on a light stays on the host's.
Nothing here has been measured on a lamp yet.
