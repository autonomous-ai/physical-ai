# Time a spoken recall on the lamp

The two GitHub artifacts contain unmodified Linux ARM64 release test programs for
`71719bd5bc` and `f38626dc7e`. Each uses a temporary store of 9,600 invented
exchanges and its own local bus. No live lamp services or personal data are needed.
The launcher runs only `server::services::tests::time_spoken_recall_over_bus`.
Cargo and Python are unnecessary on the lamp.

Unpack the artifacts as sibling directories named `recall-71719bd5bc` and
`recall-f38626dc7e`. From their parent directory run

```bash
bash recall-71719bd5bc/run.sh both
```

To time just one revision, run `bash run.sh` inside its directory.
Each package checks its files and the existing all-MiniLM-L6-v2 ONNX model
and tokenizer in `/opt/pai/memory/models/semantic` against the product pins.
Set `PAI_MEMORY_SEMANTIC_MODEL` to an absolute directory to use another
copy of the same files. Nothing is downloaded.

Keep the complete output. Each PAIR96 summary times the sum of two sequential
client round trips in milliseconds. It includes bus transport, store and decoding.
Fixture creation and result hashing are outside those calls. The first pair
is included in the median and nearest-rank p90 across all 33 pairs. Each
BUS96 row reports case, repetition, phase, result count, round-trip time,
store time, encoder time (microseconds) and result digest. VECTOR96 reports
the wait for a vector in microseconds. Only this variable wait is removed
before hashing the reply. A missing pair or unequal replies fails the run.
