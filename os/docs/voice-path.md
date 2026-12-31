# Follow a spoken answer in Software V3

Start with the last thing that worked. Did the lamp hear a line, decide to answer, produce sound, or play it? Each step leaves different evidence. On a developer machine, [try a typed question first](brain-v3-start.md#1-get-a-lamp-on-your-laptop). That exercises the reply path while bypassing the microphone.

## From a voice to a reply

| Check | Where to look | What it establishes |
|---|---|---|
| Can the lamp listen or speak? | [`pai-gate`](programs/pai-gate.md) publishes `gate/senses`, `gate/may_say` and `gate/hold`. | Check the privacy slide, mute and any hold before diagnosing a silent turn. Leave the person's choices in place. |
| Did sound arrive? | [`pai-sound`](programs/pai-sound.md) captures the head microphone and publishes `mic2/audio`. [`pai-name`](programs/pai-name.md) listens for the name. | A name detection alone says nothing about the words that followed. |
| Did the lamp get the words? | [`pai-hear`](programs/pai-hear.md) publishes the turn on `hearing/turn` and the recognized line on `hearing/line`. | Follow the same line ID through recognition and any correction. A line can be a conversation between other people. |
| Was it addressed to the lamp? | [`pai-mind`](programs/pai-mind.md) publishes `call/verdict` and decides how to respond. | A settled verdict can explain why the lamp stayed quiet. [`pai-thought`](programs/pai-thought.md) considers what to do on the lamp's own initiative. |
| Did the answer reach speech? | [`pai-speak`](programs/pai-speak.md) accepts `speak/say`, turns the words into samples and sends them on `speaker/play`. | Acceptance means the request reached speech. A pause, stop or cancellation can still intervene. |
| Did playback advance? | [`pai-sound`](programs/pai-sound.md) reports `speaker/played`. `pai-speak` reports what was said on `voice/line`. | Match the playback report to the request by its `of` field. To check the sound in the room, see the [speaker check](speaker-check.md). |

**To make the lamp speak from an app**, call [`voice/say`](../../sdk/reference/services.md#topic-voice-say).
The bridge asks `pai-act` for a turn on the app’s behalf. Only `pai-act` and
`pai-mind` can call the lamp’s private [`speak/say`](../crates/speak/src/serve.rs) action.

**To follow a conversation from an app**, subscribe to `voice/heard` and `voice/said`. In Software V3
[`pai-bridge`](../../sdk/bridge/src/talk_lines.rs) makes those events from
`hearing/line` and `voice/line`. Match them by request number when available.
The raw `hearing/line` stays on the lamp. For a line marked `care` or `harm`,
the app gets no words and no reply.

For an interruption, [`pai-stop`](programs/pai-stop.md) listens for a possible “stop” or “wait” over the lamp's own speech. [`pai-hear` checks that short piece of audio](../crates/hear/src/word.rs) separately and reports it on `hearing/word`. Keep ordinary transcription checks on `hearing/line`.

A typed line can also come from `pai-mind`. For a microphone test use the [conversation instructions](brain-v3-start.md#2-have-a-conversation). Only inspect recordings you have permission to use. Keep people's words out of issue reports.

## Which service should I check?

On a Software V3 lamp, these read-only commands show the service states. On the virtual lamp use the [virtual lamp guide](brain-v3-try.md) instead.

```sh
systemctl is-active pai-gate.service pai-sound.service pai-hear.service
systemctl is-active pai-mind.service pai-thought.service pai-speak.service
```

The results follow the order of the arguments. A running service can still be waiting for permission or input. For a local check of just one step, each [program page](programs/README.md) includes a way to run it alone.

## Reading older instructions

Software V2 on customer lamps used `pai-voice.service`. Software V3 retires that unit. A missing old unit is expected. Use the [installed service list](../crates/update/src/install.rs) and [package manifest](../deploy/package-binaries.json) for the build you are diagnosing.

| Name you may still see | Meaning in Software V3 |
|---|---|
| `pai-voice.slice` | A systemd resource group used by [sound](../deploy/product/pai-sound.service), [hearing](../deploy/product/pai-hear.service) and [speech](../deploy/product/pai-speak.service). |
| `voice/now`, `voice/state`, `voice/phrase`, `voice/saying`, `voice/line` | Topic names retained by `pai-speak`. The prefix does not identify the executable. |
| `voice/say` | Apps still call this through the bridge. On the lamp’s internal bus, Software V3 uses `speak/say`. |
| `/etc/pai/voice` and `/var/lib/pai/voice` | Configuration and migration paths. The [switch procedure](../tools/brain-v3-arm/lamp_side.py) checks the old mute record. Preserve these files. |

For changes to the interface, use the [numbered contract notes](contract/README.md). Older designs, pilot logs and test commands refer to the revision they describe.
