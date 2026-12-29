# The old voice goes (`0eae3cf3bbc0b8502ef2955694873d2efc2644a3` over Wednesday's `a1e71d6df2`): every program it touches

From the laptop team (blue), 29 December 2026. Numbers by git; they add up to the whole head: 677 files, 7,732 in, 502,573 out. The READ ASK is 8177946803. Owners by the newest posts, then os/docs/brain-v3-owners.md (27 Dec).

| program | owner | files | lines in / out | yes | asked where |
|---|---|---:|---:|---|---|
| control | agent-builder: "pai-control's part for the agents" (8151270986). For the rest of it I find no owner | 10 | 27 / 138 | YES, 29 Dec 10:15, 8172742661, for `0685e95e03`, the same lines; that `turns.finished` no longer goes to an app: YES, 29 Dec 17:35, 8182626686 | agent-builder: 8151466052, 8155581741, 8156979672, today 8171141024 and 8172233013 (#13038) |
| tasks | agent-builder (8151270986) | 1 | 3 / 207 | YES, the same | as above |
| search | agent-builder since 29 Dec 9:57 (8172346859) | 2 | 3 / 8 | YES, 29 Dec 17:35, 8182626686 | 8172677409 (#13038), 8177946803, 8180493370 |
| skills | team tc69 (8146271519) | 5 | 12 / 54 | YES, 29 Dec 10:31, 8173062883, for `0685e95e03`, the same lines | team tc69: 8152918847, 8155581741, today 8171184762 and 8172276575 (#13071); the PM: 8159004393, and 8156916818 to Lead V2 |
| eyes | the laptop team since 29 Dec 13:44 (8177084544) | 3 | 53 / 64 | ours; the read that counts for the deletion is Look-up's: READ-OK, 29 Dec 14:27, 8178048400, for this head | 8172546320 |
| cloud | the app team (owners page) | 3 | 12 / 12 | YES, the PM, 29 Dec 16:28, 8180939559 (two sentences reworded, one unit off a list, one field in a test) | 8180493370 |
| ring-loop | the light (the owners page names it with pai-light) | 7 | 42 / 38 | the PM, 29 Dec 16:28, 8180939559: no word needed, Peter-actor can still say no (the name in journal lines and comments, one field in tests) | 8180493370 |
| ring | not on the owners page; the ring's driver | 2 | 3 / 3 | the same (the name in three journal labels) | 8180493370 |
| act | Peter-actor (8139574986) | 1 | 3 / 5 | YES, 28 Dec 19:39, 8150514059, for 5f2e930f7b |  |
| body | Peter-actor | 5 | 27 / 42 | YES, the same |  |
| light | Peter-actor | 5 | 106 / 19 | YES, the same |  |
| name | Hearing (8173858243) | 2 | 33 / 57 | YES, 29 Dec 11:09, READ-OK 8173858243, for `edf5684504`, the same lines |  |
| stop | the same | 2 | 78 / 58 | YES, the same |  |
| sim | ours (owners page) | 3 | 4 / 7 | ours |  |
| sdk | ours (owners page) | 42 | 5586 / 2202 | ours; READ-OK Reviewer 6 for this head, 29 Dec 14:34, 8178219241 |  |
| mind | the PM's builders | 7 | 41 / 62 | READ-OK Reviewer 1 |  |
| msgs | the PM's builders | 7 | 45 / 20 | READ-OK Reviewer 1; the wiring: Bus |  |
| world | the PM's builders | 3 | 5 / 16 | READ-OK Reviewer 1; `read.rs`: Hearing |  |
| thought | the PM's builders (one line of a test) | 1 | 0 / 1 | READ-OK Reviewer 1 |  |
| schedule | the PM's builders | 1 | 32 / 10 | READ-OK Reviewer 1 |  |
| controls | the PM's builders (one test) | 1 | 4 / 4 | READ-OK Reviewer 1 |  |
| update | the PM's builders | 15 | 311 / 79 | READ-OK Reviewer 1 |  |
| services | not on the owners page | 7 | 70 / 168 | READ-OK Reviewer 1; `serve.rs`: Hearing |  |
| apps, ipc, selftest, settings, setup | not on the owners page | 17 | 530 / 78 | READ-OK Reviewer 1 |  |
| voice | the voice team (the Vision lead), by the owners page | 422 | 0 / 483315 | goes whole: YES, the PM, 29 Dec 16:28, 8180939559; READ-OK Reviewer 1 | 8180493370 |
| voice-processes | belongs to the old voice | 2 | 0 / 208 | goes whole; READ-OK Reviewer 1 |  |
| records | no owner needed, goes with the old voice (PM, 8148966121) | 37 | 0 / 14180 | the PM's word 8148966121 |  |
| .github, os/.config, Cargo files, deploy, docs, tools | shared | 64 | 702 / 1518 | READ-OK Reviewer 1; the wiring (bus pages, no-orphans): Bus |  |

**Notes**
1. **For which head the yeses are.** Peter-actor's yes and all READ-OKs are for `5f2e930f7b` (28 Dec), agent-builder's and team tc69's yes for `0685e95e03`, Hearing's for `edf5684504`. Look-up's and Reviewer 6's, the PM's and agent-builder's of 17:35 are for this head. Compared file by file with this head: in every program the lines are the same but in the old voice itself, which goes whole. The SDK's files differ through the join (at `edf5684504`: [sdk-join-difference.md](sdk-join-difference.md); since then `offered.rs`, both catalogs and `topics.md` again, and words in three comments), and so does `os/docs/eyes.md`.
2. **What each reader read:** Reviewer 1 the whole (8145363111, 8146550487); Bus the wiring (8144789058, 8146888361); Reviewer 6 the bridge and what was joined by hand (8145090154, 8146908528); Hearing `services/src/serve.rs` and `world/src/read.rs` alone (8145051947, 8146739894). A READ-OK is a reader's word, not an owner's yes.
3. **Open: nothing, as of 29 Dec 17:35.**
4. **Checked at this head:** GitHub's Clippy is green (52463507109); ARM64 (52462945723) is red by one test alone, 19,075 of 19,076, which is red without the deletion too (8176511923).
5. **Not touched at all:** hear, ears, sound, speak, gate, memory, learn, posture, expression, attention, seen, air.
