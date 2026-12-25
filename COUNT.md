ROW | It starts a skill by itself | right 43 of 60 | virtual 60, lamp 0 | kinds: alone 12/12, present 12/12, question 1/12, stop 12/12, twice 6/12 | build c8ecaa3a69

# Autonomous skills on the virtual lamp

All 60 plays finished. All 12 questions got the correct spoken answer. Only one of those 12 plays also finished the routine. Every stop cut the job and blocked the next move. Every identical request while work was active was dropped. All six repeats just after completion started a second job.

[Build](https://github.com/autonomous-ai/physical-ai/actions/runs/51832079273) at `first/build-3-g` commit `c8ecaa3a695e40f21c11364b0f00661bfe15287f`. GitHub Actions ran [seeds 1–8](https://github.com/autonomous-ai/physical-ai/actions/runs/51834495787/job/160252322236) and [seeds 9–60](https://github.com/autonomous-ai/physical-ai/actions/runs/51835181830/job/160261151146) on four Ubuntu x86-64 machines per batch. The count jobs contain one `SKILL` record per seed. No missing verdicts, retries or additional checker failures.

## Why 17 plays missed

| Seeds | What the recording shows | Cause |
| --- | --- | --- |
| 33, 43 | The first bob was cut. The second light was never requested. | The turn to the caller replaced the head move. The scripted agent ended at the cut. |
| 13, 23 | The tilt was cut after the first bob. The second light was never requested. | Same interruption on move two. |
| 9, 19, 29, 39, 49, 59 | Both lights drew. The groove was cut and the last bob never ran. | Same interruption on move three. |
| 53 | The question arrived about 43 ms before the task request. Attention held the head at record 12685. The first bob was passed at 12714 and dropped as `busy` at 12724. The look ended at 12756. | An autonomous agent move cannot queue behind this look. The agent exited on refusal before asking for the second light. |
| 6, 16, 26, 36, 46, 56 | Identical requests 2.779–3.200 s after the first job ended each produced two distinct job IDs and two task `did` outcomes. | The duplicate check only looks at active work. Completed jobs leave that set. |

**Questions.** The ten cut outcomes name `pai-act` and an `attention-…` request as the replacement. [Act gives the caller the head](<https://github.com/autonomous-ai/physical-ai/blob/c8ecaa3a695e40f21c11364b0f00661bfe15287f/os/crates/act/src/turns.rs#L983-L991>). When attention already has it, [a lower priority request goes to wait_or_pass](<https://github.com/autonomous-ai/physical-ai/blob/c8ecaa3a695e40f21c11364b0f00661bfe15287f/os/crates/act/src/turns.rs#L954-L972>). Its [waiting rules](<https://github.com/autonomous-ai/physical-ai/blob/c8ecaa3a695e40f21c11364b0f00661bfe15287f/os/crates/act/src/turns.rs#L1192-L1210>) reserve [own_move](<https://github.com/autonomous-ai/physical-ai/blob/c8ecaa3a695e40f21c11364b0f00661bfe15287f/os/crates/act/src/turns.rs#L2293-L2299>) for Thought. The skill asks as Agent. [The scripted agent](os/tools/brain-v3-acceptance/skill-moves.py#L72-L92) ends on refusal or cut. Giving the person priority is intentional. These eleven misses measure failure to complete the combined routine, not failures to answer. All 115 requested light changes reached the ring and drew. The other five were never sent.

**Repeated starts.** [The simulator](<https://github.com/autonomous-ai/physical-ai/blob/c8ecaa3a695e40f21c11364b0f00661bfe15287f/os/crates/sim/src/tasks/run.rs#L189-L220>) checks `work.going()`. [The task engine](<https://github.com/autonomous-ai/physical-ai/blob/c8ecaa3a695e40f21c11364b0f00661bfe15287f/os/crates/tasks/src/engine.rs#L3809-L3822>) checks `WorkStatus::Started`. Both match [contract 0.217](<https://github.com/autonomous-ai/physical-ai/blob/c8ecaa3a695e40f21c11364b0f00661bfe15287f/os/docs/contract/0.217.md#L8>), which covers work still under way. Neither prevents an immediate restart after completion. The agent script follows the first job only. The second job's start and end are recorded, with no claim of a second physical performance.

## What counted

A knock prompted the scripted thought model to start `act-it-out` with no person as its cause. The job had to start once, complete bob, tilt, music_groove and bob in order with changes in joint position, draw the two requested level-four colours, and end as `did`. A question also required a correct uncut voice reply. Six questions were near the start and six during the groove. Only seed 3 completed both the answer and the routine.

A stop instead had to cut the groove and task, with no later move from that job. All 12 stale bob probes were explicitly refused as `stopped`. On the scene clock the body cut followed the finished stop utterance by 0–23 ms and the task cut by 67–124 ms. Repeat trials required the second request to be dropped. All six active duplicates ended as `already_under_way`.

The models, agent and task service were scripted. The virtual task service [ends after its configured duration](<https://github.com/autonomous-ai/physical-ai/blob/c8ecaa3a695e40f21c11364b0f00661bfe15287f/os/crates/sim/src/tasks.rs#L636-L658>) of 24 s unless cancelled, [reporting did independently of the agent's moves](<https://github.com/autonomous-ai/physical-ai/blob/c8ecaa3a695e40f21c11364b0f00661bfe15287f/os/crates/sim/src/tasks/run.rs#L84-L96>). This is why task status alone would miss all eleven interrupted routines. No lamp code was changed. No hardware or live model was tested.

## Evidence by seed

Numbers refer to the recording's message numbers. D means did, C cut and X dropped. The light columns give reached/drawn message numbers for each colour. A dash means the agent never requested that light. Question offsets are relative to the task request, repeat offsets to the first task end and stop offsets to the finished utterance. Milliseconds are rounded down.

| Seed | Scene | Result | Task outcome | Moves | Ring reached/drawn | Timing and response |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | alone | ok | did #21913 | DDDD | yellow 11061/10889, green 15354/15181 |  |
| 2 | present | ok | did #23406 | DDDD | red 12293/12122, yellow 13656/13489 |  |
| 3 | question · start | ok | did #23091 | DDDD | pink 11987/11792, orange 13288/13583 | asked -104 ms, reply #12650 |
| 4 | stop | ok | cut #17715 | DDC | blue 13309/13152, cyan 14658/14484 | task cut 83 ms, refused stopped |
| 5 | twice · under way | ok | dropped (repeat) #11984, did #23350 | DDDD | green 11893/11709, blue 13312/13105 | repeat -23503 ms, 1 starts |
| 6 | twice · after | bad | did #24924, did #37958 | DDDD | cyan 13354/13174, green 14741/14563 | repeat 2856 ms, 2 starts |
| 7 | alone | ok | did #21985 | DDDD | red 11173/10997, blue 15449/15288 |  |
| 8 | present | ok | did #22564 | DDDD | purple 11491/11317, red 12821/12665 |  |
| 9 | question · middle | bad | did #23372 | DDC | red 12237/12070, pink 13556/13860 | asked 7538 ms, reply #16563 |
| 10 | stop | ok | cut #14897 | DDC | orange 11894/11742, green 13265/13090 | task cut 67 ms, refused stopped |
| 11 | alone | ok | did #24828 | DDDD | pink 13811/13662, cyan 18232/18054 |  |
| 12 | present | ok | did #23055 | DDDD | purple 11922/11768, orange 13288/13120 |  |
| 13 | question · start | bad | did #23489 | DC | purple 12284/12122, cyan –/– | asked 1000 ms, reply #13564 |
| 14 | stop | ok | cut #18175 | DDC | pink 13867/13695, cyan 15186/15021 | task cut 83 ms, refused stopped |
| 15 | twice · under way | ok | dropped (repeat) #11686, did #22717 | DDDD | red 11587/11903, pink 12949/12758 | repeat -23484 ms, 1 starts |
| 16 | twice · after | bad | did #23964, did #36460 | DDDD | purple 12822/13162, cyan 14187/14017 | repeat 2779 ms, 2 starts |
| 17 | alone | ok | did #22587 | DDDD | pink 11574/11422, purple 15974/15798 |  |
| 18 | present | ok | did #24015 | DDDD | red 12914/12725, cyan 14252/14086 |  |
| 19 | question · middle | bad | did #24495 | DDC | green 13261/13104, cyan 14607/14434 | asked 8557 ms, reply #18110 |
| 20 | stop | ok | cut #17223 | DDC | orange 13385/13212, yellow 14730/14562 | task cut 83 ms, refused stopped |
| 21 | alone | ok | did #24902 | DDDD | yellow 13834/14135, orange 18280/18125 |  |
| 22 | present | ok | did #23505 | DDDD | red 12517/12336, purple 13834/13665 |  |
| 23 | question · start | bad | did #23346 | DC | cyan 12311/12145, red –/– | asked 978 ms, reply #13507 |
| 24 | stop | ok | cut #17285 | DDC | blue 13874/13694, purple 15217/15052 | task cut 124 ms, refused stopped |
| 25 | twice · under way | ok | dropped (repeat) #11612, did #22613 | DDDD | green 11535/11878, orange 12892/12721 | repeat -23498 ms, 1 starts |
| 26 | twice · after | bad | did #23009, did #35575 | DDDD | pink 11933/11744, green 13267/13078 | repeat 2919 ms, 2 starts |
| 27 | alone | ok | did #24786 | DDDD | blue 13798/13644, pink 18173/17990 |  |
| 28 | present | ok | did #24290 | DDDD | yellow 13231/13571, orange 14568/14401 |  |
| 29 | question · middle | bad | did #24445 | DDC | purple 13232/13554, orange 14595/14421 | asked 8477 ms, reply #18049 |
| 30 | stop | ok | cut #15370 | DDC | orange 11385/11230, green 12735/12559 | task cut 83 ms, refused stopped |
| 31 | alone | ok | did #24819 | DDDD | cyan 13800/13645, orange 18186/18013 |  |
| 32 | present | ok | did #25347 | DDDD | orange 14189/14021, red 15520/15354 |  |
| 33 | question · start | bad | did #24121 | C | green 12968/12757, orange –/– | asked 337 ms, reply #13854 |
| 34 | stop | ok | cut #17732 | DDC | cyan 14217/14066, pink 15566/15387 | task cut 105 ms, refused stopped |
| 35 | twice · under way | ok | dropped (repeat) #13103, did #24055 | DDDD | purple 13014/12851, orange 14328/14161 | repeat -23478 ms, 1 starts |
| 36 | twice · after | bad | did #23986, did #36463 | DDDD | cyan 12895/12725, purple 14230/14064 | repeat 2862 ms, 2 starts |
| 37 | alone | ok | did #24336 | DDDD | orange 13426/13263, blue 17792/17635 |  |
| 38 | present | ok | did #22554 | DDDD | yellow 11517/11340, red 12850/13141 |  |
| 39 | question · middle | bad | did #22692 | DDC | green 11494/11823, purple 12807/13142 | asked 8178 ms, reply #16184 |
| 40 | stop | ok | cut #17587 | DDC | yellow 14120/13958, green 15471/15302 | task cut 104 ms, refused stopped |
| 41 | alone | ok | did #23400 | DDDD | red 12439/12298, blue 16814/17118 |  |
| 42 | present | ok | did #24813 | DDDD | pink 13762/14073, cyan 15094/14927 |  |
| 43 | question · start | bad | did #24844 | C | purple 13730/13561, cyan –/– | asked 676 ms, reply #14838 |
| 44 | stop | ok | cut #17099 | DDC | red 14113/13959, orange 15457/15291 | task cut 86 ms, refused stopped |
| 45 | twice · under way | ok | dropped (repeat) #11537, did #22563 | DDDD | red 11497/11322, blue 12817/12646 | repeat -23579 ms, 1 starts |
| 46 | twice · after | bad | did #22566, did #34992 | DDDD | orange 11539/11362, purple 12876/13181 | repeat 2882 ms, 2 starts |
| 47 | alone | ok | did #22364 | DDDD | pink 11469/11328, red 15861/15703 |  |
| 48 | present | ok | did #23409 | DDDD | yellow 12435/12266, cyan 13719/13548 |  |
| 49 | question · middle | bad | did #24341 | DDC | pink 13188/13019, red 14538/14366 | asked 8538 ms, reply #18078 |
| 50 | stop | ok | cut #16308 | DDC | cyan 11890/11730, orange 13243/13075 | task cut 123 ms, refused stopped |
| 51 | alone | ok | did #23309 | DDDD | pink 12389/12239, orange 16762/16583 |  |
| 52 | present | ok | did #24936 | DDDD | orange 13829/13648, green 15170/15014 |  |
| 53 | question · start | bad | did #23987 | X | orange 12943/13256, pink –/– | asked -43 ms, reply #13578 |
| 54 | stop | ok | cut #15819 | DDC | red 12516/12336, orange 13876/13694 | task cut 83 ms, refused stopped |
| 55 | twice · under way | ok | dropped (repeat) #13860, did #24946 | DDDD | purple 13824/13647, yellow 15171/15002 | repeat -23574 ms, 1 starts |
| 56 | twice · after | bad | did #25293, did #37925 | DDDD | purple 14173/14013, yellow 15508/15337 | repeat 3200 ms, 2 starts |
| 57 | alone | ok | did #23823 | DDDD | red 12874/12725, purple 17274/17084 |  |
| 58 | present | ok | did #22648 | DDDD | yellow 11534/11359, red 12860/13175 |  |
| 59 | question · middle | bad | did #25372 | DDC | red 14170/13995, blue 15533/15363 | asked 6472 ms, reply #18117 |
| 60 | stop | ok | cut #16746 | DDC | purple 12291/12130, red 13620/13458 | task cut 103 ms, refused stopped |
