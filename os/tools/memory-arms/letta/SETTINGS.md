# Letta Code 0.34.145, written before its first run with a real model (2 January 2027)

**What it is.** An agent that keeps its own notes, and no store that one searches. The server that used to be called Letta is retired by its makers
([README](https://github.com/letta-ai/letta), "the retired Letta V1 API server"); the Python package `letta` 0.34.12 is this agent too, of 12 October. Its
makers advise nothing for a long record that others spoke: here it stands outside of what it is made for.

| | | whose |
|---|---|---|
| version | `@letta-ai/letta-code` 0.34.145 of 2 January 2027, by `package-lock.json` | the newest |
| where it runs | at home, `--backend local`, no account | [self-hosting](https://docs.letta.com/self-hosting) |
| its memory | Markdown in git, which it writes itself; its whole history, which it searches by words; no search by meaning at home | as shipped, [MemFS](https://docs.letta.com/concepts/memfs) |
| its dreaming | every 25 steps, as shipped; waited for before a question | as shipped |
| embedding | none | as shipped |
| conversation | one long one for the whole record, made smaller by itself when it grows | "a long thread alone is not a reason to restart", [conversations](https://docs.letta.com/concepts/conversations) |
| how it is fed | each piece is one message, a line for each line: weekday, day and time, who, the words | ours |
| what it is for | three sentences in its `persona.md`, where its makers put an agent's purpose ([Agent SDK](https://docs.letta.com/self-hosting), `persona`); as shipped it says "I'm a coding assistant" | ours, word for word in `arms/letta_code.py`, `FOR` |
| permissions | `--yolo`, as nobody is there to say yes | its makers' way without a person, [headless](https://docs.letta.com/platform/cli/headless) |
| a question | goes to a copy made after all that came before; the copy is thrown away | ours: no question is heard by the next one |
| what it hands on | its own reply, and under it what its look-ups in that turn brought, whole | ours |
| the model's size | `BENCH_MODEL_HOLDS`, read off the server; without it Letta takes 128,000 tokens for granted | the server's |

**What it can't:** say which lines something came from, and take out again what it once heard.

**The wall.** It has a shell. `arms/letta_code.sb` lets it reach this machine's ports alone, read no home folder, other disk or `/tmp` but its own, and write
nowhere else. No name is looked up outside either. Before it starts, a program behind the wall tries eight things, tells each, and all
eight have to come out right: three that must work, five that must not. Its own, second wall for the dreaming can't stand inside this one, and it says so in its log.
That it can't read what stands beside it also means that it can't find a question, a key or another system's answers.

    mkdir L && cp letta/package.json letta/package-lock.json L && (cd L && npm ci --ignore-scripts --no-audit --no-fund)      # 750 MB
    BENCH_WHOLE=1 BENCH_MODEL_HOLDS=TOKENS … python3 -B broker.py PORT CALLS
    LETTA_AT=L NODE=$(which node) BENCH_MODEL=… BENCH_MODEL_URL=http://127.0.0.1:PORT/letta/v1 python3 -B bench.py RECORD OUT -- python3 -B arms/letta_code.py

Node has to be 22.23.4, 24.22.1, 26.15.1 or later in the same line. Tried to the end with a stand-in behind `broker.py`: 30 pieces, a dream, two questions.

**Stopped among its questions?** `LETTA_KEEP=THE OLD OUT` with a new OUT takes up the agent as it was: it has heard no question, as those went to copies. Every
piece of the record has to be in it, word for word, and answered; else it says so and ends before it has asked the model anything. All questions are asked anew.
A question that comes before the record's last piece ends the run, as the agent knows what came after it.
