# Long timers and service restarts

In a disposable checkout at the repository root, with Rust and Python 3 installed, run

```sh
(
  set -e
  cd os
  bench=tools/brain-counts/long_timers
  test ! -e crates/schedule/tests/long_timers.rs
  cp "$bench/long_timers.rs" crates/schedule/tests/
  log=$(mktemp)
  echo "$log"
  BENCH_TRIALS=12 cargo test --locked -q -p pai-schedule --test long_timers -- --exact long_timers --nocapture > "$log"
  python3 "$bench/summarize.py" "$log"
)
```

The fixture stays outside the regular test suite because it measures elapsed time.
The copy goes in the disposable checkout so it can use the crate's test dependencies.

The test starts the scheduler's `runtime::serve` in a child with a temporary
SQLite store, a local Unix socket and a private bus directory. The test clock
starts on 1 January 2036 UTC. It advances wall and boot time together to
1.3 seconds before each deadline, then runs at normal speed. The host clock
never changes.

Each of six pairs uses the same schedule twice. One run keeps the process
alive. The other shuts it down cleanly and reopens the same store in a fresh
process before each of five deadlines. The boot ID stays the same.

* A relative timer runs for one to six hours, increasing by an hour per pair.
* An absolute time ranges from 08:15 to 13:15 UTC.
* A daily reminder runs at 16:30 UTC on two consecutive days.
* A 24-hour timer falls between those two daily occurrences.

A separate 45-minute timer is cancelled before advancing time. The clock
skips past that deadline. Any outstanding cancelled item would fail the
pending count or ID check. This control adds no scored deadline.

A subscriber must see zero pending before each deadline, then one item
with the expected store, ID, due time and delivery number. Acknowledging
it must leave zero pending. Each MEASURE line gives trial, kind, restart,
subscriber delay in ms, bus header delay in ms and scheduler late_by_ms.
The score uses first receipt of the correct pending item from 0 through
300 ms after the deadline. The scorer rejects incomplete runs and reports
each miss. This measures delivery to the bus subscriber. Speech, power
loss, OS reboot and hours of continuous uptime are outside the test.

The 29 December run used `5a6dec2bbd48ab77b0e0be683d6c422e7743c088`.
The 60 observations in `measurements.tsv` follow the same column order.
