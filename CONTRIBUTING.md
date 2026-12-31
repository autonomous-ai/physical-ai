# Contributing to PhysicalAI

Thank you for being here. This page takes you from "I'd like to help" to a merged change. You don't need a robot, and you don't need to be an expert.

## Before your first change

Do these in order. They take an evening, and they'll save you more than that.

1. **Do the [half hour in the README](README.md#get-started)** by hand. You'll meet topics, services and the most common mistake.
2. **Read [how PhysicalAI works](ARCHITECTURE.md).** Pay attention to "How we decide things". Most changes that get sent back break one of those rules.
3. **Say hello in [Discussions](https://github.com/autonomous-ai/physical-ai/discussions).** Tell us what you'd like to work on, and what you didn't understand. The second part helps us most.

## Find something to do

- **Fix what annoyed you.** If a page confused you or a command failed, you're the best person to repair it. You still remember what a newcomer doesn't know.
- **Take a [good first issue](https://github.com/autonomous-ai/physical-ai/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22).** Write a comment before you start, so two people don't do the same work.
- **Build one of the [20 ideas](sdk/guide/ideas.md).** Most of them are waiting for someone.

For anything bigger than a day's work, open an issue first and describe the problem. It's much nicer to disagree about a paragraph than about a week of code.

## What you can contribute

| | What you make | A good one to read first | Check it with |
|---|---|---|---|
| **A skill** | `skill.toml` and `SKILL.md` | [Stretch break](skills/stretch-break/) | `pai skill check skills/my-skill` |
| **An example** | A short Python program and its page | [Hello nod](sdk/examples/hello-nod/README.md) | Run it on a virtual lamp |
| **An environment** | A room, its people and what counts as doing well | [FILAMENT](environments/dj-club/) | `pai env check environments/my-room --require-score` (leave out `--require-score` if an AI judge scores the room) |
| **A page** | A guide someone can follow | [Key concepts](sdk/guide/concepts.md) | Run every command on it |
| **The SDK** | A command or a library function | [The Python library](sdk/python/README.md) | The SDK tests, below |
| **A robot** | `robot.toml` and `ROBOT.md` | [Porting guide](os/docs/porting.md) | The robot tests, below |
| **An agent** | An adapter and its installer | [Agents](agents/README.md) | Tests with recorded output |
| **The robot's system** | A Rust change with a test | [The system](os/README.md) | `cargo test`, below |

## Set up

Fork the repository on GitHub, then:

```sh
git clone https://github.com/YOUR-NAME/physical-ai.git
cd physical-ai
python3 -m venv .venv
. .venv/bin/activate
pip install -e 'sdk/python[test]'
```

`pai` now runs from your copy, so your changes take effect at once.

**The SDK tests.** While you work, run the file closest to your change. Before you send it, run them all. That takes about seven minutes.

```sh
python -m pytest sdk/python/tests/test_guide.py
python -m pytest sdk/python/tests
```

**The robot's system** is written in Rust. [Its page](os/README.md#build-and-test) lists what to install. Then test the part you changed:

```sh
cd os
cargo test --locked -p pai-body --lib
```

**The robot tests** check every `robot.toml`:

```sh
cd os
cargo test --locked -p pai-selftest --test robots --bin pai-selftest
```

## Send your change

1. **Make it small.** One change, one reason. Small changes get read sooner.
2. **Try it like a stranger would.** Run it from the start and watch the robot, not only the test.
3. **Open a pull request to `main`** and answer the questions in the form. Say these in your own words:
   - What was wrong or missing?
   - What did you change, and what else did you consider?
   - What did you test, and what still needs a real robot?

**If an agent helped you write it,** that's fine. You're still the author. A reviewer will ask why it works, and "the agent wrote it" isn't an answer.

## What happens next

A reviewer reads your change and writes one of two things:

- **`READ-OK`** and a commit number: approved, exactly as it stands at that commit.
- **`HOLD`** and a commit number: something needs to change first. The comment says what.

If you push again after a `READ-OK`, the reviewer reads the new part too. When the checks pass, a maintainer merges it, sometimes together with other changes.

The form asks **"Which rules does this add?"** It means timers, limits and special cases that decide what the robot does. We try hard to avoid those, and the [design rules](os/docs/design-rules.md) explain why. If your change has none, write "Adds no rule".

If nobody answers you, write a comment on the pull request. You're not bothering anyone.

## Be kind

People here come from many countries, and many of us write English as a second language. Ask before you assume, explain before you correct, and assume the other person means well.

Found a security problem? Please don't open an issue. [Report it privately](.github/SECURITY.md).
