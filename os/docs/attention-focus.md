# Who the lamp attends to (`pai-attention`, `attention/focus`)

Scope: `crates/attention`. Brain v3's attention, first version
([brain-v3.md](brain-v3.md), the PM's 14:55 line on the Queue #11258). The
topic was proposed on #11791 for the contract.

`pai-attention` keeps one focus: the face the lamp attends to, and why. It
reads one topic, the lamp's one picture, and says two: the focus, and the head's aim from it
([Aiming the head](#aiming-the-head)). The eyes send the body
no aim of their own.

| In `world/state` | For |
|---|---|
| `signals.faces` | the eyes' newest look (`humans/faces/tracked`), taken once: the faces in view, each face's box, whether its mouth speaks (`speaking: yes`), whether it looks at the lamp (`looking`, else `facing`; for the `facing` reason `looking`, else `straight`), and a track it follows (`follows`) |
| `signals.body` | the surest body in view, for someone whose face is out of the picture |
| `signals.name`, not yet `sure` | the lamp's name: each word sure of it (90 of 100) while the name is still being said, and the last word of a hearing only where none before it was sure, with when it began; one over 1.5 s old is no call |
| `signals.turn` | a line as it begins, before any word of it is known (contract 0.142) |
| `signals.verdict` | a line called by the lamp's name (`kind: "start"`), as `pai-mind` judged it: taken once per line, as it is read, at the moment the name is heard in an open line; and that it is settled what a line was (`settled`) |
| `here` | whether someone is at the lamp, held a minute past the last sight or sound of them: who has come, and who was here all along |
| `conversation_open`, `self.doing` | whether a conversation is open, and whether the lamp speaks now |
| `signals.mind.attends` | what the stream attends to (0.152): a person, a thing or nothing. On a thing or nothing, chosen after someone became the focus, the head no longer follows them, until they call, begin a line with their mouth seen to speak, a talk opens or the stream comes back to a person. They stay the focus (0.143) |

`pai-world` keeps each signal in the picture until a newer one and says the
picture again at every change, so each look, name and call is taken once
(`world_in.rs`); an open line counts each time, as a mouth seen to move later
still tells who says it. A name or a call that was in the first picture after
a start is from before it, and nobody is turned to for it. How long ago the
mind chose what it attends to is counted once, as its word changes: counted at
each repeat, an old choice would look newer than someone who has just come.
With no `pai-world` it sees nobody, and the head follows nobody.

## Among people who are busy with each other

`world/state` says `room: busy` after several lines in a minute that weren't for the lamp, and ends it by itself. While it
does, and no conversation is open, each sentence, each mouth that moves and each new face is theirs. Then only three are
attended to: who calls, who is turned to the lamp, and who has come to it where nobody was. For anybody else there is no
focus, so no turn is asked and the head follows nobody, a back or a body near it neither. They are there all the same: `body/gaze_command`
has whoever would be attended to with `let_go`, so that a look the lamp is asked for, as it speaks to one of them, finds them. Who sat down meanwhile is no news once it gets quiet. On 28 December, among people in an office, the head had turned 505
times in two hours, and in 219 of 1,135 changes of its focus it went to and fro. *What it costs:* somebody in such a room who talks to it
without its name and without turning to it is attended to only once their line is settled as for the lamp, as that opens
a conversation; and somebody close whose
face the picture cuts off is looked up at only once they call.

## The order

The focus goes to the face with the best reason, in this order:

1. **`called`**: the one who called the lamp by its name. On the first verdict of a line called by the name, read on pai-attention's own clock (the line's `start_us` is the voice's, and the faces are kept only as last seen), the
   face whose mouth was seen to say that line, though it's shut by the time the line is judged; else the
   face in view whose mouth is speaking, else the one looking at the lamp,
   else the largest. The call holds while a conversation is open, or for 15 s
   after it (as a call carries in the voice), while that face is in view.
   A call nobody was seen to make waits as long for its caller: whose face comes
   into view meanwhile made it, and is turned to. So does one that went to somebody
   far off who neither speaks nor looks at the lamp: it may be them, and they are turned
   to, but they may be passing by while somebody calls from behind.
   Who is picked at the name is a guess. `pai-world` finds by the line's sound and their lips who said it, and tells it on
   the line's own entry (`happened`), as it ends or once its last lips are read. Said by nobody in view, they are let go
   of, and the call waits for its caller: none of those who were there, unless their mouth is seen to speak. Said by
   somebody else in view, or by them after all, it is theirs, and they are turned to. Where it can't be told the guess
   stays, and another line of the same talk takes nothing from who called.
   **The name heard** (the sure words of a hearing: today's ear says them while the
   name is still being said, about half a second before the line is heard called; an ear whose
   yes is its only sure word says it once the name is over, and that one counts) picks the caller the same way, as it is
   read, and holds them for 2 s alone, whether a conversation is open or not:
   a glance, since a first sign can be a near miss. The line's call then
   holds them as above, and a later word of the name for the same face doesn't cut
   that call short. With the head's aim below, the head turns to who calls
   while the name is still being said.
2. **`heard`**: the one who says the line the lamp hears now ("I heard you",
   #12872). Taken as the line begins: the face whose mouth is speaking, else
   the one looking at the lamp, of two the larger. Someone only in view is not
   taken, since the voice may be another's, out of the picture. A mouth seen
   moving later in the line corrects one picked for looking. It lasts until
   it is settled that the line was not for the lamp, or the line turns out to
   have no words. One for the lamp lasts to its end, or until it is settled when
   that comes later: its name settles a line before the rest of it is said. Picked for looking alone is a guess, since a sound of the
   room begins a line too: while the stream attends to a thing or to nothing,
   it takes nobody, and only a moving mouth does.
3. **`speaking`**: a face whose mouth the eyes judge speaking.
4. **`facing`**: a face looking at the lamp itself: the eyes' word where it was read (`looking`), else the head turned
   to the lamp itself (`straight`, 16 degrees and a few more toward the sides). A head only roughly the lamp's way
   (`facing`, 60 degrees: somebody at a screen beside it) is no reason of its own; it still counts for who says a line.
   Eyes that don't say `straight` are read by `facing`, as before.
5. **`arrived`**: the newest face to come into view, of those `people` says are
   `near`. Passers-by far off take no focus by being new.

Of two faces with the same reason, the larger wins.

**It holds.** The focus moves to another face only when that face has a better
reason than the focused face has now, or when the focused face has been out
of view for 1 s. The focused face either has a reason now or gives the focus up:
`why` is always the reason it has now, never one that has lapsed (a call 15 s old
with no conversation is said as what the face is now). One far off who neither
looks nor speaks has none, so nobody is the focus then; while the lamp speaks,
they are held until it is done. Each face is known by whose it is: the `track` of the one
of `people` whose `ids` have it, and since when they have been here. Where the world
lists none, a face that follows an earlier one (`follows`, the eyes' refound face) keeps
that one's focus and call. So does a face whose `track` changes: somebody who comes back
has a new one until the eyes know who it is, a look or more later, and then the one they had before.

**While the lamp speaks, only a call moves the focus from a face still in
view.** The lamp makes no move of its own over its own words (#11876, finding
1: the motor's sound cut its answers), and it stays with the one it talks to,
as the eyes' own aim did (#1810). So someone who talks over the answer takes
the head once the words end, or at once by calling the lamp.
**A sound taken for a line, while nobody's mouth is seen to move, turns it to no larger face**: it stays with whom it is with, if they look at it.
**One look alone is no turn**: who is turned to the lamp still is until a second look says otherwise, and the same the other way round; two looks that
can't tell are of one who doesn't, as of somebody turned right away the marks can't be read. By day 7 of 100 looks at somebody who looks at it say that they don't, with both beside it saying that they do, and for each
the head went over to whoever sat beside them. Who calls it is picked by the newest look, as they look up while they call.
The kinds of its row are played through `pai-world` itself in `tests/kinds.rs`, with eyes as good or as poor as one likes. If the focused
face's reason lapses meanwhile, `why` stays the last it had. A focused face
out of view for 1 s gives the focus up as ever, and within that second one that a look missed is still
near, as it was. The name's first sign makes
no glance while the lamp speaks: a near miss would swing the head over its
words, and a real call still comes by the line's call. A line begun over
its words turns nobody either; one still open as they end does. A face held only by a
glance that is over isn't the one it talks to, so it doesn't keep the focus.

## What it says

`attention/focus` is kept: said on a change (at most 10 times a second) and
once a second.

| Field | What it is |
|---|---|
| `track` | Whose face it is, as `people[].track` in `world/state` has it (the eyes' passing id where the world lists none), or `null` when nobody is the focus. Never a name |
| `why` | `called`, `heard`, `speaking`, `facing` or `arrived`; `null` with no face |
| `line` | The line that face says now, as `signals.turn` names it, whatever the `why`: one who called is still heard at each line of the talk. Absent when they say none |
| `since_us` | Since when this face is the focus, or nobody is |
| `aim` | `{x, y}`: the middle of the face's box, each 0 to 1 of the picture with (0, 0) the top left, as the eyes give it; `null` with no face |
| `at_us` | When it was said, on the host's monotonic clock |

Each picture is timed by when `pai-attention` reads it, on its own host's
clock, as `pai-posture` does.

**On the virtual lamp's scene clock** (`pai-sim scene-clock`), it runs as
`pai-posture` does: `--clock-file DIR/scene-clock --boot-id pai-sim-scene`.
Its clock is then the file's (`MONOTONIC_US WALL_MS`, read at each use, its
last good reading kept), so the bus takes the scene's pictures as this
boot's, and `attention/focus` is stamped on the scene's clock. The two go
together; one alone is refused.

`pai-world` reads it into the world view as `focus: {track, why}`
(`pai_msgs::WorldFocus`), while said within 3 s, with the track made a code as
`people[].track` is ([world.md](world.md)).

## Aiming the head

After each look of the eyes, `pai-attention` says the head's aim on
`body/gaze_command` (`pai_msgs/BodyGazeCommand`, the body's own declaration:
kept, each lasting 250 ms), and `pai-body` takes it from
`pai-attention.service` as `pai` (`pai_body::targets::GAZE`, in place of
`pai-eyes`, which never wrote the topic). One aim a look, as the eyes' own
aim was:

- **The focused face, when that look has it and it is near, or called the lamp
  from wherever they are:** `{"face":{"x",
  "y","size","turned"}}`, its middle from the picture's middle (-1 left
  or top, 1 right or bottom). Where the picture's side cuts a near face, that is
  the whole face's middle, told by its height (`Face::middle_across`, contract
  0.260), and `x` goes past 1 when more than half of it is outside. `size` is
  its height as a share of the picture's, and `turned` 0 (the faces don't carry where the nose is, and the body doesn't
  read it).
- **A person whose face isn't in the picture, when that look has no face at
  all:** where their head must be, from the eyes' body points
  (`signals.body`, said in the last 500 ms; the surest body). That's the
  head's own points (nose, eyes, ears) when the model is sure of any (score 0.3
  or more). Else it's above the shoulders, 0.6 of their width over the line
  between them (about 25 cm over 40 cm), with the 4:3 picture's width taken
  into its height. A head above the picture is aimed at its top edge (`y` −1),
  so the head tilts up until the face is in the look, and the face then takes
  over. Its `size` is the face the shoulders' width gives (half of it), and
  only someone near is aimed at (0.15, as for a face; with one shoulder seen,
  just that). This is the product owner's case at the desk (23 Dec): leaning
  close, the picture cut at the chin, and the head stayed put with no face to
  follow. The focus is unchanged, since it is faces only.
- **With `"thing":{"x","y","age_ms","look"}`** while the stream attends to a thing and
  said where it is (`signals.mind.attends`' `at`, 0.134): as a face's place, from the
  picture's middle, with that picture's own age. `look` counts them: the same
  number is the same look said again. The head goes there and stays
  for as long as this is said. While the stream attends to a thing whose place isn't known yet, the
  last thing's look goes on being said: not found yet is not let go of. It ends as `let_go` does. `named_ms` in it says how
  long ago the stream turned to the thing, however often it was placed since: a look
  that came while the lamp rested belonged to then, and the body doesn't make up for it
  when somebody's voice wakes the lamp (0.241).
- **With `"let_go":true`** beside the face, while the stream attends to a thing
  or to nothing (0.143): they are there, and the head isn't to follow them.
  The body still stays up for them, answers their call and turns to them for
  a look.
- **Else no face,** `{"face":null}`: nobody in view, a focus across the room
  that didn't call it (under 0.15 of the picture's height, the line the eyes'
  own aim drew), or a
  focused face missing from this look. The focus holds such a face for 1 s,
  but no aim is made from where it was: the body holds its aim, and after a
  while lets it go.

So the head goes to the one the lamp attends to, by the focus's order (who
called, who speaks, who faces it, who came last), where the eyes' own aim
took the largest near face, and during an answer the one seen asking.

On the scene clock the aim is stamped on it, as the focus is.

**When the looks stop.** The camera closed, or failed, with the last aim at
someone: 2 s after the last look pai-attention says `{"face":null}` once
(`LOOKS_STOPPED_US`). The body counts someone as there until it is told nobody
is, and stays up for them, so without this it would stay up for a person who
left while the camera was closed.

**One aim at a time in the body.** `pai-eyes` sends the body no aim of its
own (it did, one datagram a look, until 23 Dec). This is meant: one aim, no
second opinion. So `pai-attention` is needed for all the body does with a
face. While it is stopped, the head follows nobody, and a folded lamp doesn't
stand up for someone who sits down in front of it; if it failed while aiming at
someone, the body counts them as there until it is back. Its unit
restarts it 10 s after a failure, and gives up after five in 10 minutes. The
body still has its gaze socket: for the simulator's stand-in face, a skill's
look where no unit names the sender, and the developer bridge's `body/gaze`. While
`body/gaze_command` has said anything in the last second, the body takes only
its word and drops the socket's datagrams (`pai_body::targets::Aims`,
[body.md](body.md)).

