//! What the voice tells its model of work handed over, each line put together from its slots
//! ([`NewsWords`]), and where the lamp's skills are installed.
use std::path::PathBuf;

/// Where the lamp's skills are installed (`pai-skills --dir` in the
/// product's unit), each in a folder of its name.
pub const INSTALLED: &str = "/var/lib/pai/skills";

/// The skills folder the voice reads, as the manage helper and lamp-update
/// say it on `skills/folder` (#10709), taken only when it is [`INSTALLED`],
/// as `pai-skills` takes it only for its own `--dir`. With nothing said
/// (neither has run since the lamp started), or another folder said,
/// [`INSTALLED`] itself, the fallback: a said path is never read, so
/// whoever can write the topic can't point the voice anywhere.
pub fn installed_folder() -> PathBuf {
    installed_folder_on(pai_bus::Bus::from_environment().ok().as_ref())
}

/// [`installed_folder`] with the bus `bus`.
pub fn installed_folder_on(bus: Option<&pai_bus::Bus>) -> PathBuf {
    let said = bus
        .and_then(|bus| bus.latest(pai_msgs::SkillFolder::TOPIC).ok().flatten())
        .and_then(|message| message.parse::<pai_msgs::SkillFolder>().ok());
    match said {
        None => PathBuf::from(INSTALLED),
        Some(said) if said.folder == INSTALLED => PathBuf::from(said.folder),
        Some(_) => PathBuf::from(INSTALLED),
    }
}

