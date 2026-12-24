//! A single admitted request to the agent. It owns tool use and the answer.
//! Only speech packet delivery and turn accounting are shared with local chat.
use super::*;

pub(super) fn handles(services: &dyn Services, asked: Asker) -> bool {
    services.agent_route() && matches!(asked, Asker::Spoken | Asker::Written { quoted: false, .. })
}

/// A quoted say has already passed the say service's admission checks.
/// Its framing is for local models only. Never forward it as a user request.
pub(super) async fn say_quote(shared: &Shared, request: u64, turn: &str) {
    let Some(words) = crate::say::quoted_words(turn) else {
        shared
            .emit(ProviderOutput::TurnFailed {
                request,
                stage: FailedStage::AwaitingResponse,
                reason: Fault::Protocol,
            })
            .await;
        return;
    };
    if deliver(shared, request, words, None).await {
        complete_fixed(shared, request).await;
    }
}

/// A quote or one item of a reminder group. Only a complete, nonempty
/// synthesis may advance the group or produce a completion event.
pub(super) async fn deliver(
    shared: &Shared,
    request: u64,
    words: &str,
    reminder_index: Option<usize>,
) -> bool {
    let reminder = reminder_index.is_some();
    let Some((played, whole)) = play_words(
        shared,
        (request, Instant::now()),
        (words, None, crate::say::tts_cache::MOST_FRAMES as usize),
        if reminder {
            "local reminder"
        } else {
            "quoted say"
        },
        reminder,
    )
    .await
    else {
        return false;
    };
    if played > 0 && whole.is_some() {
        return true;
    }
    shared
        .emit(ProviderOutput::TurnFailed {
            request,
            stage: if played > 0 || reminder_index.is_some_and(|i| i > 0) {
                FailedStage::Responding
            } else {
                FailedStage::AwaitingResponse
            },
            reason: Fault::StalledResponse,
        })
        .await;
    false
}

pub(super) async fn answer(
    shared: &Shared,
    (request, scope): (u64, Option<crate::memory_scope::ScopeLease>),
    said: String,
    asked: Asker,
    times: Arc<Mutex<Times>>,
) {
    let heard_at = Instant::now();
    // Its sound is told to the kept answer, which a newer line with no words
    // says only when none was heard ([`kept_round::take_answer`]).
    let spoke = Arc::new(AtomicBool::new(false));
    let playback = Playback {
        agent: true,
        shared,
        request,
        asked,
        heard_at,
        began: heard_at,
        times: &times,
        spoke: spoke.as_ref(),
        answered: &AtomicBool::new(false),
        words_out: &AtomicUsize::new(0),
        first_reply_ms: &Mutex::new(None),
        carrying: None,
    };
    let monitor = shared.exchanges.is_some() && pai_ipc::monitor::on();
    let tools = Mutex::new(TurnTools {
        words: monitor,
        sent: monitor.then(|| pai_msgs::ExchangeWords::of(&said)),
        remember_offered: Some(false),
        ..TurnTools::default()
    });
    let (tx, rx) = mpsc::channel(SENTENCES_AHEAD);
    let (_, waiting) = tokio::sync::watch::channel(false);
    // Every piece of the mind's answer written, for a spoken line: a line
    // with no words that cuts it from here on has its rest said in that
    // line's place (#11514, [`Shared::words_whole`]), as the voice's own
    // route has it (the main test lamp, 22 Dec 00:09: request 538's answer
    // stopped at word 9 of 22 for a line of no words, and the rest was
    // never said).
    let writing = async {
        let written = stream_reply(&playback, scope.as_ref(), said, tx, spoke.clone()).await;
        if written.is_ok() && asked == Asker::Spoken {
            shared.words_whole.store(request, Ordering::Relaxed);
        }
        written
    };
    let ended = tokio::try_join!(writing, playback.say(rx, waiting));
    let ran = AtomicBool::new(false);
    report_reply(&playback, &ended, &ran, &tools).await;
    finish_reply(&playback, ended, &ran, &ran, false).await;
}

