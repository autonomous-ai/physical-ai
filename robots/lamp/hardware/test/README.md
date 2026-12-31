# Lamp hardware test (bench and qualification)

The hardware side's bench scripts for production testing
([#1700](https://github.com/autonomous-ai/lampOS/issues/1700)), ported to V2
lamps one at a time ([#1764](https://github.com/autonomous-ai/lampOS/issues/1764),
item 3). How the hardware side works, and the stress tests these serve, are in
[lampOS/docs/hardware-process.md](../../../../lampOS/docs/hardware-process.md).
Every limit here is a proposal until the hardware lead approves it.

## `tools/burn-in.sh`: memory, storage and board heat

```bash
sudo ./burn-in.sh            # full run: RAM, 256 MB SD check, 10-minute heat soak
sudo ./burn-in.sh --quick    # spot check: 512 MB RAM, 64 MB SD, 60 s soak
sudo ./burn-in.sh --io-mbps 2 --io-mb 128   # gentler on the SD card
```

Needs root and `memtester`; `stress` is used when installed, otherwise shell
busy loops. Results go to `/var/lib/autonomous/burn-in.{log,json}`.

| Stage | What runs | Pass |
|---|---|---|
| Memory | `memtester` over the free RAM, less 1 GB | no mismatch |
| Storage | ext4 state, then a write and read-back in 1 MB chunks, at most 4 MB/s, each chunk synced, lowest I/O priority, read with the cache bypassed | clean filesystem, checksums match |
| Board heat | every core loaded for 10 minutes | hottest zone under 85 °C for the whole run |

**Thermal guard.** For the whole run, memtester included, the hottest thermal
zone is read every second. At 85 °C the load (memtester, the soak) is paused,
and resumed at 80 °C. At 88 °C the load is killed and the run is stopped, so
the CPU never reaches 90 °C. Pausing at the pass limit means a pause is already
a thermal FAIL: the guard protects the board without hiding a bad heatsink or
a stopped fan.

**Exit codes.** 0 PASS, 1 FAIL, 2 could not run, 3 INCOMPLETE: a stage was
skipped or stopped. A skipped or stopped stage is never a pass.

A run moves no part of the lamp, but it heats the board and writes to the SD
card: on a lamp, only with its person's yes.

## `tools/routine-run.py`: the routine run, each step spoken

The routine cases of [cases/test-cases-v0.toml](cases/test-cases-v0.toml) on one
V2 lamp, in order: assembly inspection, head pads (`steps.sh` step 2), the
factory self-test (step 4), ring pixels, privacy switch, speaker buzz, the
spoken exchange. Each step is announced on the lamp's speaker first, as the
bench test `lamp_fulltest.py` does. It writes `answers.json` and
`selftest.json` for `lamp-station`. An unanswered question or a step that
could not run is `not_checked`, never a pass.

```bash
bash tools/make-prompts.sh prompts          # once, on a Mac: the spoken prompts (not committed)
scp -r prompts tools orangepi@<lamp>:/tmp/
ssh orangepi@<lamp> 'sudo mkdir -p /var/lib/lamp-test/factory && sudo cp -r /tmp/prompts /tmp/tools /var/lib/lamp-test/'
# steps.sh of the lamp's build (lampOS/deploy/factory/, os/deploy/factory/ on the renamed lampOS) goes to /var/lib/lamp-test/factory/steps.sh
lamp-lock.sh <lamp> run <builder> <session> routine -- \
  ssh -t orangepi@<lamp> sudo python3 /var/lib/lamp-test/tools/routine-run.py --unit-id <lamp>
```

- **The prompts** are short phrases from macOS `say`, levelled to about
  -20 dBFS, the lamp's own speech, and played at the lamp's own volume. The
  runner never changes the volume and never plays a tone. `--no-voice` mutes
  them, and a missing prompt is silence.
- **lamp-voice holds the speaker on V2.** So each prompt is played with
  lamp-voice stopped, and lamp-voice is started again (`--voice-settle`, 6 s)
  before every step that needs it. A prompt is always finished before a step
  uses the microphones or speaker.
- **Post a slot first:** the prompts, the self-test and the spoken exchange
  make sound, so post `PLAYING <lamp> HH:MM–HH:MM` on the software Queue
  (#3126) before a run, as every builder does (hardware-process.md, "How a
  hardware builder works").
- `--only` / `--skip` take the step names; `--dry-run` says what it would do.
- `tools/routine-run-test.py` tests it on a host with stand-ins (no lamp, no sound).

## `tools/factory-voice.py`: the factory steps, each step spoken

`steps.sh` (4c, 4c4) with every step told to the person at the lamp on the
lamp's own speaker, as it is needed ([#3576](https://github.com/autonomous-ai/lampOS/issues/3576)).
On [#3530](https://github.com/autonomous-ai/lampOS/issues/3530) the self-test's
20 s touch window closed four times before its console prompt reached the lamp.
`steps.sh` runs unchanged under a pseudo-terminal: its questions, its output,
Ctrl-C and its exit status are its own.

```bash
bash tools/make-prompts.sh prompts          # once, on a Mac: includes the factory_* prompts
# prompts to /var/lib/lamp-test/prompts, factory-voice.py beside steps.sh, as above
sudo python3 factory-voice.py -- ./steps.sh --unit-id <ID> --write --to 3     # 4c1-4c3, lamp unset
sudo python3 factory-voice.py -- ./steps.sh --unit-id <ID> --write --from 4   # 4c4, lamp set up
```

- **What it says.**
  - **Each question:** what to do, then "Say ready when you are ready".
  - **Step 1:** each stand, "Arm measured", and a refused rest read ("My head
    is not on its stop…").
  - **Step 2:** the head pads' timeline, started at the yes. It fits inside
    discover-head's fixed 40 s:
    - hands away for 11 s;
    - then **10 s for pad one** ("Press and hold it for two seconds,
      twice");
    - 10 s for pad two;
    - any other pad until 39 s.
- **`--auto`, one go.** At each question (the stand, letting a held lamp go,
  the head pads, the self-test) the lamp says what to do, then "Starting in
  five seconds", and answers the question itself after those 5 s. The reset
  is never answered for the person. Ctrl-C stops at any time.
  `factory-lamp.sh` runs this way by default; `ASK=1` answers each question
  at the laptop.
  - **Step 4:** the self-test's touch window as it opens, its result and the
    reset.
  - **Any failed step:** "A step failed. Please check the laptop."
- **The strip.** On r2 the base strip is not read (`LAMP_CONTROLS_STRIP` is
  unset), so the touch window asks for the head and the button only; `--strip`
  asks for the swipe too.
- **The speaker.**
  - **Steps 1 to 3** run on a lamp not set up: lamp-voice is not running and
    `aplay -D device_speaker` has the speaker.
  - **Step 4** runs on a set-up lamp. lamp-voice holds the speaker the whole
    time it runs (a continuous PCM clock, `crates/voice/src/playback.rs`) and
    must keep running for the self-test. So before `steps.sh` starts, as
    `routine-run.py` does, lamp-voice is stopped and the whole self-test is
    told up front: "In about one minute I will stand up. When I am up, touch
    my head, then press my button. Keep doing it for twenty seconds." Then
    lamp-voice is started again and given `--voice-settle` (6 s). During step
    4 a prompt the speaker refuses is skipped and said once on the console.
  - **`--auto-reset`** (a batch's explicit choice) answers a passed
    self-test's reset too, after `--before-reset CMD` has run.
- **A factory tool, not the product:** the prompts belong to the hardware
  team's bench and are never part of the image.
- `--no-voice` mutes it and `--dry-run` prints each prompt instead.
  `tools/factory-voice-test.py` tests it on a host with stand-ins (no lamp, no
  sound).

## `tools/factory-lamp.sh` and `tools/factory-run.sh`: many lamps from one Mac

Each lamp runs its own factory steps (`factory-run.sh`, started detached on
the lamp) and says every step on its speaker. The Mac only starts runs and
collects results, so one person keeps several lamps going at once:

```bash
export LAMP_PASS=<lamp password> PROMPTS=prompts
export STEPS=<steps.sh from lamp-voice> STEPS_SHA=<its sha256>     # only for lamps with lampOS's old names (below)
tools/factory-lamp.sh start 3e83 29e7 75c9     # unset lamps: ~20 s each over its hotspot, then the next
tools/factory-lamp.sh follow 3e83              # optional: watch one lamp's run
# … set every lamp up from the app (iPhone Auto-Join off) …
RESET=yes tools/factory-lamp.sh selftest 172.168.20.180 172.168.20.189   # all at once, bench network
tools/factory-lamp.sh collect 3e83 29e7 75c9   # one table: factory-records.csv
```

**On lampOS 18890 and later the run is for a lamp set up from the app** (24 Dec): `lamp-body` starts only on one, and the run ends by seeing it run. So `factory-lamp.sh start`, which reaches lamps not set up, stops there at its first check. Set the lamp up, then `bench/frun.sh ID IP` (`fenv.sh` watches it to its end).

**The unset run, on the lamp** ("unset" is only its name now):
1. **Checks,** before anyone touches the lamp or the arm moves: nothing is on that has the arm or the heat (a servo benchmark, the wire test, a burn-in), and the lamp's body is not held off since (then: off and on first); nothing a reset would refuse at the end (`lamp-guard.sh start`, below); r2 (no `country_code`), 4b (camera `01da:5875`, on any USB port), 4f (the command `lamp-update` really runs is on the stable feed, and it starts at a power-on), 4g; a HAT v2 lamp on 21233 or later. After the servo check, a v2 arm on a lampOS that can hold it: 23970 or later, or 21233 on a HAT v2 lamp, where the kit's own body v2 holds it (below).
2. **The head onto its stop:** `head-nudge.py`, when the rest read refuses.
3. **Step 1, the arm stand.**
4. **Every input in one window** (`input-check.py`, below).
5. **Step 3, the key.**
6. **4d:** `--gaze`.
6a. **The fan test, HAT v2** (`tools/hatv2/fan-check.py`, the hardware lead, 23 Dec). The fan is driven at 100 %, 50 % and 0 % and its tacho (PD0, line 96) counted at each: 100 % needs at least 3000 RPM, 50 % between 35 and 65 % of what this fan did at 100 %, 0 % at most 300. The fans fitted are not all as fast: 3620 to 5950 RPM at 100 %, each at 49 to 54 % of that when set to 50 % (until 25 Dec the 50 % step asked for 900-2700 RPM and failed a good 5950 RPM fan). A fan that stands still gives 0/0/0. Through lamp-fan's manual file when lamp-fan runs, else straight onto pwm5. During 4h the fan then runs lamp-fan's curve, or 100 % held by hand when lamp-fan is not set up yet (`FAN_DURING_STRESS`). `fan-check.py --full` holds it at 100 % for a look. Recorded as `FAN_TEST`, `FAN_RPM_100`, `FAN_RPM_50` and `FAN_RPM_0`.
   - **Every row in the API has its real start and length** since 28 Dec (the hardware lead: "what wrong with our script when submit test result to API"; 462 of 669 rows had 0 s and the time they were sent). A run writes `RESULT_UNSET_STARTED` and `RESULT_UNSET_TOOK_S` into its record. What is noted later goes as `check record: the run of ...`, with that run's times. A check by hand needs its start (`device-tests.sh check NAME OVERALL FILE STARTED`, `DEVICE_TESTS_ENDED`), or its note says that it was not timed. Host test: `tools/results-times-test.py`.
   - **The Device Tests API** gets the whole record as each run's payload (`tools/device-tests.sh`, and `results.py save`), so `LAMP_COLOR`, `FAN_TEST`, `FAN_RPM_*` and `SERVO_STRESS_CPU_RESULT` go with every run.
   - **pwm5 must be live:** the overlay is read only at boot. A v2 lamp without it gets the overlays written at the start of the run (`hatv2/overlays.sh`, the same lists hatv2-setup.sh writes) and the run stops before any input and reboots the lamp to read it (the hardware lead, 23 Dec: "Reboot it, why ask me to do?"); `bench/frun.sh` follows the reboot and starts the run again. That first piece is no fault: since 28 Dec the record and the API say `PARTLY TESTED: REBOOTING for the fan`, and the lamp says that it restarts (before, both said that it had failed). A lamp whose boot already read pwm5 and still cannot drive channel 5 fails instead of rebooting again.
   - **The reset gate** (`tools/lamp-guard.sh`, below) also wants `SERVO_STRESS_CPU_RESULT` and `INPUTS` passed, and on a v2 lamp `FAN_TEST` and `HATV2_SETUP`, on the ship way too. A v1 lamp has no fan test, and none is asked of it.
7. **4h:** the arm stress test. Every core is loaded at the same time (`SERVO_STRESS_CPU`, held at 78-83 C), and the head ring cycles red, orange, yellow, green, cyan, blue and purple, 5 s each, at lampOS's brightest (120 of 255; `SERVO_STRESS_RING`, the hardware lead, 23 Dec), then goes dark. The ring is lit only after the inputs are read, since a lit ring makes the touch chips blink. The CPU part must pass too (`SERVO_STRESS_CPU_RESULT`, the hardware lead, 23 Dec: "need test fan, fan speed, cpu stress test, pass, before ship"): it fails when the load is stopped at 88 °C or is on less than `SERVO_STRESS_CPU_MIN_PCT` (80) % of the run (0304 held 84 % and 8b63 92 % of 25 min; 01c0, its fan standing still, was stopped after 5 min); servo-stress.py exits 3, the run FAILs on it, and `SERVO_STRESS_CPU=0` ends the run PARTLY TESTED. The ring never fails the test.

**New lamps ship with lamp body v2** (the hardware lead, 30 Dec: "from now on hw team ship body v2 by default"). There is nothing to say for it, at any start: the run reads which arm the lamp has from its head servo, and tests, writes and ships the stands of that arm. A v1 arm still goes through on its own v1 stands, and the `PASS` says `WARN a v1 arm`, so that the lead is asked before it is packed.

**A v1 arm comes to no harm by it** (the lead, the same day: "ensure it wont harm any issue to servo of body v1"). It can't reach a v2 stand: its head servo would press against its end there, all through the stress. So nothing ever sends an arm to a stand outside its head servo's own limits:
- **The rule** (`tools/lamp-names.sh`, `lamp_arm` and `lamp_stand_is`): 738-892 to 2099-2475 on every v2 arm, 1172-1441 to 2861-3090 on every v1 arm (106 calibrations of 80 lamps, nothing between). Every v1 arm misses the v2 lower stand by at least 357 counts, or 31 degrees.
- **The run** sets a `lamp.env` aside that has another arm's stand (a v1 arm put into a lamp that had a v2 one comes calibrated to the same rest, so nothing else tells), and measures this arm's own (`LAMP_ENV_ASIDE`).
- **The stress** reads the limits of all five servos first. A stand outside them, whoever asks for it, ends it before a single goal or torque is sent.
- **`tools/body-v2/put.sh on`** refuses a v1 arm, **`bench/stand.sh`** asks the servos themselves and never gives one a v2 stand, and **the reset guard** lets no lamp go to a customer with a stand out of its arm's reach.
- lampOS's own update asks the same limits before it lowers a stand (`migration/host/body_v2.rs`, `shipped_stand`).

Host tests: `tools/arm-stand-test.py`, `tools/servo-stress-sim-test.py`.

**The v2 stands** (14 Dec, posed by hand on lamp-f76a), made for mass production, because many elbow servos (servo 3) overheat at the old stand:
- **Lower stand:** the elbow stays folded and does almost no work. Shoulder +431, elbow +1, head pitch −994 from the lamp's rest. On f76a: 2473/2050/1018.
- **High stand:** moves servos 2, 3 and 5. Shoulder +701, elbow +342, head pitch −810. On f76a: 2743/2391/1202.

**The lamp's colour** (the hardware lead, 23 Dec): `LAMP_COLOR=dune factory-lamp.sh start ID` (or `bench/frun.sh`, `frun50.sh`) records `LAMP_COLOR` with the run, lower case, spaces as `-` (`dune-pro`), and `LAMP_COLOR_SAID`, when it was said. The lead gives the colour each run. **There is no default** (the lead, 28 Dec: "remove the default color ... asking me its color if i forgot"; a dune and a matcha lamp had gone into the database as charcoal). Without a colour, and with none said for an earlier run of the same board, nothing starts, and the script says what to ask. `LAMP_COLOR=ask` starts the run while the lead is being asked, and `bench/color.sh ID IP COLOUR` puts the answer in, also while the run is on (`color.sh ID off COLOUR` for a lamp that is switched off). No lamp is reset before its colour is said (`tools/lamp-guard.sh`). Host test: `tools/lamp-color-test.sh`.

**A lamp pro's UART** (the hardware lead, 28 Dec: "every run with lamp pro need add a step to test uart session, create tmux and test by tmux send key"): when the colour has `pro` in it, `bench/frun.sh` starts `bench/uart-test.sh ID IP` beside the run, so it takes no extra time. The bench Mac's USB serial adapter has to be on the lamp: its RX on pin 8, TX on pin 10, GND on any GND, 3.3 V. A tmux session, `uart-lamp` (`tmux attach -t uart-lamp` to watch), reads the adapter, and the script types into it with `tmux send-keys`: the login line has to be this lamp's, the login has to work, 64 random characters have to reach the lamp unchanged, and 200 lines have to come back unchanged. That takes 7 seconds. Without the adapter, or with the cable on another lamp, it says so on the Mac once a minute, and gives up after 15 minutes. The result is `UART_TEST` in the lamp's record. No pro lamp is reset without a PASS (`tools/lamp-guard.sh`); run it by hand after plugging the cable in later. A colour that was asked for and turns out pro needs it by hand too (`bench/color.sh` says so). Host test: `tools/uart-test-test.py`.

**4h on a v2 arm** cycles rest → lower stand → high stand → rest, for 5 min, then holds the lower stand, the lamp's everyday v2 stand, for the other 20 of the 25 min (the hardware lead, 18 Dec). On v2 the elbow carries almost no load, so the hold is what heats the shoulder (servo 2). Standing, the temperature register reads high at random, so the hold keeps the lowest of five reads, folds for a clean read when one reaches 60 C, and fails only on a clean 60 C, as the cycle does. It ends folded with a clean read. At each stand it holds 4 s, then swings the base yaw ±250 and the wrist roll ±300 (servos 1 and 4). `BODY_V2_LOWER` and `BODY_V2_HIGH` (`SHOULDER,ELBOW,PITCH` offsets) replace the stands.

**The run also writes that lower stand into `lamp.env`** after 4d, as lampOS's own stand: head pitch at home − 994 (lower counts lift the head), roll and yaw as measured, shoulder at fold + 431, elbow at fold + 1 (`BODY_V2_LOWER`), plus `--body v2`, which lets all five servos go once the lamp is folded. It's recorded as `BODY_V2_STAND`. Before this, lampOS stood v2 lamps on the measured v1 stand (pitch 1772) and the head faced the table (the hardware lead, 24 Dec). It's written only when the lamp's body binary lists `--body v2` in its help: 23970 and later do, and there a stand under the 1670 pitch floor takes the floor down with it. Step 1 on those builds takes the lower stand itself, with lampOS's own `steps.sh --low-stand` (the same offsets), so the arm is seen to reach it. The head servo's own limits are looked at first, less the 20 counts lampOS stays inside them: a head that was not moved all the way up in the calibration fails there, with nothing written, and the run asks for a new one. **18890, 20540 and 21233 do not** (an earlier version of this page said 21233 does). Their body does not start with `--body v2` in `lamp.env`, and with the lower stand alone it stops half way up with the torque on. So `lamp.env` keeps the v1 stand there, and a v2 arm on it looks at the table. What the run does about it:

| Lamp with a v2 arm | |
|---|---|
| on 21233, either HAT | passes: the run puts the kit's own body v2 on, which holds the stand (`tools/body-v2`, below) |
| on an older build, either HAT | tested as it is, and ends `PARTLY TESTED`: it updates itself after that, and passes when the run is started once more (below). **No new card** |
| on 23970 or later | passes: the stand is in `lamp.env` |

**An older card (18890, 20540) is not changed** (30 Dec: lamp-4011, lamp-8f93 and lamp-b55c passed this way). Until 28 December lampOS's updater took no HAT v2 lamp further, and the kit asked for a new card; since 28786 it takes a lamp that a run of this kit has set up. The run tests such a lamp as it is and ends `PARTLY TESTED`, since nobody gets a lamp on that build. Then:
1. **It updates itself.** `sudo bash /home/orangepi/lamp-updates.sh free` on the lamp, then off and on. Set up from the app, it's on the newest build in about ten minutes. The app says "Rolled back" after that update (#13205); the lamp is on the new build all the same. A v2 arm looks at the table then: lampOS gives it its own stand only with the update after that one.
2. **Factory env once more,** on the new build. It writes the stand and gives the `PASS`. The calibration and a passed stress are kept, so it takes about 5 minutes.

`bench/stand.sh ID IP` puts only the stand right, at once, for a lamp that is wanted standing before that. Half a minute, hands off. `V2_ANY_BUILD=no` refuses an older build at the start, for a lamp that is to get a new card anyway.

New HAT v2 lamps are flashed with the image of 21233: there is none of a later build yet (30 Dec).

**Which arm a lamp has** (24 Dec): lamp body v2 is another arm, not only another pose, and either arm comes on either HAT. It's read after the servo check or the calibration and recorded as `ARM`; limits in neither range fail and ask for a calibration.

**Every result goes to three places: the lamp, this Mac and the Device Tests API** (the hardware lead, 25 Dec: "MUST"). `bench/save.sh ID IP` does it, nothing twice, and every tool that tests a lamp ends with it: the factory run (`fenv.sh`, `full.sh`, `frun50.sh`, `factory-lamp.sh`), the burn-in, the servo benchmark and the wire test.
- **A run nobody watches** (`frun.sh` by itself) leaves `run-save.sh` behind, which waits for its end and saves it (`~/.factory-lamp/runs/save-ID.log`). The lamp gets the API's key at the start of a run, in memory only (`api-key.sh`), and sends its own result as well.
- **The servo benchmark and the wire test** write theirs into the lamp's factory record too: `BENCH_STRESS`, `BENCH_STRESS_CPU`, `BENCH_STRESS_AT`, `WIRE_TEST`, `WIRE_TEST_AT`. `servo-bench.sh ID IP send` sends a benchmark that did not get through.
- **What could not be saved is said loudly** (`NOT SAVED`), after three tries, and **no lamp is reset before all three have its results**, in any mode (`reset-lamp.sh`).

**Servo benchmark** (24 Dec). `bench/servo-bench.sh ID IP [MINUTES]` runs the arm stress on one test lamp to learn how long the servos last. It is not a factory step and gives no pass to ship.
- **Moves:** base yaw, wrist roll and head pitch swing over their whole calibrated range, 60 counts inside each limit (`SERVO_STRESS_FULL=1,4,5`). The shoulder and elbow do what the body v2 stress always does: 5 minutes of cycles, then the lower stand held.
- **The head's full nod is for the high stand only.** At the lower stand it stops at home - 216: from the CAD it has about 30 mm to the lower arm there, and past home - 30 it would touch it. At the high stand the whole nod keeps 25 mm.
- **Log:** `SERVO_STRESS_CSV` takes every goal, read, clean temperature and torque change of all five servos, with position, speed, load, voltage, temperature and current. The runner copies it to `~/.factory-lamp/records/lamp-ID/servo-bench/`.
- **After it** the arm is folded with torque off, and lampOS's own body, voice, controls and updates stay off until the next boot (`bench/remote/bench-hold.sh`), as hands may be on the arm. So from its start on the lamp hears nothing, and its button, pads, reset hole and slide do nothing: a run nobody stands by isn't ended by a pad that reads as the main button (a renamed HAT v2 lamp without its own wiring reads Touch 1 so, and 5 to 15 s of it switch the lamp off). End a run with `stop`; in an emergency hold the arm and pull the plug. To give the lamp back to its own software, hands off and reboot it. An arm that does not get down, with something under it or a servo without power, stands still and is held: the status says `NOT folded`, and nothing lets it go but a person.
- **One program at a time:** the benchmark, the endless run and the wire test do not start beside each other, a factory run or a burn-in. None stops lampOS while it updates itself.
- **All five at once:** `mode all [SPEED] [ACCEL] [low]` (`SERVO_STRESS_ALL=1`; `low` leaves the tall pose out, so the elbow opens 30 degrees at most; `still=4` holds one of servos 1, 4 and 5 at its middle, for a wire that opens when it turns), yaw, roll and nod each to and fro on their own, while the shoulder and elbow lift the lamp from just over its fold through the high stand and its full height (about 49 cm) to the pose set by hand on 24 Dec (+1406/+1890 over the fold, stopped 40 counts short, 2 s there) and back. From the CAD every mix keeps 28 mm between all parts. By the mass model the lamp stays on its feet at 600 counts a second; at full speed (3400) it can tip, so over 600 the base must be clamped or carry 3 kg (`CLAMPED=yes`). `straight` lets the arm stand straight up on its way, the highest it gets (its head 50 cm over the desk), 2 s there. `arm-still` keeps the arm at the high stand and swings yaw, roll and the head's whole nod: at full speed too it needs no clamp (25 mm of the 76 to the edge by the mass model; the arm at full speed comes to 120). `half` lets yaw, roll and the nod take half of their whole range, round their place at the high stand (`SERVO_STRESS_SHARE=0.5`; the hardware lead, 28 Dec: "half angle motion, with speed above average", which is `mode all 2600 38 arm-still half`). `SERVO_STRESS_RAMP=1000:15,2000:30,3400:50` with `SERVO_STRESS_RAMP_SECS=40` goes up in speed:acceleration steps of one's own. On 4b27 (28 Dec, 12 min, the hardware lead holding the base) full speed was 189/154/180/294/198 degrees a second for servos 1-5, the first three held down by the lamp's 60 % force limit, with 46 C at most and 11.7 V at least. `mode one` goes back.
- **Over 600 the load reading means something else.** It is how hard a servo is driven, near 100 % at full speed with nothing wrong. So a strain is then a high load on a servo that does not get on, the first minute goes up in steps, a step that pulls the supply under 9 V is taken back, and a servo that reads 60 C on the move folds the arm for a clean read.
- **A servo that loses its 12 V while another has it** (under 8 V, or back limp after a silence) has a bad wire or plug. The benchmark stops, every servo stands still, and the arm goes down only once all five have their power, all arriving together; if one stays without it for 20 s, the arm stays up and is held (24 Dec: the elbow was away for 5.7 s, the shoulder folded alone and the head came down on the desk). A factory run fails on it too since 28 Dec (the hardware lead: "count as fail, need replace, since they not stable"): the arm folds, and the servo and its cable are changed before the next run. One odd low read is not enough: the read is repeated at once, another servo must have its 12 V at that moment, and a second odd one in the same run counts. In 5.5 million reads of two good lamps not one was under 8 V. Host test: `tools/servo-stress-sim-test.py`. Seen on the benchmark lamp on 24 Dec: elbow and head pitch, three times, each time with the elbow opened wider than the old test does.
- **Which servo's move drops it:** `bench/wire-test.sh ID IP [quick]`, one servo at a time, slow and at the test's speed, about 10 minutes: [procedures/servo-wire-test.md](procedures/servo-wire-test.md). Run it before the endless run on a new lamp.
- **Without an end**, and only on a lamp that never ships (the hardware lead, 25 Dec; `INTERNAL_USE`, below): `loop` in place of the minutes runs 25 min blocks one after another on the lamp itself, without the processor load, until `stop`. With all five at once it first feels its way for 5 minutes: slow over all the moves, both sides, and a light touch (35 %, shoulder and elbow 45 %) folds the arm and ends it. A servo at 60 C lies let go until all five are under 45 C, then it goes on. A servo that loses its 12 V for a moment ends only its block: the arm folds, the loop waits a minute and goes on, with a line in `cuts.log`; ten in a row end it. A strain, a swing that is held up or three heat stops in a row end the loop. `watch` and `pull` follow it and copy its logs; `blocks.csv` has one line a servo and block.

**The names lampOS goes by** (`tools/lamp-names.sh`, 24 Dec). lampOS renamed itself from build 23970 on: `lamp-voice` is `pai-voice`, `/etc/lampOS` is `/etc/pai`, and so on. The whole kit asks for its units, folders, programs, bus and set-up marker by the names the lamp has, and this one file says which they are. `sudo bash /home/orangepi/lamp-names.sh` prints them.

| `KIND` | The lamp |
|---|---|
| `old` | lampOS up to 21233: `lamp-*`, `/etc/lampOS` |
| `moved` | renamed by an update. The old unit names are aliases there and the old paths links; nothing in the kit uses them |
| `born` | from a renamed image: the new names only |
| `mixed` | both `lampos.target` and `pai.target` are units. lampOS's own updater takes no build there, and the kit refuses such a lamp: flash it again |

**The voice is four programs on Brain V3.** Up to 29751 one program, `pai-voice`, has the speaker, the voice's microphone and the ring. Brain V3's update takes it off the lamp: there `pai-sound` has the speaker and the microphone, `pai-light` the ring, `pai-hear` listens and `pai-gate` says whether it may. `lamp-names.sh` tells them by their unit files (`SOUND`, `LIGHT`, `VOICE`), and the kit stops and starts the four together wherever it wants the speaker, a microphone or the ring for itself. `pai-gate` is among them because one that runs on while `pai-controls` is stopped cannot read the slide and mutes the lamp. A kit from before 31 Dec says on such a lamp that the voice's microphone is dead (HAT v2), or stays silent all through the run (HAT v1). Tried with V3's own unit files on a stand-in lamp, not yet on a real one.

- **Nothing is written at a moved old name.** A real file there stops the lamp's next factory reset for good: the set-up marker goes first, then the reset refuses every 20 s, with no hotspot.
- **`steps.sh` is lampOS's own and names its files itself**, so a renamed lamp needs its own build's. Without `STEPS`, `bench/frun.sh`, `frun50.sh` and `factory-lamp.sh` take it out of this clone at the commit the lamp has installed (`tools/steps-for.sh`, which fetches that commit from GitHub when the clone does not have it). A run whose `steps.sh` is for the other names fails before it stops anything.
- **The record** of a renamed lamp says `LAMPOS_NAMES=moved` or `born`.
- **The speaker's level on HAT v1** goes to the unit udev starts when the card comes (`SPEAKER_UNIT`), and that rule is the image's. A lamp made from an older image still starts `lamp-cmedia-speaker.service` after the rename, which has moved the factory's file to `pai-cmedia-speaker.service.d`, where nothing reads it: from its next power-on such a lamp is at -28 dB. There the run writes the level into the folder of the unit that starts, as `zz-factory-speaker-level.conf`, a name the reset does not mind. It writes the same into `pai-cmedia-speaker.service.d/zz-factory-speaker.conf`, for when lampOS gives that unit its new name.

**The lamp's own updates** (24 Dec). Since 25181 went to stable, a lamp set up from the app updates itself about 10 minutes later: the new updater, 21233, then the rename to `pai-*`. So that it does not come in the middle of a run:
- **The run holds the updates, and the hold stays** (`tools/lamp-updates.sh hold`, the run's first step, `UPDATES` in the record). An update already under way is let finish, 15 minutes at most; when that was the rename, the run stops there, with nothing of the lamp stopped, and is started again. `lamp-update` then stays off after the run too, passed or failed, over every power-on: a lamp switched off for a repair would otherwise rename itself before its second run. A run stopped while it waits, or in the middle of taking the hold, leaves all of it or none, and never stops a part of lampOS under an update.
- **What ends it:** any factory reset, by the bench, by the lamp's own button or from the app. The hold's file is in `/etc/lampOS/kit`, an old folder nothing reads, which the reset plans of 18890, 20540 and 21233 all empty; on a renamed lamp in `/etc/pai/kit`, which every reset from 23970 on empties. `sudo bash lamp-updates.sh free` ends it on a lamp that is kept without a reset (`fenv.sh` and `frun50.sh` say so at their end, also of a run that was stopped). Updates then start with the next power-on. Builds up to 17414 have a reset that does not empty that folder: there nothing is held, and the run stops at its first step (let the lamp update itself first, or flash it).
- **HAT v2:** lampOS holds the rename of a lamp that has the kit's files. The run writes them as soon as it has read the board (`hatv2/hatv2-controls.sh`, under HAT v2 below), also when it fails before that, is stopped while it writes them, or stops because the lamp renamed itself meanwhile.
- **The servo benchmark** stops the updates too, and the lamp's body, until the next boot. Factory env refuses the lamp until then.
- Not yet run on a lamp as of this commit: tested with stand-ins only.

**What stops a reset or a power-off** (`tools/lamp-guard.sh`, 24 Dec). Every way the bench resets a lamp or switches it off asks it first, and does nothing without its `GUARD|ok`: `bench/remote/reset.sh` in all its modes, the self-test's own reset, the power-off checks (`bench/*/lamp-okoff.sh`), `bench/offhot.sh` and `bench/lamp-plainoff-run.sh`. It changes nothing on the lamp and says every reason.

| Asked for | It refuses |
|---|---|
| `any`: every mode, the lead's "reset and turn it off" too | an update or the rename under way, or a factory run, benchmark, wire test or burn-in; a newer build that lampOS refused, an install that was cut, or a mark a rename left (a reset keeps these, and the lamp would not update again by itself; it says when lampOS tries once more, and that the app can ask for a refused build again; by the old names only 21233 and the renamed builds count, as lampOS goes on past the others); on a renamed lamp anything at one of the 62 old names that is not the rename's own link, or no real folder at `/etc/lampOS/body` or `policy` (its reset would stop half way, for good, at the latest after lampOS's next update); the privacy slide closed, or read backwards by the board that is there now |
| `ship`: a lamp for a customer on the lead's word | also what his word does not cover: a lamp for internal use, which never ships (the hardware lead, 25 Dec: `INTERNAL_USE` in its record, or its board in this Mac's `~/.factory-lamp/lists/internal-lamps.txt`, which `bench/reset-lamp.sh` asks because a new card has no record); the CPU stress and the inputs not passed, on HAT v2 the fan and the board setup; results of another board (`MAC_END0`, `HAT`), or not known to be this one's; a slide that cannot be read; updates not on the stable feed; a HAT v2 on a build under 21233; a v2 arm by the old names without the kit's own body v2, or with poses of another calibration in it. `SHIP_VERDICT` counts only when it was noted after the last run, or the last self-test, that it is about. A `PASS` of a kit that does not say which one it is needs his word too |
| `pass` | also a record that is not `RESULT_UNSET=PASS` by a kit that says which one it is (`KIT`, `RESULT_UNSET_KIT`), a self-test that failed since, and on a renamed lamp a PASS from before its rename (`LAMPOS_NAMES`) |
| `start`: the run's first step | what no repair on the bench changes, so that nobody calibrates such a lamp: the marks and the old names |

What a stricter word would refuse is printed as a note. The factory run and a bench reset make the two old folders on a renamed lamp that lacks them; `sudo bash lamp-names.sh mend` does it by hand. A reset stops lampOS's updater before its parts, and lets the servos go once lamp-body has stopped.

**How hard the lamp normally pushes** (the hardware lead, 28 Dec: the arm gets "just enough force to move lamp body"). The arm stress takes it from its own cycles, so it costs no time. In the record, in % of all a servo has, servos 1 to 5, the middle one of all cycles (`SERVO_STRESS_PUSH_CYCLES`):
- `SERVO_STRESS_PUSH_MOVE`: the most it needs in a whole cycle, so what moves this lamp's body. It is the same measure as the servo's force limit (register 48).
- `SERVO_STRESS_PUSH_UP`: in the rise from the fold, at 600 counts a second and acceleration 40. A lamp at home can compare its own rises with it.
- `SERVO_STRESS_PUSH_STAND`: while it stands still.

Not recorded for a run that failed or had fewer than 5 cycles. The reset keeps the record (`/var/lib/lamp-test/factory.env`). For lamps tested before 28 Dec, `peak load %` in `SERVO_STRESS` is the nearest there is: the single highest read of the run, a push by a hand included.

**Always the newest kit** (the hardware lead, 28 Dec: "make sure all hw agent use it"). `bench/fenv.sh`, `frun.sh`, `frun50.sh`, `reset-lamp.sh` and `factory-lamp.sh` ask `tools/kit-newest.sh` first. A copy that is only behind GitHub's `hw-first/kit-hat-v2` is brought up to it, forward only, and starts again with the new files. One with commits or changed files of its own that misses some stops before it copies anything (`KIT_ANY=yes` goes on all the same). A copy that has the newest and more goes on. GitHub not reached is said, and the run goes on. Host test: `bash tools/kit-newest-test.sh`.

**Which kit, and which board** (24 Dec). The bench scripts send the commit the kit stands at (`tools/kit-id.sh`; `+changed` when a file of the kit was changed since), recorded as `KIT`, and the lamp's `end0` address, read just before. A lamp's name is the last four digits of its board's serial number, and names repeat. A name this Mac already has records of on another board is only said and recorded (`MAC_END0_OTHERS`, `results.py boards ID`). A run stops, with nothing written, only on another board than the one it was started for, such as another lamp of that name at the same address after the reboot for the fan. `END0=<address> bench/frun.sh ID IP` starts it on that board only. A reset goes by the board as well: the one at the address has to be the one this Mac last saved results of under that name, or `END0=<address>` says it is meant. A copy of the kit outside git has no commit to give, and starts no run.

**A check left out is never a pass.** A run with `/home/orangepi/NO_CAMERA_OK` (the camera is out, the rest tested anyway) or with `SERVO_STRESS_MIN=0` (no arm stress) ends as `RESULT_UNSET=PARTLY TESTED: not tested: …`. The Device Tests API gets it as `partial`. Its status starts with `FAIL unset: partly tested`, so nothing follows, resets or ships it as passed. The lamp passes only on a run with nothing left out. At its start a run marks what the run before found as `not run in this run`, so a run that stops early never shows an older pass as its own; the older record is in `history/`.

**A passed stress is not done twice** (the hardware lead, 25 Dec: a lamp that ships doesn't go through it again). `bench/frun.sh` looks up the last full stress this board passed (`results.py stress ID END0`; the runs of other Macs count too) and sends it with the kit. The run keeps it instead of its own, also after a new card, when all of this is true:
- The arm and the CPU passed 25 minutes in the last 30 days, and nothing has failed or was cut short since.
- The board (`end0`), the HAT and the arm are the same, and the servos hold the same calibration, firmware and acceleration.
- The folded arm rests within 150 counts of where it did then. An arm that was opened and put together a hole further has the same numbers in its servos, so only this finds it.

What can't be read is a no, and the stress runs as ever; `frun.sh` and the run's log say why. The record says `kept from <time>`, and the status `PASS unset; kept: the stress of <time>`. Such a run takes 5 to 7 minutes. It can't tell that the fan, the heatsink or a part of the arm was changed: then `RETEST=yes bench/frun.sh ID IP`. Runs from before 23 Dec, 16:00, have no CPU verdict, so the same rule (loaded for 80 % of 25 minutes, not stopped at 88 °C) is applied to their numbers. Host test: `python3 tools/kept-stress-test.py`.

**The ring's seven colours** are shown during the stress (the hardware lead, 23 Dec), and for 35 seconds in a run without one. lampOS's waking face holds the ring until the voice asks for it, and the run keeps the voice off, so the ring stayed dark in 6 of 8 runs until 30 Dec. The run now stops both first (`free_ring`). `SERVO_STRESS_RING` names whoever still holds it.

**The servos are let go** whenever the run has stopped lamp-body, which leaves them holding: before the inputs are read, and at the end of every unset run, passed or failed (the hardware lead, 23 Dec). A passed run starts lamp-body to check it runs on the new lamp.env, then stops it, before "All steps done" is said: nothing moves after that. The lamp is left with lamp-body stopped and torque off until it is set up, reset or switched off. `systemctl stop factory-run` folds a standing arm first: the servos are let go only when no program of the run has their port any more (30 s at most). A servo that stops answering in the stress does not end the fold either: it is told to fold with the others, and the arm has at least 5 s. The bench `lamp-check.sh` starts lamp-body again after its servo read only if it was running before. `servo-calibrate.py release` turns torque off on all five and reads it back, recorded as `SERVO_RELEASED`. It does not check the arm is folded: torque off does not hurt a servo, and every lamp is folded before factory env (the hardware lead, 22 Dec).

**The body stays still while hands are near** (24 Dec). "Hands off me until I ask" is said before lamp-body is stopped, since it folds the arm as it stops. From before the run's first `daemon-reload` until the run itself starts it near the end, a condition keeps lamp-body from starting (`/run/lamp-test/factory-body-off`, put there by `lamp-updates.sh hold body`): on a set-up lamp each reload has systemd start every stopped part again. The self-test with `RESET=yes` holds it the same way until it has said that the lamp will stand up, and the bench's servo reads (`lamp-check.sh`, `hw-check.sh`) and the servo benchmark leave no reload behind them. A HAT v2 lamp whose sound is not set up yet cannot say it at the start, so its arm is left alone until the speaker step has said it.

**A servo that looks new is calibrated** (`servo-calibrate.py check`, recorded as `SERVO_CAL_NEEDED`): the base yaw, wrist roll or head pitch with limits 0-4095, or the shoulder or elbow with offset 0 (register 31). The shoulder and elbow keep 0-4095 limits by design, so only their offset shows a swapped servo (review #12331). A calibration that would leave either at offset 0 writes 1 (0.09 degrees), so offset 0 always means a servo never calibrated.

**A head turned past half a turn** (30 Dec) is stored as 132 degrees to each side of its rest. From half a turn on the servo's count goes on at the other end, so the moved range read 0-4095, which is what a new servo has: each later run asked lamp-8f93 for its calibration again, and its passed stress no longer counted. A lamp that was stored so before is known by its offset and is not asked. About 110 degrees to each side is enough, and is what the 100 calibrations before 29 Dec have in the middle; the ones since have 145 to 174. Host test: `tools/servo-calibrate-test.py`.

**So is an arm that was opened or changed** (24 Dec). Its servos all look calibrated, but the folded lamp does not rest where its `lamp.env` says. When the shoulder, the elbow or the head pitch, the joints that rest on a stop, reads more than 150 counts (13 degrees) from that rest, the run asks for a calibration and does not use the old numbers. The base and the wrist have no stop, and a hand turns them on a healthy lamp, so they are printed and never counted. On the logs kept until 24 Dec, four lamps that had passed came back with the folded shoulder a quarter turn off, and only a person who remembered `CALIBRATE=yes` had them calibrated. The rule asks at all four, and at all 23 kept reruns where a person then did calibrate; it stays quiet at the 5 of an unchanged lamp (at most 77 counts off on any joint). The other 62 kept reruns do not say where the lamp rested. A calibration sets `lamp.env` aside (`lamp.env.before-cal-<time>`) before it writes anything to a servo. One that was begun and did not end well is asked for again by the next run (`/var/lib/lamp-test/cal-begun`).

**The owner of such a lamp can set it right alone** (`tools/arm-zero.sh`, for the hardware lead, 29 Dec): the arm lies folded as it should, and the lamp says it is bent back too far. Logged in to the lamp, they paste one line, `curl -fsSL URL | sudo bash`. It asks whether the arm is folded, then sets the stored zero of the one arm servo that reads a quarter turn under its fold (within 5 degrees) and starts the lamp's body program. When anything else is not as it should be, it changes nothing and says why. With `| sudo bash -s calibrate` the owner calibrates by hand instead (the lead's video of 29 Dec): every joint to both ends, then the arm folded again. That corrects any joint by any angle, the arm by its fold and the base, wrist and head by the ends the factory stored, and it stops when a servo does not come back to its number. The lamp says what is done and what is left, in its own voice. A calibration that does not come to its end leaves the arm loose and the lamp's body program off, as the arm may be in somebody's hands: until a later run, the quick one too, sees the arm lie where it lay before, or the lamp is started anew. `lamp.env` and the servos' limits are never touched. The number before is kept in `/var/lib/lamp-test/arm-zero.log` and, as `SERVO_ZERO_SET`, in the record. A joint is "done" only at the end of its way (the lead, 29 Dec): the base, the wrist and the head at both ends, the shoulder laid over to the front, the elbow straight. `tools/arm-zero-test.py` is its host test. On the bench a calibration is still the way. What the app needs to do the same under Maintenance: [`procedures/arm-calibration-in-the-app.md`](procedures/arm-calibration-in-the-app.md).

**The kit's own body v2** (`tools/body-v2`) is a `lamp-body` for 21233 with the low stand of a v2 arm. `bench/frun.sh` sends it with the kit to every lamp with lampOS's old names, from this Mac (`~/.factory-lamp/body-v2`; a Mac without it downloads it by itself from the release `lamp-v2-image-21233`, and takes it only when its checksum is right). A lamp with the v2 arm gets it, whichever its HAT, where the run starts the lamp's body, after the stress: the stand is worked out from the lamp's own `lamp.env`, the body is watched for 20 seconds, and if it isn't well lampOS's own is put back and the run fails. It's recorded as `BODY_V2_STAND`. A factory reset keeps it, and lampOS's rename knows it and carries its stand over (`migration/host/body_v2.rs`). Its poses are in a file of its own, which a calibration sets aside with `lamp.env`. The same run writes them again as soon as it has the new stand, before the stress, so that a run that fails there leaves a lamp whose body still starts. With a v1 arm in the lamp the run takes this body off again. Only when it didn't come with the kit does a lamp that has it end `PARTLY TESTED` after a calibration: `put.sh ID IP on` checks the new stand.

The person answers nothing: each question is said, then "Starting in five seconds", then answered (`factory-voice.py --auto`).

**The self-test (step 4)** runs on set-up lamps in parallel.
- **The ring:** the hardware process accepts a colour drawn **within 4 s**; lamp-selftest allows 1 s, which can't be changed. When the ring is the self-test's only failed part, `ring-check.py` decides it. Any other failed part fails the lamp.
- **Not checked:** only `touch_by_hand` and `storage` may be not checked (#3530; `ALLOWED_NOT_CHECKED`). Any other part not checked (`head_move` while the lamp listens or a joint is warm, the speaker, the camera) fails the step, to be run again, and the lamp is never reset.
- **The reset:** with `RESET=yes`, a passed lamp is reset for packing the way `steps.sh` resets it, when `lamp-guard.sh pass` finds nothing in the way; else the run ends `FAIL selftest: passed, but not reset: …`. Its record is written first; then the lamp is stopped and each part waited on, then `lamp-setup reset-now` runs as `lamp-setup-wipe` (`pai-setup`, `pai-setup-wipe` on the renamed lampOS).

**On the lamp, in `/var/lib/lamp-test`** (outside the reset's wipe list, so it survives the 5 s reset):
- `factory.env` — the record:
  - `KIT` (the commit of the kit that ran) and `RESULT_UNSET_KIT` (the kit and the time of the last PASS); `MAC_END0`, `MAC_WLAN0`, `MAC_END0_OTHERS`;
  - `HAT` (`v1` or `v2`, and why); on HAT v2, `USB_HAT` (the socket its USB cable is in);
  - `HEAD_PAD_LINES` (two of 37, 96, 97, 98, differing by unit; 99 and 98 on HAT v2);
  - `BUTTON_PRIMARY`, `RESET_BUTTON`, `PRIVACY_SWITCH` (on HAT v2: `BUTTON_PRIMARY`, `BUTTON_BT3`, `SLIDE_SWITCH`, `PRIVACY_MAP`, `PRIVACY_PINS`);
  - `HEAD_REST`, `BODY_POSES`;
  - each step's result, `SELFTEST_FAILED`, the build and `steps.sh`'s sha256;
  - on the renamed lampOS `LAMPOS_NAMES`, and with HAT v1 `SPEAKER_UNIT`.
  - a result of a step this run has not come to is `not run in this run`.
- `factory-run.log` — everything the steps printed.
- `factory-run.status` — `RUNNING <step>`, `PASS <mode>` or `FAIL <mode>: <why>` (`FAIL unset: partly tested, not tested: …` when a check was left out).
- `history/<start>-<mode>-<pass or fail>/` — each run's own copy of the record, its part of the log and the files its steps wrote, so the next run does not write over them.

**The Mac:** each unset lamp is at `192.168.100.1`, so each gets its own `known_hosts` (in `STATE`, default `~/.factory-lamp`), and its hostname is read before anything runs. A re-flashed card's new host key is accepted once, and that hostname check decides. `follow` and `collect` use the bench network first, and a lamp's hotspot only when it is unset.

## `tools/results.py`: every lamp's results, saved and read back

Each lamp's test results are kept in three places:

| Where | What | How long |
|---|---|---|
| The lamp | `/var/lib/lamp-test`: the record and every run's own copy | through a factory reset |
| The bench Mac | `~/.factory-lamp/records/lamp-ID/`: the same, with the burn-in's result and the backend's entries (`device-tests.json`) | always; what changes on the lamp is kept in `before/` |
| The backend | the Device Tests API | 90 days |

```bash
tools/results.py                          # one line a lamp: its last factory run
tools/results.py 17f0                     # every test of one lamp, then its last record
tools/results.py --key SERVO_STRESS       # one key of every lamp's record (more: KEY,KEY)
tools/results.py --fail --since 2026-12-10
tools/results.py pull                     # the backend's entries for every lamp, onto this Mac
tools/results.py save 17f0 <ip>           # one lamp's results, off the lamp now
tools/results.py boards 1dd6              # every board (end0 address) this Mac has records of under that name
```

**Saving is automatic:** the bench's factory-env and burn-in scripts save when the run ends, `factory-lamp.sh` when `follow` or `collect` ends, and `bench/reset-lamp.sh` before every reset. **A lamp whose results did not reach the Mac is not reset.** A run the lamp could not send itself (on its own hotspot, or without the key) is sent by the Mac; with no internet there either, the next save sends it. A run started by hand needs `results.py save ID IP` after it. A self-test with `RESET=yes` resets the lamp by itself, so its result goes to the backend and stays on the lamp: `results.py pull` brings it to the Mac.

## `tools/input-check.py`: every input in one window

```bash
sudo python3 input-check.py            # 30 s touch and press, 30 s hands off, write the pins
sudo python3 input-check.py --dry-run  # the same reading, nothing written
```

**The windows** (nobody races a clock):
1. **Waiting.** The lamp says "Input test. Touch any head pad or press my button to begin." and waits up to 5 min (`--wait-seconds`).
2. **30 s touch,** from that first touch, which counts: "Slide the privacy switch to its other end and back. Touch each head pad, press my button, and press the reset button briefly. Thirty seconds, any order, as many times as you like." The slide comes first, since the next touch of a pad cuts the prompt short. (An older kit's prompts do not ask for the slide: `frun.sh` makes the ones that are missing, `MISSING=yes make-prompts.sh`.)
3. **Hands off.** After "Now hands off me", touches finishing late still count as touches. The 30 s quiet window opens only once nothing has been touched for 3 s (`--settle-seconds`).

**What it reads:**
- the four pad candidates, each probed with both pulls (a driven line is a pad's chip, and its level is its rest);
- the button (line 99), the reset (line 100) and the privacy switch (chip 1, line 9), where the pins file names them.

**When it passes:**
- two or more pads, each touched twice or held 0.5 s, and still in the quiet window, as `steps.sh` judges;
- the button and the reset each pressed;
- the privacy switch moved, on HAT v2 at both its ends (24 Dec): a slide nobody moved is a check not made, and with its line shorted to ground it would read open for good, with nothing else in a run to show it. It is to be left open (`PRIVACY_LEFT`): a closed one fails nothing here but stops the reset, so the lamp asks for it while the person is there, and the status says it during the stress and at the `PASS`;
- nothing stuck.

HAT v1's pins file has to name the button, the reset and the privacy switch; one it does not name fails.

**What it writes:** the pads into the pins file exactly as `steps.sh` step 2 writes them (`head_pads` and `head_rest`, which lamp-controls reads, #711), with the profile kept beside. Every result goes out as `RECORD` lines for `factory.env`.

**lamp-controls is stopped** while the lines are read, so a reset held here resets nothing. It is started again however this ends, also when a run that failed or was stopped ends the reading.

**The touches of a calibration** count for a run started within two hours, so nothing is pressed twice, also after a reboot, but only on the board they were made on (25 Dec; until then a new HAT passed with the touches of the old one). A HAT, or a card, is not changed without switching the lamp off, and the lamp's log tells a reboot from a power-off or a pulled plug. HAT v2 carries the servo adapter, whose USB serial number tells the same HAT after a power-off too. On HAT v1 it is a part of its own: after a power-off the inputs are touched again.

### HAT v1 and HAT v2

**A touched head pad says its number**, "one" or "two" (v2: Touch 1 and Touch 2; v1: by line), in the touch window and while `servo-calibrate.py` counts touches. It cuts a prompt short, so no touch is silent, except the one that opens the touch window: the prompt answers that. The sounds are `factory_number_*.wav`, from `make-prompts.sh`.

The main board decides which lines are read. `factory-run.sh` reads it first (`input-check.py --detect`) and records it as `HAT=`. `HAT=v1` or `HAT=v2` in the run's environment sets it instead.

- **How it is told:** v2's slide switch holds PL4 (chip 1, line 4) at a level in either position, through the HAT's 10 kΩ pull-up or the switch's ground. On v1 nothing is wired to PL4, so it follows each pull. PL5 (BT_3) is read beside it for the record. Both are read as inputs only.
- **HAT v1:** everything above.
- **HAT v2** ([`../hat-v2/pinmap.md`](../hat-v2/pinmap.md)):
  - **Pads:** Touch 1 and Touch 2, chip 0 lines 99 and 98, LOW when touched, with a pull-up. Both must pass.
  - **Buttons:** BT_2 (PL12) is the main button, recorded as `BUTTON_PRIMARY`. BT_3 (PL5), recorded as `BUTTON_BT3`, has no product role yet: it is pressed as v1's reset is, and it ends a calibration. Both must be pressed.
  - **Slide switch:** PL9 and PL4, recorded as `SLIDE_SWITCH` (moved or not, and an end that never moved is named). It fails when either end never changed, and with both ends low at once, a short: where it starts, or at any poll of the waiting, touch or hands-off window.
  - **Filter:** every v2 input is read as the hardware team's handoff of 8 Dec reads it (`hat_inputs.py`, `hat_test.py`). A pad counts as touched after 80 ms LOW and as released after 100 ms high, and a new touch waits 250 ms after a release; the buttons and the slide take 30 ms each way. The lit LED ring makes the touch chips blink LOW for a few ms: `input-check.py` drops those blinks, prints how many (`HAT v2 filter: … blinks dropped`) and keeps them in its report (`glitches`). servo-calibrate.py reads the inputs the same way.
  - **Never claimed by the input reads:** line 37 (MUTE_AMP, held only by the run's amp holder below), 96 (the fan's tacho), 97 (ENA_PWR, wired to 3V3), 100 (unused) and PK24 (line 344).
  - **`input-check.py` writes no pins on v2** (`PINS_FILE=not written`). lampOS's wiring for this board is the kit's, next item.
  - **lampOS's Controls gets v2's wiring as soon as the board is read** (`tools/hatv2/hatv2-controls.sh`; `PRIVACY_MAP`, `PRIVACY_PINS`). A lamp set up from the app has v1's, which reads this board's slide backwards: privacy ON reads as open. Until 24 Dec the run changed it only once the inputs had passed (from 19998 on) or at the end of a passed run, so a lamp that failed before that kept it from its next power-on. Now such a lamp is left with the slide the right way round and with lampOS's mark of a HAT v2 lamp, so that its updater holds the rename. A run that ends before that is done asks the files, not the mark, and writes them as it ends.
    - **A build before 21233 is tested as it is,** and ends `PARTLY TESTED`: the lamp updates itself after that and passes with one more run ("An older card", above). No new card.
    - **A HAT v1 board with v2's wiring on its card** (the card, or the HAT, was in another lamp) gets the lamp's own two files back in one step (`hatv2-controls.sh stock`), since v2's reads its slide backwards too, and the mark taken away. When the card has more of HAT v2's on it (its services, its sound), the run then fails: flash the card again.
    - The lamp's own files are kept as `controls.before-hatv2-dev.json` and `controls-pins.before-hatv2-dev.json`. The second is that mark.
    - v2's are Touch 2 on line 98, named `head-1`, no buttons and no reset (line 100 floats on v2 and reads as phantom presses), and the slide. Controls starts only when `controls.json` and `controls-pins.json` name the same buttons and pads, place by place, and the stock `controls.json` names a button, so both files are replaced in one step.
    - Before that, the lamp's own Controls is asked whether it starts on the two (its `replay`). If not, nothing is replaced and the run fails.
    - **The renamed lampOS** (23970 and later) reads all of v2 itself. There one file is written, `/etc/pai/controls/controls-pins.json`, in the form lampOS's updater gives such a lamp: the slide, `button_chip` with BT_2 on chip 1 line 12 and BT_3 on line 5, and Touch 2 under the first pad's name in `controls.json`. Its own is kept as `controls-pins.before-hatv2-dev.json`, and a file that is right already is left as it is. The kit's own readers of BT_3 and the slide are not installed there, and are deleted if they are still on the lamp.
  - **Privacy slide:** privacy ON is the slide's position 2, PL9 high and PL4 low (the hardware lead, 9 Dec, read on a v2 lamp). From build 19998 ([#9964](https://github.com/autonomous-ai/lampOS/pull/9964), `V2_PRIVACY_FROM_BUILD`) lampOS takes v2's section in the pins file as written: `{"chip":"/dev/gpiochip1","line":9,"active_low":false,"pull":"up"}` (PL9 HIGH muted, so a lost contact or a slide between positions reads muted too). Updates and the reset keep it. Before 19998 it takes only v1's, chip 1 line 9 LOW muted, and any other section fails the whole pins file. Such a lamp gets the **early way** (`HATV2_PRIVACY_WAY=dev`): `lamp-dev-privacy` reads the slide, and a drop-in, `zz-hatv2-dev.conf`, has lamp-controls take it from there (`--privacy-from`). The drop-in replaces lamp-controls' `ExecStart`, so lampOS's updater refuses every round on that lamp, and it stays on its build until it is flashed again. **Flash v2 lamps with the card image of 21233 or of a later build**, as above.
  - **The HAT's USB cable belongs in the Orange Pi's socket right under the blue one, never in the blue one.** That is bus 1; the two sockets beside them are fine too (bus 3). The HAT's hub is USB 2.0 and brings the camera, the servo board and, without a ReSpeaker, the voice's microphone. The blue socket has its own lines for USB 3.0, but its USB 2.0 lines go to the OTG controller (bus 5, or 6; the Orange Pi 4 Pro manual v1.4, 5.3.1, and the board's schematic, sheet 21), which is no host until the image's own script makes it one. So there the servo board comes up 10 s or more later than in the others, where it's there after 3 to 6 s. lampOS's body starts at about 11 s and gives up after three tries, so it can be left without its servos. The run reads where the servo board is and records `USB_HAT` (`ok` or `LATE`, with its place). A late one shows as a `WARN` in the status, before anyone calibrates and again with the `PASS`; it fails nothing (25 Dec: 8 of the 37 HAT v2 lamps tested so far).
  - **Both microphones are found and heard** before anything moves (`MIC_1`, `MIC_2`: which card, and its level), by `tools/hatv2/mics.py`, on every run. lampOS's own `asound.conf` puts mic 1 (`device_micro1`, the room's) on v1's C-Media card, so on v2 it is deaf until the setup below (lamp-17f0, 10 Dec). Mic 2 (`device_micro2`, the voice's) is the ReSpeaker Lite, or on the basic variant the one USB mic of any make that is not the camera's or the DAC's; mic 1 is the onboard codec, or the DAC's own input when a mic on CN1 is heard there. Every lamp has both (the hardware lead, 11 Dec), so nothing stands in for a missing one: without the USB mic the run fails and says what it saw on the HAT's USB port 2, such as a mic that connects as low-speed (its two data wires are likely swapped, lamp-776b). A mic that gives no audio or a flat line fails the run.
  - **The speaker is set for the run only** (`SPEAKER_LEVEL=70% (HAT v2: …)`, `LAMP_VOLUME=not set`). v2 has no C-Media speaker and lampOS has no v2 audio yet, so the run plays its prompts the way [`../hat-v2/docs/03_CHUC_NANG.md`](../hat-v2/docs/03_CHUC_NANG.md) (3.2, 3.3) does:
    - the ReSpeaker Lite (card `Lite`, 16 kHz only) through the softvol `HAT Volume`, at `LAMP_VOLUME`;
    - or, on the **basic** variant (the handoff's `asound.conf.basic`; `HAT_V2_AUDIO=basic`), the USB DAC that drives the amp in the ReSpeaker's place. `tools/hatv2/dac.sh` finds it on every run, whatever its make: the one USB sound card that plays and is neither a camera nor the voice mic (so far the AB17X, `001f:0b23`, on lamp-1baa, lamp-b841 and lamp-879b). It writes `/etc/udev/rules.d/90-lamp-hat-dac.rules` for that card's USB id, so the card is `lamp_dac` now and after each boot, and waits until the renamed card answers. No such card, or more than one, fails the run with the USB cards it saw. The DAC's own level in alsamixer (its first playback volume control, `Headset` on the AB17X) goes to what its make plays at (`dac.sh`, `level_of`): **the AB17X at step 111 of 120, which is 92 in alsamixer and −4.5 dB** (the hardware lead set it by ear on lamp-0a1f, 30 Dec: "use that volume as default for ALL lamp has same DAC type"; it was 70 %, −18 dB, from 23 Dec), any other make at 70 %. `DAC_LEVEL=...` at the start gives another, as amixer takes it. It's stored with `alsactl store` and set again by the card's rule, so it holds across boots (the lampOS app volume is apart from it) (the AB17X dropped off USB for a second there on lamp-17f0: the run waits up to 10 s for it and records `DAC_DROPPED`) and the softvol on the HDMI card to `LAMP_VOLUME`, as lampOS's speaker will be;
    - the TPA3138 amp unmuted while a prompt plays on either card (line 37, MUTE_AMP, held low; high again after 2 s of quiet, and when the run ends). The run waits for the holder to own line 37 and fails, with the holder's reason, if it cannot (the prompts would be silent).
  - **lamp-controls is held off until the next boot** (`CONTROLS=held off until the next boot`). It reads v2's floating line 100 as v1's reset button ([#9865](https://github.com/autonomous-ai/lampOS/issues/9865)), and it holds line 37. A runtime drop-in (`/run/systemd/system/lamp-controls.service.d/zz-factory-hat-v2.conf`) with a condition that never holds stops anything from starting it again during the run, including `lamp-voice`, which wants it; the run does not start it at the end. A reboot clears `/run`.
    - Only the run's `aplay` sees it: an `aplay` first on `PATH` gives it its own `.asoundrc` in `/var/lib/lamp-test/hat-v2-audio`. lampOS's `/etc/asound.conf` is not touched, and nothing is kept after the run.
    - lamp-controls holds line 37 as a v1 pad, so it stays stopped for the run; a passed run's setup starts it on v2's lines.
    - The first prompt (`factory_run_start`) plays before the board is read, so on a lamp without v2's sound it is silent and is said again once the speaker is set. So is `factory_failed` when a run fails in its checks (the camera, the build): read the run's status instead.
  - **A passed run ends with the lamp's lampOS setup** (`tools/hatv2/hatv2-setup.sh`, recorded as `HATV2_*`; [#9865](https://github.com/autonomous-ai/lampOS/issues/9865)). lampOS has no v2 support yet, so the kit sets up each v2 lamp itself. It runs after the last prompt, and the run's amp holder hands line 37 over first. A failed setup fails the run. The reset and lampOS updates keep it all. By hand: `sudo bash hatv2/hatv2-setup.sh`, safe to run again. It installs:
    - **the HAT's overlays** (`uart7`, `pwm5`), from the lists in the hardware team's `setup_hat_test.sh` but without its `apt-get`: the image has the packages, and a lamp on its hotspot has no internet;
    - **the hardware team's `lamp-amp-auto` and `lamp-fan`** (`hatv2/code/`, from the 8 Dec handoff). The amp's unit is theirs with this board's sound cards and the path of the gpiod stand-in written into it. They were in a drop-in until 24 Dec, which lampOS's rename sets aside with every drop-in of a `lamp-*` unit: from its next start the amp then stayed muted. A rerun takes that drop-in away. The fan follows temperature (pwm5 is live: the run checked it at its start); On a renamed lamp the drop-in `lamp-amp-auto.service.d/zz-hatv2.conf` is lampOS's own and stays as it is (until 30 Dec the setup took it away, and lampOS does not write a file again that it has on record). lampOS writes silence to the speaker all the time, so `lamp-amp-auto`, which goes by the sound card, never mutes there; from [#13268](https://github.com/autonomous-ai/physical-ai/issues/13268) on lampOS's own speaker program is to take line 37 and mute the amp when nothing is to be heard. The setup takes either holder, and `HATV2_AUDIO` says which.
    - **`/etc/asound.conf` on the ReSpeaker Lite under lampOS's names.** It keeps v1's shape, a softvol over a plug; lampOS's own `pro-respeaker-lite` dmix makes lamp-voice exit. On the basic variant, `asound-basic.conf`: the speaker on `lamp_dac` in the same shape, and `lamp-amp-auto` watching `Lite,lamp_dac`, as the handoff's installer notes. lamp-voice keeps its speaker stream open, so the amp stays unmuted while lamp-voice runs (lamp-1baa, 10 Dec). Either way mic 1 and mic 2 go on the cards `mics.py` found (above);
    - **gpiod for `lamp-amp-auto` and `lamp-hatv2-reset`:** python3-libgpiod when the image has it, or else the kit's stand-in `hatv2/py/gpiod.py` (the part of libgpiod 1.6 they use, on the kernel's GPIO device) on their `PYTHONPATH` (`HATV2_GPIOD`; in the amp's unit itself, in a drop-in of the reset's). lamp-1baa's image has none. `lamp-fan` runs either way; without libgpiod it only stops reading the fan's speed;
    - **lamp-controls on v2's lines and the slide** (`hatv2-controls.sh` again, above). On lampOS's own way (`HATV2_PRIVACY_WAY=lampOS's own`) with the board profile `/etc/autonomous/hardware-profile` (`pro-respeaker-lite` on the ReSpeaker; none on basic, which has no lampOS variant yet), and what an earlier early way left on the lamp is deleted, its privacy reader too: lampOS holds a lamp that still has it.
    - **the reset button, BT_3 (PL5),** through `lamp-hatv2-reset` (the renamed lampOS's Controls reads BT_3 itself): held 5 s and let go on a set-up lamp, a factory reset, as v1's reset under lampOS. It stops lampOS's updater, once no update is under way (it waits 3 minutes at most), then the lamp, and runs `lamp-setup reset-now` as `RESET=yes` does. A button read pressed through its first second resets nothing until the service starts again, and a lamp not set up has nothing to reset.
    - **the USB sound board's level, each time the board appears** (basic; 25 Dec). After a power-on the AB17X drops off USB at its first sound and is back a second later as a new card, at 100 %: what `alsactl` had stored went to the card that was gone (lamp-32d1, over its hotspot: 17 dB louder than its run had set it). `dac.sh` now writes the level into the card's udev rule (`lamp-dac-level`), and the setup tries that rule on each lamp (`HATV2_DAC_LEVEL`). It fails nobody yet; a level that is not kept is said beside the PASS. Seen on a lamp after a real power-on: it dropped off at its first sound and was back at 70 % by its rule (28 Dec). What sets the drop off is the amplifier: half a second after it switches on for the first time since the power-on the board drops off USB, whatever is played, and never again after that. With the amp muted it stays (lamp-d152, 28 Dec). So `lamp-dac-wake.service` plays silence on the lamp's own sound path at the start, before the voice: on lamp-c200 the drop was over 17 s after the start, and the first words after a real power-on were heard.
    - **a login on UART7** (25 Dec, the hardware lead: on by default, some developers need it; the connector itself is fitted on demand): `serial-getty@ttyS7` on header pins 8 (TX) and 10 (RX), 3.3 V, 115200 8N1, user `orangepi` with its password (`hatv2/serial-getty-uart7.conf`, recorded as `HATV2_UART`). The image's own serial-getty would leave the port at 9600 and let `orangepi` in without a password. Boot messages don't come here, only on the board's own debug port. To use the port for a part of your own: `sudo systemctl disable --now serial-getty@ttyS7`. A lamp set up before 25 Dec has none: run `hatv2-setup.sh` on it again. It is the first thing a factory run does (28 Dec, the hardware lead: "move the enable UART to first step"). The port's overlay is read only at a boot, so a new lamp has the login after the one restart the run does anyway for the fan, from then on at every boot, and no other restart is needed. During the run it can be the run's own unit, `uart7-console`; the last step puts the lasting one in its place, and whoever is logged in then logs in again.

    A rerun on a lamp set up this way holds `lamp-amp-auto`, `lamp-dev-privacy` and `lamp-hatv2-reset` off before the board is read (`V2_OWN_HELD`), so the run gets v2's lines; the setup at the end lets them go, and a failed run starts them again.

    On the early way it stops before changing anything if this lampOS's lamp-controls has no `--privacy-from`. Once installed, the setup fails if a microphone does not open, or the speaker in the formats lamp-voice asks for.

`input-check-test.py` checks both boards and the v2 filter on stand-in lines: `python3 input-check-test.py`.

## `tools/measure.py`: how strong the speaker and the microphones are

Until 25 Dec the kit asked only whether each of them lives. The hardware lead's word on [#12331](https://github.com/autonomous-ai/lampOS/issues/12331), section 1: measure them. **This version writes numbers down and fails nobody.** There is no limit yet.

Two lines that the run says anyway are said while both microphones listen: "Camera and speaker checked. Checking my servos." (the arm folded and let go) and the one before the arm stress. That is about 5 s more for each.

| Key | What it is |
|---|---|
| `SPEAKER_DB` | the line as the room microphone hears it, as if its file were at -20 dBFS: how strong the speaker is. 6 dB less is half the sound pressure |
| `MIC_VOICE` | whether the voice microphone heard the line. **Never its strength:** its chip evens levels out |
| `SPEAKER_DB_2`, `MIC_VOICE_2` | both again, with the second line: how well two takes agree |
| `MIC_ROOM_DB` | the arm's own noise in the first 90 s of the stress test, at the room microphone. The speaker has no part in it, so with `SPEAKER_DB` it should tell a weak speaker (only that one low) from a weak room microphone (both low) |
| `ROOM_MIC_GAIN` | HAT v2: that microphone's gain, set to 10 (30 dB) by its card's name. It stays at 0 on a lamp whose camera comes up as a sound card first. Set again and stored by `hatv2-setup.sh` |
| `SPEAKER_LEVEL_WAS` | HAT v1: the speaker's level before the run set it. In a rerun after a power-on it shows a lamp whose start does not set its level |

- **In place of a number:** `not heard` (a match under 0.4, or under 3 dB over the room; for the ReSpeaker a rise under 5 dB) or `not checked: <why>`, which is no pass: a match of 0.4 to 0.7 (somebody else spoke, or the line is broken up), a clear match in a room that was as loud just before it, more than 1 % of the samples at the microphone's ceiling, HAT v1's gain not set as asked, a busy card, the privacy slide closed. The slide is asked before, every second or so meanwhile, and after. Once it is closed the listening stops and what was heard is thrown away.
- **A part that looks dead** (a flat line, no such card, a speaker that does not open, a line that neither take heard) is said beside the `PASS`, `; WARN look at it: ...`, and kept as `LOOK_AT`. It holds nothing up: look at the lamp.
- **What the numbers cannot tell:** a weak voice microphone; one dead speaker of two (only 3 to 6 dB less); on HAT v2 the sound the customer gets, since the run plays through its own sound path and the shipped one (`/etc/asound.conf`, `lamp-amp-auto`) is another, not measured yet.
- **Not known yet:** whether the arm is clearly louder moving than still at that microphone (compare `MIC_ROOM_DB` with its `still`): only then does it tell the two apart. How a HAT v2 lamp reads.
- **Tried on one HAT v1 lamp (25 Dec):** the same line twice read the same to 0.1 dB, a copy of it 19 dB quieter read within 0.5 dB, and the speaker turned from 100 to 24 % (28 dB) read 28.5 dB lower. At the factory's level nothing was too loud for the microphone. A line takes about 5 s longer than without.
- **The line is said once** whatever becomes of the measurement, and no sound is kept: the numbers are in the record and in `measure.jsonl` beside it, with a copy in `history/`. HAT v1's room microphone has its gain control off and its gain down while it listens; both are put back.

**How a limit is to be made:** from at least ten lamps known to be good, never by guess. Good: a person heard it speak and be heard at 1 m, and nothing was repaired since. Each kind has its own (HAT v1 with the new speaker, with the old one, ReSpeaker, USB DAC): `results.py --key SPEAKER_DB,SPEAKER_DB_2,MIC_ROOM_DB,SPEAKER_LEVEL,ROOM_MIC_GAIN,HAT_V2_AUDIO` lists them.

**The ring, by hand only.** `measure.py ring` has the head's own camera look at the lamp's base while the ring shows each colour twice, then one LED after the other: `RING_LEDS` names the dark ones, `RING_R`, `RING_G`, `RING_B` and `RING_W` say how bright. Only on a **v2 arm** (`ARM=v2` in the record, or `ring v2`), folded on its rest, since a v1 arm's folded camera looks into the room. Stop lampOS's voice first; it stops the waking face by itself (`RING_STOPPED`). No lamp has been measured with it yet: `not checked: the camera's curve` means that this camera needs another `GAMMA` in the program. Compare only lamps of one colour, looked at in one exposure step (`RING_LOOK`).

```bash
sudo python3 measure.py ring             # on the lamp, the arm folded, nobody's hands on it, lampOS's voice stopped
sudo python3 measure.py sound /var/lib/lamp-test/prompts/factory_checks_done.wav device_cmedia device_micro2     # HAT v1; v2: sndi2s4 Lite
python3 tools/measure-test.py            # on a computer, with stand-ins
```

## `tools/ring-check.py`: the ring, each colour within 4 s

```bash
sudo python3 ring-check.py               # a set-up lamp: the ten colours, 4 s each at most
sudo python3 ring-check.py --within 2    # a stricter bound
```

- **The bound:** the hardware process's ring check (the hardware lead, #3530, 27 Oct). lamp-selftest's ring allows 1 s (`DRAWN_WITHIN` in `crates/selftest/src/ring.rs`); on lamp-29e7 on 7071 it failed three runs in a row with colours late.
- **How:**
  - Each of the self-test's ten colours is asked for exactly as lamp-selftest asks: `lamp_msgs/Light` (`pai_msgs/Light` on the renamed lampOS) on `light/test`, level 3, asked again every second.
  - It is seen on `light/drawn`, from the ring owner's own write receipts.
  - The bus is spoken directly (docs/bus.md), because the image has no `lamp-bus` binary.
- **Records** `RING` and `RING_DRAW_S`, each colour's time.
- **Exit:** 0 all in time, 1 some not, 3 none drawn (the privacy switch closed, or a turn owns the ring).
- **Test:** `tools/ring-check-test.py` tests it against a stand-in ring owner (no lamp).

## `tools/head-nudge.py`: a head off its stop

```bash
sudo python3 head-nudge.py --dry-run            # read and print the plan, write nothing
sudo python3 head-nudge.py --id 5 --target 2010 # head pitch down, then let go
```

- **What it writes:** only RAM registers (torque limit 48, goal 42, torque enable 40), never EEPROM.
- **How it moves:** the torque limit is capped at 50% first, then the goal moves 3 counts every 80 ms.
- **When it stops:**
  - load at 45%;
  - lagging the goal by 40 counts;
  - 55 °C;
  - 30 s;
  - settled for 1 s.
- **How it ends:** always with torque off and the limit put back.
- **The target:** a servo under so small a push holds about 16 counts short, so `factory-lamp.sh` aims at 2010 to rest inside the body's 1760..2020 home range. On lamp-3e83: 2102 → 2026, peak load 9%.

## Five lamps at a time

One hardware builder per lamp (`hw-member1` … `hw-member6`), each with its own
person or one person for all five. Each runs `routine-run.py` on its own lamp
under that lamp's lock. Two things are the station's to keep apart:

- **Audio:** a lamp's self-test listens to its microphones, and its speaker
  check reads its own last speech, so another lamp's prompt or speech nearby
  can colour it. Start the five runners about two minutes apart, so no two
  self-tests overlap. Or seat the lamps far enough apart that one doesn't hear
  another.
- **Hands:** the head pads, button and switch steps need a person at that
  lamp. One person for five lamps means staggering them anyway.

## `tools/heat-steps.sh`: what one fan holds

Stress on 2, 4 and 8 cores in turn, the CPU zone and the clocks read every
second, with burn-in's 85/88 °C guard. A qualification aid for the fan
question (#1852), not a pass/fail. On lamp-dbda (one fan, 20 Oct): 2 cores
peak 77 °C, 4 cores 82 °C, 8 cores reached the guard, on the hottest zone of
all. The CPU zone alone held 8 cores at 79 °C in burn-in v1.2.