/// `text` with each `{slot}` filled, in one pass, so a filled value (a
/// task's words, an agent's answer) is never read as a slot.
pub fn fill(text: &str, slots: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|close| open + close) else {
            break;
        };
        out.push_str(&rest[..open]);
        let name = &rest[open + 1..close];
        match slots.iter().find(|(slot, _)| *slot == name) {
            Some((_, value)) => out.push_str(value),
            None => out.push_str(&rest[open..=close]),
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// What the news of work handed over says (Task news' `[news.words]`):
/// each told inside the voice's "(Nobody has spoken. …)", the task's and
/// the answer's words quoted and cut by the voice (`task_news`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewsWords {
    /// Finished, with its answer whole: `{who}` (twice), `{when}`,
    /// `{asked}`, `{answer}`, `{computer}` and `{no_question}`.
    pub done: String,
    /// ...or cut: the same slots.
    pub done_cut: String,
    /// Waiting for the person, having said nothing: `{who}`, `{asked}`,
    /// `{waiting}`.
    pub asking: String,
    /// ...or with what it last said: and `{answer}`.
    pub asking_said: String,
    /// `{waiting}`, with `{who}` and `{computer}`: it said nothing...
    pub waiting: String,
    /// ...or something.
    pub waiting_said: String,
    /// Stopped, or failed, without finishing: `{who}`, `{asked}`,
    /// `{answer}`.
    pub stopped: String,
    /// A task whose stop the tasks part could not resolve in time, ended
    /// `failed` with pai-tasks' lost-track words (`direct::LOST_TRACK`):
    /// said whole, once, with `{asked}` and `{who}`; never a stop told, and
    /// never those words quoted as the agent's. A skill without it says the
    /// built-in words.
    pub lost_track: String,
    /// `{when}`: within ten minutes...
    pub just: String,
    /// ...or longer ago.
    pub while_ago: String,
    /// `{no_question}`: whole...
    pub no_question: String,
    /// ...cut...
    pub and_no_question: String,
    /// ...and for Devin Cloud, whose answer may ask something (`{asks}`):
    /// whole...
    pub no_question_asks: String,
    /// ...cut.
    pub and_no_question_asks: String,
    /// `{asks}`, with `{computer}`.
    pub asks: String,
    /// A hand-over that did not reach its agent: `{asked}` and `{who}`...
    pub failed: String,
    /// ...or may not have.
    pub failed_unsure: String,
    /// ...or did not, as the folder it works in isn't on `{computer}`
    /// (pai-tasks' `serve --folder-missing`, #2840). A skill without it
    /// says the built-in words, so one written before it still passes.
    pub failed_folder: String,
    /// ...or did not, as `{who}` isn't signed in on `{computer}`
    /// (pai-tasks' `serve --engines-ready`, openharness#1788). A skill
    /// without it says the built-in words, so one written before it still
    /// passes.
    pub failed_signed_out: String,
    /// ...or did not, as Harness on `{computer}` can't hand `{who}` a first
    /// prompt (pai-tasks' `engine_no_prompt`): no retry helps until it is
    /// updated there. A skill without it says the built-in words.
    pub failed_no_prompt: String,
    /// ...or did not, as the session the router chose for it on
    /// `{computer}` is busy (pai-tasks' `agent_busy`):
    /// nothing was typed into it, and no new one was started. A skill
    /// without it says the built-in words.
    pub failed_busy: String,
    /// ...or did not, as the earlier session the person named is closed
    /// (pai-tasks' `session_closed`, Harness's `NOT_RUNNING`, or
    /// `session_stopped`, `serve --reply-named`, #5535): nothing was typed
    /// and nothing new started, and the person is told how to open it
    /// again or to ask for a new one. A skill without it says the built-in
    /// words.
    pub failed_closed: String,
    /// ...or as reopening it could not be confirmed yet (pai-tasks'
    /// `session_resume_unconfirmed`): the same,
    /// and that they may try again in a moment. A skill without it says
    /// the built-in words.
    pub failed_closed_soon: String,
    /// ...or was not sent, as the lamp is still getting ready (pai-tasks'
    /// `openclaw_gateway_not_ready`, or `harness_not_running`, #7282):
    /// told at once in [`NOT_READY_LINE`]'s words, not as a plain
    /// failure. A skill without it says the built-in words.
    pub failed_not_ready: String,
    /// ...or was ended as the lamp's kept session got stuck and was
    /// restarted under it (pai-tasks' `one_session_stuck`, #7906 sign 5):
    /// told at once in [`STUCK_LINE`]'s words. A skill without it says the
    /// built-in words.
    pub failed_stuck: String,
    /// ...or was not sent, as the agent it was for (OpenClaw) is not the
    /// lamp's agent now (pai-tasks' `agent_not_lamp_default`,
    /// `direct::NOT_DEFAULT`): told at once in [`NOT_DEFAULT_LINE`]'s
    /// words, not as a plain failure. A skill without it says the built-in
    /// words.
    pub failed_not_default: String,
    /// A new start that timed out, being checked (pai-tasks'
    /// `start_checking`, #8170): `{asked}` and `{who}`. Never said as
    /// failed, and no retry offered. A skill without it says the built-in
    /// words.
    pub checking: String,
    /// ...checked, and never begun (`not_started`): said plainly as not
    /// started. A skill without it says the built-in words.
    pub failed_not_started: String,
    /// ...checked, and not sure (`start_unsure`: two sessions fit, or the
    /// computer could not be read): never said as failed. A skill without
    /// it says the built-in words.
    pub start_unsure: String,
    /// A hand-over that went into an earlier session of the person's, by
    /// its name (pai-tasks' `serve --reply-named`, #5535): `{asked}`,
    /// `{who}` and `{session}`, so a wrong one is heard at once. A skill
    /// without it says the built-in words.
    pub joined: String,
    /// ...or, with no name of its own, by what it was first asked:
    /// `{asked}`, `{who}` and `{earlier}`.
    pub joined_asked: String,
    /// Said after [`Self::joined`] or [`Self::joined_asked`] for a session
    /// that was closed and reopened for the work (pai-tasks'
    /// `dispatch.joined.resumed`): with its earlier
    /// conversation...
    pub joined_reopened: String,
    /// ...or in a new one. No slots; a skill without them says the
    /// built-in words.
    pub joined_fresh: String,
    /// A question task answered (`agent_tasks::QUESTION`), with its answer
    /// whole: the slots of [`Self::done`], `{asked}` the person's question.
    /// A skill without it says the built-in words, so one written before it
    /// still passes.
    pub answered: String,
    /// ...or cut: the same slots.
    pub answered_cut: String,
}

/// [`NewsWords::failed_folder`]'s words, built in.
fn failed_folder() -> String {
    "The work the person asked you to hand over, \"{asked}\", did not reach {who}: the folder it works in isn't on {computer}, so it could not start. Tell them that in one plain, light sentence, with no technical words or paths, and that the folder has to be made there first.".into()
}

/// [`NewsWords::failed_no_prompt`]'s words, built in.
fn failed_no_prompt() -> String {
    "The work the person asked you to hand over, \"{asked}\", did not reach {who}: {computer} can't start it with work yet, so trying again won't help. Tell them that in one plain, light sentence, with no technical words, and that the software on that computer has to be updated first.".into()
}