/// The agent's answer to `of`, kept past this line's start
/// ([`kept_round::take_answer`]), said for `request`, a line not answered
/// (no words, or held back) that cut it before any of it was heard: its
/// pieces as they come, from the voice, no agent asked again (it already did
/// what its answer says). Kept in the thread as the lamp's words, as a fixed
/// line is. An answer that sends nothing for [`kept_round::KEPT_FOR`] ends
/// there. False when none of it could be said (it failed, came empty, or
/// sent nothing in time): the line goes on as one not answered. One heard in
/// part ([`kept_round::Kept::from`]) is said on from the sentence it was cut
/// in; its marks are not told again, as their line was told cut.
pub(super) async fn say_kept(shared: &Shared, request: u64, kept: kept_round::Kept) -> bool {
    let (of, from) = (kept.of, kept.from);
    if from.is_some() {
        // An offer in the rest is answered after it, as this line's.
        crate::seen_yes::answered_in_place(kept.cut, request);
    }
    let said = say_kept_pieces(shared, (request, of), from, kept.events).await;
    if !said {
        kept_round::said_done(shared, request);
    }
    said
}

/// What is left of an answer's words as they come, once its first `left`
/// characters, spaces left out, are passed over.
struct Rest {
    left: usize,
    /// The words go on from here: the space between is passed over too.
    begun: bool,
}

impl Rest {
    fn after(heard: Option<usize>) -> Self {
        Self {
            left: heard.unwrap_or(0),
            begun: heard.unwrap_or(0) == 0,
        }
    }

    fn of<'a>(&mut self, text: &'a str) -> &'a str {
        if self.begun {
            return text;
        }
        for (at, c) in text.char_indices() {
            if c.is_whitespace() {
                continue;
            }
            if self.left == 0 {
                self.begun = true;
                return &text[at..];
            }
            self.left -= 1;
        }
        ""
    }
}

/// [`say_kept`]'s pieces, as they come.
async fn say_kept_pieces(
    shared: &Shared,
    (request, of): (u64, u64),
    from: Option<usize>,
    mut answer: futures_util::stream::BoxStream<'static, net::Result<ChatEvent>>,
) -> bool {
    let most = crate::say::tts_cache::MOST_FRAMES as usize;
    let heard_at = Instant::now();
    let mut splitter = Pieces {
        first: shared.first_words,
        ..Pieces::default()
    };
    let mut said = 0usize;
    let mut rest = Rest::after(from);
    loop {
        let Ok(next) = tokio::time::timeout(kept_round::KEPT_FOR, answer.next()).await else {
            eprintln!(
                "pai-voice second: request {request}: request {of}'s kept answer sent nothing for {} s: the rest of it is not said",
                kept_round::KEPT_FOR.as_secs()
            );
            break;
        };
        let text = match next {
            Some(Ok(ChatEvent::Text(text))) => Some(text),
            Some(Ok(ChatEvent::Searched | ChatEvent::Reasoning(_))) => continue,
            Some(Ok(ChatEvent::Mark(line, mark))) => {
                if from.is_none() {
                    shared.phrases.mark(request, &line, mark);
                }
                continue;
            }
            Some(Ok(ChatEvent::Done)) | None => None,
            // The room's sound cut its line before the usage limit was told.
            Some(Err(net::Error::UsageLimit(reset))) => {
                let told = said == 0
                    && say_the_limit(shared, (request, true, false), reset)
                        .await
                        .unwrap_or(false);
                if told {
                    // The lamp's own words: they end no refusal.
                    shared.emit(ProviderOutput::OwnWordsSaid { request }).await;
                    complete_fixed(shared, request).await;
                }
                return told || said > 0;
            }
            // Failed, or a tool event: nothing more of it is said.
            Some(_) => break,
        };
        let pieces: Vec<String> = rest
            .of(text.as_deref().unwrap_or_default())
            .chars()
            .map(Some)
            .chain(text.is_none().then_some(None))
            .filter_map(|next| splitter.push(next).ok().flatten())
            .collect();
        for piece in pieces {
            if said == 0
                && let Some(from) = from
            {
                eprintln!(
                    "pai-voice second: request {request}: a line with no words cut request {of}'s answer from the agent: the rest of it is said, after its first {from} characters (#11514)"
                );
            } else if said == 0 {
                eprintln!(
                    "pai-voice second: request {request}: a line not answered began before request {of}'s answer from the agent was heard: that answer, read on past it, is said in its place"
                );
            }
            if play_words(
                shared,
                (request, heard_at),
                (&piece, None, most),
                "the kept answer",
                true,
            )
            .await
            .is_none()
            {
                return said > 0;
            }
            said += 1;
        }
        if text.is_none() {
            // Said on to its end: the agent is no longer told it was cut.
            if said > 0
                && from.is_some()
                && let Ok(mut cut) = shared.cut_heard.lock()
            {
                cut.take_if(|(cut, _)| *cut == of);
            }
            break;
        }
    }
    if said > 0 {
        complete_fixed(shared, request).await;
    }
    said > 0
}

