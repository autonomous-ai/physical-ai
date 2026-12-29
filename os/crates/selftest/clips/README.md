# The clips of the updater's private voice question

One opening ("Hey Lamp, can you repeat just these two digits,") and the ten
digits, each on its own, for `pai-selftest --private-question` to put together.
The two digits are chosen anew at each attempt.

**Form:** raw PCM, no header, mono, signed 16-bit little-endian, 16 000 Hz.

| file | samples | sha256 |
|---|---|---|
| opening.pcm | 50155 | b81de4f032f772554f1872d1b9e10b6ddd70bc7b88d1f15ef482b5578e5b9d91 |
| zero.pcm | 9102 | 0a4fedb0e6cb27609c98f64b8908ed3f8e6cea15bf624a2d5a86721d90744419 |
| one.pcm | 6398 | 9d39890a4016c32345ec993c6cdb8eab4c6657470cb99ef1d258703421879973 |
| two.pcm | 8359 | 6327f3be7565aed2df6ebd376b20817d5068dc48a163477880bfa8fab44d3fb2 |
| three.pcm | 8844 | 90d773ba324100c28c56f1be92ca20d3531c1c74958527387c242374ba171e5b |
| four.pcm | 8359 | 2315bc5979d8c1ff29a5a63901a64cf368b9d016e7c6f6a629bebc11f9298abc |
| five.pcm | 8702 | 0d2a69256ee906d24dde49edc1f3d5cde5af7e059e0c498a7006476f3dbb003e |
| six.pcm | 10588 | da3466978c71f5ed17de95b0766ebab52f24c44a39b49c5f52442da9e6b9f3a3 |
| seven.pcm | 8678 | 45b2b1c90987325805b4fabc8a21a847d76478f8af81dea4232f3223b41965ae |
| eight.pcm | 6873 | db0340896db9e6751511e903153e845417f347e9e285e84cfa9ee58b884bdcb2 |
| nine.pcm | 8916 | b0864ca4d5b640e38ea4e8953478fefc8d20fd89dfddb45644752f384dc7e9b7 |
**Source:** made by us with Piper (the `piper-tts` package) and its voice
`en_US-ljspeech-medium` from `rhasspy/piper-voices` (MIT). The voice was trained
on the LJ Speech dataset, which is in the public domain (read by one LibriVox
reader, not by anybody of ours). Piper itself is GPL-3.0; it is a tool at our desk
and is not shipped. Each text was synthesised alone, brought to 16 000 Hz with a
windowed sinc filter, and cut to its sound (level over 200 of 32767) with 20 ms
left on each side. Piper's output varies from run to run, so these files are the
record: making them again gives other bytes.

**Tried as:** 200 ms of silence, the opening, 150 ms, the first digit, 150 ms,
the second digit, 500 ms. All 100 pairs were written word for word by an offline
recogniser (faster-whisper `base.en`). The lamp's own hearing, which is in the
cloud, has not heard them.