/// [`NewsWords::lost_track`]'s words, built in.
fn lost_track() -> String {
    "I lost track of '{asked}' after you asked me to stop it, so it may still be running on {who}. Please check on it there.".into()
}

/// [`NewsWords::failed_busy`]'s words, built in.
fn failed_busy() -> String {
    "The work the person asked you to hand over, \"{asked}\", did not reach {who}: {who} on {computer} is busy with something else right now, so it was not given to it. Tell them that in one plain, light sentence, with no technical words, and to ask you again once it is done.".into()
}

/// [`NewsWords::failed_closed`]'s words, built in: the first builder's
/// ruling on #5784's follow-up, said as it is.
fn failed_closed() -> String {
    "The work the person asked you to hand over, \"{asked}\", did not reach {who}: the earlier session they named is closed, so nothing was typed into it and nothing new was started. Tell them in these words, and nothing more: \"That session is closed. Open it in the Harness app and ask me again, or I can start a new one in the same project.\"".into()
}

/// [`NewsWords::failed_closed_soon`]'s words, built in.
fn failed_closed_soon() -> String {
    "The work the person asked you to hand over, \"{asked}\", did not reach {who}: the earlier session they named is closed, and reopening it could not be confirmed yet, so nothing was typed into it and nothing new was started. Tell them in these words, and nothing more: \"That session is closed. Open it in the Harness app and ask me again, or I can start a new one in the same project. Or try again in a moment.\"".into()
}

/// What the person hears when the lamp is still getting ready. The same
/// sentence as #7278's `made_skill::NOT_READY_LINE`; merge the two into
/// one constant once both are on pai-voice.
pub const NOT_READY_LINE: &str = "I'm still getting ready. Give me a minute and ask me again.";

/// How long after the lamp starts a not-ready refusal is told as
/// [`NOT_READY_LINE`] (El's P2 on #7351): pai-tasks' own most for a lamp
/// said to be starting (`STARTING_AT_MOST`, 180 s). Past it, a Gateway or
/// Harness still not up is broken, not starting, and is told as a plain
/// failure, as before, never "give me a minute" for good.
pub const NOT_READY_WITHIN_MS: u64 = 180_000;

/// Whether a not-ready refusal at `since_boot_ms` after the lamp started
/// is told as [`NOT_READY_LINE`]: within [`NOT_READY_WITHIN_MS`]; an
/// unknown time is not.
pub fn not_ready_told(since_boot_ms: Option<u64>) -> bool {
    since_boot_ms.is_some_and(|since| since <= NOT_READY_WITHIN_MS)
}

/// The time since the lamp started, from `/proc/uptime`; none where it
/// can't be read.
pub fn since_boot_ms() -> Option<u64> {
    let uptime = std::fs::read_to_string("/proc/uptime").ok()?;
    let seconds: f64 = uptime.split_whitespace().next()?.parse().ok()?;
    (seconds.is_finite() && seconds >= 0.0).then_some((seconds * 1000.0) as u64)
}

/// [`NewsWords::failed_not_ready`]'s words, built in.
fn failed_not_ready() -> String {
    format!(
        "The work the person asked you to hand over, \"{{asked}}\", was not handed to {{who}}: the lamp is still getting ready, so nothing was started. Tell them in these words, and nothing more: \"{NOT_READY_LINE}\""
    )
}

/// What the person hears when the lamp's agent got stuck under their ask
/// and is being restarted (#7906 sign 5): the ask ended, the next one goes
/// to the restarted session.
pub const STUCK_LINE: &str = "I can't handle that right now; please ask me again in a few minutes.";

/// [`NewsWords::failed_stuck`]'s words, built in.
fn failed_stuck() -> String {
    format!(
        "The work the person asked you to hand over, \"{{asked}}\", was not handed to {{who}}: the lamp's agent got stuck and is being restarted, so nothing was done. Tell them in these words, and nothing more: \"{STUCK_LINE}\""
    )
}

/// What the person hears when work they asked of OpenClaw was refused at
/// once because OpenClaw is not the lamp's agent now (pai-tasks'
/// `agent_not_lamp_default`): only OpenClaw is refused so.
pub const NOT_DEFAULT_LINE: &str = "OpenClaw isn't the lamp's agent right now.";

/// [`NewsWords::failed_not_default`]'s words, built in.
fn failed_not_default() -> String {
    format!(
        "The work the person asked OpenClaw to do, \"{{asked}}\", was not handed over: OpenClaw is not the lamp's agent now, so nothing was started. Tell them in these words, and nothing more: \"{NOT_DEFAULT_LINE}\""
    )
}

