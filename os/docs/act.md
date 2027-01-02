# pai-act: the shared action layer

The Curious Lamp's design (23 Dec 2026, the design page's row 19) puts one
program between the lamp's own minds and its parts. The stream
(`pai-thought`), the reflexes (`pai-attention`, `pai-expression`) and the
talker each say what they want done on `act/request`. `pai-act` gives each
device one turn at a time, by one fixed rank, and is the one writer of what
those minds ask the parts. It is the mirror of the shared picture
(`world/state`): one place where everything the lamp means to do meets.

It decides nothing about meaning. There are no word lists, no paces and no
caps: the brain decides when to move, look or speak (the product owner, 23 Dec
2026). `pai-choice`, which used to sit here, is retired ([choice.md](choice.md)).

## On the lamp

To make an act, from a video to viewers who aren't told its name: [the acts' own page](../acts/README.md).

- **The library of acts** (contract 0.197). An act is one Python file, `acts/NAME.py`: an async function of the
  same name whose docstring's first line says what it shows. `kind: act` with that name plays it; a name no file
  has is refused, `unknown_act`. `act/library` says every name with its line, read from the files, told as
  one changes and each second, as a mind hears only what is said while it listens.
  - **Where:** the build's (`os/acts`) are carried in `pai-act`, which lays them out in `/run/pai-acts` as it
    starts. An act added on the lamp goes in `/var/lib/pai-acts/acts`: no build, no restart. One of the same name
    there takes precedence for an available act.
  - **Later.** [The build's list](../acts/later.json) names the dances awaiting review for use on a real lamp.
    Their files stay in place. The lamp leaves those names out of `act/library` and declines a direct request
    with `unknown_act`, even for a local copy. To return a cleared dance, remove its entry and rebuild.
  - **The dances.** When someone asks for a dance, the talk chooses from the available `dance_` and `music_`
    acts. These include `dance_529`, `dance_long` (three dances in one, drawn with their light) and all eight music dances.
    A dance played to its end completes the app's Try page ([cloud.md](cloud.md)). The dance acts replaced
    the separate dance skill.
  - **Drawn as one:** `pai_act.flow` gives an act its body and its light on one clock: shapes that flow into each other with no
    corner, the joints following the hips one after the other, a sway with the head against it, a dip on the beat, and paints for
    the 32 pixels. What it draws is within what every lamp takes, one without a reach map too.
    `Flow.play(robot, face="smile")` makes the ring an eye over those paints: it looks where the head is about to go, blinks as
    the head turns quickly, and its lids follow the head up and down. The faces are `open`, `smile`, `tease`, `puzzled`, `shy`
    and `heavy`; without one the ring shows the paints alone. `weave` makes a slow body of each joint's own long curves, one on
    its way while another turns.
  - **At rest:** `small_stretch`, `look_lazily`, `look_over_desk` and `follow_something` are slow, gentle acts of 16 to 17 s,
    each to one side or the other by chance. They bring no light: nobody asked for them,
    so the ring stays as somebody set it. Their lines say what they show, a lamp busy by itself, and the mind picks
    them by those lines as it does any act. `scanning`'s says that it searches the room for something.
  - **Who runs it:** `pai-act-run@.service`, which systemd starts for each connection of `pai-act`'s to
    `/run/pai-act-run/run.sock`: a user of its own, no bus, no network, nothing to write. Not a child of
    `pai-act`, which the bus would take for `pai-act` itself. The virtual lamp has no systemd, so there `pai-act`
    starts the same command (no `--acts-socket`). One is always started ahead and waits for its first line, so an act
    begins without waiting for a program's start (0.23 to 0.60 s on a lamp); within a second of it the next one waits.
  - **What they say,** a line of JSON each way. In: `{act, args}` or `{list: true}`, then `{id, begins: true}` as
    the body begins a move of the act's, and `{id, went, why?}` for each ask's end. A script that times a light or a
    word by its move waits for that beginning (`robot.begins(move)`, `Flow.at`): the lamp may first look to who called. Out: `{id, action, drawn?, with?}` for each ask, and last `{done: true}` or `{failed: why, id?}`, `id` the ask it couldn't go on without.
    An ask is a move, a light or a sound (`kind: talk`, its words as `what`). `with` names another ask: it goes as
    the body says that one plays.
  - **One turn, one end.** The act has the head while a move of its own is under way, at its asker's rank, and
    its asks go inside that turn, so nothing of a lower rank comes in between two moves. With no move the head is
    let go as any turn is, and the act goes on; another act of a lower rank is still `busy`. A newer move of its own takes the
    place of the one before. Its light, asked again under one id, holds until the act ends and is then given
    back. `act/progress` has one end under the act's id, `act.NAME`: `did`, `failed` (`script` when the script itself broke, `not_begun`), or
    `cut` (`stopped`, `outranked`, `instead`, `withdrawn`). `by` says who cut it: `person` for a stop or a "wait", else the asker whose
    ask took its place. `by_ask` has that ask, the gate's for a stop. An act that waited for a move somebody else
    had the body for ends as that move did, for its reason and with its `by`: `dropped` when nothing of the act was seen. An act that only lights has the head too.
    One that lit the ring and asked for no move is told as the light's (`who: light`), any other as the body's.
    `took_ms` counts from its first ask to its end, and `undone` names each move of it that wasn't done, and each light,
    as `light`: one passed over here, or one the ring never showed or that another took the place of (`by` says whose, `person` for
    their own light). One that gave way to the act's own next light isn't missing, and one still held as the act ends has its own end after it, which `undone` can't have.
    A move that `failed` (the body played it and it came up short) is one of those, and the act goes on; one `cut` or
    `dropped` ends the act, as the body is no longer its own. An act none of whose moves was made has `failed`.
  - **At a moment,** `when: {at_us}` on the lamp's own clock: the script starts at once and its first ask waits, so
    two lamps that agreed on one begin together. The act has its turn meanwhile, and a stop ends it.
    One whose moment is past when its turn comes asks for nothing and ends `dropped`, `late`.
  With each goes a `digest`, a hash of the act's file and of each pose, rhythm, recording and light it
  names (as a text in its file, or in a pose it names), so two lamps can tell that theirs are the same.
  `VOICE = "yawning, sleepy"` in an act's file says how the voice says the words the act is marked on, up to the end
  of their sentence (`voice` in the list, contract 0.221). The mind puts it on the mark, and the voice says it so also
  when the body can't move. `whisper` and `drowsy` have that line alone and wait for nothing (`voice_only`): they take
  no turn, so a move may be marked on the same words, and end `did` by the voice as their phrase begins. Asked for
  with no words, by the function `act`, one is refused as `voice_only`.
  - **Its own voice** (contract 0.256): `robot.say("[sleepy, soft] Mrrrow?", beside=move)` in an act's file, and the
    lamp says it in its own voice as that move begins; without `beside`, now. What stands in `[]` goes to the voice as
    it is, so voice and motion carry one feeling; it is told on `voice/line` without them, as the lamp's own words.
    - **Made ahead.** `says` in the list has the words each file says as a text in the call. `pai-voice` renders each one
      once and keeps it (`voice/schedule-delivery/act-sounds`), so it begins with its move. One not made is never said
      late: beside a move it is left out (`not_made`); without one it is made then.
    - **Now or not at all.** The voice says one thing at a time, and what it says to somebody goes first: a sound is left
      out (`busy`) while the voice has its turn, or somebody is talking, or the lamp is muted, and one under way ends as the
      voice begins to answer. One whose move is over is left out as `late`. The act goes on each time, and `undone` names
      each as `say`.
    - It has no turn of its own and no line of its own in the talk. The act is over once its moves and its sounds are, and
      whatever ends the act ends its sound. An act that only says something is told as the voice's (`who: voice`).
  - **A sound with no words** (contract 0.304): `robot.sound("hm")`, a soft "hm?", `robot.sound("waking")`, a sleepy one
    (0.508), or `robot.sound("breath")`, a long breath out. As with words it goes beside a move or now, and is left out while the voice has its turn. It isn't speech.
  `REFLEX = True` in an act's file says that the lamp does it by itself for what was done to it (`hm`, `falling_asleep`,
  `waking`): `pai-expression` asks for it, and no mind, agent or paired computer is offered it.
  `OPEN = True` in an act's file lets another lamp ask for it. A pose is held as long as its file asks: more
  than one move takes, 20 s, is parted, and one pose that alone is more is refused with why.
