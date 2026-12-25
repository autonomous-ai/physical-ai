# New lamp plays

Build 3h is `d5f23d0e952f873a32322b555bc8261ef3f0404c`. Use the tests at `039c1156` for the original setup page. The page-only change is `1833059c`. The face input build adds one test binary to the same tree. It changes no lamp program.

## Phone

In `os/`, run these with Node, Playwright and its WebKit and Chromium browsers installed.

```sh
cargo build --locked -p pai-setup --example phone-setup
SETUP_BIN="$PWD/target/debug/examples/phone-setup" node tools/setup-plays/phones.cjs 1 120 4 > /tmp/phones.jsonl
```

The arguments are the first and last seed and number of concurrent phones. The optional PW_WEBKIT and PW_CHROMIUM variables select local browser executables. Keep Playwright on NODE_PATH if installed elsewhere. Use seeds 41–80 for the two transitions under test.

Every browser gets a fresh private directory and a loopback-only setup server. It runs the product page, HTTP handlers, input validation, two-second start delay, join decision, rollback, status and settings writes. The radio implements the Host interface. Its scan includes a duplicate and a stronger alternative. The selected network and password must produce the expected configuration. Setup sees either a simulated station connection or two wrong-key events. The account URL supplies a dummy voice key. The test never joins a network, talks to an account, changes host services, or uses a camera.

Check the visible heading against phase, run and saved marker at each transition, then verify saved settings. Each step in the results is [action, heading, phase, run, marker]. A retry that ends connected but shows a previous failure while joining fails. For a power cut, kill just the setup process after Wi-Fi configuration was written and before setup completed. Start a fresh service on the same port and files. Allow 83 real seconds for an actionable page. A manual refresh after that is diagnostic only.

## Which results to compare

- `results/plays.jsonl` contains the complete baseline, from the driver at `039c1156`. It re-selects the person's home network when the retry form comes back. The initial browser calibration had 16 wrong-cased Playwright profile names and 19 failed checkbox mouse clicks. The complete run used the registered profile names and tapped the label. The calibration is outside the score and its stops are in `results/harness-stops.jsonl`.
- `results/password-only.jsonl` uses the updated driver on the original page. The person changes only the password. With an alternative network first on the list, retry silently changes the selection.
- `results/recheck.jsonl` uses that same driver with the page fix. A person can retry by changing just the password or, after a restart, pressing Set up again. The two rechecks are diagnostic and do not change the baseline.
- Opening the bare URL in both browser engines without supplying a key separately produced “the lamp needs its voice key”. The scored tests start at the documented account link.

## First conversation

For seeds 81–120 pair the browser result with the same seed on a new virtual lamp. These are separate processes. The first conversation starts with `pai-sim --brain --new`, after the point represented by the setup marker. The model is scripted. The fixture cannot judge spontaneous conversation or actual novice comprehension.

The first camera helper read the face topic on the host clock. Its 20 invalid attempts are in `results/camera-clock.jsonl`. The second build at `55ec6a19` attaches to the same scene clock and boot ID as the lamp and logs whether the recognition result includes a name, person ID and track.

The plays workflow reads the plan in `../brain-v3-acceptance/plays.json`. The second-person scenes require the world to go from one person to two and back to one, a reply to each introduction and a single first talk. They do not test account invitations or microphone speaker identification. In the face scenes a person asks explicitly, leaves and returns under a new tracking ID. The companion feeds a synthetic unit vector when a face is in view to the simulator's own recognition service. It provides no identity and no known event. Look for the same name on the independent service probe after return, recognition in world state and a recorded face in setup.

With the four plays artifacts unpacked in a folder, run `python3 tools/setup-plays/score.py FOLDER /tmp/phones.jsonl --faces REPEAT_FOLDER --out /tmp/results.jsonl`. A missing segment is a miss. Keep unsuccessful harness starts separately. The six groups are consecutive blocks of twenty, starting at 1.
