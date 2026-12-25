# Three asks, by each way

The parts for one question (the PM, #12831 c8051287008): for one ask of the robot, which way costs least time? A tool the talk calls, a
tool an agent calls, a skill page with its own script, or a short Python program an agent writes. Off the lamp; nothing here is the product's.

| Ask | A tool | A page with a script | A program |
|---|---|---|---|
| "Make the light warm" | `light {"to": "warm"}` | – | `robot.light(to="warm")` |
| "Do a little dance" | `dance {"moves": [six]}` | `pages/little-dance` | `robot.dance([...])`, or `robot.move` six times |
| "Look left and right and tell me what you see" | `look {"where": "left"}`, then `right`, a judgement between | – | `robot.look(where="left")` |

`tools.json` is what an agent is told: twelve tools. `robot.py` does them, for all of the ways alike, so that only the way differs:

```
cargo build -p pai-sim -p pai-bus ...                         # the virtual lamp's programs, as docs/brain-v3-try.md
pai-sim run DIR --kit=8799 --full --brain                     # the virtual lamp, in DIR
export ROBOT=DIR BIN=os/target/debug                          # whole paths
export SEES='{"left": "a plant", "right": "a bunch of keys"}' # what its eyes find each way: there is no camera here

python3 robot.py light '{"to": "warm"}'                       # one act
python3 robot.py serve                                        # the twelve as an MCP server, for Hermes's `mcp_servers`
python3 robot.py times 10                                     # the acts' own time, with no model
python3 pages/little-dance/scripts/dance.py                   # with ROBOT_PY=this folder, once the page is copied elsewhere
BIN=os/target/debug python3 on_the_body.py 6                  # a search, a dance and a stop on running bodies, called as an agent calls
python3 test_three.py                                         # their tests: no virtual lamp
```

- **Every act goes through `pai-act`** (`act/ask`) and is over when its part says so (`robot/outcome`), so an ask is refused while another
  move is under way, and a person's stop ends it. The SDK's `robot_*` tools go to the parts themselves.
- **`from: talk`.** `pai-act` knows no agent as an asker, and on a lamp takes `act/ask` from `pai-mind` alone. So this works on the virtual lamp only.
- **`light` stays as it is set,** by `pai-actions`, as when a person asks the talk for it.
- **`height` answers as the body begins to move:** `robot/outcome` says `did` for the `pose` skill then, and nothing says when it is there.
- **`volume` is refused on a virtual lamp:** it has no mixer.
- **After a `stop` the lamp holds still** until somebody speaks to it or touches it, so every later move is refused as `held`. Play it last.
- **`say`** goes to the stand-in voice's own door.
