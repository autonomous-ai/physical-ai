# pai-light: which light the ring shows at rest

`pai-light` (`crates/light`) takes every light asked of the lamp and settles
which one its ring shows while the lamp rests. It draws the ring too
("Who draws the ring" below).

| | Topic | What |
|---|---|---|
| in | `light/call` (a private service) | the `light` tool: on, off, a colour, a level, a step; from `pai-act` alone |
| in | `light/command` | the person's own light, from `pai-light` itself for the `light` tool, the app and a person's program (its `light/command`, which `pai-bridge` asks of `pai-act`) |
| in | `light/state`, `light/drawn` | the light the ring took, and the one it last drew: what a step starts from, and when it is done |
| in | `light/request` | a light asked for that lapses, from `pai-act`: a skill's, a paired computer's, the app's preview; and a program's, from `pai-bridge` |
| in | `gate/hold` | whether the lamp may have been told to stop (`why: "maybe_stop"`), from `pai-gate` alone |
| in | `light/reached` | the ring's word that it showed a request's light. Said of the sign that the lamp thinks, it counts for the light under it as well, where the sign has just that light: one asked for in a talk has then begun, before the lamp speaks |
| out | `light/command` | the person's new light, from `light/call` |
| out | `light/show` | the person's light and the one request shown over it, for the ring |
| out | `light/outranked` | a request held but not shown, and what is over it |
| out | `act/progress` | how each request with an `id`, and each `light/call`, ended, once |
| out | `act/progress` | the same end, by the same call; and before it `started`, once, as the ring first shows the light |

It has no motor, camera, microphone or speaker of its own.

## Who draws the ring

`pai-light` does, with `--draws CEILING` in its unit (contract 0.285), or it
stays dark. The ring never has two writers:

- Its unit says `Conflicts=pai-voice.service`: the old voice, which drew the
  ring before, can't run beside it.
- Each start of it opens the ring like an eye: its unit wants
  `pai-waking.service`, whose face shows until `pai-light` asks for the ring
  ([ring-choreography.md](ring-choreography.md), "The waking face").
- While something else has the ring's device, `pai-light` says so once, asks
  again each second and draws nothing.

What it draws (`crates/light/src/ring.rs`):

| The lamp | The ring | From |
|---|---|---|
| rests, listens or thinks | its own light, as settled below | `light/show`, read by the loop |
| is spoken to and can't reach the internet | the offline breath | `hearing/turn`, `robot/online` |
| speaks | the speaking face, a mouth at the foot of the ring that opens as loud as its voice sounds; not while its answer stands still because somebody speaks | `voice/state`, `voice/now`, `speaker/played` |
| has its privacy slide closed | the red breath, or the look the person chose | `gate/senses`, `why: "slide"` |
| was put to sleep | the person's light, at most one level down while the body is folded, else the asleep face. Their light keeps to the night's limit there too, also to one that begins or ends while it sleeps, and what they set it to meanwhile shows at once: "off" is dark | `gate/senses`, `why: "put_to_sleep"`; `output/caps`; `light/state`; `world/state`'s `self.posture` |
| has started and isn't ready: it doesn't hear, understand or speak yet | the waking face, which `pai-light` leaves on the ring until it has had the ring once; a light that somebody asks for since the start (`light/command`) takes the ring all the same; a closed slide, a mute and sleep show at once, dark too: the waking face is asked to go | `world/state`'s `self.ready`, `gate/senses` |
| is muted another way, or the gate says nothing | dark; on a lamp without a slide the asleep face | `gate/senses` |

- **The gate's word lasts as long as it says** (`GateSenses::LASTS`). Without a
  newer one no light says that the lamp hears.
- **It has a thread of its own,** so that a slow write to the ring never holds
  up an ask. If that thread dies the program ends too, and systemd starts it
  again. While the ring isn't drawn, `diagnostics` says so.
- **It keeps the person's light** in `/var/lib/pai/light`, where the voice did.
- **What it can open.** It runs as `pai`, with one right more
  (`CAP_DAC_OVERRIDE`), as the ring's device, that folder and the waking
  face's socket are root's. Of `/etc`, `/run` and `/var/lib` it sees only what
  it uses, and of the devices only the ring's.
- **A press on the button** (`controls/touch_state`) is felt as a hand on the
  head is: the ring warms and brightens at once and fades again, however short
  the press. The two brightest lights have no room for more, so for either
  touch they turn amber or white for that moment, whichever is farther from
  their own colour.
