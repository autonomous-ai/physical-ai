# The door: `pai-models`

Which model each program asks, and where. The product owner's word (the PM's 05:05, 06:36 and 08:23 on
#12464): a model is one line to swap, and no program holds a rule about model names. The door keeps one
table from program to model and route, and every model call asks it first. It holds no key and makes no
model call: each program keeps its own credential and asks its own model.

```
pai-models --bus-root DIR [--owner FILE]
```

## The table

One line a program, `PROGRAM MODEL [BASE]`, with `#` starting a comment:

- **The robot's lines** are `deploy/robots/lamp/models`, built into `pai-models` as the stream's opening
  is built into `pai-thought`, so a lamp needs no file for them. Today it holds the stream's line,
  `pai-thought qwen/qwen4-35b-a3b https://campaign-api.autonomous.ai/ai/v1/qwen/v1`: Qwen 4 on the
  company relay's Qwen route, where the desk trials asked it (the relay's `.../ai/v1` is the voice's
  DeepSeek route, which refuses a Qwen model: #11876 c7968944048).
- **The owner's file**, `/etc/pai/models` (or `--owner`), goes over the robot's line by line when it is
  there. It is read again at each ask, so an edit takes the program's next call, with no restart.
- **`BASE`** is the model's OpenAI-compatible base: https, or plain http on loopback. With none, the
  program asks the base its own settings name (for `pai-thought`, `second.json`'s `llm_base_url`).
- **Refused**, with the line's number: a line that isn't `PROGRAM MODEL [BASE]`, a name that isn't a
  program's (`pai-` and lowercase letters, digits or hyphens), a program named twice, a word over 256
  bytes, and a base that isn't https or loopback http. A broken robot's table stops the start; an
  owner's broken file is said to the asker, and the robot's line isn't answered in its place.

## `models/route`

A private ask on the bus (`pai_msgs::model_route`, contract 0.44). The callers are the programs that ask
a model: `pai-thought.service` and `pai-mind.service`, as root. Each is answered **its own line only**,
by its unit: `{"program": "pai-thought"}` gives `{"program", "model", "base", "from"}`, with `from`
`robot` or `owner`, or `none` and `model` null when the table has no line for it. A host with no units
(the virtual lamp) is answered for the program it names.

`pai-thought` asks before each of its model calls (`crates/thought/src/door.rs`, `DoorModel`), 300 ms at
most. It makes its chat client again only when the line changed, and says the change in its journal
(`the stream's model is … (the door: the robot's line)`). If the door doesn't answer, it keeps its last
line and says so once; with none yet, the call fails with why. `--model` with `--model-base` is a fixed
line in place of the door, for a test or the virtual lamp's scripted model. `pai-mind` doesn't ask yet.

## The unit

`crates/models/pai-models.service`: user `pai`, the bus alone (`ReadWritePaths=/run/pai-bus`, no
network), `--owner /etc/pai/models`. `pai-thought` takes `models/route`'s answers from that unit as
`pai` alone (`door::DOOR`). The B arm adds it with `pai-thought` (`tools/brain-v3-arm`, `NEW`).

The journal says `pai-models: started, models/route answered for pai-thought from the robot's lines and
/etc/pai/models over them`, and one line for each refused ask (who asked and why, never a key).
