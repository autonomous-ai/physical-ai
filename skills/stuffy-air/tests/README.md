# Stuffy air: the recordings of dust

The seven traces keep the original readings, times and names. They cover
dust that persists, clears and returns, a dip, the old boundary, a
conversation and the night. Replaying sensor messages alone must produce
zero calls in every case. The skill has no trigger.

Run `pai-skills test skills/stuffy-air`. The separate `pai-skills` test
`dust_waits_for_a_pick_and_is_said_once_when_picked` checks that a
pick still produces the spoken step. The thinking gets the dust from the
world alongside the other facts that inform its choice.

The four traces under `os/crates/skills/tests/fixtures/air-traces` also
run through the skill in `cargo test -p pai-skills air_traces`. They need
no real dust. The smoke warning retains its own tests.