/// What the person hears when their work stopped because the lamp
/// switched to another agent (pai-tasks' `direct::SWITCHED`).
pub const SWITCHED_LINE: &str =
    "That stopped because I switched to another agent. Please ask me again.";

/// [`NewsWords::checking`]'s words, built in (#8170).
fn checking() -> String {
    "The work the person asked you to hand over, \"{asked}\", was slow to start with {who}, and you are not sure yet whether it started: it can still begin there in the next few minutes. Tell them that honestly in one or two plain, light sentences with no technical words, such as \"I'm not sure it started yet. I'll tell you if it does.\": never that it did not start or failed, and do not offer to start it again.".into()
}

/// [`NewsWords::failed_not_started`]'s words, built in (#8170).
fn failed_not_started() -> String {
    "The work the person asked you to hand over, \"{asked}\", did not start: you watched for it for fifteen minutes, and {who} never began it. Tell them that in one plain, light sentence, with no technical words, and that they can ask you again.".into()
}

/// [`NewsWords::start_unsure`]'s words, built in (#8170).
fn start_unsure() -> String {
    "The work the person asked you to hand over, \"{asked}\", may have started with {who}, but you are not sure: you could not tell which session on their computer it is. Tell them that in one plain, light sentence, with no technical words, never that it failed, and that they can look on their computer before asking again, so it doesn't run twice.".into()
}

/// [`NewsWords::joined_reopened`]'s words, built in.
fn joined_reopened() -> String {
    "It was closed, and you reopened it for this with its earlier conversation: begin with \"I reopened that session\".".into()
}

/// [`NewsWords::joined_fresh`]'s words, built in.
fn joined_fresh() -> String {
    "It was closed, and you reopened it for this, but in a new conversation: begin with \"I reopened that session\", and say it starts fresh, without the earlier conversation.".into()
}

/// [`NewsWords::joined`]'s words, built in.
fn joined() -> String {
    "The work the person asked you to hand over, \"{asked}\", went to {who} in their earlier session \"{session}\", not a new one. Tell them that in one short, plain sentence, naming that session, with no technical words, and that they can tell you if it's the wrong one.".into()
}

/// [`NewsWords::joined_asked`]'s words, built in.
fn joined_asked() -> String {
    "The work the person asked you to hand over, \"{asked}\", went to {who} in their earlier session, the one that was asked to \"{earlier}\", not a new one. Tell them that in one short, plain sentence, saying which session by what it was asked, in your own words, with no technical words, and that they can tell you if it's the wrong one.".into()
}

/// [`NewsWords::answered`]'s words, built in.
fn answered() -> String {
    ANSWERED.into()
}

/// [`NewsWords::answered_cut`]'s words, built in.
fn answered_cut() -> String {
    ANSWERED_CUT.into()
}

const ANSWERED: &str = "News from a question you handed over for the person. {who} {when} answered the question they asked it: \"{asked}\". Its answer: \"{answer}\". Tell them now in one or two natural spoken sentences, starting with something like \"{who} says…\", then the answer in plain words. Do not read out code, lists, file paths or links; if there is more than fits, say the rest is on {computer}. {no_question}";
const ANSWERED_CUT: &str = "News from a question you handed over for the person. {who} {when} answered the question they asked it: \"{asked}\". Its answer is long; it begins: \"{answer}\". Tell them now in one or two natural spoken sentences, starting with something like \"{who} says…\", then the answer in one plain line from that beginning, then that the rest is on {computer}. No code, lists, file paths or links, {no_question}";

/// [`NewsWords::failed_signed_out`]'s words, built in.
fn failed_signed_out() -> String {
    "The work the person asked you to hand over, \"{asked}\", did not reach {who}, as it isn't signed in on {computer}, so it could not start. Tell them that in one plain, light sentence, with no technical words, and that it has to be signed in there first.".into()
}

