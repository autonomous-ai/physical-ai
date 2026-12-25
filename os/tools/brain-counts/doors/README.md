# The four doors, timed with no model

How long one ask of the robot takes by the bus, by the SDK's tool server (`pai mcp`), by a Python program from its start
and by the `pai` command. The way in only: no model is called, and nothing here is the product's.

```sh
cd os
cargo build --release --locked -p pai-sim -p pai-body -p pai-control -p pai-skills -p lamp-bridge -p pai-actions \
  -p pai-schedule -p pai-expression -p pai-controls -p pai-world -p pai-posture -p pai-gate -p pai-light -p pai-attention \
  -p pai-mind -p pai-call -p pai-learn -p pai-memory -p pai-bus -p pai-thought -p pai-act \
  --features pai-bus/sim-paths,pai-sim/sim-paths
cargo build --release --locked -p pai-act --example doors_bus --features pai-bus/sim-paths
PAI_SIM_SPEAKER=silent target/release/pai-sim run DIR --bin-dir target/release --listen 127.0.0.1:OTHER_PORT --kit=PORT --brain
python tools/brain-counts/doors/doors.py DIR PORT --bin target/release     # the Python the SDK is installed in
```

`DIR` is a private folder; the kit's door answers a few seconds after the lamp says it is up.

- **`light`** is `actions/call`'s `light_colour`, blue and warm by turns. "To the light asked" is when `light/command` came
  on the bus, "to the light shown" when `light/state` did, and the answer waits for that. The last two hold the virtual ring's own pace,
  the same for every door.
- **`nothing`** is a function there is none of, refused at once by the same program: the door alone.
- **The talk's way** is `act/ask` to `pai-act`, as `pai-mind` asks. `examples/doors_bus.rs` stands for `pai-mind` or `pai-act` in the
  virtual lamp's table of its parts, as both services are private.
- **`--pai-mcp PATH`** also times `sdk/mcp`'s own server, the one with 37 `robot_*` tools, from an environment of its own
  (`pip install ../sdk/python ../sdk/mcp`). Its `robot_light` borrows the light with `light/request`, and answers once the ring
  has said it showed it for 350 ms.
- Every answer is checked, and wrong ones are counted.

## On a robot's board

`on_a_lamp.py` times the start of Python and of `import pai` there, with nothing but Python's own library. It opens no part of
the robot, runs in about half a minute as any user, and takes its one folder away. A robot doesn't carry `pai`, so take it along:

```sh
D=$(ssh ROBOT mktemp -d)
tar -czf - -C os/tools/brain-counts/doors on_a_lamp.py -C ../../../../sdk/python/src pai -C ../../../os/crates/tasks/script-helper/runtime websockets | ssh ROBOT "tar -C $D -xzf - && python3 $D/on_a_lamp.py $D; rm -r $D"
```
