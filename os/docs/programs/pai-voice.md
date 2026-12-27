# `pai-voice` in development

The [package manifest](../../deploy/package-binaries.json) keeps this executable for development. On a lamp, follow the signal through these programs.

1. [`pai-sound`](pai-sound.md) captures microphone 2 and removes the lamp’s playback.
2. [`pai-hear`](pai-hear.md) publishes the turn and the spoken line.
3. [`pai-mind`](pai-mind.md) decides whether to answer.
4. [`pai-speak`](pai-speak.md) accepts `speak/say` and sends samples to [`pai-sound`](pai-sound.md).

[`pai-gate`](pai-gate.md) grants permission to sense. [`pai-light`](pai-light.md) draws the ring.

[All packaged programs](README.md)
