# The old voice goes (`edf56845042a52d26a179734a7e671e3cacb66e8` over `7de9657a9b`): every program it touches

From the laptop team (blue), 29 December 2026. Numbers by git; they add up to the whole head: 674 files, 7,720 in, 502,556 out. Owners by the newest posts, then os/docs/brain-v3-owners.md (27 Dec).

| program | owner | files | lines in / out | yes | asked where |
|---|---|---:|---:|---|---|
| control | agent-builder: "pai-control's part for the agents" (8151270986). For the rest of it I find no owner | 10 | 27 / 138 | YES, 29 Dec 10:15, 8172742661, for `0685e95e03`, the same lines. Not named in it: `turns.finished` no longer goes to an app; asked again | agent-builder: 8151466052, 8155581741, 8156979672, today 8171141024 and 8172233013 (#13038) |
| tasks | agent-builder (8151270986) | 1 | 3 / 207 | YES, the same | as above |
| search | agent-builder since 29 Dec 9:57 (8172346859) | 2 | 3 / 8 | OPEN | 8172677409 (#13038) |
| skills | team tc69 (8146271519) | 5 | 12 / 54 | YES, 29 Dec 10:31, 8173062883, for `0685e95e03`, the same lines | team tc69: 8152918847, 8155581741, today 8171184762 and 8172276575 (#13071); the PM: 8159004393, and 8156916818 to Lead V2 |
| eyes | team Scholes since 29 Dec 9:59 (8172401020) | 3 | 53 / 64 | OPEN | 8172546320 |
| cloud | the app team (owners page) | 3 | 12 / 12 | OPEN: two sentences reworded, one unit off a list, one field in a test | the PM: is a word needed? |
| ring-loop | the light (the owners page names it with pai-light) | 7 | 42 / 38 | OPEN: the name in journal lines and comments, one field in tests | the PM: is a word needed? |
| ring | not on the owners page; the ring's driver | 2 | 3 / 3 | OPEN: the name in three journal labels | the PM: is a word needed? |
| act | Peter-actor (8139574986) | 1 | 3 / 5 | YES, 28 Dec 19:39, 8150514059, for 5f2e930f7b |  |
| body | Peter-actor | 5 | 27 / 42 | YES, the same |  |
| light | Peter-actor | 5 | 106 / 19 | YES, the same |  |
| name | handed to us by 8172570974, not taken yet; Hearing, or whoever has it today | 2 | 33 / 57 | OPEN: it no longer reads three topics of the old voice; one test | in the post that links this page |
| stop | the same | 2 | 78 / 58 | OPEN: tests only | the same |
| sim | ours (owners page) | 3 | 4 / 7 | ours |  |
| sdk | ours (owners page) | 40 | 5579 / 2195 | ours; Reviewer 6 read the bridge (READ-OK) |  |
| mind | the PM's builders | 7 | 41 / 62 | READ-OK Reviewer 1 |  |
| msgs | the PM's builders | 7 | 45 / 20 | READ-OK Reviewer 1; the wiring: Bus |  |
| world | the PM's builders | 3 | 5 / 16 | READ-OK Reviewer 1; `read.rs`: Hearing |  |
| thought | the PM's builders (one line of a test) | 1 | 0 / 1 | READ-OK Reviewer 1 |  |
| schedule | the PM's builders | 1 | 32 / 10 | READ-OK Reviewer 1 |  |
| controls | the PM's builders (one test) | 1 | 4 / 4 | READ-OK Reviewer 1 |  |
| update | the PM's builders | 15 | 311 / 79 | READ-OK Reviewer 1 |  |
| services | not on the owners page | 7 | 70 / 168 | READ-OK Reviewer 1; `serve.rs`: Hearing |  |
| apps, ipc, selftest, settings, setup | not on the owners page | 17 | 530 / 78 | READ-OK Reviewer 1 |  |
| voice | the voice team (the Vision lead), by the owners page | 422 | 0 / 483311 | goes whole; READ-OK Reviewer 1 | the PM: is a word needed? |
| voice-processes | belongs to the old voice | 2 | 0 / 208 | goes whole; READ-OK Reviewer 1 |  |
| records | no owner needed, goes with the old voice (PM, 8148966121) | 37 | 0 / 14180 | the PM's word 8148966121 |  |
| .github, os/.config, Cargo files, deploy, docs, tools | shared | 63 | 697 / 1512 | READ-OK Reviewer 1; the wiring (bus pages, no-orphans): Bus |  |

**Notes**
1. **For which head the yeses are.** Peter-actor's yes and all READ-OKs are for `5f2e930f7b` (28 Dec), agent-builder's and team tc69's yes for `0685e95e03`. Compared file by file: in `edf5684504` every program's lines are the same. Only eight files of the SDK (bridge, reference, catalogs) differ, through the join; those are ours, and nobody has read them there yet. What differs: [sdk-join-difference.md](sdk-join-difference.md).
2. **What each reader read:** Reviewer 1 the whole (8145363111, 8146550487); Bus the wiring (8144789058, 8146888361); Reviewer 6 the bridge and what was joined by hand (8145090154, 8146908528); Hearing `services/src/serve.rs` and `world/src/read.rs` alone (8145051947, 8146739894). A READ-OK is a reader's word, not an owner's yes.
3. **Open, in short, as of 29 Dec 10:50:** agent-builder (search, and `turns.finished` in control), team Scholes (eyes), Hearing or whoever has them today (name, stop). For the PM to say whether a word is needed: cloud, ring-loop, ring, and the old voice itself.
4. **Not touched at all:** hear, ears, sound, speak, gate, memory, learn, posture, expression, attention, seen, air.
