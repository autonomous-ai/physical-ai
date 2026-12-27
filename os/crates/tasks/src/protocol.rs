//! Bounded local requests. Trusted Voice attestations use the same envelope,
//! but their authority comes from the runtime route, never a JSON field.
use serde::{Deserialize, Serialize};

pub const MAX_LINE_BYTES: usize = 8192;
pub const MAX_REPLY_BYTES: usize = 131_072;
pub const MAX_PAGE_SIZE: u16 = 8;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Guard {
    pub store_id: String,
    pub revision: u64,
    pub request_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Status {},
    /// Who work can be given to: each target's alias and engine, never its
    /// machine or project. The voice tells the model of them.
    Targets {},
    List {
        #[serde(default)]
        after_id: u64,
        #[serde(default = "page_size")]
        limit: u16,
    },
    GetTask {
        id: u64,
        /// Memory's id of the person who asks: the task then says `theirs`, whether they are the
        /// one who asked for it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<String>,
    },
    GetObservation {
        id: u64,
        observation_id: u64,
    },
    /// The agent's progress line and what was read with it, kept in memory
    /// with `serve --progress`: for the lamp about to say it.
    GetProgress {
        id: u64,
    },
    /// Every task being worked on or lately settled, newest first, in one
    /// bounded record kept in memory with `serve --progress`
    /// ([`crate::now`]): who has it, its state and since when, and its last
    /// step in the agent's own words, marked untrusted.
    TasksNow {},
    /// One piece of work handed to an agent, by its id (#7930,
    /// [`crate::works`]): a store task's id as a decimal string. Its
    /// record, or `no_such_work`.
    Work {
        id: String,
    },
    /// The work records, newest handed over first: at most `limit`, 1 to
    /// [`crate::works::LIST_MOST`], [`crate::works::LIST_DEFAULT`] when
    /// not named.
    WorkList {
        #[serde(default = "work_list_size")]
        limit: u16,
    },
    Prepare {
        guard: Guard,
        text: String,
        /// One of the targets' aliases. Left out: where the person's work goes now
        /// (`Engine::goes_to`).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        target: String,
        /// The caller owns presentation (developer kit): suppress unsolicited
        /// product task news without hiding results or changing execution.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        no_news: bool,
        /// The session the person named for the work, in their words
        /// (#5535): typed into that one with `serve --reply-named`, never a
        /// new one ([`crate::harness::Launch::session`]). Absent, as before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
        /// The engine the person named for the work (#6492), by any name
        /// Harness gives an engine (`hermes`, `openclaw`, `claude`, …).
        /// Accepted but not read: one agent per lamp, so the lamp's own
        /// target ([`crate::runtime::PAI_TARGET`]) always runs on the
        /// lamp's default engine, never refused for the name and never
        /// moved elsewhere; another target runs on that computer's own.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        engine: Option<String>,
        /// Brain v3's ask (`docs/brain-v3-contract.md`, "The agents' asks"): the line it
        /// answers. Absent, as before; not read for the work.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<String>,
        /// The asker's claim, carried for the record. Absent, as before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        claim: Option<pai_msgs::Claim>,
        /// Memory's id of the known person who asked for the work (contract 0.185), kept with
        /// it and answered to nobody: [`Self::GetTask`] says only whether it is theirs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<String>,
    },
    Confirm {
        guard: Guard,
        id: u64,
        prepared_digest: String,
        session_id: String,
        /// The ask this starts the work for: the `tasks/run` goal's own call id, never read from a body.
        #[serde(skip)]
        ask: Option<String>,
        /// The line whose yes this is: a `tasks/run` goal's `act/progress` carries it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<String>,
        /// The asker's claim, carried for the record. Absent, as before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        claim: Option<pai_msgs::Claim>,
        /// When the line that asked for the work ended, on the bus's clock. Absent: now.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line_us: Option<u64>,
        /// Memory's id of who asked, when they are known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<String>,
    },
    /// Work begun at once, asked for on `tasks/request` (contract 0.217): the
    /// asking is the yes, so there is no offer. The guard's request id is the
    /// ask's own: asked again under it, it is the same work and never a
    /// second. On a trusted route only. A skill's task keeps its name and the
    /// words; its page is opened as the run starts ([`crate::skill_page`]).
    Start {
        guard: Guard,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        occasion: Option<Box<crate::handover::Occasion>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skill: Option<String>,
        /// Where they said it is to be done ([`pai_msgs::place_named`]).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        /// What they said, and what the work needs to know.
        words: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<String>,
        /// As [`Self::Confirm`]'s.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line_us: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<String>,
        /// They asked to be told as it ends ([`pai_msgs::TasksRequest::tell`]).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        tell: bool,
    },
    /// A look at the session the person named on `target`'s computer, in
    /// their words (#6274, [`crate::harness::Cli::look_session`]), on the
    /// voice's route only: with `join`, to open it to them (one stopped is
    /// reopened); without, to say how it
    /// stands. Answered at once, `done` false while the look runs; asked
    /// again with the same `look` (the voice's own id) for its `found` or
    /// its `code`.
    Session {
        look: String,
        target: String,
        session: String,
        #[serde(default)]
        join: bool,
    },
    /// The owner's "forget everything" (#6274), on the voice's route only:
    /// the index of the sessions the lamp started
    /// ([`crate::session_index`]) removed whole. Answered with whether
    /// there was one (`forgotten`).
    ForgetSessions {},
    Cancel {
        guard: Guard,
        id: u64,
    },
    /// The person's "stop that task": a running direct task (the lamp's own
    /// OpenClaw or Hermes, [`crate::direct`]) aborted on its engine and
    /// ended `stopped_by_person` once the engine confirms; one not yet
    /// begun dropped as `cancel` drops it. Guarded as `cancel` is, but its
    /// guard's revision may be stale: a stop needs only the store's id and
    /// a fresh request id. Answered `{"id","stop"}`: `stopped`,
    /// `unconfirmed`, `unresolved`, `not_started`, `remote`, `cannot_stop` or
    /// `not_running` (`docs/tasks.md`, "A person's stop of a running task").
    /// `wait_ms` is how long whoever asks can wait for the answer: told by then, or `unconfirmed`,
    /// and a job on a computer that is closed later is told as news (contract 0.333).
    Stop {
        guard: Guard,
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wait_ms: Option<u64>,
    },
    Observe {
        guard: Guard,
        id: u64,
    },
    ClaimSpeech {
        guard: Guard,
        id: u64,
        observation_id: u64,
        text: String,
        session_id: String,
    },
    AckSpeech {
        guard: Guard,
        id: u64,
        observation_id: u64,
        claim_id: u64,
        text_digest: String,
        session_id: String,
        played: bool,
    },
    /// The voice told this observation's news (#1390): the model said it in
    /// its own words, so no exact text is claimed. Its harness may then be
    /// closed (`serve --close-told`).
    Told {
        guard: Guard,
        id: u64,
        observation_id: u64,
        session_id: String,
    },
    /// The mind told whoever asked for work `id` its word `word`
    /// ([`pai_msgs::TaskWork::untold`]), and they heard it. It needs no
    /// guard: it names one word of one store, and told twice is told.
    WorkTold {
        store_id: String,
        id: u64,
        word: u64,
    },
    /// Whether the last word `word` of work `id`, whose agent ended its turn
    /// ([`pai_msgs::TaskWork::asks`]), asks whoever gave the work something it needs an answer to: the
    /// talk read it, before it tells it (contract 0.485). It needs no guard, as [`Self::WorkTold`].
    WorkAsks {
        store_id: String,
        id: u64,
        word: u64,
        asks: bool,
    },
    /// The agent of work `id` asks whoever gave it that work, by `pai-control`
    /// ([`crate::person_asks`], contract 0.312).
    AskPerson {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skill: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until_us: Option<u64>,
        question: String,
        /// What of it they have to hear as it stands, such as the addresses a mail goes to
        /// (contract 0.328).
        #[serde(default)]
        say: Vec<String>,
    },
    /// What became of its question `word`: their answer, or that it waits.
    Asked {
        id: u64,
        word: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run: Option<String>,
        #[serde(default)]
        finish: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<String>,
    },
    /// What the person said to question `word` of work `id`, from the
    /// action layer: their words, whether those were a yes, and when their
    /// line ended on the bus's clock.
    AnswerAsk {
        id: u64,
        word: u64,
        words: String,
        yes: bool,
        line_us: u64,
    },
    /// The whole words of work `id`, for whoever tells them: `tasks/progress` has their beginning
    /// ([`pai_msgs::TaskWords`]).
    Read {
        store_id: String,
        id: u64,
    },
    /// Start Harness's sign-in by a spoken code, or give back the one open
    /// (`serve --sign-in-by-code`, [`crate::sign_in`]): on the trusted
    /// route only, since the code it gives is said aloud by the voice.
    SignInStart {},
    /// Where the sign-in is: its code, the email to ask about, or how it
    /// ended.
    SignInState {},
    /// Atomically take the initial telling of the current code. A new
    /// heard request still uses `SignInStart` to ask for the code again.
    SignInTakeCode {
        id: u64,
    },
    /// The voice heard "Sign in as …?" said whole, for sign-in `id`, in its
    /// `request`: from then an answer is taken.
    SignInAsked {
        id: u64,
        request: u64,
    },
    /// The person's spoken answer to "Sign in as …?", in the voice's
    /// `request`: taken only once it was told, in a later request, within
    /// two minutes ([`crate::sign_in::Session::answer`]).
    SignInAnswer {
        answer: Answer,
        request: u64,
    },
    /// The person's yes or no to sign-in `id`'s "Sign in as …?", from the action layer: `cause` is
    /// the line they said it in, checked before it comes here (`runtime/bus_yes.rs`).
    SignInConfirm {
        id: u64,
        answer: Answer,
        cause: String,
    },
    /// The owner's app starts Harness's sign-in (#5198, `serve
    /// --app-socket`), by its code or its QR (`"method":"qr"`), or is given
    /// back the one it started that is open, whatever its method. Only on
    /// the app's route.
    AppSignInStart {
        #[serde(default)]
        method: crate::sign_in::Method,
    },
    /// Where the sign-in is, as the app shows it: a voice-started one too,
    /// without its email.
    AppSignInState {},
    /// The app's yes or no for its own sign-in `id`, once it was given the
    /// question ([`crate::sign_in::Session::answer_from_app`]).
    AppSignInAnswer {
        id: u64,
        answer: Answer,
    },
    /// pai-cloud's word on sign-in `id`'s code or question handed to the
    /// backend over HTTPS for the app (#5198): `delivered` false after a
    /// put that failed, so the app's view says `relay_failed`; true again
    /// after one that worked.
    AppSignInRelay {
        id: u64,
        delivered: bool,
    },
    /// The owner's choice in the app of the lamp's default engine (#6492),
    /// by any engine's name among the lamp's engines, on the app's route
    /// only: kept in
    /// [`crate::runtime::ENGINE_DEFAULT_FILE`] and used at once.
    AppEngineDefault {
        engine: String,
    },
    /// The lamp's default engine as it is now, and whether the app chose
    /// it (#6492), on the app's route only.
    AppEngineDefaultState {},
    /// The person's default agent on a computer paired through Harness
    /// (#8697), by the computer's alias and any name Harness gives an
    /// engine, on the voice's route only: kept in
    /// [`crate::runtime::REMOTE_DEFAULT_FILE`], apart from the lamp's own
    /// default engine, which it never changes.
    RemoteDefault {
        computer: String,
        agent: String,
    },
    /// Back to the lamp's own agent (#8697), on the voice's route only:
    /// the remote default's file removed.
    RemoteDefaultClear {},
}