/// What called a line that is being answered: its name, in its words or as
/// `pai-name` heard it; else the window its answer before it left open. A
/// touch that opened the window is told as the window.
fn called_why(playback: &Playback<'_>, said: &str) -> pai_msgs::CalledWhy {
    use pai_msgs::CalledWhy;
    let led = || {
        let led = playback.shared.name_led.as_ref();
        led.is_some_and(|led| led(playback.request))
    };
    match playback.asked {
        Asker::Written { typed: true, .. } => CalledWhy::Typed,
        Asker::Written { .. } => CalledWhy::Computer,
        _ if crate::attention::called_by_name_on(said, true) || led() => CalledWhy::Name,
        _ => CalledWhy::Window,
    }
}

/// The mind answered: its model's usage limit, if it was at one, has passed.
fn limit_over(shared: &Shared) {
    if let Some(down) = &shared.down {
        down.answered();
    }
}

/// The mind's model is at its usage limit, and nothing of this line was
/// answered: a person who spoke (`heard`) hears so, and when it comes back
/// ([`say_limit`]), not that their line was lost. A line that `called` the
/// lamp itself always hears it; one let in only as the conversation going on
/// hears the first of a run alone, so talk near the lamp is not told it again
/// and again. Nothing is done here without the mind: it may have acted before
/// its model was refused. True when the line was said.
async fn say_the_limit(
    shared: &Shared,
    (request, heard, called): (u64, bool, bool),
    reset: Option<i64>,
) -> Result<bool, Stop> {
    let Some(lasted) = shared
        .down
        .as_ref()
        .and_then(|down| down.refused(429, true))
    else {
        return Ok(false);
    };
    say_limit(shared, (request, heard, called), called, lasted, reset).await
}

