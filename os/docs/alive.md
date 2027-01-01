# Always alive: the idle layer, sleep and waking

Task 36 (#714), the first piece of [creature.md](creature.md)'s order of
building that the research ranks first: an idle layer that never stops,
with everything else laid over it, a sleep that noise does not break, and
a small stretch on waking. It is part of Expression
([expression.md](expression.md)) and off unless a catalogue has an
`alive` part: [`crates/expression/alive-behaviours.json`](../crates/expression/alive-behaviours.json)
is lamp-4ace's catalogue with one. Everything here was built and measured
on a laptop (Apple M2 Max, macOS); nothing was run on a lamp, and no
number here is a lamp's.

## What exists and what we take

**The research** ([creature.md](creature.md), "What the best companions
teach"): an always-on idle layer of breathing, a little drift and blinks,
with other moves blended in over 0.1 to 0.35 s (Disney); a visible sleep
that noise does not break, only the name, a touch or a reminder (Vector,
Astro); mood as the style of the same move, never as added randomness
(Anki, Luxo Jr.); and a body that moves plainly and little while someone
works under the light (Apple's ELEGNT).

- Taken: all four, as written below; the last one is optional since #5955 (the lead, 10 Nov: the breath and drift go on with someone working close and still), and the product leaves it out.

**The ring breathes and blinks already.** At rest the ring shows "a slow,
dim, warm breath (5.2 s)" and, with `PAI_RING_EYE=on`, blinks every 7 to
16 s ([ring-choreography.md](ring-choreography.md)). Its breath is a pure
function of the boot clock: `0.5 - 0.5 cos(2 pi s / 5.2)` with `s` the
seconds of `CLOCK_MONOTONIC` within the hour (`crates/ring-loop/src/ring_face.rs`).

- Taken: the body's breath is the same function of the same clock, so the
  head lifts as the ring brightens, with no message between them. The
  blink stays the ring's.

**What the body does with Expression's head offsets** (read in
`crates/body/src/body.rs`; the body is the fifth builder's and was not
changed):

- At rest, only with the body's `--rest-glance on`: head pitch and roll,
  cut to 50 and 25 counts, then to each joint's reach. lamp-4ace runs
  `--reach 150,15,1,250`: a resting head may lift 50 counts but dip only
  15 (1.3 degrees), and its roll moves 1 count. So at rest the idle layer
  can show itself only by lifting the head.
- The planner asks every 20 ms. Against simulated servos (the body's own
  test harness, with the planner's stream of zero offsets before and after
  as on the lamp, in a scratch test not kept), a resting head given slow
  lifts follows them a count a step with no jumps, and a zero stream writes
  nothing. Its "glance from rest" lead never engages under that stream
  ("Found on the way", below).
- In the other moods: pitch, roll and the base's turn, cut to 60, 45 and
  70 counts, and the body's 20-count rest applies.
- The body has its own idle (`--idle on`, on lamp-4ace): a standing lamp at
  rest shifts by one of a few small moves (the old runtime's 10 s `idle`
  clip, a look up, a dip; off in the product since 24 December, #12872; a tilt either way only on a head that tilts
  standing, which lamp-4ace's does not) after a random wait of 40 s to 3 min
  (`docs/body.md`, since 2026-10-16). With presence (#7301)
  a standing lamp stays up while someone is at it (since 24 December until it
  is asked down, #12872), and shifts every 20 to 60 s, livelier for a few
  minutes after talk or an arrival, with a sixth move that sags the arm
  toward its fold (`docs/body.md`, "Someone at the lamp"). While a body clip plays, Expression's
  offsets are not added, except under a shift at rest: that is one layer
  with the breath and the drift, starting and ending at their offsets, and
  neither a shift nor a drift begins within 30 s of the other.

- Taken: the breath and the drift lift the head only, within what lamp-4ace's
  body takes at rest. Which idle author a lamp keeps is the first builder's
  choice ("What to run on the lamp").

## What it does

| | When | What the body is asked |
|---|---|---|
| Breath | The voice resting, the body free (no hold, no concentration, fresh joints), and, with a work light in the catalogue, nobody working under the light | The head lifts and settles with the ring's breath: 0 to 0.03 rad (about 20 counts, 1.7 degrees) over 5.2 s; while Mood runs, at the lamp's one breath Mood keeps, the ring's too (#1670, [ring-choreography.md](ring-choreography.md#the-lamps-one-breath-1670)) |
| Drift (PARKED: off on every lamp since 24 December, `alive.rs` `DRIFTS`, #12872: it moved by a clock) | As the breath | Every 30 to 90 s (not on a beat), the head eases over 3 s to a new small lift (0 to 0.035 rad, about 23 counts) and tilt (up to 0.02 rad either way), and stays there until the next |
| Coming in and going out | When the breath may begin or must stop | Over 0.35 s (the catalogue's `blend_us`); over the 4 s of settling when it falls asleep |
| Still for work (PARKED (#5955): off on every lamp, `WORK_GATE` in alive.rs, even where an installed catalogue still has `work`; the product has none) | A face of at least 0.04 of the picture (about a fifth of it each way) whose middle has stayed within 0.05 of the picture for 5 s; held 30 s after (a head bent over work is often no face) | Nothing from this layer: the body moves plainly and little |
| Falling asleep | A hand held on the head, or the voice's mute to sleep: a person's ask ([One sleep rule](#one-sleep-rule)) | Over 4 s, everything else gives way to the sleeping pose: the head bowed 0.023 rad (15 counts, all lamp-4ace's down reach allows) |
| Asleep | Until woken | Only a slow breath: the head lifts 0.015 rad (10 counts) over 9 s. No clip begins: a bang, talk in the room, the voice listening are not answered by Expression |
| Stirring | With `PAI_REST_THROUGH_SOUNDS=on`, asleep by the sleep rule: its counted name (#4285, see below) | The head rises 0.04 rad (about 26 counts, 2.3 degrees) from its bow over 0.4 s, eased, from the next tick; held while its answer is awaited, 5 s from the last counted name, then back down over 2 s. Its answer begins a full wake from where the stir holds the head |
| Waking | Its name (with `PAI_REST_THROUGH_SOUNDS=on`, asleep by the sleep rule, a stir instead); a tap, double tap or stroke (an enabled `controls/gesture` that is not a long press); a reminder newly due (`schedule/due`, once each); the voice thinking or speaking (with `PAI_REST_THROUGH_SOUNDS=on` in `pai-expression`, asleep by the sleep rule, speaking only, #1672: see below); Mood saying awake (an arrival, its name, a touch: [One sleep rule](#one-sleep-rule)) | A stretch of 2.7 s: the head rises 0.065 rad by 0.9 s, tilts 0.04 and turns 0.03 by 1.5 s (the turn only where the body takes it, outside rest), and settles, while the bow and the rest of the plan cross back over |
| Energy | Always | One number, 0 to 1 (0.5 in the catalogue): the same moves 0.7 to 1.3 times as large and 1.25 to 0.75 times as long. Where Mood runs, its liveliness (`pai_msgs::mood_liveliness`, -0.5 to 0.5: its breath's pace laid on that range, 0 when calm and awake) is added to the catalogue's, within 0 to 1: livelier with energy, quieter dozing and asleep, exactly where the breath is quicker or slower (#1670). The breath's period is the lamp's one breath, so it stays with the ring |

Since #3748, the ring shows the same asleep
face as a hand's sleep while Expression says `asleep` in `expression/state`,
fading in 1.5 s into the sleep and out on waking; the person's light, on,
wins ([ring-choreography.md](ring-choreography.md), "The night's sleep").

Woken by a reflex while the sleep rule still says asleep (a reminder said to an empty
room), the head stays up 30 s past the lamp's last word (`UP_FOR_US`), then
bows again.

**Its own answer, not its thinking (#1672).** A line's end puts the voice
in thinking while its words are written down, with no words heard too, and
with words not said to the lamp, whose answer is held back. On lamp-06c1
on 28 to 29 Oct that woke the night's sleep three times (00:43:38 and
01:51:37 on lines of no words, 03:35:52 on three words not said to it),
though talk in the room should not wake it. With
`PAI_REST_THROUGH_SOUNDS=on` in `pai-expression` (off unless set, the
same switch as `pai-skills'`, [switches.md](switches.md)), asleep by
the sleep rule, the voice thinking does not wake it: the voice speaking, its own answer, does,
as it begins. A touch, a tap on the head and a reminder wake it as
before; manual sleep, another skill's rest and an awake lamp are
unchanged. Off, thinking wakes it, as before.

**Stir at the name, wake on the answer (#4285, the first builder's call,
30 Oct 03:5x).** With the same switch, asleep by the sleep rule, its counted
name (heard with the person's speech where `name_requires_speech` asks
it; an `ignored sleeping name` does nothing) no longer wakes it: it
stirs. The head rises 0.04 rad from its bow over 0.4 s, eased, from the
next tick, so it has risen within half a second of the name, as a sleeper
lifts its head at a voice. The stir is held 5 s from the last counted
name (`STIR_HOLD_US`); its answer in that time (the voice speaking)
begins the full wake from where the stir holds the head. With no answer
(a name held back, nobody going on, a TV) it settles back to its bow over
2 s and the sleep is unbroken: still asleep, no wake. A false name from a TV costs a stir, never a wake.
Tests: `alive.rs` `with_the_switch_the_nights_sleep_says_it_rests_through_sounds`
and `only_expressions_state_says_it_rests_through_sounds`.
`expression/state` names it `stirring`. The ring is not lifted: the
voice's ring worker owns the ring at night and reads nothing of
Expression's (it publishes no light), so a lift there would
show nowhere; a ring half is the ring worker's, after a lamp look at the
head's. Tests in `night_sleep.rs`:
`with_the_switch_a_sound_of_no_words_ending_in_thinking_does_not_wake_the_lamp`,
`with_the_switch_its_own_answer_wakes_it`,
`with_the_switch_its_name_stirs_it_and_only_the_answer_wakes_it` and
`with_the_switch_a_tap_or_a_reminder_wakes_it`; with thinking waking it,
the first fails, and with a counted name waking it, the third. In
`alive.rs`:
`with_the_switch_a_counted_name_stirs_within_half_a_second_and_does_not_wake`,
`with_the_switch_a_name_with_no_answer_settles_back_and_the_sleep_is_unbroken`,
`with_the_switch_the_answer_after_a_stir_wakes_it_from_the_stir` and
`with_the_switch_an_ignored_sleeping_name_does_not_stir`, each red when
its part is taken out. A long hold of the base or the button is Sleep (#9036);
it does not wake the lamp. A face seen does not wake
it by itself: the sleep rule wakes at an arrival, and the head with it.

With `alive.sleep.name_requires_speech: true` (#749), a sleeping name needs
accepted `voice/activity` person speech within two seconds before or after
the name's source onset. The switch defaults to false; existing catalogues
and wake paths stay unchanged. The onset is publication time minus `ago_ms`,
not receipt time, and must pass the existing context freshness limit (5 s in
the supplied catalogue). Plain Listening, transcript text, room noise and
the lamp's own audio are not speech evidence. Voice supplies an observation
after its echo/attention policy, with an 80 ms heartbeat and 120 ms speech
hold; this is not a raw microphone acquisition timestamp.

The first matching pair requests the existing stretch on the next planner
tick (20 ms target), without a deliberate wait. A name arriving first waits
only until onset + 2 s + the existing Activity delivery limit (300 ms here).
That delivery allowance does not enlarge the two-second source window.
There are at most 16 pending names and 128 recent speech observations;
overflow fails closed, and repeated names do not extend earlier deadlines.
Voice cancellation, owner restart, lost retained input or stale Voice clears
the evidence. A normal Resting-to-Listening turn preserves a pending name.
Uncorroborated names produce a one-shot journal line beginning
`pai-expression: ignored sleeping name`, with a reason and count (bursts
are coalesced between ticks). This does not change microphone privacy or the
independent touch, reminder, morning-face and Thinking/Speaking wake paths.

## The feeling in the head and the ring

One planner shows [what the lamp feels](mood.md) through the head
(`feeling.rs`) and the ring (`glow.rs`).

Both read the feeling's dials ([mood.md](mood.md)) and never its name, as the
body's breath does, so they rise and brighten, or sink and dim, together (the
living lamp, #12872).

| Dial | The head | The ring |
|---|---|---|
| Height: the energy, but low for a feeling that pulls away | Up or down | Up to two levels brighter or dimmer |
| Energy | How fast it comes in, 0.6 to 4.5 s | One breath in 4 to 12 s, and above the energy at rest beats in its place: wholly from 0.8 on, about one a second, and quicker from 0.9 on, up to two |
| Warmth | | Amber, white, or for a cold one a cool white |
| Direction: toward somebody or away | How near it leans | Away, the breath draws in to the ring's foot; else the whole ring moves as one |
| How it comes (`comes`) | | `around`: a wide bright side goes round; `in_bursts`: four quick beats, then a rest as long |

**Their work light is theirs.** Over a light above level 2 (`glow::LOW`) a
feeling asks once, for 2 s, eased in over 1 s: one level up, or white to warm. It
never dims it or breathes in it, and a feeling that follows another straight away
doesn't lift it again. Over a low light a breath goes down to the person's own
level, or to level 1 where that is where it glows. What the table says is for
a light at level 1 or 2, which the lamp may breathe in for as long as it feels
so. There it always has a breath, at level 2 at least, since below that five
feelings were the same still light.

The request says a colour, a level and a breath. The cool of the white and the
shape are the ring's own (`Face::feeling`): it reads the feeling itself, as for the
colour of its words, so the bus says no more about a feeling than before.

Calm is the lamp with nothing added. The sizes are in
[expression.md](expression.md#the-feeling-in-the-head-brain-v3) and `glow::over`.

- **The glow begins at rest.** With fresh joint readings it starts as the head
  shows the feeling. Without them the head stays still and the ring can
  show the feeling alone. The head joins the same glow when readings return.
- **Both yield** when the lamp is held, asleep, still for work, interrupted,
  thinking, paused or being put down to unplug. A gate hold on the lamp's own
  moves or light also stops the glow. Its last request expires within 2 s.
- **Nothing over a light they put out.** A colour they chose, any but white and
  warm, stays: there the brightness and, over a low light, the breath say it.
- **Theirs comes first.** It asks on `act/request`, and `pai-act` gives it
  to the ring at `idle`, under every other asker. A person who changes their light has it back
  until the lamp feels something anew.
- **Over a low light, as long as it is felt,** at any hour: the lamp's own feeling decides, with
  no quiet hours and no limits of the ring's (the PM's rulings 2 and 5 on
  #12464, 23 Dec). After a nod or a thought it comes back with the head.

At the ring its source is `expression-feeling`, which names no feeling. Its colour and its
breath can still be read from it on the bus, as with a skill's
([privacy-switch.md](privacy-switch.md)).

The sizes are authored. None has been looked at on a lamp. Tests:
`crates/expression/src/glow.rs`, and through the service
`feeling_light` in `crates/expression/tests/runtime.rs`.

## The light's first answer to a person

The Dec 22 design gives the first second to the body (#11876, piece 11), and
the light answers first (`crates/expression/src/notice.rs`).

- **An arrival:** `world/state`'s `here.someone` turns from a fresh `false` to
  `true`. The world keeps someone here until presence
  ([presence.md](presence.md)) has said nobody for a minute, so a person at
  the desk isn't met again when they look up from the page or come back from
  the next room. The head's turn to them is
  `pai-attention`'s, by the same `here` ([attention-focus.md](attention-focus.md)). With `here` not known
  (stale, or never said), there is no arrival. The ring lifts one level over the
  person's light in that tick, with the ring's own quick ease (no `fade_ms`:
  the contract keeps those for a second or more), for 1.5 s.
- **Someone joins them.** The same lift answers a new `face_came` in
  `world/state.happened` while the person it names and another person are in
  view. The world already tracks a stay through a lost picture. The ring
  takes each event once, starting after the first fresh picture. Recognition
  of that face later does not lift the light twice. If `away_s` says the
  lamp last saw a reader during this stay, looking up from the page is
  still a look. The lamp cannot tell that apart from a familiar person
  leaving and coming back while someone else stays. Neither gets a new
  arrival lift. For a stranger there is no absence to compare, so a new
  track after a long gap can still be a new arrival. The thought stream gets
  the event and each person's time here and decides whether to speak.
- **A look:** a person turning back to the lamp. A face that looks at it for
  0.6 s (its eyes where they were read, else its head turned to it) after 4 s
  or more of looking elsewhere, or of no face in view, lifts it the same way
  for 1 s. Someone who sits facing the lamp is answered once, never again
  while they keep looking. After each lift, an arrival's too, a look waits a
  rest that doubles while they stay: 20 s, then 40, 80 and 160, up to 5
  minutes, starting again when they leave. Someone glancing up from their
  work every half minute is answered about five times in ten minutes, not
  twenty. A look that comes sooner is passed over, never answered later. A
  glance away and back is no look.
- **A touch that opens its ear** (contract 0.435): the ring lifts as for a call as soon as the hand has left, and stays so
  for as long as a line may begin that needs no name. `pai-mind` says so (`call/open`), and the world passes it on
  (`signals.open`). Then the light goes back by itself.
- **A line heard,** "I heard you" (the living lamp, #12872): the moment someone
  begins to speak to the lamp, `world/state`'s `focus` names their `line`,
  before the head moves, and the ring lifts in the next tick. It stays
  lifted for as long as the line is named, renewed under one `id`, and is back
  within a second of its end: once the line is over, or it is settled that it
  was not for the lamp, or it had no words. It has no time of its own and no rest. While the lamp speaks no line
  is named, so nothing lifts. Nor does it for people who talk to each other: a line that isn't called
  lifts the ring only where the last line judged (`happened`) was for the lamp, in an open conversation
  too, and none does before any was judged. With no conversation open, over a light someone works by, levels 3 to 5
  (`glow::LOW`), the ring stays as it is and the head alone answers: a line may be
  meant for somebody else. It lifts the whole ring; the side they are on isn't shown
  yet.
- **A call** (contract 0.258) is for the lamp and nobody else, so it is answered over every light, a
  work light and a dance's too. The ring lifts at its name's first sign (`name/rising`, in
  `signals.name`), while it is still being said, for 1 s, and as soon at something so like the name that
  it may be it (`name/nearing`, 0.85 and over, `signals.nearly_name`, contract 0.259): a person looks up
  at that too. It stays up for as long as a line is said that calls it: by its verdict, or in an open
  conversation unless the last line judged was for somebody else. A line whose words so far sound as if they were for
  the lamp (`seems_for_it`, contract [0.399](contract/0.399.md)) has it too, from then until it is settled, or the judge knows that it is for somebody else. The line is `signals.turn`'s and not a
  face's, so who calls from behind the lamp, or with the camera shut, sees it too. It is a person's, so
  no hold on the lamp's own light is on it: the first call after a stop is answered. The light that stands
  supplies the colour. The ring lifts one level. At level 5 it dips to 3 so the answer is
  visible without changing the colour. If the person put the light out, the ring answers in
  amber at level 1. It returns to the off light's faint ember when the sign ends. It is asked with `cause: "called"`, and
  `pai-act` ranks it with the head's turn to who called, so it goes to the ring at `conversation` as
  `expression-called`.
- **That it thinks** (contract 0.264): from the line's end on, while `voice/state` says `thinking`, a
  point goes round in that colour (`pattern: circle`, every 1.15 s). At level 1 its peak
  rounds to the same brightness as the tail, so the point uses at least level 2. With the
  light off the point is amber. It is asked with `cause: "thinks"` and in the place of the answer to
  the call, and needs no turn of the voice's. Called again meanwhile, the ring lifts for that first. For
  some seconds after its answer the voice says so of every line: one that follows a line to somebody else
  shows no point until it is judged to be for the lamp. A point that goes round already, for an answer
  still owed, goes on whatever they say to each other.
- **That it looks something up** on the web for them (`signals.looking`): the same point goes on once "let
  me look" is said, while the voice rests, until what came is told or the look is let go of (a stop, a
  mute, nobody there). It is for the line the lamp answered last: another line for it ends the point,
  though the look goes on, and a line for somebody else changes nothing. Once the voice speaks with the ask there that
  tells what came (`looking`'s `ask`), the point is over, though the look is let go of a moment after the last word. And one whose find is kept for
  somebody who has gone (`kept`, contract 0.475) shows nothing to whoever sits there now.
- **That work waits for them** (`self.tasks`, `waits_for: person`, with no stop asked for): one soft arc goes round in
  the standing colour (a `pulse`, 4 s, at level 2 at the least) as the work begins to wait and the lamp isn't talking.
  Somebody who comes, or turns to the lamp, gets the arc in the place of the plain lift, with the same rests between two,
  until the question is answered. Nothing shows between these, over a light they put out, in an empty room or under a hold on
  the lamp's own light. A guest sees it too: it says that something waits, and never what. It asks with the `cause`
  `waits_for_them`, so whoever asks what that light was hears that, and not that the lamp noticed them.
- **Work that failed** has no sign of its own. The talk tells it, and marks what it feels with those words; the ring has
  that feeling to the last one ([mood.md](mood.md)).
- **One place draws them.** While the lamp listens and thinks the voice draws no face of its own: the
  ring goes on in the lamp's own light, in a turn as at rest, and shows these. `world/state`'s
  `self.light` stays the light under them.
- **Small, and theirs first:** one level up; at the brightest, white goes one
  step warm and a colour they chose has none. Before anyone set a light (a
  lamp untouched since it started, and the virtual lamp, which never says
  `light/command`), it lifts the light the ring rests in then: warm at its
  lowest, to warm 2. Nothing but a call lifts a light that is off. Nothing lifts
  while the gate holds the lamp's own light, paused, in shadow, or as the lamp
  is put down to unplug. It asks on `act/request`, and `pai-act` gives it to the
  ring at `idle` as `expression-notice`, a source of its own, so a turn's, a skill's or a person's light
  comes before it, and the glow's renewals don't cut it. One seen when it
  couldn't be shown is passed over, never shown late. It runs while the
  feeling's light can be asked for (`with_feeling_light`), on the same
  publisher.
- **Measured:** each lift carries its own `id` (`notice-<boot>-<time>`), so
  `pai-light` ends it with one end on `act/progress` (`who: light`, `did`, how long
  it took): the virtual lamp's `first-arrival` and `first-look` read that.
  The journal also says `pai-expression: the light lifts for an arrival` (or
  `a look`) with its time.

Tests: `crates/expression/src/notice.rs`.

## One sleep rule

With nobody around for fifteen minutes the lamp falls asleep by itself, and wakes as somebody comes, calls or touches it: the product owner's rule of 23 December, for homes since
31 December (#13330). `pai-thought` alone decides it ([thought.md](thought.md)) and says it in `mind/state` (`why: asleep`), and the head follows (`runtime::asleep_by_itself` to
`Engine::set_rule_asleep`): it bows over its 4 s, with the body free and the voice at rest, and rises as the thinking thinks again or, before that has been said, as the world has somebody
there. A mind that is gone, or can't think for another reason, lifts and bows nothing. Nor does it bow while a person has the lamp stand as it does, by word or by hand. A person's own sleep (a hand
held on the head, the voice's mute to sleep) and a skill's leased rest (Bedtime) are not this rule's to end. Whoever doesn't want it says so to the lamp; its own test lamps have that wish in their memory.

Gone with it: Expression's 23:00 to 06:00 and its 15 minutes of nobody
(`alive.sleep`'s `night` and `nobody_us`; an installed catalogue that still
has them has them named in the journal as unread), the first face of the
morning, and the `night-sleep` skill with its 15 minutes (#940). An update leaves
its old folder on a lamp, and `pai-skills` passes over it. The claim's type in
`pai_msgs` (`expression/sleep_claim`) is said and read by no program, and is to be taken out next.

Tests: `alive.rs` `the_head_sleeps_and_wakes_by_moods_word_alone`,
`no_word_from_mood_leaves_the_head_as_it_is`,
`moods_word_wakes_neither_a_persons_sleep_nor_a_skills_rest`,
`it_does_not_bow_in_a_hand_or_a_turn`,
`woken_by_what_mood_sleeps_through_it_bows_again_after_its_last_word`,
`a_rest_let_go_while_mood_sleeps_stays_down`; over the bus,
`tests/runtime.rs` `the_head_follows_the_sleep_the_thinking_tells_of`, `it_does_not_bow_where_a_person_has_it_stand`.

## The catalogue

The `alive` part of `alive-behaviours.json`, every field checked when the
catalogue is read (`crates/expression/src/alive.rs`):

| Field | lamp-4ace's | Allowed |
|---|---|---|
| `states` | `["resting"]` | 1 to 3 voice states, never speaking: the lamp keeps its head still while it talks |
| `blend_us` | 350,000 | 100,000 to 350,000 |
| `energy` | 0.5 | 0 to 1 |
| `breath.period_us`, `breath.inhale` | 5,200,000; head pitch -0.03 | 2 to 20 s; the head only, at most 0.06 rad, 0.06 rad/s and 0.12 rad/s² at the largest energy |
| `drift.every_us`, `drift.move_us` | 30 to 90 s; 3 s | waits of 5 to 600 s, moves of 1 to 10 s |
| `drift.low`, `drift.high` | pitch -0.035 to 0, roll -0.02 to 0.02 | the head only, zero between them, within 0.06 rad and the same speed and acceleration as the breath at the quickest energy |
| `work.face_area`, `still`, `still_us`, `hold_us` (optional: absent, no work gate; the product leaves it out, #5955; and PARKED (#5955): read but not used while `WORK_GATE` is off, since an updated lamp keeps the `work` its install wrote) | 0.04, 0.05, 5 s, 30 s | (0, 1], (0, 0.5], 1 to 60 s, at most 600 s |
| `sleep.name_requires_speech` | omitted (`false`) | `true` requires corroborating person speech for a sleeping name; First enables it after the compatibility minute |
| `sleep.settle_us` | 4 s | 1 to 10 s |
| `sleep.pose`, `sleep.breath` | head pitch +0.023; 9 s, -0.015 | the head only, within 0.06 rad, reached slowly |
| `wake.keyframes` | five, over 2.7 s | 1 to 5 s, from and back to nothing, the head and the base only, no light, within the catalogue's limits, at most 0.35 rad/s and 2 rad/s² |

lamp-4ace's own "settle at rest" clip is left out of this catalogue: the
drift does what it did, and two authors of rest would be more movement,
not more life.

## What it reads

| Input | From | For |
|---|---|---|
| `voice/progress` (or `voice/timing`) | The voice | Resting or not; thinking or speaking wakes it |
| `body/joint_states` | The body | Fresh joints, as every request needs |
| `world/state`'s `signals.faces` | The eyes | Nobody there, someone working close and still (with a work light only) |
| `signals.name`, once `sure` | The name listener | Waking |
| `signals.turn` | The voice's validated person-speech detector | Corroborates a sleeping name only with `sleep.name_requires_speech: true` |
| `signals.press` | Controls | Waking, by an enabled tap or stroke. New to Expression |
| `signals.due` | Schedule | Waking, once for each notice that comes due. New to Expression |
| `signals.touch`, `signals.held` | `--touch` Controls, only with `serve --head-touch` | The head (#711, below) |
| `signals.mute` | The voice, with `--controls-mute` (head touch on or off: `ControlsOptions::says_mute`, the PM on #9697, 11 Dec); read only with `serve --head-touch` | Sleep from the head, the voice's mute with the reason `sleep` (#711, below) |
| The local time of day | The live service itself, from the wall clock and `--zone system` (the lamp's own time zone, written at setup) or `--utc-offset-minutes` (420 in Vietnam), at start and every minute | Only whether the ring may glow with a feeling (by day, [the feeling](#the-feeling-in-the-head-and-the-ring)); sleep has no hour. With `--kernel-clock` it is given only while the kernel says the clock is set (`pai_ipc::clock_synced`, #830): not set, the ring does not glow; one line says each change. |

`--zone system` (or `--zone America/New_York`) takes the zone's offset at
each moment, so day stays at the same clock hours across a daylight-saving
change (#820); `--utc-offset-minutes` is the same all year, as before. The two
together are refused; an unknown zone ends the start (never a silent UTC).
`--zone system` follows `/etc/localtime`: when setup points it at the home's
zone while Expression runs, the next minute's reading takes the new zone, with
no restart. A change that cannot be read keeps the last zone (`pai-local-time`,
shared with Memory and the policy).
### The head (#711)

Off unless `pai-expression serve --head-touch`, and Controls runs with
`--touch`. The owner's design is in [creature.md](creature.md#touch):
- **A hand kept on the head a second** (Controls' head Stroke) is leaned
  into: the head lifts a hair and tilts toward it (`LEAN`: pitch -0.015,
  roll 0.02 rad, authored, to be looked at on a lamp), easing in over 0.5 s.
  It lasts while the head's state says that contact is still there, or that it
  pets the head (`world/state`'s `signals.pat`), and eases
  out over 0.6 s once it is gone, or once the state has said nothing for
  0.5 s, so a stopped Controls never leaves it leaning. Only awake, and only
  with the body free.
- **A hand kept three seconds** (Hold) puts it to sleep at once, by day too,
  as the night's own sleep does: the same bow and breath. Not the hand that has just
  stopped its words: that one has had its answer, and whoever wants it to sleep lets
  go and lays the hand on again. Never while
  onboarding is under way (#3747): the voice declines that hold, and its
  word that it is awake keeps Expression from folding.
  The voice says so first, with `PAI_SLEEP_LINE=on` (on in the product,
  #6028): "Going to sleep. Tap my head to wake me." at the hold's 2 s, in
  the owner's language, the breath in its place in the quiet hours
  ([controls.md](controls.md)). The ring's asleep face is the voice's, in
  its muted wait ([ring-choreography.md](ring-choreography.md), "The asleep
  face"), not Expression's. Asleep, Expression's journal line "ignored
  sleeping name (N): voice ownership, input readiness or freshness was
  lost" is a name heard in the sleep that a voice event (a new session, a
  lost input, a turn's end) left without its speech to count it: the sleep
  is kept, only that name is let go (#6028).
- **A tap** on a lamp put to sleep opens its ears and lights it low, and it sleeps on unless somebody speaks to it (#13006); a hand kept a second wakes it (#3747), without a sound; the button wakes it with one. Awake, a tap is "are you there?" (First,
  #711, 05:05). It looks up: the head lifts (`LOOK_UP`, pitch -0.06 rad,
  made plain by #8635 from 0.035, under the wake's 0.065), and toward a face
  the eyes saw in the last second, more for one high in the picture and
  less for one low (`LOOK_UP_TOWARD`, 0.025 rad at the edge).
  - **Never the same twice in a row (23 Dec, #11876 piece 11):** each look
    that begins takes the next but two of five (`LOOK_UP_VARIANTS`): the lift
    scaled 0.85 to 1.15 and the head tipped up to 0.018 rad either side. The
    first is the authored look. A tap that follows its touch keeps the
    touch's look. Test: `each_look_up_at_a_touch_is_a_little_unlike_the_last`
    in `crates/expression/src/alive.rs`.
  - **From the first touch (#8635):** the look starts at the head's first
    qualified touch (Controls' `Touch`, at 20 ms), not only at the tap's
    release, so a tap held half a second is seen within 300 ms of the
    touch; the tap then holds it from its release. A hand that stays to
    the stroke (1 s) lets the look go, eased, for the lean. Tests:
    `alive_engine`'s
    `a_touch_on_the_head_looks_up_within_300_ms_and_a_kept_hand_lets_it_go`
    and `a_touch_that_stops_speech_looks_up_once_the_voice_has_stopped`.
  - **Timing:** in over 150 ms, the moment of the voice's "hm?" and the ring's
    listening face; held 2 s, as long as a call waits; held on while someone
    is speaking (the voice says Listening); out over 0.5 s. It follows the
    touch itself. The ring's listening face follows the hum, so it is shown
    only when the hum plays (17 Oct); its warm brightening follows the hand
    (ring-choreography.md).
  - **Only:** awake, with the body free, and not while the lamp thinks or
    speaks. A touch that stops the lamp's speech keeps its look, shown once
    the voice no longer says Speaking, within the look's 2 s (#8635).
  - **Never while muted for privacy** (First on #711, 17 Oct 10:18). Looking
    up says "I'm listening", which a muted lamp must not seem to do. Such a
    tap neither looks up nor wakes a lamp asleep. A mute that begins while
    it looks up ends the look, eased as usual. Muted means either of these:
    - **A person's mute:** `gate/muted` muted, not `sleep`. The
      voice's sleep is not this: a tap still wakes it.
    - **The privacy switch closed:** `gate/senses` with the slide closed or
      not known (`pai_msgs::GateSenses::slide`). A lamp with no slide has none
      to close, and `gate/muted` leaves the switch out.
    - **Read without subscribing:** once at each request from the head and at
      each step of a look.
    - **The last word holds**, however late, until a word replaces it. So a
      sender that stops, or a voice ending or restarting while muted, never
      reads as open. The switch is open only when the last lease said is
      valid and says it is: unknown (the lamp can't listen then either), a
      lease that fails its check or doesn't parse all count as closed. Only
      never said counts as open.
    - **The tap that clears the voice's mute** (the restart guard's,
      `PAI_RESTORED_MUTE`, `controls.md`) gets its look-up, or wakes the
      lamp, once the voice says it is open, within `TAP_OPENS_US` (1.5 s)
      of the tap (the seventh on #1282). The voice's once-a-second "still
      muted" in between uses nothing up.
    - **Tests:** `alive_engine`'s `muted_for_privacy_a_tap_gets_no_look_up`,
      `muted_for_privacy_a_tap_does_not_wake_it`,
      `the_voices_mute_holds_until_it_says_open` and
      `the_tap_that_clears_a_mute_looks_up_once_it_is_open`. Through the
      bus, `runtime`'s `a_tap_while_the_privacy_switch_is_closed_gets_no_look_up`
      and `the_switch_closed_mid_look_ends_it`, and its reader,
      `a_closed_switch_reads_from_the_last_privacy_lease_said`.
  - **Only the head:** never a turn of the body, so it sends no gaze, which
    would turn the base.
- Nothing else: a request not enabled, or not from the head, does nothing.
  Asleep, only a tap does anything.

**Where the gate says the mute** (`gate/muted`, said every second and kept
three), sleep from the head is the voice's, because it is the voice's
software mute with the reason `sleep`: microphones off (First, #711).
- While the voice says it was put to sleep, the lamp sleeps, by day too, and
  nothing else wakes it: not a tap the voice did not take, its name, a
  touch, a reminder or a face. After a restart of either part it is asleep
  again from the voice's first word.
- Put to sleep, the voice ends its cycle and says no `voice/timing` until
  it opens, only its mute. While that mute says sleep, Expression stands
  its last timing in as a resting voice, so the asleep face is held through
  the sleep, not dropped as "fresh voice timing" missing 0.5 s in (#3748).
- The body sleeps with it (#1362): pai-body, with `PAI_HEAD_TOUCH=on`,
  reads the same word and folds now, over its stand time, even with
  somebody in front of it ([body.md](body.md), "Asleep"). The sleeping pose
  here is the head's only, 0.023 rad, too small to see; the fold is what a
  person sees. Woken by a tap, the body stands up at once.
- When the voice opens again (its name, a hand kept on the head for a second, a short press of the
  button or the app's `mic.set`, #9036), it wakes.
- A hold the voice did not take as sleep (the voice open, or muted for a
  person's privacy) is not a sleep here either.
- When the voice has said nothing for three seconds, the head acts as above.

The eye's countdown between one and three seconds is the voice's ring's.

## Measured

On the M2 Max, Rust 1.96.0.

**Tests through the engine**, `crates/expression/tests/it/alive_engine.rs`
(16) and `alive_replay.rs` (6), with the catalogue above: the breath
equals the ring's function to 1e-9 and only lifts; it is in within 0.35 s
and out within 0.35 s, leaving exactly the listening posture; over 15
minutes, nine or more drifts, each 33 to 93 s from the last, with no tick
asking more than 0.75 milliradians of pitch more than the tick before
(0.4 of roll), also across the hour where the ring's phase jumps; a face
close and still stops the layer, and a moving one does not; with no work light (the product, #5955), and with one installed while the gate is PARKED (an updated lamp), a close, still face keeps the breath going, and the product's catalogue has none; the work-light test itself is ignored while PARKED; asleep after
15 minutes of nobody at 23:30, into the pose in exactly 4 s, under a
milliradian a tick; not asleep by day, with the eyes silent, without the
time of day, or with someone passing every ten minutes; a bang and talk
do not wake it; its name, a tap, a stroke, a new reminder and its own
answer do, a long press and a shadow touch do not, the same reminder only
once, and the first face after 06:00; waking takes 2.7 s with no tick over
10 milliradians and ends at exactly the listening posture; energy 0 and 1
give 0.7 and 1.3 times the breath and waits 1.25 and 0.75 times as long;
and nineteen kinds of catalogue that could twitch or reach too far are
refused. A replay longer than ten minutes is refused without `--long`; an
import takes touch and reminders and is given the time of day; the live
service tells the planner the time every minute.

**A written hour through the built `pai-expression replay --long`**
(debug build; the voice resting, joints and the room every 100 ms, the
eyes reporting nobody every 600 ms; inputs written, not recorded):

| The hour | Inputs | Planned | Largest change in one tick | Farthest |
|---|---|---|---|---|
| From 10:00 | 114,065, none refused | Breathing in all but the first of 180,011 ticks; 53 drifts (8,003 ticks) | Pitch 0.0022 rad, the layer coming in; roll 0.00036 | Pitch 0.065, roll 0.0195 |
| From 22:45 | 114,065, none refused | Breathing for 15 minutes and 14 drifts; falling asleep at 23:00 (200 ticks), the breath fading over the same 4 s and no drift beginning; asleep for the remaining 45 minutes | Pitch 0.0022 rad, the layer coming in; falling asleep less | Pitch 0.054, roll 0.0195 |

An hour took about 100 s to replay in the debug build.

None of this says how it looks, whether the head moves at all for such
small asks, or how it sounds.

## What to run on the lamp

Smallest first. Nothing below moves the lamp until step 3.

1. **A quiet hour, recorded and replayed** (nothing moves). On lamp-4ace,
   with nobody talking to it:

   ```sh
   pai-bus record /tmp/quiet-hour voice/progress voice/activity voice/sound \
     body/joint_states humans/faces/tracked room/state light/command \
     room/activity name/heard ears/sudden controls/gesture schedule/due \
     --seconds 3600 --max-mb 128
   ```

   (An hour of `body/joint_states` at 12.5 a second is about 45,000
   messages; `--max-mb 128` keeps any one topic's file from stopping at the
   default 64 MiB.)

   then, on a laptop or the lamp:

   ```sh
   pai-expression import --clock-id "$(cat /proc/sys/kernel/random/boot_id)" \
     --long --utc-offset-minutes 420 /tmp/quiet-hour/*.jsonl > hour.jsonl
   pai-expression replay --long --enable --clock-id "$(cat /proc/sys/kernel/random/boot_id)" \
     --catalogue alive-behaviours.json --input hour.jsonl > /dev/null
   ```

   The summary (on standard error) says in how many ticks each behaviour
   was planned and how often it began, the largest change in one tick and
   the farthest the body was asked. Expected: no input refused, breathing
   in nearly every tick of the hour, about a drift a minute, the largest
   step under 0.003 rad. Run at night with nobody seen for 15 minutes, it
   should fall asleep. (The import needs the boot of the recording: run it
   before the lamp restarts, or give that boot's id.)
2. **Install the catalogue** (copied to
   `/opt/pai/expression/catalogues/alive-lamp-4ace.json`) and add to
   the `pai-expression serve` command lamp-4ace runs (`pai-expression.service`,
   with `--enable`):
   `--catalogue /opt/pai/expression/catalogues/alive-lamp-4ace.json --utc-offset-minutes 420`.
   The body keeps `PAI_EXPRESSION_BODY=on` and `--rest-glance on` (without
   it a resting lamp takes nothing from Expression). For one idle author,
   the body's `--idle on` should go off.
3. **Watch it at rest**, standing and folded, ten minutes each: does the
   head lift and settle with the ring, or not move, or move in steps? Does
   a drift read as a creature shifting, or as a servo hunting? Is the servo
   heard? Then once at night (or 15 minutes after the last person, at any hour): it bows and breathes slowly; say "Lamp" and
   it stretches.

## On lamp-4ace (first builder, 2026-10-14)

Merged at 23:03 (pull request #729). Its CI build of `pai-expression`
(`321e44e3…`, run 38581248942) ran on lamp-4ace from 23:02 with lamp-4ace's
catalogue as it was, without an `alive` part: a minute, no restart,
Expression `ok`. From 23:07 it runs `deploy/lamp-4ace/expression-alive-lamp-4ace.json`
(this catalogue, copied unchanged) with `--utc-offset-minutes 420`. Against
the catalogue it replaces, the only difference besides `alive` is that
"settle at rest" is gone. The body runs with `--rest-glance on`, so a resting
head takes the breath and the drift. What it looks like, and the first night
asleep, are not yet seen: at 23:08 the lamp was standing for the played
checks of the overnight soak.

## Where it is most likely to be wrong on the lamp

1. **Too small to show, or shown in steps.** The breath asks about 20
   counts of the head at 12 counts a second at most. On lamp-52e6 a
   25-count ask of the head reached 12 to 14 ([body.md](body.md), "How the
   head follows"), and a servo with a proportional gain stops short of a
   small goal and pushes there. If nothing moves, `breath.inhale` can go to
   -0.045 (the rest clip's size); if it moves in steps that read as a servo
   hunting, the breath goes to 0 and the ring breathes alone.
2. **The servo heard.** A head always moving a little at rest is heard in a
   quiet room, and the name listener and the voice listen at rest. Ten
   minutes of the microphone at rest, with and without the layer, through
   `pai-name check`, would say whether it matters.
3. **Sleep broken by a voice.** Expression holds its own plan, but the
   body's listening pose answers any speech the voice takes as a turn: a
   lamp asleep still looks up when two people talk near it, until the
   voice's busy-room rule gives up. A sleep that holds needs the voice or
   the body to know it is asleep; the inner state (#713) is where that
   belongs.
4. **A bow nobody sees.** 15 counts, all lamp-4ace's down reach allows.
5. **Working light guessed.** A face of 0.04 of the picture and 5 s still
   are guesses; the eyes see little of a head bent over a desk.
6. **The time of day.** From the board's clock and the battery-backed one,
   at UTC+7; a clock not yet set at boot would make a wrong night.

## Not shown

- Anything on a lamp: how any of it looks or sounds, the servo's own
  response to small slow asks, and the ring and the head together.
- A real quiet hour of lamp-4ace: the hours above are written.
- The inner state (#713): energy is a constant here, and the lamp's
  "asleep" is Expression's alone; nothing else on the lamp knows it.
- The full-body stretch: the body's `stretching` clip moves the arm, which
  Expression cannot; waking with it would be the voice's or the body's.
- The ring's look while asleep (the eye, #712, has none yet). Its breath
  should take this catalogue's sleep period when it does.

## Found on the way, not mine

The body's glance from rest (task 32, `--rest-glance on`) is laid "from
where it rested", with a head lifting from rest led 40 counts ahead. Both
need the body to have counted 50 steps at rest, and every request from
Expression resets that count. Expression asks every 20 ms, zero offsets
at rest included, so on a lamp neither ever engages: a glance is followed
as in any other mood. Against simulated servos, with zero requests before
and after the glance as on the lamp, the glance lifted the goal 50 counts,
against 80 to 90 in the body's own test that asks only during the glance;
lamp-4ace lifted 49 at 18:40, the same. lamp-52e6's head needs the lead to
start from below. Said on #714 for the fifth builder.
