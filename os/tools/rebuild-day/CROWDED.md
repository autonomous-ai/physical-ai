# Do both parts reach the question?

An additional retrieval check for #13006, independent of the PM's two-call answer test. The short test deliberately gives the model both parts. Here the question competes with other conversations.

I ran the same twenty questions on two invented stores, each with 300 exchanges. One has all twenty endings, the other has the twenty open updates. Each contains the twenty beginnings, the twenty updates and 260 other lines (twenty kinds of remark about thirteen ordinary objects, one object per day). This deliberately repetitive load tests ranking. Its frequencies do not estimate what happens in a home.

| Both the beginning and the later words in the talk's automatic matches | Ended | Open |
|---|---:|---:|
| Words and names alone | 4/20 | 5/20 |
| With the local sentence encoder too | 19/20 | 17/20 |

The beginning was present every time. With meaning, the ending of the invitation story W11E was missing. Its question names the invitation mix-up. The later words tell of replacing it and the printer approving the proof. No statement in the matches connects those two lines. W01O, W11O and W15O also lost the update. This is a risk before an answer is written. It does not tell us whether the learned list fills the gap, or how often the lamp is wrong.

On 806fc3207a, follow the generator directions in WEEK.md, with `week_crowded.rs` in place of `week.rs`. Run `cargo run --locked -p pai-learn --example week_crowded` in `os/`. Each line gives the case, path, entries returned, beginning present and update present. Compare the output with `crowded.txt`. We check the exact invented words after the real caller formats the returned lines. No weekly chapter or learned list is included in that check. No model endpoint is used. The two runs use the same installed encoder as the short test.
