# Mute after a restart

Does the first mute count after `pai-controls` alone, or `pai-gate` alone, is
restarted? A virtual lamp with the real `pai-controls` and `pai-gate`; the
button is held and tapped and `gate/muted` is read after each. Linux, no lamp,
no key, about two minutes.

From `os/`:

    cargo build --release -p pai-sim -p pai-body -p pai-control -p pai-controls \
      -p pai-gate -p pai-mind -p pai-thought -p pai-light -p pai-bus \
      --features pai-bus/sim-paths,pai-sim/sim-paths
    TMPDIR=<a folder of your own, mode 700> python3 tools/mute-restart-test/restart_test.py target/release

The lamp's folder is made under `TMPDIR`. From ba1279595a `pai-sim` refuses one
under `/tmp`, which others can write.

Status 0 when every hold and tap was taken, 1 otherwise. On 8e3b897b52 the hold
after the `pai-controls` restart fails. It does not test `pai-control` (a
computer's mute).
