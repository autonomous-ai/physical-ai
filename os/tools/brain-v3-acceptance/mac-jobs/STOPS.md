# A stop on the Mac

Recorded on the combined tree of `results/computer-stop` and `second/stop-computer`. The virtual lamp ran its real task service, action and conversation code. Its talk model followed a script. The test adapter ran a real Mac worker waiting on a private FIFO and only accepted a close for the saved test machine and that worker's agent with `--now --json`. The production Harness transport and a physical lamp were outside this test.

| Batch in [stops.json](stops.json) | Running when asked to stop | Exact closes | Complete passes |
| --- | ---: | ---: | ---: |
| first5, no `--close-told` | 5 | 0 | 0/5 |
| lamp5, deployed setting | 5 | 5 | 5/5 |
| verified5, deployed setting and corrected watch exit | 4 | 4 | 4/5 |

For all nine stopped workers, the task tool returned `stopped`, the lamp said it, the process received SIGTERM and no size file appeared. Times in seconds run from the stop input to the recorded process exit. Teardown kills never count. In the second batch the adapter returned success from watch on a stop. The service expects exit 4. The corrected adapter was used for the third batch and all subsequent tests.

The fifth job of verified5 remained `prepared` at revision 1. The start came back `uncertain`, the model received `unconfirmed`, and the stop found nothing running. Between model calls 1 and 2 the conversation spent 4.866 seconds. A controls loop missed 635 ms nearby. The record cannot distinguish a late prepare reply from a confirm that never reached the service. There were no worker launch or close calls. [unconfirmed.json](unconfirmed.json) is that model input.

The product service supplies `--close-told` in `os/deploy/product/pai-tasks.service:84`. In `os/crates/tasks/src/engine.rs` the task keeps this bit at creation (3040). A joined session clears it (3623). The stop path checks ownership in `ours_there` (960). The virtual lamp entrypoint at `os/tools/virtual-lamp/entrypoint.sh:288` omits the option. The negative control deliberately exercised that mode.

The joined-session test passed with [the added stop assertion](joined.patch). With the deployed setting a joined session returned `remote`, scheduled no close, and kept its store revision. The task then finished normally. This was an engine test on the Mac, with an in-memory store. No existing personal session was touched.
