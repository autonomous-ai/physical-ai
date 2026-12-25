# memory-server

A lamp's lines on a server of ours: keep them, find them again, forget them. A first step, for made-up
words only: no real lamp's line goes in until it is settled who may be told what. The three calls and what
they answer are at the top of `memory_server.py`.

It needs Python 3 with `numpy`, PostgreSQL 16 with `pg_trgm`, and an embedding server that speaks
OpenAI's `/embeddings`. It listens on 127.0.0.1 alone, with no encryption of its own.

```sh
PG_BIN=/path/to/postgresql/bin EMBED_URL=http://127.0.0.1:PORT/v1 EMBED_MODEL=qwen3-embedding:4b \
  python3 memory_server.py PORT FOLDER KEYS
PG_BIN=/path/to/postgresql/bin python3 test_memory_server.py
```

The memory bench asks it through `os/tools/memory-arms/arms/server.py`.

**Its limits.** It compares every vector of a lamp, in memory: about 1.2 GB for 96,014 lines of 2,560
numbers. `pgvector` keeps them in the database instead; its index takes 2,000 numbers of full precision,
so these need `halfvec`. After a start it finds by the words alone until the vectors are read. It does not
know who is asking on a lamp, or who may be told a line.
