# The owner's yes to being seen (`pai-seen`, #6543)

> The updater `lamp-update` keeps its original program name, paths and settings.

Whether the lamp may notice what somebody does at the desk is a yes that
its owner or anyone at the lamp gives and takes back. `crates/seen`
follows that yes for `pai-eyes`, on a thread of its own, and has the lamp
say it back once each way.

**No picture is sent anywhere for this.** What the person at the desk is
doing, eating and drinking with it, is read by the eyes on the lamp's own
chip (`humans/doing_now`, [eyes.md](eyes.md)), and a break is a stand-up,
which the eyes see too (`room/activity`'s `break_s_ago`,
`room/stood_up`). Until 25 Dec 2026 `pai-seen` sent the camera's pictures,
encrypted, to a perception service to be labelled, and said `humans/doing`
and `humans/doing_seen` from the answers: that, its account and key, its
sending rules and its posture reading are gone from the code.

What stands on the yes: `humans/doing_now` (the eyes ask it of
`consent/state` themselves, [eyes.md](eyes.md)) and the eyes' count of
visits ([below](#in-the-eyes-process)).

`humans/doing_more` and `humans/posture` are still declared, and nothing
says them: the posture skill and the four seen remarks name them, quiet
since 30 Nov, and end with them.

## The yes

1. **The opt-in is off by default.** It is a yes on that lamp, given in
   the app or spoken at the lamp by anyone: one spoken ask turns desk
   noticing on and one turns it off, with no mouth seen, no owner match, no
   voice likeness and no offer first (the owner's call on #7767,
   c7210153642, 27 Nov: "Just one ask and the lamp can turn on and off,
   not mouth or owner check"). Only a line spoken at the lamp counts
   (`heard`); one nobody spoke (a skill's, a written turn's) is refused
   (`seen_yes::NOT_SPOKEN`). `PAI_NOTICING_BY_DEFAULT=on` (#7767,
   switches.md; off unless set, on in the product's units) turns a missing
   `seen-activity.json` into a yes nobody gave (`"by":"default"`, no
   time), by `pai_msgs::consent::allowed`'s one rule, shared with face
   expressions, room sounds and health reports (these with their own
   default, on, since 25 Nov 2026): exactly `"yes"` is on,
   exactly `"no"` stays off with the switch on, and a file that can't be
   read is off. With it off, a missing file is no, as before. With it on,
   the voice's stop and the app's desk off keep a no (`consent::no_bytes`)
   where today they remove the file (#7767, slice 2): the voice's
   `stop_looking_at_my_desk` writes `"no"` (`"by":"voice"`) for seen
   activity and face expressions both, under the mark's lock with the mark
   raised, and the app's `desk_noticing` off writes it (`"by":"app"`) for
   seen activity alone, with the mark raised to its `request_id`, so a late
   app yes still loses to it. Face reads have their own switch in the app
   (`consent.set`'s `face_expressions`, a later slice), so the app's desk
   off and on leave them as they are. The stop's answer counts face reads
   too: with only faces on it says it stopped, in its own line
   (`seen_yes::STOPPED_FACES`, since pai-seen says back only seen
   activity's change). `look_at_my_desk` ("start looking again") keeps
   anyone's spoken ask with no offer and no "turn it on in the app",
   turning a no in either file back to a yes, and says it is on already
   only when both were (`LOOKING_FACES` when only faces come back). With
   both on already, anyone's ask is told it is on already and nothing is
   written (lamp-06c1's re-row of #8674, 26 Nov, Q9); anyone's stop still
   keeps a no, under the mark's lock. With the switch off the same one
   spoken ask keeps seen activity's yes, with or without the voice's offer
   before it. On the
   second route, a heard line naming the looking or the desk
   (`seen_yes::STATE_WORDS`: "look", "watching", "notice", "see",
   "camera", "desk", "eye", "eyes" and the like, one word enough, so a line
   whose other words the speech-to-text lost, "Now stop watching the", is
   told too; a bare looking verb counts only with no object in its clause,
   or the desk or the lamp's own looking as its object, "stop watching my
   desk", "are you watching me", never another, so "Lamp, watch the
   timer." and "Look at the weather for me." are told nothing) is told
   the state read just then by the same rule
   (`seen_yes::state_note`: on by default, on by a yes, faces only, or
   off), with the function to call and that it stands whatever earlier
   turns said, so the model never answers "are you watching my desk?" or
   a stop from the conversation's history (the same row: 0 of 4 state
   answers right, and two stops said with no call). The two consent files
   are read on that line only, never cached, so a change to them between
   turns reaches the next one. The Live route tells the same note
   (`seen_yes::LiveState`, the Reviewer-lead's c7203343369, item 3): the
   input transcript's pieces of a heard request are matched as they come,
   by the same words, and once they name the looking the state is read
   (the same two small file reads, once per request, on that piece only)
   and given as the request's note (`Session::try_note`, as the staff's
   and the name's notes are), which is sent inside the request's activity
   just before its end, so the model has it before its reply starts and
   the reply waits for nothing. Words naming it only after the input was
   closed are late: nothing is told, and the journal says `not told:
   late`. A written turn or a reminder's hears no person and is told
   nothing. The note goes to the model only, never said to the person;
   with any other note due in the same request it gives up its room under
   the service's 1024-byte cap (`seen_yes::without_state_note`: only the
   state and the whitespace just before it go, the rest of the note, its
   newlines too, kept byte for byte). And the reply is checked as it is
   said, on both routes
   (`seen_yes::claims_stopped`, `seen_yes::ClaimWatch`), for a person's
   spoken turn only (the second route's `Asker::Spoken`, Live's heard
   turns with a heard line), where `stop_looking_at_my_desk` could run;
   never a written turn (a skill's say, a look's prompt) or a reminder. A
   reply that says the lamp itself stopped looking, or isn't looking, in
   one clause, the lamp as subject ("I've stopped watching your desk", "I
   won't look", "I'm not looking at your desk", "no longer watching",
   "desk noticing is off", "my camera is off"), or a bare "I've stopped."
   to a line asking it to stop looking (`seen_yes::names_the_looking`),
   while seen activity or face reads are still on, runs the stop itself,
   the same kept no as `stop_looking_at_my_desk` (anyone's, `"by":"voice"`,
   the mark raised), before the second route's sentence is given to the
   voice and as Live's output transcript ends each sentence, with one
   journal line (`the reply says it stopped looking ... so the stop is
   run`). The lamp never says it stopped looking while it looks (lamp-06c1's
   third re-row of #8674, 26 Nov, Q3: "I've stopped watching your desk"
   with `calls=none`, and the bursts went on). A word of the looking in the
   person's line alone makes no claim ("Music stopped." to "Let me see,
   stop the music"), nor a "not" or "off" with no lamp in it ("Try not to
   look at the screen.", "Take your eyes off the screen and stretch."), nor
   a question, with its "?" or opening as one ("Should I stop watching?"),
   nor an offer before the claim ("you can turn it off any time", "If you
   ask, my camera goes off", "I'll stop watching if you'd like"); an offer
   after the claim's clause is only how to undo it, so "I've stopped
   watching your desk, but you can turn it back on any time" still claims;
   nor a stop with a negation before it, past the lamp or an auxiliary
   ("I haven't stopped watching your desk", "No, I never stopped
   watching"), which says the lamp is still looking: where the claim is
   unclear, it is none. Live's transcript pieces are joined as
   given (a word split across two is still the word), and a sentence is
   judged only once it has ended, or at the turn's end
   (`GenerationComplete`, or the transcript's `finished`); the second
   route's pieces are whole sentences or clauses with the space between
   them given back (the Reviewer-lead's three must-fixes on #8674,
   c7185816145).
   Once both are off (a stop called first), nothing more is written. It
   adds a word check on a sentence already in hand, and on a claim the
   stop's own two small writes. The
   model judges the phrase from the two descriptions, and no function is
   added. A forget removes only a kept yes and keeps a no, so it never
   turns noticing on, and pai-seen's forget latch holds only an explicit
   yes, never the default's: the default is only a missing file
   (`consent::Kept::by_default`), never a file's text, `"by":"default"`
   or not. The voice's start and setup's walk leave a kept no in place too
   ([onboarding.md](onboarding.md), "Room sounds"). The reset still removes
   the file, the no too, so the next setup starts at the default.
2. **Voice never leaves the lamp for this**, and neither does a picture.
3. **Forget everything turns the opt-in off.**
4. **The opt-in is said back once when it's turned on, and once when it's
   turned off** (the first builder's wording and the lead's addition).

- **The opt-in** (`opt_in.rs`). It is kept as room sounds and face
  expressions are ([cloud.md](cloud.md), #5500, #5884), in
  `/var/lib/pai/consent/seen-activity.json`, present only while the yes
  stands:
  `{"version":1,"seen_activity":"yes","at_unix_s":N,"by":"voice"|"app"}`,
  as `pai_msgs::consent::bytes` writes it. That folder is the voice's and
  root's helper's own store: `pai-seen` neither reads nor writes it.
  - **Taken on `consent/state`** (`opt_in::Topic`, subscriber
    `seen_consent`): `pai_msgs::ConsentState`'s `seen_activity`, from
    `pai-voice.service` run as root alone, said at each change and every
    second, each message good for 3 s, as the voice reads the file by the
    one rule (`pai_msgs::consent::read_or`: exactly `"yes"` is a yes;
    missing, unreadable, over 4096 bytes, not JSON or anything else is no,
    the default aside). It carries who kept it (`by`), when
    (`at_unix_s`) and whether there is a file at all (`gone`), which the
    line said back and the forget's latch need.
  - **Asked at every step** (100 ms): a no is taken within a second of
    the voice saying it. No good message (none heard yet, the last run
    out, or one that can't be read) is no too, but says nothing back: the line said back waits on the last opt-in known, and on a
    start on the first message, so a voice restarting is no person's off.
  - `--opt-in-folder`, which units from before pass, is taken and ignored,
    said once.
- **The opt-in said back, once each way** (`said_back.rs`). The lamp says
  one line, word for word, through the voice's say service
  ([speaking-first.md](speaking-first.md#asked-by-another-part-the-say-service-939)):
  `{"skill":"seen", "text":…, "priority":6, "expires_in_ms":120000}` as a
  goal on the voice's `voice/say` bus action (`said_back::BusSay`; its
  private goal service takes `pai-eyes.service` as `pai`), on a thread of
  its own. "Begun" is the action's feedback (`{"event":"begun"}`), and any
  other end is its result's `outcome`. The lines:

  > On: I'll look now and then to see if you're eating or drinking. I keep
  > none of the pictures.
  >
  > Off: Okay, I've stopped looking at the desk.

  - Once the voice has begun a line it counts as said, and what it said is
    kept in `/var/lib/pai-seen/said-back.json` (`--seen-state`):
    `{"said":"on","for_at_unix_s":N}` for the yes it was for, or
    `{"said":"off"}`. Never under `consent/`. A restart says neither
    again. If the record can't be written, the line is still not said
    again while the process runs. A record kept while the lines named
    posture or the more doings reads as the on line said.
  - The off line is owed only after the on line was said. A lamp whose on
    line never began says no off line. A forget says it too.
  - **No line for the default, and no second off for a spoken stop**
    (#7767). With `PAI_NOTICING_BY_DEFAULT` on, the default's yes (no
    file, nobody's yes) is owed no on line. A no the voice kept (a spoken
    stop, `"by":"voice"`) is owed no off line: the voice's own answer
    already said it. An off from the app still says the off line, and a
    person's own yes still says the on line.
  - Not begun (no say action, refused, expired): asked again 2 min later
    (`said_back::RETRY_US`), while that line is still the one owed.
  - **A line still queued is withdrawn when the line owed changes**, for
    example a forget before the on line has begun, or another yes. An on
    line withdrawn before it began was never said, so no off line follows
    it. One that had begun before the cancel reached it counts as said,
    and the off line follows.
- **Forget everything** (`memory/forgot`). Any forget turns the opt-in off
  in the running process at once. The voice removes the kept yes;
  `pai-seen` doesn't. Until the file is read gone, or replaced by a yes
  given after the forget (a later `at_unix_s`), a yes is refused, however
  slow the removal is. A yes with no time can't be shown to be later, so
  it stays off until then.
- **Health.** Once a second it says on `diagnostics` (part `seen`, so on
  `robot/health`) whether the opt-in stands. The journal says each change
  of it and each line said back.

## In the eyes' process

`pai-eyes` runs this part (`pai_seen::serve::start`) given `--seen-state`.
Until 24 Dec 2026 it was the program `pai-seen` with a unit of its own; an
update takes that unit and its program off a lamp (`install::RETIRED`), and
a move from the old names retires `lamp-seen.service`
(`migration::catalog::RETIRED`).

- **No look waits on it**, and **a fault in it never ends the eyes**. A
  loop that ends or panics is begun again after 5 s, as its unit did, with
  one journal line, and from the moment it ends the opt-in counts as no.
- **The opt-in, for the eyes' visits** (`standing::Standing`): said at
  every 100 ms step and read by the look loop at every turn. Off until a
  yes; a no or a forget turns it off within a step; a yes not said again
  within 3 s has run out, so a loop that hangs lets go too. A yes given or
  taken back counts within a second of the voice saying it, and a voice
  that stops is no within 3.5 s.
- **Its own state**: `/var/lib/pai-seen` (0700, the eyes' second
  `StateDirectory=`, wiped by the reset plan), where it always was, so a
  lamp that updates does not say its opt-in back again. The consent folder
  is neither read nor written, and the unit hides it.
- **Not in `robot/health`'s expected parts**: it still says its own state
  on `diagnostics` as `seen`.

Tests: `standing.rs` (a yes stands until a no or until it runs out),
`serve.rs`'s `the_opt_in_stands_as_it_is_given_and_taken_back` (the loop
running, the voice's part played on `consent/state`) and
`a_loop_that_fails_or_panics_is_begun_again_with_the_opt_in_off`, and the
eyes' `visits.rs` (opting in and out while they run).
