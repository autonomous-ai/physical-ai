# Brain v3 into `main`, and the way back

For whoever has to act on the day `first/brain-v3` is merged into `main`. The project lead (PM) merges. The times are those of 4 and 5 January 2027.

> **The trap. Once `main` has been taken back, nobody merges it into `first/brain-v3` or a branch over it until the PM says Brain v3 is in again.** Whoever does loses Brain v3 in their branch, and git hardly says so. In the rehearsal a branch with one mend of its own lost 65 of the 66 files of `pai-thought`, and git asked about one. [It happened all the same?](#somebody-merged-the-taken-back-main)

[Before the merge](#before-the-merge) · [The merge](#the-merge) · [Something is wrong](#something-is-wrong) · [The way back](#the-way-back) · [In again](#brain-v3-in-again)

## Before the merge

| when | what | who |
|---|---|---|
| Monday 20:00 | `first/brain-v3` closes and `main` stands still. `main`'s hash is written on the issue | PM, train cutter |
| right behind it | a draft pull request `first/brain-v3` → `main` is opened and read there. It is the train's one member, **and needs a READ-OK at its full hash by the second reader.** One on the train itself doesn't count: the review gate then stays red with every run green | train cutter, second reader |
| Monday 20:15 | `first/train-…` is cut from both and opened into `main`, **not as a draft.** Its text names the member as `#number` with its full hash. One push and no second: a mend gets a new branch and a new pull request | train cutter |
| by about 22:00 | everything below is green on that very head, each opened and read by its own log | train cutter, second reader |
| then | that head runs on the team's lamp and is left alone till morning | lamp keeper |

**Green means:** ARM64 `(build)`, `(release)`, `(1/3)`, `(2/3)` and `(3/3)` · Clippy · every scene by its own check · the virtual lamp, kit start, image builder, robot compliance, record pairs, links, private paths and old names. **"Skipped" isn't green.** GitHub reads only the first 300 files of a change, so what didn't start is started by hand. `main` has no required checks: GitHub stops nobody from merging a red train.

## The merge

**Tuesday 7:15, four looks.** `main` is still at the noted hash · the train's head is the one that was read · there is no HOLD on it · nothing fell on the lamp in the night. The goals page, which goes into `main` every morning, waits that day until the merge is in: the PM holds it back. Before it, it would cost the tested build. Anybody of the PM, the train cutter, the second reader and the lamp keeper can say stop until 7:30, without a reason.

**Tuesday 7:30:** "Create a merge commit". Not squash, not rebase. Write the merge's full hash on the issue: it is `M` below.

The push takes over the train's [tested build](updates.md#the-build-and-its-identity) if the merged tree is the tested one. **The build is signed at about 7:41 then, and at about 8:11 if it has to be built anew.** A quiet half hour is no fault. The **development** lamps are offered the signed build by themselves. Customers get nothing by the merge: a build for them is a run of its own, by hand.

## Something is wrong

| | |
|---|---|
| it can wait for a mend | leave `main` as it is. Mend forward, in a new train |
| a customer needs a fix that same day | **the Lead says whether one does.** Then the PM starts [the way back](#the-way-back), for that alone |
| a development lamp is unwell | it is put back by hand to **build 30872**, the last one signed before the merge, if Monday's try on a lamp has held. If it was muted, mute it again: that a mute outlives the way back isn't shown |
| a run has begun to sign and publish | don't break it off. That can leave the lamps' feed without a head |

## The way back

One branch, one pull request, one build: first the taking back, then the fix, each a commit of its own. **Some 50 minutes in all,** as its build is made anew.

```sh
git fetch origin
M=<the merge, all 40 letters>
git switch -c first/take-back "$M"
git revert --no-edit -m 1 "$M"
git diff --stat "$M^1" HEAD     # must print nothing
git rev-parse HEAD              # this is R: write it on the issue
git cherry-pick <the fix>       # or write it here; a pull request of several commits: git merge <its head>
git push origin first/take-back
```

- **It goes into `main` by "Create a merge commit" too.** Squashed, `R` is gone, and Brain v3 can't be brought in again this way.
- **It needs a READ-OK at its own head, by somebody other than its author.** It's no train, so nobody else's stands for it.
- Has `main` moved on since `M`, then put `origin/main` in place of `"$M"` in the `git switch` line. The `diff` then shows just what came after the merge.
- The development lamps follow `main` by themselves, so they are offered the old programs again as soon as that build is signed. Their keeper hears of it first.
- Say the trap at the top of this page on the issue, in the same minute.

## Brain v3 in again

```sh
git fetch origin
M=<Tuesday's merge, all 40 letters>
R=<the taking back, all 40 letters>
git switch -c first/brain-v3-again origin/main
git revert --no-edit "$R"         # R itself, without -m
git merge origin/first/brain-v3   # what was mended meanwhile
git diff --stat "$M" HEAD         # must show the fix and what was mended meanwhile, nothing else
```

| don't | because |
|---|---|
| merge `first/brain-v3` without the `git revert` | git says "Already up to date" and nothing comes. With newer commits in it only those come |
| revert the taking back's **pull request** in place of `R` | the customer's fix goes with it, and git says nothing |

**If the `git revert` stops,** the fix touched a file that Brain v3 has changed as well. `git status` says which kind it is:

| `git status` says | do |
|---|---|
| **deleted by them** | Brain v3 has deleted that file: `git rm` it. The fix isn't in Brain v3 then, and somebody says whether its new program needs it too |
| **both modified** | the file stays. Put the fix into Brain v3's version by hand, then `git add` it. **Never `git rm` it:** Brain v3 needs it |

Then `git revert --continue`.

Afterwards it goes the whole way again: a train, all checks, the lamp, the PM.

### Somebody merged the taken-back `main`

Finish that merge, then take the taking back out of that branch too:

```sh
git revert --no-edit "$R"
```

It asks about the files touched in that branch: keep your own. In the rehearsal everything was back, with the branch's own mend.

## What the rehearsal showed

Done on 1 January 2027 with git alone, on a copy: that day's `main`, Brain v3 as a trial join of 6,303 files, and two open fixes; and once more over the head of the next day, 6,518 files. Taken back, `main` was its old self, the same tree to the last byte. Both fixes went on, and Brain v3 came in again whole with only the fix beside it. No build and no test was run on these trees. What an older build makes of what Brain v3 has stored on a lamp isn't shown.