- **Not there yet:** the point that goes round while it thinks, as
  `pai-expression` learns that from the old voice's `voice/state`; and the
  listening face on a tap's "hm?", which nobody says on the bus without the
  old voice.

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

   **Who may ask here:** of the lamp's own services `pai-act`, which checks
   who asks it, and `pai-bridge`, for the programs of people and of installed
   apps, until the bridge asks `pai-act` too. The bridge cannot name a paired computer
   (`control:…`) or the call sign (`expression-called`). The kernel names the sender (`requests::sent_by_its_own`).
   One from any other `pai-*` service is refused, `dropped`, why `refused`,
   and counted as `not_theirs` in pai-light's diagnostic. With no service
   named (a person's own shell, a Mac), or one that isn't the lamp's (a CI
   runner, with the virtual lamp's programs under it), a request is taken as
   it names itself. **The limit:** the service is read from the sender's
   `/proc/<pid>/cgroup` as pai-light reads the request, so a sender that has
   already exited names none, and its request is taken. This narrows the gap
   and doesn't close it (a kernel-held pidfd would, `pai_bus::caller`).
2. Among equals, the newest claim. A renewal keeps its claim's place.
3. The person's own light once no request holds. It ends earlier requests below
   `person` even when renewed without a gap. The sign of a call follows the
   new setting for the remainder of its own claim.

**When somebody calls**, `pai-light` first settles the colour as usual.
The lift and the circling point (`expression-called`) use that colour.
The colour keeps its owner, order and expiry. A mark in an answer can
supply the colour only while it would itself be showing. A safety light,
a paired computer and the app's preview still have the ring to themselves.

While somebody speaks, that sign goes with their voice: the light stands at
the bottom of the ring and goes up both sides, to the whole ring at their
loudest (`voice/level`, from `pai-hear`). One level up alone can't be seen
over a light that is already bright; how much of the ring is lit can, with
the rest of it out: a tenth of a light looks lit on the real ring. Once it has gone with a voice, the ring
stays at its lowest as they fall silent, until the sign ends: it would else
light up whole just as nobody speaks any more.

**While it isn't known whom a line is for**, the lamp shows that it hears somebody (`hears`), and no more: one pixel at the
very foot of the light that stands goes out softly as they speak, and one on each side of it goes down with it, further as they are louder. It comes back
as they fall silent, in under a second. No pixel gives more than that light, whoever's it is, and the ring as a whole gives more than nine
tenths of it, as somebody may read by it; and it goes with their phrases and not with each syllable, since most
lines beside a lamp are for somebody else. `pai-expression` asks for it (cause `hears`) from the line's beginning, whoever says it, until `call/verdict` settles it.
It is no light and no act: `light/show` has its claim in a field of its own, `hears`, beside the light that stands, and its end is told
to nobody. Not over a light that is out, one drawn pixel by pixel, a paired computer's, the app's preview or a safety light, nor under the sign that
the lamp listens or thinks. After a stop it waits for the hold's end, as any light of the lamp's own.

**The states of a talk are on `light/sign`**, in `what`, one at a time and by what the ring took:

| `what` | The lamp | The ring |
|---|---|---|
| absent | nobody speaks | the light |
| `hears` | hears somebody, and doesn't know yet whom it is for | the light, its foot going softly with the voice |
| `called`, `touched` | listens: the line calls it or seems to be for it, or a hand opened its ear | lit from the bottom up both sides with the voice, the rest out; after the line at its lowest, until the line is judged |
| `thinks` | thinks of its answer | a point goes round |
| `speaks` | talks | the speaking face, with its own voice |

The sign carries its own ID on `light/show`. The ring confirms the
colour and level it drew on `light/reached`. Neither the sign nor the
colour it uses is reported as `outranked` by the other. The sign never
writes `light/command` or changes the stored setting. See
[the call and its answer](alive.md) for levels and the return to off.

Each asker has one request, its newest valid one, for 30 s at most.
An expired request releases the light only with the same ID or no ID.
With another ID it ends as `expired` and leaves the current light alone.
At most 16 askers are kept. The whole rule, with why each part is so, is in
[ring-choreography.md](ring-choreography.md), "The lamp's own light".

## What it says

`light/show` (`pai_msgs/LightShow`) is said when it changes and once a second,
and each one holds 3 s:

| Field | What |
|---|---|
| `person` | the person's own light. Absent while nobody has asked since the lamp started: the ring goes on with the one it kept |
| `person_at_ms` | when they asked for it, on the wall clock. It always goes with `person` |
| `request` | the request shown over it while its `claim` holds. A call carries the colour and level to draw |
| `taken_at_us` | when that request was last taken. A new time is a renewal. It always goes with `request` |
| `chosen` | the light as the lamp chose it by itself, while `request` has what it feels breathing in it (contract 0.459) |
| `more_at_ms` | when somebody last asked for the most light there is: a limit on the light whose window that word fell in lets it go until the window is over (contract 0.510) |
| `under` | while `request` is a sign (it hears, thinks or notices someone), the request it is shown over, without pixels or a drawing: the lamp's light, also one asked for while the sign is up (#13320). Absent with only the person's light under it. `world/state`'s `self.light` is this one |
| `hears` | a claim: while it holds, the lamp hears somebody and doesn't know yet whom the line is for, and the foot of the light that stands goes with their voice (contract 0.611). Never beside the sign that it listens or thinks |

**Whose a light is decides its name.** The ring keeps one light for each name (`claim.source`), and the rank
decides between names. So what one asks never takes the place of another's:

| the light | its name | rank |
|---|---|---|
| for a while, asked for by a person ("blue for ten minutes") | `light-theirs` | `conversation` |
| marked in the lamp's words | `pai-act-said` | `conversation` |
| for a while, the lamp's own idea | `light` | `skill` |
| an act's (a dance), or a colour of the thinking's with no time | `pai-act` | its asker's |

An idea of the lamp's own waits under a light that somebody asked for, 30 s at most, and is then told as `dropped`,
`outranked`, by that name. `world/state`'s `self.light` has all four as the lamp's (`whose: lamp`), with `asked_by` for one
a person asked for.

**A light the lamp chose by itself is part of its mood.** The stream asks for one often, for 10 to 60 s, and
it would cover the feeling's own light (`expression-feeling`, at `idle`). So while a feeling breathes at rest, it
breathes in the chosen light: with the feeling's pace, depth and shape, down from the light's own level. A
light at level 1 has nothing under it: `request` then says 2, and the ring keeps the breath under what a light at 1 does
at rest, so one the lamp turned down gets no brighter for a feeling, beside somebody asleep perhaps. The colour stays as chosen. White goes a little cool with
a cold feeling, as at rest. It stays as it is where a person, their computer, a skill or an agent asked for it, where the person works by a light of level 3 or more (a feeling only lifts
that once), and where it is out or moves by itself. A light marked in an answer's words stays too: nobody
knows of it whether the person asked. The ring dims the lamp's words by the level that was chosen.

**What the ring shows over the light** is on `light/sign` ([contract](contract/0.487.md)), from the thread that draws and after the ring
took the frame: `what` (that it hears somebody, a call, the thinking point, its voice, no internet, the slide, asleep, an update, a hand, a held button),
`since_us`, `looks` and the ask it came `of`. The reason comes from the place that chose the frame (`ring_worker.rs`'s
`held_sign` and `face_sign`, `ring_sign.rs`, `RingLight::sign`, `ring.rs`'s `slide_sign` and `dim_sign`), never from a colour.

## How an ask ends

A `light/request` with an `id` ends with exactly one end on `act/progress`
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

## The `light` tool

"Make your light blue", from the talk or from a skill, is a call: `pai-act`
asks `light/call` with `{op: "call", name: "light", args: {to}, id, cause,
claim}`, and answers its asker with what comes back
(`crates/light/src/calls.rs`).

- **One tool, one word:** `to` is `on`, `off`, one of the ten colours, a level
  from `1` to `5`, `brighter`, `dimmer`, `warmer` or `cooler`
  (`crates/light/src/jobs.rs`, whose `catalog` is what the model is told of
  it). On and off keep the colour and the level, a colour or a level switches
  the light on, a step is one level or one shade and stops at the ends. Anything
  else is refused. It stays as the person's own light.
- **Over time:** a `light/request` may carry `drawn: {step_ms, frames}`, sent whole as a drawn move is
  (contract 0.197), on `act/ask` and `act/request` too, beside the action. `pai-light` plays it, blending from each frame to the next, and gives the ring `pixels`
  alone, every 40 ms. A frame is one colour for the whole ring, or its 32 pixels. 2 to 101 frames, steps
  of 40 ms or more, 30 s at most. The last frame stays while the claim holds; the same `drawn` asked
  again goes on, another begins at its first. It has no `pixels` or `pattern` beside it.
- **While the lamp may have been told to stop** (`gate/hold`, why `maybe_stop`), the light an act, a
  skill or a program plays stands as it is, as the body does, and goes on from there when the words
  say it was none (`Requests::stand_still`). What the act asks meanwhile shows then. Another asker's
  light over it, the person's own among them, shows as ever. No other hold stops a light here.
- **Whole:** the app's Light row sets colour and level at once, `{light: {on, colour, level}}`,
  from the app alone, and it stays.
- **For a while:** with `seconds` (1 to a day) it is a light that ends by itself,
  and the person's own is there again after it. `pattern` (`breathe`, `candle`,
  `pulse`) goes with it, or without `seconds`, and then it stays until nobody is there ("candlelight, please"); it brings the light it is seen in: a light too low
  for it is raised to the level it needs (2, a candle 3) while it lasts. It is answered as it begins. Its time counts from when
  the ring first shows it, since the talk's own face is drawn over it (a talk
  that begins after that still covers a part of it), and one
  not shown within a claim's 30 s is dropped. `pai-light` renews its claim, at
  the rank `pai-act` gave the ask, a
  newer one of the same asker's (`claim.source`) takes its place, and the person's own light ends it. A
  person's stop (`act/request` from `pai-gate`, read here itself) ends one the
  lamp asked for itself, or a skill or an agent did, in work a person asked for too (`cut`, `stop`,
  by `person`). One a person asked for (`said_us`, which `pai-act` sends along for those alone) stays, as their own light does, and so does a computer's.
