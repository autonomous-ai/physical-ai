# Lamps together

Lamps on one home network can talk to each other and do something together: one tells the others something, or invites them to dance, and each lamp's own mind decides whether to. It works with no server, no account and no pairing.

```mermaid
flowchart LR
    M["the mind<br/>pai-thought, pai-mind"] -- "act/request, kind lamps" --> A["pai-act"]
    A -- "lamps/ask" --> L["pai-lamps"]
    L <-- "UDP, this network only" --> O(["other lamps"])
    L -- "lamps/heard, invited, plan, sent" --> W["pai-world"]
    W -- "world/state: happened" --> M
    L -- "lamps/plan" --> A
    A -- "at the agreed time" --> P["body and light"]
```

- **`pai-lamps`** carries messages, keeps the books of an invitation and reports. It decides nothing.
- **The mind** decides everything: what to tell, whom to invite, whether to join, and when to stop. A person asks for it in words, as for anything else.
- **`pai-act`** asks `pai-lamps` what the mind wants, and starts the agreed acts on time.
- **`pai-world`** puts what other lamps say into the one picture both minds read.

The types are in `os/crates/msgs/src/brain_lamps.rs`, and the topics in [the contract](brain-v3-contract.md) (0.182, a number reserved and not yet claimed).

## What a lamp can do

| `args.do` | `what` | Also |
|---|---|---|
| `tell` | the text, at most 400 characters | `to`, one lamp's name; without it, every lamp |
| `invite` | the name of an act that is open to other lamps, or `light` for a light alone | `to`; `light`, a light's word or `{what, args}`; `in_ms`, how long until it begins (11 s without it) |
| `join` | the invitation's code | |
| `decline`, `stop` | the invitation's code | `why`, in a few words |

A step's or an ask's `what` holds at most 480 bytes, so a text with many accented letters may have to be shorter than 400 characters.

## Doing something together