## Asking for the turn

Turning to someone is asked of the shared action layer, as row 19 of the
design has it (the PM's 14:50 on #12464, 23 Dec): `pai-attention` sends
`act/request` (`from: "attention"`, which `pai-act` ranks 3, before the
talker, the stream and the reflexes) with the action `{"kind": "body",
"what": "look", "args": {"why", "lasts_ms"}}`, the shape `pai-act` takes
(#12651): `why` is the focus's reason (`called`, `heard`, `arrived` or `speaking`), and
`lasts_ms` how long the turn holds once the body plays the look, 2,000 (the gaze's own turn). The `cause` is
always `attention`: to `pai-act` every turn to someone is then one plan, so a
turn to a second person (B starts speaking while A's arrival holds the head)
follows the first's, where a different cause at the same rank would be passed
over as `busy` and B left with no claim against the stream's moves. Only the
newest waits: `pai-act` lets go an older turn to someone that has not begun
(`withdrawn`), so they never line up:

- **When:** once, each time the focus moves to another person who called,
  came or speaks, or the person it holds calls the lamp. Each call asks one
  turn, also while they still talk and when they never left, unless the name's
  first sign asked it already. The same call asks no second one when their face
  is lost and found meanwhile. A turn for a call names the line that called
  (`args.line`), once there is one.
- **Once for each line heard to begin** (`why: "heard"`, with the line's id in
  `args.line`): from the person it holds too, and in an open conversation, so
  they see they were heard before any word is known. Not when the name's first
  sign has just turned the head to them.
- **Someone who comes to an empty desk, once** (`why: "arrived"`): `here` goes
  from nobody to someone, and their face is in view, also when they look at the
  lamp already. If the eyes have the face first, the look is asked as `here`
  says so; if they were heard first, as their face comes into view. `here` not
  known is no coming.
- **Not for a face that is back** while `here` has someone all along: a person
  at the desk who reads, whose face the camera loses for more than a second,
  is not met again each time they look up. The same beside somebody else: the
  world keeps their `track` when the eyes find the face under another id.
- **Someone new beside those who are here, once** (`why: "arrived"`): a track
  that `people` says is `near` for the first time since somebody came, beside
  another who was near before. A face far off is nobody who came: the test
  lamp's office had 407 new ones beside others in half an hour (24 Dec).
- **Never for `facing` alone:** someone simply sitting there is no turn, so a
  nod while they talk still plays.
- **Not again** while the same person is held for the same reason. Someone who
  left, a minute or more, and comes back is turned to again.
- **Its id** is `attention-<boot>-<at_us>-<n>`: the first 8 letters and digits
  of the kernel's boot id (the scene's with `--clock-file`), when it asks, and
  a count since it started. The time keeps it unique when `pai-attention`
  starts again on the same boot and counts from 1: `pai-act` passes over an id
  it has seen.

`pai-act` then gives the head to that turn for its claim's length, passes
the stream's and the reflexes' body moves over as `busy`, and cuts a lower
move under way by asking `look_at_face` at `conversation`. The gaze stream
itself is unchanged: the body follows it as before. The diagnostics count the
asks (`asked`).

## Next

- The contract's page gets the topic's row (Builder 4's P2 on #11817: the PM's
  call, 0.3), and gets `body/gaze_command`'s row with `pai-attention` its
  writer of the aim, as the design's table has it.
