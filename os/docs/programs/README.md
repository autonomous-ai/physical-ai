# Lamp programs

Follow a spoken exchange through [sound](pai-sound.md) → [hearing](pai-hear.md) → [mind](pai-mind.md) → [speech](pai-speak.md) → [sound](pai-sound.md).
[Gate](pai-gate.md) controls permission to listen or speak. The former [`pai-voice`](pai-voice.md) executable is for development.

The [package manifest](../../deploy/package-binaries.json) lists these core and optional programs, including helpers.
Run each check from `os/` in a checkout with the pinned models. Some commands target one module or integration test.
The body supervisor and worker share a package.

| Program | One job | Check from `os/` |
|---|---|---|
| [`lamp-update`](lamp-update.md) | checks and installs releases for the lamp’s channel | `cargo test --locked -p pai-update --bin lamp-update` |
| [`pai-act`](pai-act.md) | gives each device a turn and reports how each request ended | `cargo test --locked -p pai-act --lib` |
| [`pai-air`](pai-air.md) | measures the air in the room | `cargo test --locked -p pai-air` |
| [`pai-apps-manage`](pai-apps-manage.md) | manages installed Store apps | `cargo test --locked -p pai-apps --test it manage::` |
| [`pai-attention`](pai-attention.md) | chooses where the lamp looks | `cargo test --locked -p pai-attention --lib` |
| [`pai-body`](pai-body.md) | directs motion and reports the state of the joints | `cargo test --locked -p pai-body` |
| [`pai-body-worker`](pai-body-worker.md) | runs the supervised motor loop | `cargo test --locked -p pai-body` |
| [`pai-bridge`](pai-bridge.md) | exposes the developer kit’s live bus and viewer | `cargo test --locked -p lamp-bridge --lib` |
| [`pai-bus`](pai-bus.md) | inspects the lamp bus from a shell | `cargo test --locked -p pai-bus --test it cli::` |
| [`pai-cloud`](pai-cloud.md) | connects the lamp to its account through the broker | `cargo test --locked -p pai-cloud --lib onboarding_page::` |
| [`pai-control`](pai-control.md) | connects paired programs to local lamp functions | `cargo test --locked -p pai-control --lib agent_tasks::` |
| [`pai-controls`](pai-controls.md) | reports touches, button presses and the privacy slide | `cargo test --locked -p pai-controls` |
| [`pai-ears`](pai-ears.md) | measures and classifies room sounds on microphone 1 | `cargo test --locked -p pai-ears` |
| [`pai-expression`](pai-expression.md) | coordinates the lamp’s resting pose and visible reactions | `cargo test --locked -p pai-expression` |
| [`pai-eyes`](pai-eyes.md) | tracks people and activity in the camera view | `cargo test --locked -p pai-eyes` |
| [`pai-gate`](pai-gate.md) | controls permission to sense, speak and stop | `cargo test --locked -p pai-gate --lib` |
| [`pai-health`](pai-health.md) | combines component reports into lamp health | `cargo test --locked -p pai-health` |
| [`pai-hear`](pai-hear.md) | turns a person’s speech into a timed line | `cargo test --locked -p pai-hear` |
| [`pai-keeper`](pai-keeper.md) | supervises the lamp’s running parts | `cargo test --locked -p pai-keeper --lib keep::` |
| [`pai-lamps`](pai-lamps.md) | the lamps on one network, talking | `cargo test --locked -p pai-lamps` |
| [`pai-learn`](pai-learn.md) | updates people’s notes and summaries of completed days and weeks | `cargo test --locked -p pai-learn` |
| [`pai-light`](pai-light.md) | chooses and draws the light on the ring | `cargo test --locked -p pai-light --lib` |
| [`pai-memory`](pai-memory.md) | stores and recalls what the lamp has learned | `cargo test --locked -p pai-memory --lib server::` |
| [`pai-mind`](pai-mind.md) | decides when to answer and what to say or do | `cargo test --locked -p pai-mind --test call` |
| [`pai-name`](pai-name.md) | detects the lamp’s name in microphone audio | `cargo test --locked -p pai-name` |
| [`pai-npu`](pai-npu.md) | runs shared inference on the lamp’s neural processor | `cargo test --locked -p pai-npu --lib` |
| [`pai-phonon`](pai-phonon.md) | synthesizes speech locally for the lamp | `cargo test --locked -p pai-phonon` |
| [`pai-play`](pai-play.md) | keeps the retired playback entry point callable | `cargo test --locked -p pai-play --test inactive` |
| [`pai-posture`](pai-posture.md) | reports the lamp’s own posture | `cargo test --locked -p pai-posture --lib` |
| [`pai-records`](pai-records.md) | applies retention to closed voice records | `cargo test --locked -p pai-records --lib` |
| [`pai-same-voice`](pai-same-voice.md) | compares short voice samples | `cargo test --locked -p pai-same-voice` |
| [`pai-schedule`](pai-schedule.md) | keeps track of what is due and announces it | `cargo test --locked -p pai-schedule --lib` |
| [`pai-search`](pai-search.md) | answers short web searches | `cargo test --locked -p pai-search` |
| [`pai-seen`](pai-seen.md) | turns permitted camera observations into activity reports | `cargo test --locked -p pai-seen --lib` |
| [`pai-selftest`](pai-selftest.md) | checks the parts of one lamp and saves the result | `cargo test --locked -p pai-selftest --lib` |
| [`pai-services`](pai-services.md) | manages the person’s linked services | `cargo test --locked -p pai-services --lib` |
| [`pai-settings`](pai-settings.md) | stores guarded changes to local settings | `cargo test --locked -p pai-settings --lib` |
| [`pai-setup`](pai-setup.md) | takes the lamp through first boot and configuration | `cargo test --locked -p pai-setup --lib` |
| [`pai-skills`](pai-skills.md) | runs skills and reports their progress | `cargo test --locked -p pai-skills --bin pai-skills` |
| [`pai-sound`](pai-sound.md) | carries sound between the head and the bus | `cargo test --locked -p pai-sound` |
| [`pai-speak`](pai-speak.md) | turns a speech request into timed speaker audio | `cargo test --locked -p pai-speak` |
| [`pai-stop`](pai-stop.md) | detects spoken requests to stop | `cargo test --locked -p pai-stop --lib` |
| [`pai-surround`](pai-surround.md) | coordinates local setup and maintenance | `cargo test --locked -p pai-surround` |
| [`pai-tasks`](pai-tasks.md) | runs longer jobs and reports their progress | `cargo test --locked -p pai-tasks --lib bus_tasks::` |
| [`pai-thought`](pai-thought.md) | keeps a running interpretation of what is happening | `cargo test --locked -p pai-thought --bin pai-thought` |
| [`pai-turn-end`](pai-turn-end.md) | estimates whether a speaker has finished a turn | `cargo test --locked -p pai-turn-end` |
| [`pai-world`](pai-world.md) | combines observations into a current view of the room | `cargo test --locked -p pai-world --lib` |

## Reading a page

The tables show named bus endpoints in the code. The text covers local devices, files, pipes and sockets.
A dash under Kind means the [contract](../brain-v3-contract.md) gives no kind for that topic.
A dash under a peer means the scan found no matching packaged endpoint.
A program can read its own state. Some endpoints are available only in optional modes or through the developer kit.

For context see the [design](../brain-v3.md), [owners](../brain-v3-owners.md) and [design rules](../design-rules.md).
The [virtual lamp helper](../../tools/program-pages/alone.sh) runs selected programs in isolation.

## Watch a running lamp

From your computer run `pai monitor lamp-XXXX` with the lamp’s name.
[Robot Monitor](../../../monitor/README.md) shows the past ten minutes and lets you inspect a single moment.
It displays camera images and spoken words, so use it only on a lamp you have permission to observe.

## Update these pages

From `os/` run `python3 tools/program-pages/pages.py` to regenerate the index and facts blocks.
Append `--check` to compare without writing. The tool uses Cargo metadata, the Rust scan and the contract.
Review indirect calls in `product_scan` when changing a wrapper. Edit the job in each page’s title.
