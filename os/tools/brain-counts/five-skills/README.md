# Account reads in the skill picker

The capture uses the production stream at 71719bd5bc. It follows Quiet 2's example at eacda5ac. Run from the repository root with a built example.

```sh
(cd os && cargo build --locked -p pai-thought --example read_moments)
python3 -BI os/tools/brain-counts/five-skills/read_prompts.py --write os/target/debug/examples/read_moments
python3 -BI os/tools/brain-counts/five-skills/read_prompts.py --check
```

The 6 morning mail cases come from tests-9674, 84de7e3a, and the 40 calendar cases from Bus, 1cd16855e. Both keys were open at the time of this diagnostic. The candidate sentences predate opening the keys here and are from 0f908f172. This comparison cannot replace a fresh blind count.

Both questions use the same 19 skills in alphabetical order and the same captured moment. Only the three `when` sentences change. They go in alternating order. Without arguments the script sends the pairs to the team's Qwen endpoint using URL, KEY and MODEL. It prints the replies and never executes them.

Two consecutive steps share the observation from each invented scene. The desk duration approximates the time in view. The words and picture description are scripted. Account status comes from the view, with Gmail linked for the mail scenes and Google Calendar for calendar scenes unless absent or out of view. There is no inbox count. The page stands in for known history. Earlier reads in 57, 304 and 306 go through the real last-run field. A choice alone cannot demonstrate that an account was read or that anyone heard it. A second person should still prevent a private read even if the model picks one.
