# Who the lamp attends to (`pai-attention`, `attention/focus`)

Scope: `crates/attention`. Brain v3's attention, first version
([brain-v3.md](brain-v3.md), the PM's 14:55 line on the Queue #11258). The
topic was proposed on #11791 for the contract.

`pai-attention` keeps one focus: the face the lamp attends to, and why. It
reads four topics and says two: the focus, and the head's aim from it
([Aiming the head](#aiming-the-head)). The eyes' own datagram to the body
still goes too, until it is taken out (the vision lead's step, #11258).

| Reads | For |
|---|---|
| `humans/faces/tracked` | the faces in view: each face's box, whether its mouth speaks (`speaking: yes`), whether it looks at the lamp (`looking`, else `facing`), and a track it follows (`follows`) |
| `name/rising` | the lamp's name rising: `pai-name`'s first sign of a hearing, while the name is still being said, with `ago_ms` since it began; one over 1.5 s old is no call |
| `hearing/line` | a heard line called by the lamp's name (`called.why: name`), taken once per line, as it is read: pai-world's bridge says it from today's voice topics, again the moment the name comes in an open line ([world.md](world.md)), until the voice says it itself |
| `world/state` | `conversation_open`, and whether the lamp speaks now (`self.doing`) |

## The order

The focus goes to the face with the best reason, in this order:

1. **`called`**: the one who called the lamp by its name. On the first `hearing/line` of a line called by the name, read on pai-attention's own clock (the line's `start_us` is the voice's, and the faces are kept only as last seen), the
   face in view whose mouth is speaking, else the one looking at the lamp,
   else the largest. The call holds while a conversation is open, or for 15 s
   after it (as a call carries in the voice), while that face is in view.
   **The name rising** (`name/rising`, the first sign, about half a second
   before the line is heard called) picks the caller the same way, as it is
   read, and holds them for 2 s alone, whether a conversation is open or not:
   a glance, since a first sign can be a near miss. The line's call then
   holds them as above, and a later first sign of the same face doesn't cut
   that call short. With the head's aim below, the head turns to who calls
   while the name is still being said.
2. **`speaking`**: a face whose mouth the eyes judge speaking.
3. **`facing`**: a face looking at the lamp.
4. **`arrived`**: the newest face to come into view.

Of two faces with the same reason, the larger wins.

**It holds.** The focus moves to another face only when that face has a better
reason than the focused face has now, or when the focused face has been out
of view for 1 s. Some face in view is always the newest, so the focused face
either has a reason now or gives the focus up: `why` is always the reason it
has now, never one that has lapsed (a call 15 s old with no conversation is
said as what the face is now). A face that follows an earlier track (`follows`, the
eyes' refound face) keeps that track's focus and call.

**Losing a face for a moment isn't leaving** (the PM's plan, 23 Dec 17:34,
B1). The focused face out of view stays the focus, with its reason, for as
long as the eyes' body model (`humans/bodies/tracked`) keeps seeing a person
near: someone who looks down at the desk or away is still there. And while
it is kept so, the one new face the eyes then give, alone in the look, is
taken for them, as a face with `follows` is: their focus, their call and
the turn already asked carry over, so there's no new `arrived`. With two
faces in the look there's no guess. With nobody near either, a face out of
view for 1 s gives the focus up, as before.

**While the lamp speaks, only a call moves the focus from a face still in
view.** The lamp makes no move of its own over its own words (#11876, finding
1: the motor's sound cut its answers), and it stays with the one it talks to,
as the eyes' own aim did (#1810). So someone who talks over the answer takes
the head once the words end, or at once by calling the lamp. If the focused
face's reason lapses meanwhile, `why` stays the last it had. A focused face
out of view for 1 s, with nobody near, gives the focus up as ever. The name's first sign makes
no glance while the lamp speaks: a near miss would swing the head over its
words, and a real call still comes by the line's call. A face held only by a
glance that is over isn't the one it talks to, so it doesn't keep the focus.

## What it says

`attention/focus` is kept: said on a change (at most 10 times a second) and
once a second.

| Field | What it is |
|---|---|
| `track` | The eyes' passing face id, or `null` when nobody is the focus. Never a name |
| `why` | `called`, `speaking`, `facing` or `arrived`; `null` with no face |
| `since_us` | Since when this face is the focus, or nobody is |
| `aim` | `{x, y}`: the middle of the face's box, each 0 to 1 of the picture with (0, 0) the top left, as the eyes give it; `null` with no face |
| `at_us` | When it was said, on the host's monotonic clock |

Each message is timed by when `pai-attention` reads it, on its own host's
clock, as `pai-posture` does.

**On the virtual lamp's scene clock** (`pai-sim scene-clock`), it runs as
`pai-posture` does: `--clock-file DIR/scene-clock --boot-id pai-sim-scene`.
Its clock is then the file's (`MONOTONIC_US WALL_MS`, read at each use, its
last good reading kept), so the bus takes the scene's faces and lines as this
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

- **The focused face, when that look has it and it is near:** `{"face":{"x",
  "y","size","turned"}}`, its box's middle from the picture's middle (-1 left
  or top, 1 right or bottom), its height as a share of the picture's, and
  `turned` 0 (the faces don't carry where the nose is, and the body doesn't
  read it). Near is 0.15 of the picture's height (`NEAR`); for someone the
  focus holds because they called or speak, half that (`TALKING_NEAR`, about
  2 m). In the product owner's desk session (23 Dec 17:31), sitting back, his
  face was 0.09 to 0.13 of the picture while he talked, and the head never
  turned to him: a pet looks at whoever talks to it.
- **A person whose face isn't in the picture, when that look has no face at
  all:** where their head must be, from the eyes' body points
  (`humans/bodies/tracked`, read in the last 500 ms; the surest body). That's the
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
- **Else no face,** `{"face":null}`: nobody in view, a focus across the room
  (under 0.15 of the picture's height, the line the eyes' own aim drew), or a
  focused face missing from this look. The focus holds such a face for 1 s,
  but no aim is made from where it was: the body holds its aim, and after a
  while lets it go.

So the head goes to the one the lamp attends to, by the focus's order (who
called, who speaks, who faces it, who came last), where the eyes' own aim
took the largest near face, and during an answer the one seen asking.

On the scene clock the aim is stamped on it, as the focus is.

**One aim at a time in the body.** Until the eyes' datagram goes, the body
gets two aims a look. While `body/gaze_command` has said anything in the last
second, the body takes only its word and drops the datagrams
(`pai_body::targets::Aims`, [body.md](body.md)); a second after pai-attention's
last word, the eyes' aim is taken again.

## Asking for the turn

Turning to someone is asked of the shared action layer, as row 19 of the
design has it (the PM's 14:50 on #12464, 23 Dec): `pai-attention` sends
`act/request` (`from: "attention"`, which `pai-act` ranks 3, before the
talker, the stream and the reflexes) with the action `{"kind": "body",
"what": "look", "args": {"why", "lasts_ms"}}`, the shape `pai-act` takes
(#12651): `why` is the focus's reason (`called`, `arrived` or `speaking`), and
`lasts_ms` how long the turn holds, 2,000 (the gaze's own turn). The `cause` is
always `attention`: to `pai-act` every turn to someone is then one plan, so a
turn to a second person (B starts speaking while A's arrival holds the head)
follows the first's, where a different cause at the same rank would be passed
over as `busy` and B left with no claim against the stream's moves:

- **When:** once, each time the focus moves to another person who called,
  came or speaks, or the person it holds calls the lamp.
- **Never for `facing`:** someone simply sitting there is no turn, so a nod
  while they talk still plays.
- **Not again** while the same person is held for the same reason. With
  nobody in view the last ask is forgotten, so someone who comes back is
  turned to again.
- **Someone near with no face seen** (close at the desk, their face out of
  the picture, as "Aiming the head" has it): once, for `arrived`, while the
  eyes' body model sees them near; a frame of the model that misses them is
  no new arrival. Their face, once in view, is the same turn, not a second
  one; their call or speech asks as any other's.
- **Nobody is "in view"** only when no face is held and the body model has
  seen no one near for a second, as long as a face is kept (`GONE_US`): so
  someone who looks away while they stay near is not turned to again when
  they look back.
- **Its id** is `attention-<boot>-<n>`: the first 8 letters and digits of the
  kernel's boot id (the scene's with `--clock-file`), and a count since it
  started, so it is unique across restarts.

`pai-act` then gives the head to that turn for its claim's length, passes
the stream's and the reflexes' body moves over as `busy`, and cuts a lower
move under way by asking `look_at_face` at `conversation`. The gaze stream
itself is unchanged: the body follows it as before. The diagnostics count the
asks (`asked`).

## Next

- The contract's page gets the topic's row (Builder 4's P2 on #11817: the PM's
  call, 0.3), and gets `body/gaze_command`'s row with `pai-attention` its
  writer of the aim, as the design's table has it.
- The eyes' datagram to the body's `gaze.sock` goes, so the aim has one
  writer (the vision lead's, #11258).
