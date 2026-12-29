# Stand-ins for the deaf pai-hear (29 Dec): for the search, never to be joined

The made-up speech service is the tests' own; a wire in front of it is slow (1.5 s), then drops every packet (nft).
The service's name, `stt.test`, fails to look up while cut. Plain ws/http only: no TLS, HTTP/2 or nearer server.

## Run (Linux with Docker), from the repository root on this branch
1. `cd os && cargo test -p pai-hear --lib --no-run` (the last line names the test binary)
2. `sh crates/hear/standin/run.sh 180 600 a <that binary>` (slow 180 s, cut 600 s: about 17 min)
3. `docker logs -f deaf-a`: read the RESULT lines (said / ended / worded per phase). Green: all worded after "back".

Other names for the fifth argument, one per container: `gone_drop_room`, `gone_drop_talk_that_closes`,
`gone_drop_talk_then_quiet`, `gone_drop_one_reader`. Writers beginning anew: `cargo test -p pai-hear --lib anew_`.

## Also here
- `sim-1/`: a second wire (refusing or hanging, quiet and busy rooms), by sim-1, on the same base; its
  `tests.rs.patch` and `service_gone.rs` go in place of this branch's.
- `net-hours-on-460b5dda20.patch`: hour-long healthy runs of the net (quiet, talk, slow service, dripping, television,
  music); apply on `460b5dda20` and run one `an_hour_of_…` test with `--ignored --nocapture`.
