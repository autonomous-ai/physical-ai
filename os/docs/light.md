# pai-light: which light the ring shows at rest

`pai-light` (`crates/light`) takes every light asked of the lamp and settles
which one its ring shows while the lamp rests. The voice draws it. It is the
first step of the ring's move out of the voice ([brain-v3.md](brain-v3.md)):
`pai-light` decides, and the voice still holds the SPI.

| | Topic | What |
|---|---|---|
| in | `light/command` | the person's own light, from `pai-actions` and `pai-cloud` |
| in | `light/request` | a light asked for that lapses: a skill's, a paired computer's, the app's preview |
| out | `light/show` | the person's light and the one request shown over it, for the ring |
| out | `light/outranked` | a request held but not shown, and what is over it |

It has no ring, motor, camera, microphone or speaker of its own, and it keeps
nothing on disk.

## Which light wins

The same order as before the split (`crates/light/src/requests.rs`, moved as
it was from the voice):

1. The highest priority that holds, on the host's boot clock.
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

**Not yet:** a `light/request` with an `id` gets no `robot/outcome` from here
([brain-v3-contract.md](brain-v3-contract.md), "What the ring of light
shows"). No program sends an `id` yet.

## What the voice still does

- **It draws.** The faces of a turn, the mute light, the slide's light and the
  sleeping face are the voice's, and none of them waits for `pai-light`.
- **It says what was drawn:** `light/state`, `light/drawn` and
  `light/reached`. Only the program that draws knows a light was shown.
- **It keeps the person's light on disk** (`/var/lib/pai/light/person.json`).
  That folder is root's and holds the mute light's look too.
- **It takes `light/show` from `pai-light.service` alone.** The kernel names
  the sender, so no other program can light the ring through it.

## When pai-light is not there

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

- `crates/light/src/requests.rs`: the order.
- `crates/light/tests/program.rs`: the real program on a bus, killed and
  started again.
- `crates/voice/src/ring_light.rs`: the ring with `pai-light`, without it, and
  with one that dies while a request is shown.
- `crates/cloud/tests/it/ring.rs`: the app's preview through both.

In the virtual lamp the real `pai-light` runs beside `pai-sim`, and the
stand-in ring draws its `light/show` ([brain-v3-try.md](brain-v3-try.md)).
Nothing here has been measured on a lamp yet.
