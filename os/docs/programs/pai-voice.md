# Where to look for `pai-voice`

Software V2 used a single voice service. In Software V3, follow the [spoken answer](../voice-path.md) through the programs that now handle each step.

- **No microphone input** — Check [permission](pai-gate.md) and [sound](pai-sound.md).
- **Missing or late words** — Follow the turn in [hearing](pai-hear.md).
- **A question goes unanswered** — Check the verdict in [mind](pai-mind.md).
- **A reply is silent or cut short** — Compare [speech](pai-speak.md) with [playback](pai-sound.md).

The name survives in `pai-voice.slice` and some configuration paths. Neither starts a voice process.

[All packaged programs](README.md)