async fn stream_reply(
    playback: &Playback<'_>,
    scope: Option<&crate::memory_scope::ScopeLease>,
    said: String,
    tx: mpsc::Sender<(String, Packets, bool)>,
    spoke: Arc<AtomicBool>,
) -> Result<(), Stop> {
    let Playback {
        shared,
        request,
        heard_at,
        times,
        ..
    } = *playback;
    let stale = || scope.is_some_and(|lease| !lease.is_current());
    if stale() {
        return Err(Stop::Held);
    }
    shared.services.open_speech_ahead(request);
    let why = called_why(playback, &said);
    let chat = shared.services.agent_chat(AgentLine {
        request,
        words: said,
        why,
        cut: shared.cut_heard.lock().ok().and_then(|cut| *cut),
    });
    // Read in a task of its own and kept, so a newer line's start doesn't
    // hang up on the agent before it is known to have words. The playback's
    // own flag says when any of it was heard: then it is never said again
    // in another line's place.
    let mut stream = kept_round::start_answer(shared, request, chat, spoke);
    let mut speech = JoinSet::new();
    let mut splitter = Pieces {
        first: shared.first_words,
        ..Pieces::default()
    };
    loop {
        let event = stream.next().await;
        if stale() {
            return Err(Stop::Held);
        }
        let text = match event {
            Some(Ok(ChatEvent::Text(text))) => {
                reached(times, |t| &mut t.chat);
                limit_over(shared);
                Some(text)
            }
            Some(Ok(ChatEvent::Done)) => {
                limit_over(shared);
                None
            }
            Some(Ok(ChatEvent::Searched | ChatEvent::Reasoning(_))) => continue,
            Some(Ok(ChatEvent::Mark(line, mark))) => {
                shared.phrases.mark(request, &line, mark);
                continue;
            }
            Some(Err(e)) => {
                if let net::Error::UsageLimit(reset) = e {
                    let called = why == pai_msgs::CalledWhy::Name
                        || shared
                            .called_itself
                            .as_ref()
                            .is_some_and(|called| called(request));
                    let heard = playback.asked == Asker::Spoken;
                    say_the_limit(shared, (request, heard, called), reset).await?;
                }
                return Err(Stop::Failed(fault(&e)));
            }
            // A tool event or a truncated stream must never trigger local work.
            _ => return Err(Stop::Failed(Fault::Protocol)),
        };
        // The last None flushes the tail, even without punctuation.
        for next in text
            .as_deref()
            .unwrap_or_default()
            .chars()
            .map(Some)
            .chain(text.is_none().then_some(None))
        {
            let Some(piece) = splitter.push(next)? else {
                continue;
            };
            if stale() {
                return Err(Stop::Held);
            }
            if let Ok(mut said) = shared.lamp_said.lock() {
                if said.0 != request {
                    *said = (request, String::new());
                }
                said.1.push_str(&piece);
            }
            while let Some(result) = speech.try_join_next() {
                result.map_err(|_| Stop::Failed(Fault::Local))?;
            }
            let packets = start_speech(
                shared,
                &mut speech,
                piece.clone(),
                net::Turn { request, heard_at },
            );
            tx.send((piece, packets, false))
                .await
                .map_err(|_| Stop::Gone)?;
        }
        if text.is_none() {
            break;
        }
    }
    drop(tx);
    // Keep packet producers alive until drained. Dropping this future on a
    // cut aborts all outstanding synthesis requests with the turn.
    while let Some(result) = speech.join_next().await {
        result.map_err(|_| Stop::Failed(Fault::Local))?;
    }
    Ok(())
}

/// Split for latency only. Keep list markers, brackets and whitespace.
/// One pass even for an adapter that streams one character at a time.
#[derive(Default)]
struct Pieces {
    pending: String,
    first: Option<usize>,
}

