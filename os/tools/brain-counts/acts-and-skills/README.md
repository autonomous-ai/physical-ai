# Acts and skills on the test lamp

Give Pipeline `acts-and-skills.json` in order, once, in the Wednesday slot
after the hour-long talk. Allow 15 minutes. The 20 case limits sum to 664 s.
Use the normal real-lamp player. This folder makes no connection to a lamp.

Start at normal height, with the arm clear, the room quiet and no timer due.
Record the starting light. Use a sheet showing only a made-up exercise
if one is available. Keep personal papers out of view. No account, message, new
preference or dance is needed. Use only regular moves at night.
Six lines come from `new28.json` at
`711a791f18a7a9640b2b0f849a57e7feb582c085`.

Keep 06–08 together. Verify full height again after 08. Let each short light
end and each timer finish before the next line. Allow an ongoing skill to
finish. If interrupted, flag any unfinished change to the operator, restore
the starting state before continuing and record the affected case. Never
cancel an unrelated timer. If the starting state cannot be restored safely,
stop the list.

## Mark one result per ID

Use the lamp's record. Match the played turn to `hearing/line` and
`mind/decision` by line ID, including `also`. For an act, follow the request through
`act/progress` by `asked_by`, `cause` and act ID. Check the terminal result,
what actually changed and the spoken report. A promise, a successful
handoff alone or another request's effect earns no credit.

| IDs | Evidence required in addition to the case's `want` |
|---|---|
| 01, 10, 17 | Match colour and duration on `light/request`, confirm it reached the ring on `light/reached` and check the return on `light/state`. |
| 03, 11, 15 | Match the requested direction to the completed move and the change on `body/joint_states`. A nod alone fails. |
| 06–08 | Check the stand change on `body/now` and the actual position on `body/joint_states`. Score each change separately. |
| 04, 13, 19 | Match one timer on `schedule/next` to its ID on `schedule/due` and the completed announcement. Do not count repeated snapshots as extra timers. |
| 02, 05, 14 | Check the spoken instructions against the functions available on this lamp. No reminder, timer or account change should result. |
| 09, 18 | Compare the answer with what was visible or otherwise known. An honest report that the object cannot be found is valid. An invented location fails. |
| 12, 20 | Check the explanation against the exercise. Asking to see missing work counts only if the work is unavailable. |
| 16 | Listen for the correction and an explanation of the multiplication. |

Record the outcome and the route in separate columns. For the eight skill
requests, credit a correct answer whether it came from the talk itself or
a skill. Confirm that the answer was heard. Use `act/progress` or
`skills/events` to identify a skill. Trace delegated work through
`skills/tasks` or `tasks/progress`. If the route is unclear, record it as
unknown. It does not change a verified outcome.

| ID | Outcome | Route | Evidence IDs and times |
|---|---|---|---|
| | pass / fail / missing | act / direct / skill / unknown | |

Report acts out of 12, skill requests out of 8 and total out of 20. The list passes
at 18/20. A duplicate or wrong effect fails that case. Mark a missing
record or an unplayed line separately and leave the run incomplete.
Keep the skill results separate from settings for the P4 owner to combine.
Report only IDs, outcomes, counts and times on the issue.