impl NewsWords {
    /// FALLBACK (#940): what the voice said before Task news had its own
    /// `[news.words]`, said for one release when the installed skill has
    /// none (or none that pass); the next release removes them.
    pub fn built_in() -> Self {
        Self {
            done: "News from work you handed over for the person. {who} {when} finished the task they gave it: \"{asked}\". What it came back with: \"{answer}\". Tell them now, the way a good chief of staff tells the person they work for: one or two natural spoken sentences, starting with something like \"Oh, {who} just finished…\" (or \"earlier\" if it was a while ago), then the gist of the result in plain words. Do not read out code, lists, file paths or links; if there is more than fits, say the rest is on {computer}. {no_question}".into(),
            done_cut: "News from work you handed over for the person. {who} {when} finished the task they gave it: \"{asked}\". Its answer is long; it begins: \"{answer}\". Tell them now in one or two natural spoken sentences, as a good chief of staff would: \"Oh, {who} just finished…\" (\"earlier\" if it was a while ago), then its gist in one plain line from that beginning (a story: who it is about and what happens; code: what it does now), then that the rest is on {computer}. Never only that. No code, lists, file paths or links, {no_question}".into(),
            asking: "News from work you handed over for the person. {who} has stopped and is waiting for them about the task they gave it: \"{asked}\". {waiting}".into(),
            asking_said: "News from work you handed over for the person. {who} has stopped and is waiting for them about the task they gave it: \"{asked}\". What it last said: \"{answer}\". {waiting}".into(),
            waiting: "Tell them once, in one short sentence, that {who} is waiting for them on {computer} and that they can answer it there. It did not say what it is asking: do not ask a question for it or guess one.".into(),
            waiting_said: "Tell them once, in one short sentence, that {who} is waiting for them on {computer} and that they can answer it there. If what it last said is a question to them, you may pass it on in your own words; otherwise do not ask a question for it or guess one.".into(),
            stopped: "News from work you handed over for the person. {who} stopped without finishing the task they gave it: \"{asked}\". What it last said: \"{answer}\". Tell them in one short, plain sentence, without alarm.".into(),
            lost_track: lost_track(),
            just: "just".into(),
            while_ago: "a while ago, and you have not told them yet:".into(),
            no_question: "No question at the end.".into(),
            and_no_question: "and no question.".into(),
            no_question_asks: "No question of your own at the end. {asks}".into(),
            and_no_question_asks: "and no question of your own. {asks}".into(),
            asks: "If its answer asks them something, say what it asks, and that they answer it in {computer}.".into(),
            failed: "The work the person asked you to hand over, \"{asked}\", did not reach {who}: it could not be started just now. Tell them in one plain, light sentence, with no technical words, and offer to try again.".into(),
            failed_unsure: "The work the person asked you to hand over, \"{asked}\", may not have reached {who}: you cannot tell whether it started. Tell them in one plain, light sentence, with no technical words, and offer to try again.".into(),
            failed_folder: failed_folder(),
            failed_signed_out: failed_signed_out(),
            failed_no_prompt: failed_no_prompt(),
            failed_busy: failed_busy(),
            failed_closed: failed_closed(),
            failed_closed_soon: failed_closed_soon(),
            failed_not_ready: failed_not_ready(),
            failed_stuck: failed_stuck(),
            failed_not_default: failed_not_default(),
            checking: checking(),
            failed_not_started: failed_not_started(),
            start_unsure: start_unsure(),
            joined: joined(),
            joined_asked: joined_asked(),
            joined_reopened: joined_reopened(),
            joined_fresh: joined_fresh(),
            answered: answered(),
            answered_cut: answered_cut(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #10709: the skills folder as `skills/folder` says it; the
    /// product's with nothing said, and the product's when another folder
    /// is said, so no said path is ever read.
    #[test]
    fn the_skills_folder_is_the_one_skills_folder_says() {
        let root = std::env::temp_dir().join(format!("skills-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = pai_bus::Bus::new(&root).unwrap();
        assert_eq!(installed_folder_on(None), std::path::Path::new(INSTALLED));
        assert_eq!(
            installed_folder_on(Some(&bus)),
            std::path::Path::new(INSTALLED)
        );
        let say = |folder: &str| {
            bus.publisher_declared(
                pai_msgs::SkillFolder::TOPIC,
                &pai_msgs::SkillFolder::declaration(),
                "test",
            )
            .unwrap()
            .publish_json(
                pai_bus::monotonic_us(),
                &pai_msgs::SkillFolder {
                    folder: folder.into(),
                    fingerprint: "f".into(),
                },
            )
            .unwrap();
        };
        say("/home/someone/skills");
        assert_eq!(
            installed_folder_on(Some(&bus)),
            std::path::Path::new(INSTALLED)
        );
        say(INSTALLED);
        assert_eq!(
            installed_folder_on(Some(&bus)),
            std::path::Path::new(INSTALLED)
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
