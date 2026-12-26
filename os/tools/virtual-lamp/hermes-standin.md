# hermes-standin.py: an agent that isn't ready yet, on a virtual lamp
`python3 -I hermes-standin.py --ready-after 300 --key-file DIR/key` (leave `--ready-after` out: never ready).
Start the real `pai-tasks` with the two `PAI_TASKS_DESK_HERMES_*` lines it prints; set a page skill's time a few minutes ahead.
Each request is printed with "ready" or "not ready"; a `POST /v1/runs` line means the work was handed over.
It runs nothing and checks no key: for hand-over timing only.