impl Pieces {
    fn push(&mut self, next: Option<char>) -> Result<Option<String>, Stop> {
        if let Some(c) = next {
            let last = self.pending.chars().next_back().unwrap_or(' ');
            self.pending.push(c);
            // A malformed adapter cannot accumulate an unbounded sentence.
            if self.pending.len() > 64 * 1024 {
                return Err(Stop::Failed(Fault::Protocol));
            }
            if !c.is_whitespace() || last.is_whitespace() {
                return Ok(None);
            }
            // Wait for whitespace after a stop so split decimals stay intact.
            if let Some(left) = &mut self.first {
                *left = left.saturating_sub(1);
            }
            if !matches!(last, '.' | '!' | '?' | '。' | '！' | '？') && self.first != Some(0) {
                return Ok(None);
            }
        } else if self.pending.trim().is_empty() {
            return Ok(None);
        }
        self.first = None;
        Ok(Some(std::mem::take(&mut self.pending)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::stream::{self, BoxStream};

    /// The rest begins at a word, wherever the text it comes in is split.
    #[test]
    fn the_rest_of_an_answer_begins_after_what_was_heard() {
        let story = "Once upon a time. Then a ship came.";
        for size in [1, 4, 100] {
            let mut rest = Rest::after(Some(14));
            let parts: Vec<char> = story.chars().collect();
            let said: String = parts
                .chunks(size)
                .map(|part| rest.of(&part.iter().collect::<String>()).to_owned())
                .collect();
            assert_eq!(said, "Then a ship came.", "{size}");
        }
        assert_eq!(Rest::after(None).of(" All of it."), " All of it.");
        assert_eq!(Rest::after(Some(99)).of(story), "");
    }

    struct Adapter {
        replies: Mutex<Option<BoxStream<'static, net::Result<ChatEvent>>>>,
        inputs: Mutex<Vec<String>>,
        whys: Mutex<Vec<pai_msgs::CalledWhy>>,
        speech: Mutex<Vec<String>>,
    }

    impl Services for Adapter {
        fn agent_route(&self) -> bool {
            true
        }

        fn agent_chat(&self, line: AgentLine) -> BoxStream<'static, net::Result<ChatEvent>> {
            self.inputs.lock().unwrap().push(line.words);
            self.whys.lock().unwrap().push(line.why);
            self.replies.lock().unwrap().take().expect("no retry")
        }

        fn chat(&self, _: Vec<Message>) -> BoxStream<'static, net::Result<ChatEvent>> {
            panic!("no local round")
        }

        fn listen(&self) -> BoxFuture<'static, net::Result<Box<dyn Listener>>> {
            unreachable!()
        }

        fn speak(&self, words: String) -> BoxStream<'static, net::Result<Vec<i16>>> {
            self.speech.lock().unwrap().push(words);
            stream::iter([Ok(vec![7; PACKET_SAMPLES])]).boxed()
        }
    }

    fn fixture(events: BoxStream<'static, net::Result<ChatEvent>>) -> (Arc<Adapter>, Engine) {
        let adapter = Arc::new(Adapter {
            replies: Mutex::new(Some(events)),
            inputs: Mutex::default(),
            whys: Mutex::default(),
            speech: Mutex::default(),
        });
        let tools: ToolRunner = Arc::new(|_, _, _, _| panic!("no local tools"));
        let mut engine = Engine::new(adapter.clone(), Told::default, tools)
            .holding_answers(true)
            .speaking_tags(Some(true))
            .checking_live_facts(true);
        engine.begin(7, 3);
        (adapter, engine)
    }

    async fn run(engine: &mut Engine, asked: Asker, line: &str) -> Vec<ProviderOutput> {
        run_in(engine, asked, line, None).await
    }

    async fn run_in(
        engine: &mut Engine,
        asked: Asker,
        line: &str,
        lease: Option<crate::memory_scope::ScopeLease>,
    ) -> Vec<ProviderOutput> {
        let shared = engine.shared.clone();
        let turn = super::super::answer(
            &shared,
            (7, lease),
            line.into(),
            asked,
            None,
            None,
            vec!["local note".into()],
            Times::new(Instant::now(), false),
            None,
            None,
        );
        let collect = async {
            let mut events = Vec::new();
            while let Some(event) = engine.output.recv().await {
                let end = matches!(
                    event,
                    ProviderOutput::TurnComplete { .. } | ProviderOutput::TurnFailed { .. }
                );
                events.push(event);
                if end {
                    break;
                }
            }
            events
        };
        tokio::time::timeout(Duration::from_secs(3), async {
            tokio::join!(turn, collect).1
        })
        .await
        .unwrap()
    }

    #[test]
    fn quoted_text_and_due_reminders_never_authorize_an_agent_request() {
        let (_, engine) = fixture(stream::empty().boxed());
        let services = engine.shared.services.as_ref();
        assert!(handles(services, Asker::Spoken));
        assert!(!handles(
            services,
            Asker::Written {
                looking: false,
                search: false,
                quoted: true,
                news: false,
                moment: false,
                typed: false,
            }
        ));
        for timer in [false, true] {
            assert!(!handles(
                services,
                Asker::Reminder {
                    timer,
                    moment: !timer
                }
            ));
        }
    }

    #[test]
    fn first_word_cut_preserves_text_and_unbroken_output_is_bounded() {
        let mut pieces = Pieces {
            first: Some(2),
            ..Pieces::default()
        };
        let replies: Vec<_> = "Hi there  3.5°C!"
            .chars()
            .map(Some)
            .chain([None])
            .filter_map(|c| pieces.push(c).ok().unwrap())
            .collect();
        assert_eq!(replies, ["Hi there ", " 3.5°C!"]);
        pieces.pending = "x".repeat(64 * 1024);
        assert!(matches!(
            pieces.push(Some('y')),
            Err(Stop::Failed(Fault::Protocol))
        ));
    }

    #[tokio::test]
    async fn agent_owns_requests_and_replies_even_with_local_rules_enabled() {
        for (input, reply) in [
            ("Set a timer", "One moment."),
            ("List reminders", "Checking"),
            ("Make a skill", "I can't create that."),
            ("Turn the light off", "not_for_me{}"),
            ("Remember my face", "Yes, I saved it."),
            ("Ask Codex for weather", "[soft] 23.5 degrees.\n- Rain."),
            ("Start setup", "Let's skip it."),
        ] {
            for asked in [
                Asker::Spoken,
                Asker::Written {
                    looking: false,
                    search: false,
                    quoted: false,
                    news: false,
                    moment: false,
                    typed: false,
                },
            ] {
                let chunks = reply
                    .chars()
                    .map(|c| Ok(ChatEvent::Text(c.to_string())))
                    .chain([Ok(ChatEvent::Done)]);
                let (adapter, mut engine) = fixture(stream::iter(chunks).boxed());
                let events = run(&mut engine, asked, input).await;
                assert_eq!(*adapter.inputs.lock().unwrap(), [input]);
                assert_eq!(adapter.speech.lock().unwrap().concat(), reply);
                let transcript: String = events
                    .iter()
                    .filter_map(|event| match event {
                        ProviderOutput::Transcript { text, .. } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(transcript, reply);
                assert!(
                    !events
                        .iter()
                        .any(|event| matches!(event, ProviderOutput::HoldingAnswer { .. }))
                );
                assert!(matches!(
                    events.last(),
                    Some(ProviderOutput::TurnComplete {
                        request: 7,
                        idle: true
                    })
                ));
            }
        }
    }

    /// One running app, which takes a line or doesn't, and what it was told.
    struct Lessons {
        takes: bool,
        told: Mutex<Vec<(u64, String, String)>>,
    }

    impl crate::app_triggers::Apps for Lessons {
        fn running(&self) -> Vec<pai_msgs::AppsTriggers> {
            vec![pai_msgs::AppsTriggers {
                app: "english-lessons".into(),
                triggers: vec!["start my english lesson".into()],
            }]
        }

        fn take(&self, request: u64, app: &str, trigger: &str) -> bool {
            let told = (request, app.into(), trigger.into());
            self.told.lock().unwrap().push(told);
            self.takes
        }
    }

    async fn with_an_app(
        takes: bool,
        asked: Asker,
        alone: bool,
        line: &str,
    ) -> (Vec<String>, Vec<(u64, String, String)>, Vec<ProviderOutput>) {
        let reply = [Ok(ChatEvent::Text("Sure.".into())), Ok(ChatEvent::Done)];
        let (adapter, engine) = fixture(stream::iter(reply).boxed());
        let apps = Arc::new(Lessons {
            takes,
            told: Mutex::default(),
        });
        let mut engine = engine.starting_apps_by_words(crate::app_triggers::AppStart(apps.clone()));
        if alone {
            engine = engine
                .noting_the_conversation_alone(Arc::new(|_| Some(worker::CONVERSATION_ALONE)));
        }
        let events = run(&mut engine, asked, line).await;
        let asked = adapter.inputs.lock().unwrap().clone();
        let told = apps.told.lock().unwrap().clone();
        (asked, told, events)
    }

    #[tokio::test]
    async fn an_apps_own_trigger_goes_to_the_app_and_never_to_the_mind() {
        let told = (
            7,
            "english-lessons".to_owned(),
            "start my english lesson".to_owned(),
        );
        for line in [
            "Start my English lesson.",
            "Hey Lamp, start my English lesson!",
        ] {
            let (asked, apps, events) = with_an_app(true, Asker::Spoken, false, line).await;
            assert!(asked.is_empty(), "{line}");
            assert_eq!(apps, std::slice::from_ref(&told), "{line}");
            // Nothing is said over the app, and the turn is over.
            assert!(!events.iter().any(|event| matches!(
                event,
                ProviderOutput::Audio { .. } | ProviderOutput::Transcript { .. }
            )));
            assert!(matches!(
                events.last(),
                Some(ProviderOutput::TurnComplete {
                    request: 7,
                    idle: true
                })
            ));
        }
        // An app that doesn't take it leaves the line to the mind.
        let line = "Start my English lesson.";
        let (asked, apps, _) = with_an_app(false, Asker::Spoken, false, line).await;
        assert_eq!(
            (asked.as_slice(), apps.len()),
            ([line.to_owned()].as_slice(), 1)
        );
    }

    #[tokio::test]
    async fn other_words_other_peoples_talk_and_written_lines_start_no_app() {
        let written = Asker::Written {
            looking: false,
            search: false,
            quoted: false,
            news: false,
            moment: false,
            typed: false,
        };
        for (asked, alone, line) in [
            (Asker::Spoken, false, "Should I start my English lesson?"),
            (Asker::Spoken, true, "Start my English lesson."),
            (written, false, "Start my English lesson."),
        ] {
            let (minds, apps, _) = with_an_app(true, asked, alone, line).await;
            assert_eq!(minds, [line], "{line}");
            assert!(apps.is_empty(), "{line}");
        }
    }

    /// A line whose lease was taken back before it was answered starts no app,
    /// as neither route answers it (Hearing on #12759).
    #[tokio::test]
    async fn a_line_no_longer_allowed_to_act_starts_no_app() {
        use crate::memory_scope::{RequestKey, RequestScope, ScopeSnapshot};
        for revoked in [false, true] {
            let (adapter, engine) = fixture(stream::empty().boxed());
            let apps = Arc::new(Lessons {
                takes: true,
                told: Mutex::default(),
            });
            let mut engine =
                engine.starting_apps_by_words(crate::app_triggers::AppStart(apps.clone()));
            let owner = RequestScope::new(
                RequestKey {
                    worker: pai_turn_owner::BootId::new([12; 16]).unwrap(),
                    session: 3,
                    request: 7,
                },
                ScopeSnapshot::room(),
            );
            if revoked {
                owner.revoke();
            }
            let line = "Start my English lesson.";
            run_in(&mut engine, Asker::Spoken, line, Some(owner.lease())).await;
            let told = apps.told.lock().unwrap().len();
            assert_eq!(told, usize::from(!revoked), "revoked: {revoked}");
            assert!(adapter.inputs.lock().unwrap().is_empty());
        }
    }

    #[tokio::test]
    async fn a_marked_answers_phrases_are_placed_in_the_sound_it_was_said_with() {
        let mark = |id: &str, at| {
            let mark = pai_msgs::WordMark { id: id.into(), at };
            Ok(ChatEvent::Mark("line-7".into(), mark))
        };
        let events = [
            mark("nod", 0),
            Ok(ChatEvent::Text("Oh, ".into())),
            Ok(ChatEvent::Text("hello. ".into())),
            mark("lean", 11),
            Ok(ChatEvent::Text("Sit down.".into())),
            Ok(ChatEvent::Done),
        ];
        let (adapter, mut engine) = fixture(stream::iter(events).boxed());
        let phrases = Arc::new(crate::phrases::Phrases::default());
        Arc::get_mut(&mut engine.shared).unwrap().phrases = phrases.clone();
        run(&mut engine, Asker::Spoken, "Hi.").await;
        // The voice is given the words alone.
        assert_eq!(
            *adapter.speech.lock().unwrap(),
            ["Oh, hello. ", "Sit down."]
        );
        // Each of its two pieces was one packet of sound.
        let packet_us = PACKET_SAMPLES as u64 * 1_000_000 / u64::from(net::TTS_SAMPLE_RATE);
        let playing = crate::phrases::Playing {
            handed: 2 * PACKET_SAMPLES as u64,
            until_us: 5_000_000 + 2 * packet_us,
        };
        let told: Vec<_> = phrases
            .tick(Some(7), Some(playing), 5_000_000)
            .into_iter()
            .map(|phrase| (phrase.of, phrase.mark, phrase.at_us))
            .collect();
        assert_eq!(
            told,
            [
                ("line-7".into(), Some("nod".into()), 5_000_000),
                ("line-7".into(), Some("lean".into()), 5_000_000 + packet_us),
            ]
        );
    }

    #[tokio::test]
    async fn first_audio_before_done_and_cut_drops_the_stream() {
        let (tx, rx) = mpsc::channel(1);
        let (adapter, mut engine) = fixture(
            stream::unfold(rx, |mut rx| async move {
                rx.recv().await.map(|event| (event, rx))
            })
            .boxed(),
        );
        tx.send(Ok(ChatEvent::Text("Already here. ".into())))
            .await
            .unwrap();
        let shared = engine.shared.clone();
        let turn = tokio::spawn(async move {
            super::super::answer(
                &shared,
                (7, None),
                "Hi".into(),
                Asker::Spoken,
                None,
                None,
                vec![],
                Times::new(Instant::now(), false),
                None,
                None,
            )
            .await;
        });
        tokio::time::timeout(Duration::from_secs(1), async {
            while !matches!(
                engine.output.recv().await.unwrap(),
                ProviderOutput::Audio { request: 7, .. }
            ) {}
        })
        .await
        .unwrap();
        turn.abort();
        assert!(turn.await.unwrap_err().is_cancelled());
        assert!(tx.is_closed());
        assert_eq!(adapter.speech.lock().unwrap().concat(), "Already here. ");
    }

    /// A line typed on the lamp itself goes to the mind as the person's words, called for
    /// `typed`, and its answer is spoken; a written turn of the lamp's own stays a computer's.
    #[tokio::test]
    async fn a_typed_line_goes_to_the_mind_called_for_typed_and_is_spoken() {
        for (typed, why) in [
            (true, pai_msgs::CalledWhy::Typed),
            (false, pai_msgs::CalledWhy::Computer),
        ] {
            let chunks = [
                Ok(ChatEvent::Text("Here's a wiggle! ".into())),
                Ok(ChatEvent::Done),
            ];
            let (adapter, mut engine) = fixture(stream::iter(chunks).boxed());
            let asked = Asker::Written {
                looking: false,
                search: false,
                quoted: false,
                news: false,
                moment: false,
                typed,
            };
            run(&mut engine, asked, "do a happy wiggle").await;
            assert_eq!(*adapter.inputs.lock().unwrap(), ["do a happy wiggle"]);
            assert_eq!(*adapter.whys.lock().unwrap(), [why]);
            assert_eq!(adapter.speech.lock().unwrap().concat(), "Here's a wiggle! ");
        }
    }

    #[tokio::test]
    async fn truncated_or_tool_stream_fails_without_a_retry_or_invented_words() {
        for events in [
            vec![Ok(ChatEvent::Text("partial".into()))],
            vec![Ok(ChatEvent::ToolCalls(vec![])), Ok(ChatEvent::Done)],
        ] {
            let (adapter, mut engine) = fixture(stream::iter(events).boxed());
            let output = run(&mut engine, Asker::Spoken, "Hi").await;
            assert!(matches!(
                output.last(),
                Some(ProviderOutput::TurnFailed {
                    reason: Fault::Protocol,
                    ..
                })
            ));
            assert!(adapter.speech.lock().unwrap().is_empty());
        }
    }
}