/// A spoken yes or no.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Yes,
    No,
}

const fn page_size() -> u16 {
    MAX_PAGE_SIZE
}

const fn work_list_size() -> u16 {
    crate::works::LIST_DEFAULT
}

impl Request {
    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > MAX_LINE_BYTES {
            return Err("too_long");
        }
        serde_json::from_slice(bytes).map_err(|_| "bad_request")
    }

    pub fn guard(&self) -> Option<&Guard> {
        match self {
            Self::Prepare { guard, .. }
            | Self::Confirm { guard, .. }
            | Self::Start { guard, .. }
            | Self::Cancel { guard, .. }
            | Self::Stop { guard, .. }
            | Self::Observe { guard, .. }
            | Self::ClaimSpeech { guard, .. }
            | Self::AckSpeech { guard, .. }
            | Self::Told { guard, .. } => Some(guard),
            _ => None,
        }
    }

    pub fn trusted(&self) -> bool {
        matches!(
            self,
            Self::Confirm { .. }
                | Self::Start { .. }
                | Self::Session { .. }
                | Self::ForgetSessions {}
                | Self::ClaimSpeech { .. }
                | Self::AckSpeech { .. }
                | Self::Told { .. }
                | Self::WorkTold { .. }
                | Self::WorkAsks { .. }
                | Self::AskPerson { .. }
                | Self::Asked { .. }
                | Self::AnswerAsk { .. }
                | Self::Read { .. }
                | Self::SignInStart {}
                | Self::SignInState {}
                | Self::SignInTakeCode { .. }
                | Self::SignInAsked { .. }
                | Self::SignInAnswer { .. }
                | Self::SignInConfirm { .. }
                | Self::RemoteDefault { .. }
                | Self::RemoteDefaultClear {}
                // A person's stop aborts running work: the voice's route
                // only, never any client of the request socket (the
                // Reviewer-lead's P3 3 on #8996).
                | Self::Stop { .. }
        )
    }

    /// The app's sign-in operations (#5198): taken only on the app's route,
    /// which takes nothing else.
    pub fn app(&self) -> bool {
        matches!(
            self,
            Self::AppSignInStart { .. }
                | Self::AppSignInState {}
                | Self::AppSignInAnswer { .. }
                | Self::AppSignInRelay { .. }
                | Self::AppEngineDefault { .. }
                | Self::AppEngineDefaultState {}
        )
    }

    pub fn session_id(&self) -> Option<&str> {
        match self {
            Self::Confirm { session_id, .. }
            | Self::ClaimSpeech { session_id, .. }
            | Self::AckSpeech { session_id, .. }
            | Self::Told { session_id, .. } => Some(session_id),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Status {} => "status",
            Self::Targets {} => "targets",
            Self::List { .. } => "list",
            Self::GetTask { .. } => "get_task",
            Self::GetObservation { .. } => "get_observation",
            Self::GetProgress { .. } => "get_progress",
            Self::TasksNow {} => "tasks_now",
            Self::Work { .. } => "work",
            Self::WorkList { .. } => "work_list",
            Self::Prepare { .. } => "prepare",
            Self::Confirm { .. } => "confirm",
            Self::Start { .. } => "start",
            Self::Session { .. } => "session",
            Self::ForgetSessions {} => "forget_sessions",
            Self::Cancel { .. } => "cancel",
            Self::Stop { .. } => "stop",
            Self::Observe { .. } => "observe",
            Self::ClaimSpeech { .. } => "claim_speech",
            Self::AckSpeech { .. } => "ack_speech",
            Self::Told { .. } => "told",
            Self::WorkTold { .. } => "work_told",
            Self::WorkAsks { .. } => "work_asks",
            Self::AskPerson { .. } => "ask_person",
            Self::Asked { .. } => "asked",
            Self::AnswerAsk { .. } => "answer_ask",
            Self::Read { .. } => "read",
            Self::SignInStart {} => "sign_in_start",
            Self::SignInState {} => "sign_in_state",
            Self::SignInTakeCode { .. } => "sign_in_take_code",
            Self::SignInAsked { .. } => "sign_in_asked",
            Self::SignInAnswer { .. } => "sign_in_answer",
            Self::SignInConfirm { .. } => "sign_in_confirm",
            Self::AppSignInStart { .. } => "app_sign_in_start",
            Self::AppSignInState {} => "app_sign_in_state",
            Self::AppSignInAnswer { .. } => "app_sign_in_answer",
            Self::AppSignInRelay { .. } => "app_sign_in_relay",
            Self::AppEngineDefault { .. } => "app_engine_default",
            Self::AppEngineDefaultState {} => "app_engine_default_state",
            Self::RemoteDefault { .. } => "remote_default",
            Self::RemoteDefaultClear {} => "remote_default_clear",
        }
    }
}