- **A scene:** `to` also takes `candlelight`, `sunset`, `sea`, `party` and `festive` (`Light::LOOKS`, drawn in `looks.rs`): several
  colours that move slowly and never quite repeat. `seconds` and `until` work as for a colour; with neither it stays until nobody
  is there. It takes no `pattern`. `pai-light` draws it in parts of 10 s, each from where the last one stopped, and gives the ring `pixels`
  alone. It is told, and shown by a ring without pixels, as the one colour nearest to it, at the level the light has, or 3 if that is less.
  The talk's own `light` doesn't list the names: a skill asks for them. The head looks down, so whoever sits there sees the ring's upper half:
  what a scene is known by is drawn there.
- **For while nobody is there, or for as long as they are** ([0.381](contract/0.381.md), [0.387](contract/0.387.md), [0.407](contract/0.407.md)):
  with `until` a light ends by who is there: sooner than its `seconds`, or by that alone where it has none. The thinking may say `someone`, beside its `seconds`; a skill both, with or without.
  `someone`: as `world/state`'s `here` says that somebody is there, they have their own light at once, as it was. A
  world that is silent for its 3 s or can't tell ends it too, so no light stays out on somebody the lamp doesn't see.
  `off` goes out over 30 s, as something falling asleep does.
  `nobody`: it stays until they have left the place and the eyes have seen it empty (`here.seen_empty`). Asleep at the
  desk or in bed, in the dark, with the camera shut or the world silent it stays, so none grows bright on them. A person's stop leaves
  it too. While it shows, a step, a level or a colour they ask for goes from it and not from their own light under it.
  One asked for when it is for no one is refused, with the reason: `someone` with somebody there or nobody known, `nobody` with nobody. It counts nothing itself: whether a light is for them, and when, is
  the thinking's.
- **An agent's is its work's own** (`claim.source` `agent:<task>`), so it never takes the place of one a
  person asked for. `pai-act` takes it back here (`op: "withdraw"`) when the agent does, by its id, and
  as the work ends or is stopped, whichever it has. It ends `cut`, or `dropped` if it was never shown,
  why `withdrawn`. One that is over is refused `over` (contract 0.199).
- **Without `seconds` it is refused to the thinking and an agent** (`not_theirs`, by
  `pai-act`): the light that stays is a person's.
- **The answer has the light now** (`result.light`: `{on, colour, level}`),
  beside what was done, in words.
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
- **Its end** is on `act/progress` under the ask's `id`, `who: light`, `what`
  `light.` and the word asked (`light.blue`).

## When pai-light is not there

The `light` tool is then answered as not reached.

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
In a scene (`--clock-file FILE --boot-id ID`) only its end on `act/progress` is on the
scene's clock, as `pai-body`'s is: every claim on a light stays on the host's.
Nothing here has been measured on a lamp yet.