- **Its unit, `pai-act.service`:** `pai-act --bus-root /run/pai-bus`, as the
  lamp's user `pai`, on the bus alone (`deploy/product/pai-act.service`, a
  product unit in `pai-choice`'s place). The parts take its asks from this
  unit and user.
- **On the virtual lamp's scenes** it runs on the scene's clock
  (`--clock-file FILE --boot-id ID`, which `pai-sim` gives every part in its
  `SCENE_CLOCK_PARTS`), so the bus takes the scene's messages as this boot's.
  Without it, every scene message is another boot's, expired and passed over
  with no line, and the layer hears nothing. Its claims on the body and the
  light stay on the host's clock, as every claim on a scene does. A lamp has
  one clock and never passes the flag.
- **It reads:**
  - `act/request`, from its writers alone, as the kernel names them
    (`ActRequest::WRITERS`): `pai-thought` (root), `pai-attention` and
    `pai-expression` (pai), and the talker (`pai-mind`, pai);
  - `gate/may_say` and `gate/hold`, and the stops on `act/request`, from `pai-gate` alone, and `body/lease`
    and `body/now`, from `pai-body` alone: what holds the lamp, the head's
    lease, and the body's own look to someone who called, count only from their
    one writer;
  - `world/state`'s `signals.mind`: whether the mind can think
    ([below](#a-lamp-nobody-can-think-for));
  - `world/state`, with how the lamp stands (`self.posture`). No act that
    somebody asked for and no stop waits for it: they go on while `pai-world` is gone or late;
  - `light/state`, the person's own light: what a `dim` goes down from, and, with a light the mind
    asked while it holds before it, the colour a move's glow shows where it is drawn in the resting `warm`: those pixels
    keep their brightness in that colour, every other hue stays as drawn, so an acknowledge no longer covers a colour
    somebody asked for with the lamp's amber and a light show keeps its fireworks (#13320). A move's own drawn colour is
    never kept for either: once the next move or a `dim` comes, both go from the person's. A light the person sets
    after the mind's is the light there now, though the mind's still holds: a thought's act then glows in theirs;
  - `call/verdict` from `pai-mind` alone, and the ends on `act/progress`;
  - `act/holds/<part>`, what each part has: when a call got no answer, and while a talk is open
    ([0.336](contract/0.336.md)). Held, its part tells the end. Ended already, that is its end. On no list, with no end told since, it ends here.
- **It writes:** `body/move`, `light/request`, the talker's `mind/moment`
  `talk`, `skills/run`, `tasks/stop`, plus `act/turns`, what became of each request,
  `act/now`, what holds the head, the voice and the skills and what waits for
  each (on a change and each second; ids and names, never a talk's words),
  `act/progress` for an act no part will tell the end of (below), and,
  until 10 January 2027, `policy/decisions` for the SDK's apps.

## `act/request`

```
{id, at_us, cause, asked_by?, from: thought|attention|expression|talk|skill|agent, action: {kind, what, answers?, args?}, when?, drawn?, work?, task?}
```

- The type is `pai_msgs::ActRequest`, beside the stream's step (`action` is a
  step's own `StepAction`, never an `intention`).
- `id` is the act's own: its part's `act/progress` names it as `ask`, and so
  does `act/turns`. A step's act is `<step id>-<n>`, with the step as `cause`.
- `what` is a name or short text: the move, the light's word, what to say,
  the skill. `args` are its settings (a light's `level`, a skill's
  arguments). `answers` is for a `talk` only: the line it answers.
- `kind: withdraw` takes back an act its asker no longer wants, by that act's id
  in `what`. Waiting, it leaves its queue and ends `dropped`, `withdrawn`; a move
  under way is ended by the body. A talk or a run under way can't be yet
  (`not_carried`), nor a light or a timer already set (`over`).
- A skill's step (`from: skill`) names its run as `cause`: the id of the ask
  that started it. It ranks as whoever asked for the run, which `pai-act` knows
  and the step can't say. A run keeps its own beat: its next move goes as it is
  asked, in the place of its last one, which the body blends into when that one
  is on its way home. A stop ends the run, so a step of it that comes later
  is `held`.
- An agent's act (`from: agent`, 0.188) names its work as `task`: the work's number in `pai-tasks`. It
  comes on `act/ask` alone, from the agent's door (`pai-control`) or from `pai-tasks`; a move, a light
  or a `withdraw`, for now. It says nothing of who asked: `pai-act` started the work and knows the
  person's line, and the act ranks as that person's ask. The number says whose act it is and gives no
  right.
- **After a person's stop** an agent's act is refused as `stopped` when its work was asked for before the
  stop, also when the act is asked after it and however long ago the work was. Nothing here says which
  work is "acting now": the time of the line decides, as for every other act.
- **The stop ends the work too**, in its agent: the work whose move, light or act of the library it cut,
  and any skill on the robot (`skill` on `tasks/progress`), also between two moves, before its first, or before it has
  a number. `pai-act` asks `tasks/stop` for each, by its number, and its end is told as any stop's is.
  Other work, with nothing on the robot just then, goes on.
- **Which work there is** `pai-act` reads on `tasks/progress`, whoever started it: the talk, a computer or
  an agent's own tab. Work that is no longer under way there has its acts ended here, and what waits leaves
  its queue. An act of work that `pai-tasks` doesn't say is refused as `unknown_work`: nobody could tell
  whether a stop has ended it. That is known only from what `pai-tasks` said since the act was asked: topics have no
  order between them, so an act may come before the word that names its work, though that word was said first. Until
  then its call of `act/ask` is kept, unanswered and in its order, and weighed as that word comes, within a second. It is
  kept no longer than its asker waits, and one taken back in the turn that brings the word never goes.
- `kind: withdraw` from an agent with its own work's number as `what` ends that work here: its move under
  way and its light end, what waits leaves its queue, and nothing asked for it later gets a turn. Any
  other `what` is an act of the same work.
- `kind: withdraw` from a computer with the id of its own line as `what` and as `asked_by` ends that line here
  ([0.335](contract/0.335.md)): the talk that answers it, its moves and its light end, whoever asked them, what waits leaves its
  queue, its skills on the robot end, and nothing asked for it later gets a turn (`withdrawn`). `call/verdict` says whose line it
  is: one that somebody else said is refused as `not_theirs`, and in one not judged yet nothing ends until its verdict says that it is the
  computer's. It is no person's stop: nothing else on the robot ends, and nothing is held.
- `drawn` is a move a skill drew, whole, from `skill` alone: `pai-act` passes it
  to `body/move` unread, and `what` only names it. Every move goes with when it
  was asked (`asked_at_us`), so none asked before a stop plays after it.
- It can carry words (what to say), so it never leaves the lamp, and no skill
  reads it.

## The rank and the turns

A skill's line that nobody asked for is said only if it fits: as its turn comes `pai-act` asks `pai-mind` whether others are talking with each other and whether the words can wait, and passes it over, told as `held` ([0.394](contract/0.394.md)). A line a person asked for or may have asked for (a job's late answer names no run), one for safety, and a program's are asked of nobody; a note is weighed as `pai-mind` words it.

One fixed order decides who goes first on a device (`pai_msgs::rank`):

| Rank | Who | `from` | Claim sent |
|---|---|---|---|
| 1 | a stop and safety | (its own path) | |
| 2 | a person's own app, once it asks here | `app` | `conversation` |
| 3 | turning to someone | `attention` | `conversation` |
| 4 | speaking | `talk` | `conversation` |
| 5 | the brain's own acts, a skill it runs, an agent's work, and a program on a paired computer | `thought`, `skill`, `agent`, `computer` | `skill` |
| 6 | breathing, the feeling's light and a big feeling's gesture | `expression` | `idle` |

The parts cap what `pai-act` may claim at `conversation`. A stop keeps its own
straight way to the motors, through `gate/hold`. The app's light, a paired
computer's moves and lights and a skill's go straight to the parts today; they
come here as each caller moves (contract 0.194), and nothing refuses them there
before that.

- **An act goes under its asker's own name** (`args.source`: `skill:<name>` or
  `control:<client>`, and a program on the developer's bridge any name that isn't the lamp's own; the app's is
  `cloud`), said by the program and checked
  against who calls, never by a model. The ring keeps one light for each name, so
  a skill's light and the lamp's own don't end each other. A light may carry its
  32 `pixels`, and a skill's or a computer's move may be `drawn`.
  Its light holds as long as it says, up to a claim's 30 s, and asked again under
  the same id it is renewed, or changed, with nothing cut (the ask's `id` stays, the
  call's own id is a new one each time: the service answers a call id it knows from
  what it said before, and asks nobody); the asker ends it with a
  `withdraw`. `off` keeps the `level` it says.
- **`body/move` says who asks** (`from`).
- **A computer's newer move takes the place of its last,** and never another
  computer's: that one is passed over as `busy`. Its next line or clip takes
  nobody's place: it waits for the last one's end, and each is told its own.

- **One turn per device:** the head, the voice and the skills. A request that ranks before the turn holding its
  device is sent at once, under its higher claim, and the part cuts the one
  before, as it does today. One that doesn't is passed over as `busy`, unless
  a person asked for it, or it is the lamp's own remark or a move of the thinking's: these
  wait behind that, each in one place, and a newer one takes the older's (`withdrawn`). The
  thinking's move also waits while a skill that moves the head is under way, between two of its moves too.
- **The ring is kept by the act a person asked for** (a dance, a light show), from its first light until it is over or
  gives its light back. A light marked in the lamp's words, an idea of the thinking's, and one asked for in the act's own line or
  an older one are passed over as `busy`: each would take the one place the ring has for `pai-act`'s light. So is the light for a call
  the act already answers: a call's light says its line (`args.line`, [0.279](contract/0.279.md), and since [0.344](contract/0.344.md) which sign of its name it answers), as attention's turn does. The light for a newer
  call goes, under a name of its own at the ring, and the act's light is there again after it.
- **The developer kit's bridge** (`pai-bridge`) asks `act/ask` too, and `pai-act` takes from it the
  volume's, timers' and reminders' changes and `light {to}` as an app's own, for nobody by name. In a program's own
  name (`from: computer`) it takes a light, a move the program drew, and a gesture, which is the library's act of
  that name, for its moves alone (`args.moves_alone`, [0.347](contract/0.347.md)), as the ring is the
  program's own to light: `body/gesture` tells it `began` with its first move and `over` once it is done, or
  `dropped` with why, once each, also when `act/now` has it no longer and no end was said, as when `pai-act`
  went away (`sdk/bridge/src/gestures.rs`). Nothing else (`not_allowed`): a laptop's program gains no talk, skill or other call by it. The light is what the bridge
  makes of the seven light functions of `actions/call`, which programs already out call by name.
- **An ask that answers a person comes by `act/ask`** (private; `pai-mind`,
  person keeps, `pai-control` for a computer or an agent, `pai-tasks` for an agent, `pai-cloud` for the app, and
  `pai-voice`, `pai-control` and `pai-bridge` for a volume, a light, a timer or a reminder a person changes another way), with an `act/request` as its body, and is answered: `given` once its
  part took it, with the part's `next` and `result` as they came; `waits`, with
  the act it is `behind`; or `refused` with `why`, always a code: the
  part's own, or for a call that failed `not_there`, `no_answer`,
  `not_allowed` or `busy`, else `refused`. How it ended is on
  `act/progress` under the same id. `kind: call` is a setting
  or a function by its name (`what` its name, `args` its arguments). A talk, a note
  and a marked act don't come this way (`not_carried`). Each part has its own
  thread, so a talk being worded holds up no move the talker asks meanwhile.
- **The talker asks every act here** that a person asks it for: a move, a skill, a
  setting, a task. Its `asked_by` is their line. The parts take none from it.
- **A skill a person asks for waits for no other**: `pai-skills` runs several at
  once, and refuses only one that is under way (`under_way`).
- **What a person asked for goes before the lamp's own**: a request with
  `asked_by`, or a talk with `answers`, once its line is called. It cuts the
  lamp's own move or run, and none of the lamp's own cuts it; only turning to a
  call by name, a person's app or a stop does. It is sent as `person`, with its
  cause, or the line itself when it names none, which is how each part knows it
  (a light keeps its asker's claim, so it never hides a light the person set
  since). The voice can't cut a talk yet, so an answer waits the lamp's remark
  out.
- **What the stream says a person asked for waits for that line's verdict**, as
  a talk that answers it does: the stream hears the whole room. Called, the act
  goes as the person's; not called, or never judged, it is the lamp's own idea.
- **While the body looks to someone who called** (`body/now`'s `reflex`), or a move
  plays that didn't come through here (its `other`: the voice's nod, an app's), the
  head isn't free: what a person asks waits for that to end, and a move of the
  thinking's behind it. So does the gesture of a skill nobody asked for, behind a look alone: a move that came another
  way may be long, and the gesture would come after its words. And so, behind a look alone too, does a gesture that is
  the whole answer ("Hey Lamp, just nod"): it is marked in no words, as there are none. And so does a move of a
  computer's program (`from: computer`), with nothing else before it
  ([below](#a-programs-move-beside-a-look)).
  A move of an act a person asked for, or that is marked in the lamp's answer, waits too when the look begins after the act had
  its turn (`waits` on `act/turns`), and goes as the look ends. An act of the lamp's own ends there, `busy`.
- **An answer the voice gives a person has the voice** for as long as
  `voice/now` names its line (contract 0.120): from when it is settled that the
  line was said to the lamp, before its answer is asked, so nothing comes between
  the two. It is told, never asked. Meanwhile
  an answer the stream asks for waits, and so does the lamp's own remark.
  `act/now` shows it under the line's id. A voice that is gone answers nobody.
- **A talk whose words its asker writes comes in pieces** (contract 0.160), each a
  `talk` with `piece` on `act/ask`, as it is written. The first is the talk's own
  ask: it takes the voice's turn, by the same holds and the same rank as any other
  act, and `pai-voice` tells how the talk went under its id. The later ones take
  no turn: each goes on to `voice/say` as it came, or waits behind a first one
  that waits. After the talk's end, a stop, or a first one passed over, each is
  refused `cut`: stop writing. A `withdraw` of the first one's id stops the talk for as long as the voice has it, though
  its turn here ran out meanwhile (a turn is held for ten seconds after the last words came, and a story is longer): so the mind makes room, at the end
  of a sentence, for what a person asked to be told that waits here, and asks the rest after it (contract 0.275). A piece the
  voice doesn't answer for in time is given up, and the whole talk is taken back from
  the voice with it: it may have the piece, and would wait for the rest. A first piece
  it had after all is `taken_back`, and the voice tells its end. One it does not give back is `no_answer`.
- **The lamp's own remark waits for the voice** (`waits`), behind everything a
  person asked for: it finishes its sentence, then says what it noticed. One
  waits. A newer one is what the lamp would say now, so it takes the older one's
  place, which is told `withdrawn`. A hold there as its turn comes passes it over,
  told with its code, so the mind knows it wasn't said and may ask again. A stop
  ends it. What somebody asked to be told once something has happened (`args.asked`, contract
  [0.433](contract/0.433.md)) is no remark: it waits its turn among the skills' lines, and no newer remark takes its place.
  The same wish asked for again, as after the thinking began anew, takes the older ask's place.
- **Each move says which one it takes the place of** (`body/move`'s `instead`):
  the last one sent whose end isn't told yet, else the one `body/now` says
  plays, else null for none. When the body refuses the last one sent for another
  ask's move, that move, its outcome's `by_ask`, still has the head: a look may
  wait there for the lamp to stand up, which `body/now` doesn't say. The body
  checks that against what really plays and weighs no rank. Attention's turn to a
  caller says it too: by its claim alone the body kept a program's gesture asked
  at a talk's level, or a person's dance, and dropped the look (the laptop team
  on #12831, 8061082778). An app's own move says nothing of it, nor does a move
  asked while one plays that a sender asked of the body itself, a call included
  (`body/now`'s `other`): their claims rank the two.
- **A person's newer move takes the older one's place at once** (0.161), as
  people change their minds: it cuts the move that plays, and what still waited
  of the older line is told `withdrawn`. Newer is the line that ended later
  (`call/verdict`'s `ended_us`), whichever ask comes first, so a move the
  thinking asks for late, in the older line, is `withdrawn` too. With either end
  not known it waits. A skill's step or an agent's counts by the line its run
  was asked in: "sit down" during a dance ends the dance, and a dance still
  running waits for the nod asked for since and takes nothing back.
- **Moves of one line wait their turn** (`waits`), and so does an answer behind
  another. They go in the order they came, each when its device is free, and
  before the lamp's own next idea. No `gate/hold` holds it (contract 0.9), nor a
  computer that has the head: only a stop ends it, or a newer line. Moves asked
  for under one `cause` are one
  plan, so one that fails or is cut ends those after it. This
  is the first step of "One turn-giver, and it queues" in
  `brain-v3-contract.md`.
- **A step's later moves** (the same `cause`, the same rank), and the next act of work the
  lamp began by itself (the same `task`), follow in order:
  each goes once the one before ended `did`. One that ended `cut`, `dropped`
  or `failed` passes over what waited, and so does a higher rank taking the
  head.
- **The same id again renews** its turn and its claim, and a light is asked
  again under that id, so the ring keeps one ask and cuts nothing: a reflex
  keeping its light or its look while its reason holds.
- **The light** takes every request, since the ring keeps the newest of each
  asker by claim. Every light goes to the ring as `pai-act`, but one marked in the lamp's words, which goes as
  `pai-act-said`, so that no idea of the thinking's takes its place, and the mood's (`from:
  expression`): that is `expression-<cause>`, so a feeling renewed twice a second
  ends no light the stream asked. `dim` and `lift` never go from it, a stop leaves
  it, and a feeling's end is told to nobody (`cause: feeling`). Its `args` may carry
  `pattern` and `fade_ms`, as
  `light/request` takes them, and `lasts_ms` for the claim's length, at most
  10 s. A skill's may say `owed: true`: the sign that the lamp keeps watch, a
  warning's light, or that of news a person waits for (`pai_msgs::ActFor::Owed`).
  No hold and no stop puts it out, and its asker takes it back.
- **While somebody is in need** (`signals.in_need_us`, contract 0.339), or no `world/state` of the last 3 s says whether anybody is, nothing goes that nobody asked for (`turns::unasked`): a move of
  its own, a greeting, a skill's words or light, the words and moves of a computer's program. It is refused `held`, and why stays on the lamp. What the thinking has to say goes to `pai-mind`, which lets a danger alone be said. Answers and what is marked in them (an act with all its pieces), what a
  person asked for or set for a time, the light that is owed, a program's light and warnings go on.
- **While a paired computer holds the head** (`body/lease` says `held`, or
  `suspended` while someone talks to the lamp: the computer ranks above
  speaking), every
  move of the lamp's own minds is passed over as `leased`, turning to someone
  too. What a person asks for goes, as their app's does, and so does a stop, on
  its own path.
- **Turning to someone takes the head** (rank 3, the PM's 14:50 on #12464).
  `pai-attention` asks for its turn on `act/request` (`from: attention`,
  `kind: body`, `what: look`, `args.why`: `called`, `arrived` or `speaking`,
  `args.lasts_ms`: how long the turn holds), every turn under the one cause
  `attention`, so a turn to a second person follows the first's as a step's
  later move does. One with any other `why`, or none,
  is passed over as `not_a_turn`: someone simply sitting there (`facing`) is
  no turn, so a nod while a person talks still goes.
  - It is granted as any higher rank is. A move of the brain's (5) or a
    reflex's (6) under way is cut: `body/move` has no cancel, so the look is
    asked at attention's claim (`conversation`), and the body's stronger claim
    ends the move playing and turns to the face. What waited behind that move
    in its step is passed over as `busy`.
  - A turn for a call that what plays already answers is `busy`: the call's line
    (`args.line`) is the one the act was asked in, or ended before it (0.205).
    Somebody who calls from out of view is found once their dance has begun, and
    the turn would cut it. A look for a newer call waits behind what the person asked for.
    A look on hearing the line (`heard`) or recognizing the call (`called`) also
    waits behind a library act the talker marks in its reply. Such an act has
    no `asked_by`. A nod on the body can still give way to the look.
    Only the newest look waits. A stop or wait still ends the act itself and clears a pending
    look, so the end of the act names the interruption that actually stopped it.
  - Through the turn, a move of the thinking's waits, a skill's gesture follows it (`follows`: its run
    answers what was just said, and its words begin within that look), so does a program's move, and any other own idea is
    `busy`. It is a turn's length, not a rate.
  - <a id="a-programs-move-beside-a-look"></a>**A program's move waits for that one look** (`follows`): somebody comes back,
    the lamp turns to them, and "Hello nod" nods as the look ends. It was lost as `busy`. Whatever else comes for the head
    meanwhile lets it go (`busy`): another look, what a person asks for, their app's move, an answer's or a skill's gesture, a
    move that came another way. The same program's newer move takes its place (`withdrawn`), another program's is `busy`.
    A look that doesn't end done ends it too (`before_ended`), as does a look the body never began (`busy`).
  - A person's app (2) goes over it, and a paired computer's lease keeps the
    head from it.
- **A move, a light or a feeling marked in the lamp's words waits for its phrase** (the
  PM's 22:46 on #12464, point 2). The talker asks it with `when: {of, mark}`,
  and it goes as the voice begins that phrase (`voice/phrase`, from
  `pai-voice.service` as root alone; `phrases.rs`):
  - a move goes 200 ms before its phrase sounds, or at once if that is told
    later: the head and the base take about that long to start (the test lamp,
    23 Dec; the shoulder about 360 ms, so it still starts a little after). A
    light goes as the phrase sounds, and so does a feeling ([0.517](contract/0.517.md));
  - it waits (`waits`) without holding its device, and its turn and the holds
    are weighed as it goes, at the talker's rank (4);
  - the first one, when `pai-attention` is still turning the head to who spoke, waits that turn out (`follows`, until
    2 s after the body began it), and so while the body looks to them by itself, or a move plays that came another way:
    a laugh, a shy look or a dance stands on the first words. The answer's next one takes its place there
    (`withdrawn`), and a speech that is cut takes it along (`speech_over`). Behind a move that came another way,
    which may be long, so does a speech said to its end;
  - while the same speech's mark before it still plays, it waits for that one to end (`follows`): a living
    thing finishes its nod, then tilts its head. One place: the next mark takes it (`withdrawn`). Once the words are all
    said and it still waits, it goes after the one that plays: it is the last the words said the body does ("Ooh, party
    lights! [light_show] Here they come!"), and an act of the library outlasts a short answer (#13315). An act asked for with the tool
    is never cut by a mark, and one that waits goes before the next mark (`busy`);
  - once its speech is over with its phrase never begun, it is
    `speech_over`. A talk given up before its first word (`expired`, `cancelled`) has no phrase, so the
    voice tells no end of one: its ask's `act/progress` is that end, unless a newer talk answers the same line. A phrase begun before the end keeps its move, so a mark at
    the very end plays, after one before it that still does; a speech that is `cut` keeps none. One asked after that
    end waits: it is for another answer to the same line, which the talker
    writes after a cut. Asked more than
    0.5 s after its phrase began, it is `phrase_passed`; the two topics keep no
    order, so one asked just after still goes. With nothing more said of its
    speech for 60 s it is `no_speech`, and past 64 waiting it is `too_many`.
- **A talk's `args`** go to the talker as they came, in `mind/moment`'s
  `talk.args`: the package the stream hands over with what to say. Its step's
  work for the agent (`args.task`) goes as `talk.task` (0.109): the talker asks
  first, and nothing starts without a person's yes.
  When the talk is passed over, the talker never sees them, so `pai-act` asks
  its `moves` and its `light` (at `level`) itself, as the step's own acts:
  `<talk>-m1`, `-m2`, … and `<talk>-light`. Each has its own turn and its own
  holds, so a muted lamp still nods, and after a stop nothing plays. A talk
  asked again leaves none.
- **A turn holds** until its act's `act/progress`, its refusal, or its
  claim's length: 20 s for a move (`MOVE_HOLDS_US`), so v1's longest moves
  (`scanning` 11.3 s) play whole even from a fold, which stands first, and
  10 s for the rest (`HOLDS_US`). `args.lasts_ms` shortens it, never past that;
  a move's counts from when the body plays it (`body/now`), as a folded lamp stands up first.
- **An act no part will tell the end of ends here** (contract 0.115), so the
  mind that asked is told: one end on `act/progress` under the act's id.
  - Passed over: `dropped`, with the `why` of `act/turns`. A `seen` one was
    asked before, so it ends as its part says. A `note` has none: no actor
    plays it.
  - A talk, by `voice` as `talk`. Left unsaid by the talker: `dropped`, with
    its `why` (`late`, `superseded`, `voice`), or `not_said` when it names
    none. Said: once the voice has ended every `voice/say` ask that carried
    its words (`mind/decision`'s `says`; the talker's answer names the first,
    `say`). `did` when each was, else as the first that wasn't, so one cut by
    a stop is `cut`, by the `person`, and one whose rest was dropped is `cut`
    too. It ends by its own asks alone: how another talk went says nothing of
    it. An ask no voice has (`act/holds/<part>`) and whose end wasn't told is
    `not_known`: the talk is `failed`, or `cut` when words before it were said.
    A talker that hasn't the talk any more and told no decision names no more
    asks, so it ends as its first words do. One the talker gave no answer for
    may still be said: it ends as `mind/decision`, which names it as its cause,
    and the voice tell.
  - An ask no part has once its time for an answer is over, and whose end wasn't told: `dropped`,
    `no_answer`, `not_there`, `not_allowed` or `busy` (0.336). One a part has is taken, though its yes
    never came. One the voice says no to, the voice ends.
  - A light asked for that nobody has when its claim is over: `dropped`, `no_answer`.
  - What the last `pai-act` left open, by the `act/now` it kept: `not_known`, what waited
    `dropped`, a talk or an act under way `failed`.
  - A light that could not be sent: `failed`, `not_sent`.
  - Not a move the body took: a body that is stopped ends its moves itself, and one that died leaves
    them on its list, where the next one ends them as it starts: `failed`, `not_known`. So do the other parts.
  - Work that never reached `pai-tasks`' run: `dropped`, `run`, with its code. Work that did, it tells.
  - What `pai-skills` and `pai-body` take or refuse, they tell:
    a move refused at the body's door ends as `dropped`, with the reply's why.
- **When `pai-act` itself is gone** (it died, or hangs), its `act/now` runs out after 3 s. `pai-body` then ends
  the move under way. `pai-speak` says what has come of a talk to its end, and then the talk is over: `stopped`, why
  `act_gone`, with how much was heard. The rest comes by `pai-act`, so nobody could bring it, and the lamp would think on
  without an end. A talk whose last words have come ends as always, and a person's stop ends any, as `pai-gate` asks it of
  the voice itself. Half a sentence isn't said.
- **What holds its loop** for 50 ms or more is a line in `/run/pai-acts/stalls-act.log`, with what the lamp did
  then (`pai_ipc::stalls`). A line of its own log never does: the journal takes it or it is dropped and counted
  (`pai_ipc::log_relay`).
- **A person's stop** (on `act/request` since contract 0.151, from `pai-gate.service` alone, each `id`
  once, read before any other request): every turn ends, as every part
  ends what it has under way. A step's later moves, the talks still waiting
  for a verdict and the moves waiting for their phrase go no further, each
  told `passed` as `held` (the gate holds `all` after a stop), and no request made before the stop gets a
  turn after it, a person's own app's included. **What a person asked for in a line that ended no
  earlier than the stop's `said_us` stays,** under way or waiting (contract 0.122): a stop the model
  judges comes about a second after its words. `pai-act` has each line's end from `call/verdict`
  (`ended_us`), and sends it on as `said_us` to `body/move` and `skills/run`, which go by it too.
  A line of the lamp's own, as when a reminder comes due, was heard by nobody: a stop asked for in it
  says when it ended, so the answer in that line stays. A talk that a stop ends here is taken back
  from `pai-speak` as well, which counts an ask from when it got it and may still have it open.
  An act whose line's end isn't known ends with every stop, as before, and so does the lamp's
  own move begun between the words and the stop: it says no such time, and the body ends it. So a talk waiting for its
  verdict is never said after "stop". The lights its turns asked whose claims
  still hold are given back as `settle` gives one back (the claim asked again,
  already lapsed), so none stays up for its 10 s; a person's own light, the
  app's, a computer's and the mood's are other askers' claims, and a stop
  leaves them.
- **A `timer`** of a step is passed over (`not_ours`): it rings for a person, so the talk sets it, by the call `set_timer`,
  as they ask for it. Until 27 December a step's own was set after a second, unless a line had been called in the last
  15 s or one with its label still ran; each of the three only guessed whose it was.
- **A `call`** is a setting by its name, and goes to the part that serves it
  (`pai_msgs::Actor::of_ask`): a light to `pai-light` on `light/call`, a
  timer or a reminder to `pai-schedule` on `schedule/call`, the volume to `pai-voice` on `volume/call`.
  A name nobody has is refused here as `unknown_function`, with `error` in words. `remember_face` and `forget_face` go to `pai-eyes` on
  `eyes/who`, the forget by memory's id of who said the line (contract 0.202); so does `keep_photo_face`, for the face
  they asked about (0.268). `turn_skills {skills, to?}`, a skill turned off, on or off until tomorrow, or only asked
  about, goes to `pai-skills` on `skills/turn` ([contract 0.296](contract/0.296.md)). `set_setting {name, value}` goes to the program
  that keeps that setting ([contract 0.167](contract/0.167.md)): the volume to `pai-voice` on `volume/call`, the
  reports to `pai-cloud` on `reports/request`, being looked at, the
  language and the voice to `pai-setup settings` on `voice/set`, and where work goes to `pai-tasks` on
  `tasks/remote_default`. A language or a voice that wasn't changed is answered with what it still
  is, from `setup/language` and `setup/voice` (contract 0.226). That one read stays straight: it is the answer to its own
  change, asked when setup's reply was lost, and by a world that is gone or late a change that was made would be told as failed. The language
  it speaks in with no mind there is held beside `me` of the world for one build (`pai_ipc::world_parts`), and the journal says
  whether the two ways are the same. It
  takes no turn.
  The part's answer is the asker's.
- **A note goes to memory at once** (`memory/note`, asked of `pai-memory`
  alone), once by its id. It moves nothing and says nothing aloud, so it waits
  for no turn and no verdict, and no stop or hold keeps it off its page. One
  memory doesn't keep (`full`, `none`, `failed`) is in the journal by its code.
- **What the lamp feels goes to `pai-expression` at once** (kind `feel`, `expression/feel`, contract 0.175;
  [mood.md](mood.md)), once by its id, and what it says its words with as they begin. It moves nothing itself, so like a note it takes no turn, and no stop
  or hold keeps it back. What shows of it, a light or a move, Expression asks for by itself, and goes by them.
  One it doesn't take, or not yet (`too_soon`), is in the journal by its code.
- **An intention:** an `intention` stays in the stream (`not_ours`).

## Work for the agent

Work and skills are asked for on `tasks/request`, by the talk, and a skill by the thinking too
([0.217](contract/0.217.md)). `pai-act` starts neither: a `task` here is a stop or a sign-in, and any
other is refused by the contract. What was started is on `tasks/progress`, which lets its own acts
through. A stop takes no turn (`act/src/tasks.rs`).

- **A stop**, when a person asks, is a `task` with `args.stop`: the work's number, or `true` for the
  only one going. `tasks/tasks_now` says what is going, `tasks/get_task` what each is, then
  `tasks/stop`. Given, `result: {stop, asked_by, work}`. With several going and none named, or a number that
  isn't going, it is refused `which` with `result: {going: [{task, asked_by, work}]}`, and nothing is stopped.
  `asked_by` is `them`, or `somebody` with no `work`: its words are for who asked for it
  (`args.person`, memory's id, kept by `pai-tasks`; [0.185](contract/0.185.md)).
  Its end is told by `pai-act`, `what: stop`: `failed`, `unconfirmed` when it was sent and isn't
  known to have stopped anything.
- An answer that can't say whether a change was made is asked again, whole, under a new call id.
- A person's stop ends the lamp's own acts, a skill on the robot, and the work whose act it cut. Other work with an
  agent goes on, until somebody asks for that work to stop. "Stop that", not said over the lamp's words, may ask it
  ([call.md](call.md), "By the words").

## What holds

Only safety and privacy, never a pace:

- An unheard or stale `gate/hold` holds every act of the lamp's own, and an
  unheard or stale `gate/may_say` every talk. A `gate/hold` holds its scope.
- A talk goes as `gate/may_say` lets it (0.367): none while the lamp is muted
  or its slide closed, and on one put to sleep only what a person set to sound
  at its time (`rings`). The world's mute and slide (`world/state`) hold the
  lamp's own speech.
- A talk that answers a line waits for `pai-mind`'s verdict on that line,
  which comes just after the stream's step, and goes only if the line was for
  the lamp. A stop heard in the sound alone has no verdict yet: "Hey Lamp"
  itself can sound like one, so the talk waits for the words'. With no
  verdict within 8 s it's passed over.
- **Attention's turn to who called, or is heard, waits for a hold to lift** (`held`,
  `world_holds`). Who calls within the three seconds after a stop
  (`GateStop::HOLDS`) is told `waits`, and is turned to as the hold lifts. The body keeps still by the same `gate/hold`. A newer
  one takes the older one's place, a stop ends it, and with no lift within 8 s it's
  passed over. A turn to someone who came, or newly speaks, doesn't wait.
- A person's own app (`from: app`) and a paired computer (`from: computer`) are
  never held by the lamp's own holds, nor by the lease: which computer has the head
  is `pai-control`'s to know, and it asks for no other.

## The stream's words

The stream writes the parts' words in its own vocabulary, and `pai-act` turns
them into the parts' names. That is translation, not meaning:

- **body:** the body's own words and no other (`BodyMoveRequest::is_own`): `glance`, `look` or `turn away` at
  the head of `what` ("glance at the door" is `glance`), or one of the body's own names, with spaces or not
  ("look down"): how the lamp stands and sits, and where it looks. `look` is `look_at_face`, a `glance` goes
  `look_left` then `look_right` at level 1, the small look, and `turn away` is `look_down`. `look` goes toward
  the person, so another aim after it ("look away") is passed over as `unknown_move`, and so is every name
  that isn't the body's ([0.357](contract/0.357.md)). Any other move is asked for as the `act` of its name in
  the library: by the thinking, whichever kind it wrote, and for a move left from a talk nobody could hear.
  `args.level` from 1 to 5 goes with a look as `body/move`'s `level`. `shift`
  (contract 0.148) is another way of sitting at rest, the body's choice.
  A `stand` may say how high, `args.share`, 1 to 100 percent of the lamp's own height (contract 0.213):
  it is kept on `body/stand_asked`, and the `stand` is `did` once the lamp is there, up or down. One the body
  refuses leaves the height as it was. The height a person asked for is theirs until they ask for
  another (contract 0.222): the lamp's own `stand`, its minds' and an agent's, may be lower, and one over it is
  refused, `person_asked_lower`. So after "sit down" the lamp doesn't come up by itself. A `stand` with no height is
  at theirs, or at the lamp's own when nobody asked for one. A person's is one that names the line, the touch or the
  app's ask it came from, whoever carries it but an agent. It is kept beside the height, as `person`, so
  that `body/posture` tells a person's as theirs and not the lamp's own. A fold and sleep leave it, and a restart of
  `pai-act` too. A power-up ends it.
  A `pose` (`args.name`, `reading`, with `toward` and `lasts_ms`; contract 0.213) takes no turn and moves are
  made over it: `poses.rs` says it to the body on `body/request` each second, until its time is over, its asker
  takes it back, a stop, or another's pose. The same id again renews it.
- **light:** `warm` (level 3, or the person's own level when that is higher), `dim` (two levels down) and `lift`
  (one up) from the light there now: the one last asked while its claim holds, else the person's own (`light/state`). With that one off, a `dim` asks nothing (`empty`).
  Until 24 Dec they went from the one last asked, or 3, so on a lamp resting at 1 a `dim` was brighter. A light marked in
  the lamp's words holds 25 s (`SAID_LIGHT_US`), not 10: the ring's speaking face covers it until the words end.
  `settle` (given back with no id, ending the light it gives back; its own end, `did`, is `pai-act`'s to tell),
  `off`, or one of the ring's ten colours at `args.level`.

## The day's record

For the lamp's own record (contract 0.124, `act/src/record.rs`): `turn`, what became of each ask;
`did`, every `act/progress`, whoever asked; `said`, each line of `voice/line`, with its words only
when no model's answer has them; `light`, each change of `light/show`; `verdict` and `stop`, each `call/verdict` and each stop. It reads those two topics
for this alone, and `pai-memory` keeps the rows for a day. It acts as well without them.

## `policy/decisions`, until 10 January 2027

The rc12 SDK's apps read `policy/decisions`, which `pai-choice` wrote. Until 10
January 2027, `pai-act` writes it in its whole shape (contract 0.81, the PM's
18:23 on #12464): one `ImpulseDecision` for each turn it tells on `act/turns`,
never one for a heard line.

- given is `go`, `to` `mind` for a talk and `skill` for the rest, with
  `deadline_ms` the claim's length; `follows` and `waits` are `wait`; passed
  is `dropped`, its `why` the turn's code;
- `impulse` is the request's id, so no words go in it; `about` `impulse`,
  `choice` the verdict, `probability` 1 for a go and 0 otherwise, `answers`
  empty, `by` `rule`, `took_ms` 0, `shadow` false;
- `opening` is the world view's, read from `world/state`'s facts as
  `pai-choice` read it (`opening::from_world`). It is kept for the record and
  decides nothing. With no fresh world view, no record is written, never a
  made-up opening.

## `act/turns`

`{id, cause, asked_by, of, from, kind, turn, why, at_us}`, one per request: `given`,
`follows`, `waits`, or `passed` with its code (`busy`, `before_ended`,
`not_a_turn`, `leased`, `held`, `shut`, `world_holds`, `quiet_night`, `unknown_move`, `empty`, `seen`, `already_set`,
`not_ours`, `not_carried`, `speech_over`, `phrase_passed`, `no_speech`,
`too_many`, `withdrawn`, `over`, `stopped`, `unknown_work`, `not_theirs`, `unknown_act`). A step's later move that waited is told too when
it goes no further: `before_ended` when the move before it ended `cut`,
`dropped` or `failed`, `busy` when a higher rank took the head, or the hold's
own code. Ids and codes only, never words, so it may leave the lamp. A
line not for the lamp is said `held` there, and the journal keeps the exact
reason (`ActTurn::check`). The Stream screen and the live
watch read it, and `pai-world`, to tell an act and not its pieces, and who asked for it
(`asked_by`, contract 0.429). `of` is what an act belongs to: the line it answers or was asked in, or the speech
whose words it goes with, so that who hides a line hides what the lamp does for it (contract 0.443).

## With no mind

`pai-mind` tells whoever called the lamp why it has no answer. While it is gone, or starting, `pai-act` does
(`alone.rs`): no program publishes `mind/decision` then, which the bus itself says, so no time is waited for.
The bus still lists a mind that went for up to 3 s. So a line also counts as left when another mind (another `boot`)
is there than when it came, or than when its answer was begun: a new one is never given what was said before it. If the
new one comes to that line all the same, its answer is refused (`answered`), so that nobody is answered twice. Once
`pai-act`'s own line has ended and wasn't heard whole, a late answer is taken again.

- **Whom it answers:** the newest line, if `call/verdict` said it was for the lamp before the mind went,
  a hand or a paired computer opened it, or the lamp heard its name in it. A sure sound may come anywhere
  in the line (`NameHeard::opens` through the line's end). It counts when the words show an address or
  the reader missed the name. An ordinary mention such as “the lamp” still needs the mind's verdict.
  A second reading can change that distinction until a verdict settles it.
- **What it says:** one of the lamp's lines ([hear-and-speak.md](hear-and-speak.md#when-there-is-no-answer)), as a
  `talk` that answers the line, once. Words of self-harm (`harm`) get the line with a place to turn, whoever they were
  said to. If that wasn't heard whole it is said once more.
- **An answer the mind left half written** is ended first (`hush`): its writer can't, and the voice would wait for it.
- **Not** after a person's stop, except for words of self-harm; not for a line older than 30 s, the longest any ask may
  stand; and not while `pai-voice` runs, which tells it itself: it alone
  says `voice/care`.

A mind that runs and hangs is still there by this, and then nobody answers: not covered yet.

**A timer or a reminder that is due** is told all the same (`rung.rs`): it is a promise, and its plain words need no
model. `pai-act` reads `schedule/due` too. While the bus names no program that writes
`mind/decision`, and one did since `pai-act` began, the mind is gone (`mind/state` doesn't tell: it is the thinking's,
which goes on). Then it says what `pai-mind` says without a model (`pai_msgs::ring_words`: "Your timer is done. rice"), in
the lamp's language and by the same turn and the same gate as the mind's own ask, so on a sleeping lamp too (`rings`).
The sound before the words (contract [0.468](contract/0.468.md)) is the mind's alone, so there is none. Heard to its
end, or stopped by a person, it acknowledges it to `pai-schedule`, which then names the next. Otherwise it is asked
for again with the schedule's next word.

- **Told once:** its asks begin as the mind's for the same delivery do (`ScheduleDue::asks_begin`). So it waits for one the
  mind asked before it went, and a mind that comes back finds this one, or its end, and doesn't tell it again.
- **How the plain words begin** is kept as sound. If the voice couldn't make the rest without the internet, they aren't
  begun again before it is back.
- **Not** a reminder that sounded during a call, whose words wait for the talk (`rang` on `schedule/due`, contract
  [0.511](contract/0.511.md)). It stays due until a mind is back. A timer is over with its sound.
- **Not** what only a mind can do: what the lamp was to do itself at that time (`yours`), and a skill's news. They wait.
- **Not** before `pai-act` has seen a mind, as at the lamp's start: nobody is gone then. A mind that never comes up at all
  isn't covered yet, nor one that was gone already as `pai-act` began.

## A lamp nobody can think for

The stream chooses when the lamp stands and folds (`stand`, `fold`, contract 0.119). While it
can't, nobody would ever ask a standing lamp down. So `pai-act` asks `fold` in its place
(`fold.rs`), when all of these hold:

- **The mind can't think:** `world/state`'s `signals.mind` says so, with why (contract 0.152); `pai-world` says `gone`
  there once the mind has said nothing for 3 s. With no `mind` there it isn't known yet, and nothing is asked.
  Its last ask left unanswered (`unanswered`) isn't that: the stream goes on asking and chooses with the next answer. With a
  model that stays away while the network is there, the lamp stands until the stream is `asleep`, or the body folds it.
- **Nobody is there:** `world/state`'s own word: `here.someone` is false, and nobody is heard talking
  (`opening::from_world` reads `Away`). With the camera shut there is no `here`: nobody knows, and the lamp stays as it is, in
  front of whoever shut it. Its `here` is sight and hearing together (contract 0.324). While no fresh one is
  there nobody knows, and nothing is asked: the eyes alone would miss somebody who only speaks. `pai-world`
  is started again every 2 s for as long as it takes; should it never stay up, the lamp stands until the body
  folds it for a warm arm ([body.md](body.md)). With someone there the lamp stays as it is.
- **The lamp stands**, by `world/state`'s `self.posture`, nothing plays or waits on the head, and nothing holds it.
- **No person had it stand:** if the last `stand`, still why it stands, has an `asked_by`,
  it stays up until the stream is back or a person asks it down.

This is a rule, and it holds only while no model can choose. It asks once for each time the lamp
stood up, as the lamp's own (`from: expression`, the lowest rank), so anything a person asks goes
before it. Once something else has had or held the head since (another's move, a stop's hold), it
asks again, so a fold that was dropped isn't lost. The ask's `cause` is `nobody-can-choose-` and why:
that `why`. So its turn and its end on `act/progress` both say what it was for.

`act/now`'s `posture` keeps the last `stand` or `fold` that was done, with the line a person asked
it in, if one did. One that ends on `act/progress` under an ask that isn't `pai-act`'s is taken as
asked in the line that is its `cause`. It is forgotten once `world/state`'s `self.posture` shows the lamp the other way (so not
while `pai-world` is gone, but with its next word); an arm that settles a
little lower, which that says as `folding` and then `standing`, is no other way. It is
lost when `pai-act` starts again.

While that is a `fold` a person asked for, a move of the lamp's own doesn't stand it up again, drawn or by name: a
nod marked in its words, an act or a look it thinks of itself, a feeling's move, an agent's in work nobody asked for.
The body isn't asked. The move ends `dropped`, why `person_asked_lower`, and an act ends with it, so whoever asked
knows. What a person asks for goes, in a line, a touch, the app, their skill or their computer, and stands the lamp as
before. So does a `stand` its minds choose, who are told whose the fold was. Attention's look at whoever speaks stays
down too: it comes at the first sound, before anybody knows for whom the words are. A call that is settled as one lifts
the lamp all the same, by the body itself (contract 0.376). Nothing here goes by a time: it is over when the lamp is up.