pub fn refusal(code: &str, message: &str) -> serde_json::Value {
    serde_json::json!({"ok":false,"error":code,"message":message})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_have_no_authority_or_target_override_fields() {
        for bytes in [
            br#"{"op":"status","trusted":true}"#.as_slice(),
            br#"{"op":"get_task","id":1,"machine_id":"other"}"#,
            br#"{"op":"list","limit":1,"engine":"claude"}"#,
            br#"{"op":"targets","engine":"codex"}"#,
            br#"{"op":"get_progress","id":1,"about":"anything"}"#,
            br#"{"op":"get_progress"}"#,
            br#"{"op":"tasks_now","id":1}"#,
            br#"{"op":"tasks_now","limit":8}"#,
        ] {
            assert_eq!(Request::parse(bytes), Err("bad_request"));
        }
        let targets = Request::parse(br#"{"op":"targets"}"#).unwrap();
        assert_eq!(targets, Request::Targets {});
        assert!(targets.guard().is_none() && !targets.trusted());
        assert_eq!(targets.name(), "targets");
        let progress = Request::parse(br#"{"op":"get_progress","id":3}"#).unwrap();
        assert_eq!(progress, Request::GetProgress { id: 3 });
        assert!(!progress.trusted() && progress.guard().is_none());
        assert_eq!(progress.name(), "get_progress");
        let now = Request::parse(br#"{"op":"tasks_now"}"#).unwrap();
        assert_eq!(now, Request::TasksNow {});
        assert!(!now.trusted() && now.guard().is_none() && now.session_id().is_none());
        assert_eq!(now.name(), "tasks_now");
        assert_eq!(
            Request::parse(br#"{"op":"list"}"#).unwrap(),
            Request::List {
                after_id: 0,
                limit: MAX_PAGE_SIZE
            }
        );
    }

    /// #7930: a work record by its id, a string; the list by an optional
    /// limit. Reads, on no trusted route, with no other field.
    #[test]
    fn the_work_operations_take_an_id_or_a_limit_and_nothing_else() {
        let one = Request::parse(br#"{"op":"work","id":"12"}"#).unwrap();
        assert_eq!(one, Request::Work { id: "12".into() });
        assert!(!one.trusted() && !one.app() && one.guard().is_none());
        assert_eq!(one.name(), "work");
        let run = Request::parse(br#"{"op":"work","id":"task-1795063412694-39573-92"}"#).unwrap();
        assert_eq!(
            run,
            Request::Work {
                id: "task-1795063412694-39573-92".into()
            }
        );
        let list = Request::parse(br#"{"op":"work_list","limit":3}"#).unwrap();
        assert_eq!(list, Request::WorkList { limit: 3 });
        assert!(!list.trusted() && !list.app() && list.guard().is_none());
        assert_eq!(list.name(), "work_list");
        assert_eq!(
            Request::parse(br#"{"op":"work_list"}"#).unwrap(),
            Request::WorkList {
                limit: crate::works::LIST_DEFAULT
            }
        );
        for bytes in [
            br#"{"op":"work"}"#.as_slice(),
            br#"{"op":"work","id":12}"#,
            br#"{"op":"work","id":"1","kind":"task"}"#,
            br#"{"op":"work_list","limit":-1}"#,
            br#"{"op":"work_list","limit":"5"}"#,
            br#"{"op":"work_list","limit":5,"kind":"make"}"#,
            br#"{"op":"work_list","limit":65536}"#,
        ] {
            assert_eq!(Request::parse(bytes), Err("bad_request"));
        }
    }

    #[test]
    fn trusted_operations_require_explicit_fields_and_a_separate_route() {
        let request = Request::parse(br#"{"op":"confirm","guard":{"store_id":"s","revision":0,"request_id":"r"},"id":1,"prepared_digest":"d","session_id":"s"}"#).unwrap();
        assert!(request.trusted());
        assert_eq!(request.session_id(), Some("s"));
        assert_eq!(request.name(), "confirm");
        assert_eq!(
            Request::parse(br#"{"op":"confirm","id":1}"#),
            Err("bad_request")
        );
    }

    /// #1676: the sign-in's operations are the trusted route's; they carry
    /// numbers and a yes or a no, never a code or an email.
    #[test]
    fn sign_in_operations_are_trusted_and_take_only_a_yes_or_a_no() {
        for (bytes, name) in [
            (br#"{"op":"sign_in_start"}"#.as_slice(), "sign_in_start"),
            (br#"{"op":"sign_in_state"}"#, "sign_in_state"),
            (br#"{"op":"sign_in_take_code","id":1}"#, "sign_in_take_code"),
            (
                br#"{"op":"sign_in_asked","id":1,"request":4}"#,
                "sign_in_asked",
            ),
            (
                br#"{"op":"sign_in_answer","answer":"yes","request":5}"#,
                "sign_in_answer",
            ),
        ] {
            let request = Request::parse(bytes).unwrap();
            assert!(request.trusted() && request.guard().is_none(), "{name}");
            assert_eq!(request.name(), name);
        }
        assert_eq!(
            Request::parse(br#"{"op":"sign_in_answer","answer":"no","request":5}"#).unwrap(),
            Request::SignInAnswer {
                answer: Answer::No,
                request: 5
            }
        );
        for bytes in [
            br#"{"op":"sign_in_answer","answer":"maybe","request":5}"#.as_slice(),
            br#"{"op":"sign_in_answer","request":5}"#,
            br#"{"op":"sign_in_answer","answer":"yes"}"#,
            br#"{"op":"sign_in_asked","id":1}"#,
            br#"{"op":"sign_in_asked","id":1,"request":4,"email":"someone@example.com"}"#,
            br#"{"op":"sign_in_start","email":"someone@example.com"}"#,
            br#"{"op":"sign_in_state","code":"12345678"}"#,
            br#"{"op":"sign_in_take_code"}"#,
            br#"{"op":"sign_in_take_code","id":-1}"#,
            br#"{"op":"sign_in_take_code","id":1,"code":"12345678"}"#,
        ] {
            assert_eq!(Request::parse(bytes), Err("bad_request"));
        }
    }

    #[test]
    fn no_news_is_an_optional_strict_bool_on_prepare_only() {
        let base = serde_json::json!({"op":"prepare", "guard":{"store_id":"s","revision":0,"request_id":"r"},"text":"t","target":"lamp"});
        for value in [serde_json::json!(false), serde_json::json!(true)] {
            let mut wire = base.clone();
            wire["no_news"] = value.clone();
            let request = Request::parse(&serde_json::to_vec(&wire).unwrap()).unwrap();
            assert!(
                matches!(request, Request::Prepare { no_news, .. } if no_news == value.as_bool().unwrap())
            );
        }
        for value in [
            serde_json::json!(null),
            serde_json::json!("true"),
            serde_json::json!(1),
        ] {
            let mut wire = base.clone();
            wire["no_news"] = value;
            assert_eq!(
                Request::parse(&serde_json::to_vec(&wire).unwrap()),
                Err("bad_request")
            );
        }
        assert_eq!(
            Request::parse(br#"{"op":"status","no_news":true}"#),
            Err("bad_request")
        );
    }

    /// #6492: a prepare may name an engine; absent it is None and not
    /// written back. The app's engine-default operations are the app's.
    #[test]
    fn a_prepare_may_name_an_engine_and_the_app_sets_the_default() {
        let guard = r#""guard":{"store_id":"s","revision":0,"request_id":"r"}"#;
        let named =
            format!(r#"{{"op":"prepare",{guard},"text":"t","target":"lamp","engine":"hermes"}}"#);
        match Request::parse(named.as_bytes()).unwrap() {
            Request::Prepare { engine, .. } => assert_eq!(engine.as_deref(), Some("hermes")),
            other => panic!("{other:?}"),
        }
        let unnamed = format!(r#"{{"op":"prepare",{guard},"text":"t","target":"lamp"}}"#);
        let request = Request::parse(unnamed.as_bytes()).unwrap();
        assert!(matches!(request, Request::Prepare { engine: None, .. }));
        assert!(!serde_json::to_string(&request).unwrap().contains("engine"));
        let set = Request::parse(br#"{"op":"app_engine_default","engine":"openclaw"}"#).unwrap();
        assert_eq!(
            set,
            Request::AppEngineDefault {
                engine: "openclaw".into()
            }
        );
        assert!(set.app() && !set.trusted() && set.guard().is_none());
        assert_eq!(set.name(), "app_engine_default");
        let state = Request::parse(br#"{"op":"app_engine_default_state"}"#).unwrap();
        assert_eq!(state, Request::AppEngineDefaultState {});
        assert!(state.app() && !state.trusted());
        assert_eq!(state.name(), "app_engine_default_state");
        for bytes in [
            br#"{"op":"app_engine_default"}"#.as_slice(),
            br#"{"op":"app_engine_default","engine":1}"#,
            br#"{"op":"app_engine_default_state","engine":"hermes"}"#,
        ] {
            assert_eq!(Request::parse(bytes), Err("bad_request"));
        }
    }

    /// #5198: the app's sign-in operations are the app's route's alone,
    /// never the voice's; they carry a method (`code` or `qr`), an id
    /// and a yes or a no, never a code or an email.
    #[test]
    fn app_sign_in_operations_are_their_own_and_take_only_a_method_or_an_answer() {
        use crate::sign_in::Method;
        for (bytes, request) in [
            (
                br#"{"op":"app_sign_in_start"}"#.as_slice(),
                Request::AppSignInStart {
                    method: Method::Code,
                },
            ),
            (
                br#"{"op":"app_sign_in_start","method":"code"}"#,
                Request::AppSignInStart {
                    method: Method::Code,
                },
            ),
            (
                br#"{"op":"app_sign_in_start","method":"qr"}"#,
                Request::AppSignInStart { method: Method::Qr },
            ),
            (br#"{"op":"app_sign_in_state"}"#, Request::AppSignInState {}),
            (
                br#"{"op":"app_sign_in_answer","id":7,"answer":"no"}"#,
                Request::AppSignInAnswer {
                    id: 7,
                    answer: Answer::No,
                },
            ),
        ] {
            let parsed = Request::parse(bytes).unwrap();
            assert_eq!(parsed, request);
            assert!(parsed.app() && !parsed.trusted() && parsed.guard().is_none());
        }
        assert!(!Request::parse(br#"{"op":"sign_in_start"}"#).unwrap().app());
        for bytes in [
            br#"{"op":"app_sign_in_start","method":"email"}"#.as_slice(),
            br#"{"op":"app_sign_in_start","method":"sms"}"#,
            br#"{"op":"app_sign_in_start","method":"QR"}"#,
            br#"{"op":"app_sign_in_start","url":"https://a"}"#,
            br#"{"op":"app_sign_in_start","code":"12345678"}"#,
            br#"{"op":"app_sign_in_state","email":"someone@example.com"}"#,
            br#"{"op":"app_sign_in_answer","answer":"yes"}"#,
            br#"{"op":"app_sign_in_answer","id":7,"answer":"maybe"}"#,
            br#"{"op":"app_sign_in_answer","id":7,"answer":"yes","request":3}"#,
        ] {
            assert_eq!(Request::parse(bytes), Err("bad_request"));
        }
    }

    #[test]
    fn malformed_duplicate_and_oversized_input_is_refused() {
        for bytes in [
            br#"{"op":"status","op":"list"}"#.as_slice(),
            br#"{"op":"get_task","id":-1}"#,
            br#"{"op":"status"}{}"#,
            br#"{"op":"list","limit":65536}"#,
            &[0xff],
        ] {
            assert_eq!(Request::parse(bytes), Err("bad_request"));
        }
        assert_eq!(
            Request::parse(&vec![b' '; MAX_LINE_BYTES + 1]),
            Err("too_long")
        );
    }
}
