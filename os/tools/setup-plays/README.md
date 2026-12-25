# Phone setup and face learning

Build 3-l (`ed9cdff6c8bf301adc7824d21e65a45bbace98bf`) has the same setup page as build 3. The [page change](https://github.com/autonomous-ai/physical-ai/commit/0e1aed79dff0c3fa65e0eebb95c910a8f75ec61c) adds an optional example and instructions to the existing completion screen. It uses the name already entered as text and a placeholder after a redirect. It never reports a face as saved. The lamp learns a face only on a separate spoken request.

## Reproduce

1. On the test branch, from `os/`, run `cargo build --locked -p pai-setup --example phone-setup`. With Playwright installed, run `SETUP_BIN="$PWD/target/debug/examples/phone-setup" node tools/setup-plays/phone-face.cjs 201 240 4 > /tmp/face-before.jsonl`. PW_WEBKIT and PW_CHROMIUM can point at specific browser executables.
2. In another copy with only the page change applied, build again and run the same command with a different output file, `/tmp/face-after.jsonl`. Each setup uses an isolated directory, the real setup page, router and save logic on loopback, a simulated radio and an invented account link. Test the final screen and its home-network redirect. Each group uses five iPhone and five Android phone sizes.
3. The same 40 seeds and names drive the scripted first talks in the [four-machine run](https://github.com/autonomous-ai/physical-ai/actions/runs/51850888670). It uses the [virtual lamp build](https://github.com/autonomous-ai/physical-ai/actions/runs/51848857246) with a test-only camera companion. Each of the 40 conversations runs once. The browser and simulator run separately. Pair their results by seed. There is no live face-status endpoint on this page.
4. With the four plays artifacts unpacked together, run `python3 tools/setup-plays/count-faces.py ARTIFACTS /tmp/face-before.jsonl /tmp/face-after.jsonl /tmp/result.jsonl`.

## Evidence

- The page must give an actionable request and directions for the situation on both views. Setup must complete with the expected settings. The spoken requests run even when the original page did not explain them, so missing guidance cannot hide recognition faults.
- The virtual camera reads tracked faces with the same clock as the scene. It supplies a normalized synthetic vector, never a person's name or an identity match. The camera scales all box heights by 0.75 because the default far box lies exactly at the recognition cutoff. Near, second and distant heights are 0.45, 0.15 and 0.075.
- The lamp must refuse distance or ambiguity before accepting a retry. Skipping must leave the person unknown until they return and ask. A fresh passing track after leaving must produce the right name on an independent query. A scripted greeting cannot count as recognition.
- The final rows show the reported name match and the separate setup bookkeeping signal. These plays do not establish real camera accuracy, live voice quality, or how readily people understand the text. No physical lamp, real face, real Wi-Fi or private details were used.