1. A lamp invites: a move, a light, or one of each. The message has a code, the start time, and what it is.
2. Each other lamp checks what it can know: it has those acts, each is open to other lamps and the same as the inviter's, the network has set both clocks and they agree within 0.2 s, and there is time left. Its gate holds neither its move nor its light (`gate/hold`, after a person's stop or while asleep): what a mind joins by itself would be passed over at the start. Its mind is told the invitation, and whether it could join. A join while the gate holds is refused `held`, and a `decline` with no words of its own tells the inviter `held` or whatever else keeps it (adds no rule: the gate's own `holds`).
3. Its mind joins or declines. A lamp whose mind says nothing stays out, and the one who invited isn't told so.
4. A second before the start the one who invited closes it and tells each lamp who is in. From then on each has the plan on `lamps/plan`.
5. At the start time each lamp's `pai-act` begins its own acts, by its own clock.

- **A lost end.** A plan's acts begin at its start or not at all, and no claim lasts more than 30 s. A plan still agreed 30 s after its start (a lost `robot/outcome`, `pai-act` gone) is closed by `pai-lamps` itself: `off`, why `no_outcome`, since what happened isn't known.
- **Stopping.** Any lamp that is in can stop it, and the others are told. A person's stop ends this lamp's part at once and never waits on the network. From agreed until off or over, `pai-mind` takes a "stop" for the plan, though nothing moves yet.
- **Two invite at once:** the lower code stays, and the other lamp may join it. The same for a lamp that invites over an invitation it has heard and could join: if that one has the lower code, its own is refused `both_invited`.
- **At most eight lamps** are in one plan.
- **A late yes** is told "closed", and its lamp stays out.
- **An act of the library** ([act.md](act.md), "The library") is done together only when its file says `OPEN = True` and both lamps have the same one, by its `digest`. `pai-lamps` checks it when an invitation is made and when one is heard: `not_open`, `other_version`. `pai-act` checks it once more just before the start, by the plan's `digest`. The digest covers the act's file and what it names, not the code that draws a pose's rhythm, nor how a body plays it.
- **At its moment or not at all.** `pai-act` gives such an act its turn a second before the start, since its script takes about a third of a second to begin; its first move waits for the start. A plan heard once its start is past begins nothing, and an act still waiting then behind what a person asked for is let go: both end `late`.
- **One end.** An act is one act of the plan, whatever its script asks for on the way. When one breaks off, the plan is off and the other lamp's ends too: its script, its move, eased out, and its light.
- **The same recording.** The version of a move that is no act of the library is a digest of the frames and step the body takes for it when no level is asked, before its energy level and variation (`BodyMoveRequest::DIGESTS`; a `pai-body` test fails when a clip changes without it). Another recording is `other_version`. A move made from the lamp's own pose (`stand`, `fold`, `shift`, `look_at_face`, the aims) and a light have none.
- **Update both lamps together.** A build from before the digests says `1` for every move, so it and a newer one tell each other `other_version` for a move. They can still do a light together.

## An agreed move and the lamp's own

**This adds one deciding line** to `pai-act`'s fixed order ([act.md](act.md), "Lamps together"): an agreed plan's move goes before the invited lamp's own glance and moves, and is sent to the body as `person`, the one claim that cuts a glance already playing.

- **Why:** on two virtual lamps with people talking near the invited one, 0 of 20 dances played to the end without it, and 20 of 20 with it.
- **The PM's doubt:** a lamp's own wish shouldn't reach the body as a person's. So it may be taken out, or done another way; it is one commit.

## What another lamp can't do

Nothing between lamps is signed. Anyone on the network can send a message under any name, and read every one. So:

- **An invitation names a move and a light, one of each at most,** by names this lamp already has. Never `settle`, which only gives a lamp's own light back. Never words to say, a skill, a task, a note, a function or a timer. `pai-act` checks it again before it starts.
- **A text is one plain line.** Control characters, line ends and hidden marks become spaces. The minds are told it as something another lamp said, never as a person's words or an order.
- **It listens on the lamp's own physical network alone,** and what comes in is bounded: its size, how much a second, and how much is kept.
- **None of it leaves the lamp by another way.** The topics are on `STAYS_ON_THE_LAMP`, no skill reads them, and only `pai-act` may ask.
- **What a lamp tells others is not private.** It should hold nothing a person wouldn't say aloud in the room.

## On the network

JSON over UDP broadcast, port 7756, in the frames `lamp-brain-lite` uses, so the two can hear each other. Each message is sent five times, 0.25 s apart, and a lamp drops the repeats. Every lamp that has it answers with a receipt, which is how `lamps/sent` knows who got it.

| Setting | What it does |
|---|---|
| `LAMPS_PORT` | another port, for a test that must not reach other lamps |
| `LAMPS_TO` | send to these addresses (`host:port`, with commas) and not to all: two virtual lamps on one computer |
| `LAMPS_NAME` | the lamp's name, when not its host name |

## Playing it on two virtual lamps

`os/tools/brain-v3-acceptance/run-lamps.py` runs two virtual lamps on one Linux computer that hear each other (`LAMPS_TO`), with scripted models, and plays the scenes of lamps together. It builds what it needs (`--no-build --bin DIR` to use programs already built with `pai-bus/sim-paths`). All of them, one after the other, about 20 minutes:

```sh
python3 os/tools/brain-v3-acceptance/run-lamps.py all
```

One scene by name instead of `all`: `tell`, `join`, `decline`, `held` (a lamp a person stopped is told it can't), `both`, `light`, `light-blue`; `stop`, `stop-during`, `stop-ask` (and `-inviter` of the first two); `cut-stop`, `cut-name`, `cut-ask`, `called`, `off-light` (each with `-inviter`); `act-gone` (Linux only); `alive`.

- **Its exit:** 1 means a check failed; 2 means a run itself did not work, and ends `all` there.
- **Each run's folder goes under `~/.lampsim`.** The lamp's mind makes a socket under it, so if your home folder's path is long, give a short `--root`.
- **Times need a quiet computer.** "Told to heard" and "start together" fail on a loaded one.
- **What it doesn't show:** whether a real model tells, joins or declines, and what Wi-Fi between two lamps does.

## Not done

- **An act longer than 30 s.** The plan is closed as lost then ("A lost end").
- **Two bodies' own settings aren't compared.** A switched lamp can keep its old unit, with another speed and reach; two lamps are given the same before they dance.
- **A plan far ahead.** Every "stop" said in the room counts while a plan waits. Plans are 11 s ahead today; before a mind can ask for `in_ms`, settle that one far ahead doesn't make every "stop" until then count.
- **`pai-lamps` ended and not started again** (stopped by hand, or past its start limit) leaves a plan it had agreed for `pai-mind`, and for `pai-act`, which still starts it. One that starts again, within a second of a crash or a kill, first says that plan off (`restarted`) and tells the other lamps, as after a person's stop (adds no rule).
- **An invitation or a yes under way** when `pai-lamps` ends is forgotten: its ask gets no outcome.
- **A dance a person here asked for,** as on the lamp that invites, is not cut by a move from the person's own app: that is asked as `conversation`, and the body holds the dance as `person`. A call by name and a stop end it. It is so for any move a person asked for, with other lamps or not. On an invited lamp the app's takes the agreed move's place, by naming it in `instead`: by reading, not tried.
- **A program's gesture sent straight to the body,** by the developer bridge, isn't known to `pai-act`, so a call by name can lose to it. Its mend is asked for on the call's own commit.
- **How a body plays one recording isn't compared:** its energy level and variation, its speed limits, smoothing and tuning, nor anything about a move with no recording. `peek` and `tilt` take each side in turn on each lamp, so two lamps with the same version can still go to opposite sides.
- **A lamp whose head a paired computer holds** (`body/lease`) is still told it can. A move it joins by itself is then passed over (`leased`), and it drops out of the plan, which between two lamps ends it.
- **Who said yes too late** goes to the journal alone. The mind that invited isn't told; a `lamps/late` topic is a possible later addition.
- **No lamp can prove who it is.** That needs keys, and the owners' yes to pairing.
