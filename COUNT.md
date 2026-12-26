ROW | A name goes with the face, case 15 | 28 of 32 | virtual 32, lamp 0 | kinds: seven gap and return checks 28/28, continuous overlap 0/4 | ea6641202e + setup 45f3b6d77b + camera fixture 523696bc13

[All 32 observations](https://github.com/autonomous-ai/physical-ai/actions/runs/51933781464/job/160572879353) · [Runner](https://github.com/autonomous-ai/physical-ai/commit/f605a1743fd85aa71645493ea04f723910e7994a) · [Scholes’ request](https://github.com/autonomous-ai/physical-ai/issues/12964#issuecomment-8090297662)

**The original 600 ms gap is fixed. A continuous overlap still completes setup for the wrong person.** Four hosted workers each enrolled Mara, then started eight isolated visits with only the enrollment carried over. They launched the real setup program at the second appearance. The camera supplies synthetic samples, with a different sample for the stranger. The recognition service reads its own track id. The test uses stable memory ids, the reviewed setup change and a scripted talk. All 32 visits ran to completion. No physical camera, lamp or live model was used.

| Visit | Right | Observed |
|---|---:|---|
| Case 15, 600 ms gap | 4/4 | Same id, no old name and no completion for the stranger |
| One missing look, 200 ms | 4/4 | Same id, no completion |
| Stranger turned away on return | 4/4 | No old name even while the face was unreadable |
| 1.8 s away | 4/4 | New track, no completion |
| Owner returns after one missing look | 4/4 | Fresh match at or before completion |
| Owner returns facing away | 4/4 | Completion 5.28–6.00 s after arrival, at or after a usable sample |
| One face covers the other, no missing look | 0/4 | Previous name and completed step on the stranger |
| Shutter closed during replacement | 4/4 | Observed shutter closure and cleared name, no completion |

## The four failures

In the scene the smaller face is 0.39 of the frame height. A second person moves into view with a face 0.60 of the frame height, a quarter of that face's width to the side. The boxes overlap by 0.36 of their union. Only one face is in each look, with the same id and no empty frame. These are elapsed milliseconds from the second appearance.

| Case | First old name | Setup completes face step | First new sample |
|---|---:|---:|---:|
| 25 | 0 | 0 | 1000 |
| 26 | 0 | 24 | 1000 |
| 27 | 0 | 21 | 1000 |
| 28 | 0 | 0 | 800 |

In `eyes/src/who.rs`, `Held::looked` sees the id continuously and keeps the name valid. In `sim/src/who_here.rs`, `wants_print` stays on the ordinary recognition interval. World still reports Mara when setup sees the replacement. The later correction cannot undo the completed step. No new face was saved. The run measures the virtual setup consequence of the continuous-track limitation, separate from the missing-look fix.

[Earlier head 0f4b2d171c](https://github.com/autonomous-ai/physical-ai/actions/runs/51932095491/job/160567081182) scored 24/28, with the same four overlap misses. The shutter case was added on the second head.
