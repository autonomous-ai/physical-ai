# Who the lamp attends to (`pai-attention`, `attention/focus`)

Scope: `crates/attention`. Brain v3's attention, first version
([brain-v3.md](brain-v3.md), the PM's 14:55 line on the Queue #11258). The
topic was proposed on #11791 for the contract.

`pai-attention` keeps one focus: the face the lamp attends to, and why. It
reads three topics and says one. It only publishes: nothing obeys the focus
yet, and the eyes' own fast path to the body is unchanged.

| Reads | For |
|---|---|
| `humans/faces/tracked` | the faces in view: each face's box, whether its mouth speaks (`speaking: yes`), whether it looks at the lamp (`looking`, else `facing`), and a track it follows (`follows`) |
| `hearing/line` | a heard line called by the lamp's name (`called.why: name`), taken once per line, as it is read: pai-world's bridge says it from today's voice topics, again the moment the name comes in an open line ([world.md](world.md)), until the voice says it itself |
| `world/state` | `conversation_open` |

## The order

The focus goes to the face with the best reason, in this order:

1. **`called`**: the one who called the lamp by its name. On the first `hearing/line` of a line called by the name, read on pai-attention's own clock (the line's `start_us` is the voice's, and the faces are kept only as last seen), the
   face in view whose mouth is speaking, else the one looking at the lamp,
   else the largest. The call holds while a conversation is open, or for 15 s
   after it (as a call carries in the voice), while that face is in view.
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

## Next

- The contract's page gets the topic's row (Builder 4's P2 on #11817: the PM's
  call, 0.3), and says whether `pai-attention` also writes `body/gaze_command`
  as the design's table has it. This first version does not.
