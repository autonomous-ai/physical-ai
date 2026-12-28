# A skill made by voice that sends something

**A skill made by voice that sends something asks for the yes as it is made** (designed, not built, and without a contract number until it is; #13038, 28 Dec 2026). It adds no rule: the model says whether it was a yes.

**Why.** `make_skill` ([0.298](contract/0.298.md)) makes one page. `pai-skills` writes the manifest around it, `page = true` and at most a time: no account, and nothing to send. So a skill that is to mail somebody every weekday at six is made and told as "now on". At six its work is refused, `not_in_skill`; with the account named it would still be `not_the_owner`, as nobody asked for it in a line. The write that is fixed word for word in a skill's file (`pai_services::skill_writes`) belongs to a `skill.toml` with one `write` step, which `make_skill` never makes. Until this is built `make_skill` tells the model that such a skill can't reach an account.

**From the wish to the yes**

| Writer to reader | What is new |
|---|---|
| the agent to `pai-skills-manage@` | one more line in the page's header, `sends:`, the whole write as JSON: service, action, to whom, text. Only beside a time or a `when`. An address that isn't in the wish is never guessed: `sends: unresolved`, nothing is made, and the lamp says what is missing |
| `pai-skills-manage@` to the skill's folder | the line is checked as it stands (`skill_writes::check`); the skill has that one step, its account and a package record. The folder is root's: `pai-skills` can't write it |
| `pai-tasks` to `pai-mind` | the end of the making says that there is something to agree to, and for which skill. No content |
| `pai-skills` to `pai-mind`, private | `{skill}` gives `{writes, sha256, when}`, read out of the skill as it lies on the lamp, for `pai-mind` alone |
| `pai-services` to `pai-mind`, private, `pai-mind.service` its one asker | in two steps, as `services/change` has them ([0.328](contract/0.328.md)). `{skill, writes, sha256}` changes nothing and says what a yes would do: to whom each write goes, from which account, and whether anyone can see it. The same with `agreed`, that answer, approves it, if it is still that to the letter |

**The question** is one of those that wait for an answer (`mind/src/asked_first.rs`, [0.320](contract/0.320.md)). It says what is sent, to whom, how often, and that anyone can see it, if so. All of it has to have been told, and each address heard, before a yes counts.

**Who may say it**

- The approval is the program's own call. It is none of the functions the model is offered.
- **Why the question isn't made from what `pai-tasks` says:** its agents run in its unit, and the kernel names each of them `pai-tasks`. One could have the lamp ask "every Friday?" of a skill that sends each hour. For the same reason `pai-tasks` can't approve.
- **No hash, no yes.** `skill_write_approve` takes a yes without `sha256` today and approves whatever is installed. Here it must be named.

**When it isn't a plain yes**

- **A no, or no answer:** the skill stays on and nothing is approved. Each sending is refused by `pai-services` ("waiting for the owner's yes"), and the lamp says once that the skill is on and sends nothing yet.
- **A yes to half of it** is none ([0.320](contract/0.320.md)).
- **Made anew, or its account linked anew:** nothing is approved, and it is asked again.
- **The account isn't linked:** refused with that reason, which the lamp says.
- **"Let it send after all", later:** turning on a skill that still waits opens the same question. The answer of `turn_skills` says so (`next`), or the talk would take it for done.

**What will prove it.** The virtual lamp plays a yes, a no, no answer, half told, made anew and the account gone, and a job that names another time than the package has: the lamp asks what the package says. The proof is what `pai-services` holds afterwards, not what the lamp says.

**Not looked at yet:** whether a repeating skill may add calendar events, as the event's day is fixed in the file.
