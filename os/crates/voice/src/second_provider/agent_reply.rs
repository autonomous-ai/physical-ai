//! A single admitted request to the agent. It owns tool use and the answer.
//! Only speech packet delivery and turn accounting are shared with local chat.
use super::*;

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
    if deliver(shared, request, words, None, false).await {
        complete_fixed(shared, request).await;
    }
}

/// One of the lamp's own fixed lines (`own_line::own_words`), said as
/// written and told as such, so its end ends no refusal of the model's.
pub(super) async fn say_own(shared: &Shared, request: u64, words: &str) {
    eprintln!("pai-voice second: request {request} is the lamp's own line: said as written");
    if shared.emit(ProviderOutput::OwnWordsSaid { request }).await
        && deliver(shared, request, words, None, true).await
    {
        complete_fixed(shared, request).await;
    }
}

/// A quote or one item of a reminder group. Only a complete, nonempty
/// synthesis may advance the group or produce a completion event. With `own`,
/// a line of the lamp's own ([`say_own`]).
pub(super) async fn deliver(
    shared: &Shared,
    request: u64,
    words: &str,
    reminder_index: Option<usize>,
    own: bool,
) -> bool {
    let reminder = reminder_index.is_some();
    let Some((played, whole)) = play_words(
        shared,
        (request, Instant::now()),
        (
            words,
            words,
            None,
            crate::say::tts_cache::MOST_FRAMES as usize,
        ),
        if reminder {
            "local reminder"
        } else {
            "quoted say"
        },
        (reminder, own),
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
    context: (u64, Option<crate::memory_scope::ScopeLease>),
    said: String,
    asked: Asker,
    times: Arc<Mutex<Times>>,
) {
    answer_with(shared, context, Asking::Line(said), asked, times).await;
}

/// The turn `request`, opened for the talk kept as `name` alone.
pub(super) async fn talk(shared: &Shared, request: u64, name: String, times: Arc<Mutex<Times>>) {
    let asked = Asker::Written {
        quoted: false,
        news: false,
        moment: false,
    };
    answer_with(shared, (request, None), Asking::Talk(name), asked, times).await;
}

/// Whose words a turn says.
enum Asking {
    /// The mind's answer to these words.
    Line(String),
    /// A talk's, by the name it is kept under.
    Talk(String),
}

async fn answer_with(
    shared: &Shared,
    (request, scope): (u64, Option<crate::memory_scope::ScopeLease>),
    asking: Asking,
    asked: Asker,
    times: Arc<Mutex<Times>>,
) {
    let heard_at = Instant::now();
    // Its sound is told to the kept answer, which a newer line with no words
    // says only when none was heard ([`kept_round::take_answer`]).
    let spoke = Arc::new(AtomicBool::new(false));
    let playback = Playback {
        shared,
        request,
        asked,
        heard_at,
        began: heard_at,
        times: &times,
        spoke: spoke.as_ref(),
        answered: &AtomicBool::new(false),
        first_reply_ms: &Mutex::new(None),
    };
    let monitor = shared.exchanges.is_some() && pai_ipc::monitor::on();
    let sent = match &asking {
        Asking::Line(said) => monitor.then(|| pai_msgs::ExchangeWords::of(said)),
        Asking::Talk(_) => None,
    };
    let (tx, rx) = mpsc::channel(SENTENCES_AHEAD);
    // Every piece of the mind's answer written, for a spoken line
    // ([`Shared::words_whole`]): its line was done with it, so a line with
    // no words that cuts it from here on is still the mind's to answer
    // ([`kept_round::cut_in_part`]).
    let writing = async {
        let written = stream_reply(&playback, scope.as_ref(), asking, tx, spoke.clone()).await;
        if written.is_ok() && asked == Asker::Spoken {
            shared.words_whole.store(request, Ordering::Relaxed);
        }
        written
    };
    let ended = tokio::try_join!(writing, playback.say(rx));
    report_reply(&playback, &ended, sent).await;
    finish_reply(&playback, ended).await;
}

/// An older line called and never asked is asked at once, while `request`, a
/// newer sound, is still open ([`overtaken`]). Done once the answer `request`
/// may say in its place has words enough to begin; never, if there is none.
/// A care turn's lines wait for `request`'s end, whose turn they mark.
///
/// An answer `request` itself cut in its middle is done with at once: the mind
/// says what comes now once that sound is settled as one with no words, so a
/// noise that goes on is ended as soon as no word is found in it.
pub(super) async fn asked_ahead(shared: &Shared, request: u64) {
    let mut older = shared.overtaken.take(request).await;
    let care = older.iter().any(|line| line.harm)
        || shared
            .care
            .as_ref()
            .is_some_and(|care| care.holds(Instant::now()));
    if care {
        shared.overtaken.put_back(older);
    } else if let Some(line) = older.pop() {
        eprintln!(
            "pai-voice second: request {}: called, and request {request} is open: asked now",
            line.request
        );
        shared.let_out_by_the_rule(line.request);
        // The answer to one before it, asked ahead too and never heard.
        let (cut, unheard) = cut_before(shared, request);
        let chat = shared.services.agent_chat(AgentLine {
            request: line.request,
            words: line.words,
            why: line.why,
            cut,
            unheard,
            earlier: older,
            care: false,
        });
        kept_round::ask_ahead(shared, (line.request, request), chat);
    } else if kept_round::cut_in_part(shared, request).is_some() {
        return;
    }
    if let Some(mut answer) = kept_round::coming_answer(shared, request) {
        let mut pieces = Pieces {
            first: shared.first_words,
            ..Pieces::default()
        };
        let mut begun = |next| matches!(pieces.push(next), Ok(Some(_)));
        loop {
            match answer.next().await {
                Some(Ok(ChatEvent::Text(text))) => {
                    if text.chars().any(|next| begun(Some(next))) {
                        return;
                    }
                }
                Some(Ok(ChatEvent::Done)) | None => {
                    if begun(None) {
                        return;
                    }
                    break;
                }
                Some(Ok(
                    ChatEvent::Searched
                    | ChatEvent::Reasoning(_)
                    | ChatEvent::Line(_)
                    | ChatEvent::Mark(..)
                    | ChatEvent::Withheld,
                )) => {}
                Some(_) => break,
            }
        }
    }
    std::future::pending().await
}

/// The agent's answer to `of`, kept past this line's start
/// ([`kept_round::take_answer`]), said for `request`, a line not answered
/// (no words, or held back) that cut it before any of it was heard: its
/// pieces as they come, from the voice, no agent asked again (it already did
/// what its answer says). Kept in the thread as the lamp's words, as a fixed
/// line is. An answer that sends nothing for [`kept_round::KEPT_FOR`] ends
/// there. False when none of it could be said (it failed, came empty, or
/// sent nothing in time): the line goes on as one not answered.
pub(super) async fn say_kept(shared: &Shared, request: u64, kept: kept_round::Kept) -> bool {
    let said = say_kept_pieces(shared, (request, kept.of), kept.events).await;
    if !said {
        kept_round::said_done(shared, request);
    }
    said
}

/// `request` says words no record may have: they stay out of the memory here
/// and out of the summary, whose note goes to a model and to memory.
pub(super) fn kept_nowhere(request: u64) {
    crate::remember::keep_out(request);
    crate::care_line::hold_from_summary(request);
}

/// [`say_kept`]'s pieces, as they come.
async fn say_kept_pieces(
    shared: &Shared,
    (request, of): (u64, u64),
    mut answer: futures_util::stream::BoxStream<'static, net::Result<ChatEvent>>,
) -> bool {
    let most = crate::say::tts_cache::MOST_FRAMES as usize;
    let heard_at = Instant::now();
    let mut splitter = Pieces {
        first: shared.first_words,
        ..Pieces::default()
    };
    let mut sounds = sounds::Sounds::default();
    let mut said = 0usize;
    // Its words can be said and none has sounded yet: a sound that begins now
    // takes no turn until they do, as when `request` was ended for them.
    let ready = |ready| ProviderOutput::AnswerReady {
        request,
        ready,
        // `request` is over, so there is no more of it to listen to.
        listened_us: 0,
    };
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
            Some(Ok(ChatEvent::Line(of))) => {
                if !shared.emit(ProviderOutput::Answering { request, of }).await {
                    return said > 0;
                }
                continue;
            }
            Some(Ok(ChatEvent::Withheld)) => {
                kept_nowhere(request);
                continue;
            }
            Some(Ok(ChatEvent::Mark(line, mark))) => {
                sounds.mark(&mark);
                let marked = ProviderOutput::Marked {
                    request,
                    of: line,
                    mark,
                };
                if !shared.emit(marked).await {
                    return said > 0;
                }
                continue;
            }
            Some(Ok(ChatEvent::Done)) | None => None,
            // The room's sound cut its line before the usage limit was told.
            Some(Err(net::Error::UsageLimit(reset))) => {
                let told = said == 0
                    && say_the_limit(shared, (request, true), reset)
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
        let pieces: Vec<String> = text
            .as_deref()
            .unwrap_or_default()
            .chars()
            .map(Some)
            .chain(text.is_none().then_some(None))
            .filter_map(|next| splitter.push(next).ok().flatten())
            .collect();
        for piece in pieces {
            if said == 0 {
                eprintln!(
                    "pai-voice second: request {request}: a line not answered began before request {of}'s answer from the agent was heard: that answer, read on past it, is said in its place"
                );
                if !shared.emit(ready(true)).await {
                    return false;
                }
            }
            if play_words(
                shared,
                (request, heard_at),
                (&piece, &sounds.asked(&piece), None, most),
                "the kept answer",
                (true, false),
            )
            .await
            .is_none()
            {
                if said == 0 {
                    shared.emit(ready(false)).await;
                }
                return said > 0;
            }
            said += 1;
        }
        if text.is_none() {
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
    // As `pai-call` settled it (contract 0.114).
    let settled = playback.shared.settled.as_ref();
    if let Some(why) = settled
        .and_then(|settled| settled.now(playback.request))
        .and_then(|verdict| verdict.called.why)
    {
        return why;
    }
    let led = || {
        let led = playback.shared.name_led.as_ref();
        led.is_some_and(|led| led(playback.request))
    };
    match playback.asked {
        Asker::Written { .. } => CalledWhy::Computer,
        _ if crate::attention::called_by_name_on(said, true) || led() => CalledWhy::Name,
        _ => CalledWhy::Window,
    }
}

/// How long the usage limit's line with its time may take to render before
/// the plain one, rendered ahead, is said instead.
const LIMIT_RENDER_WITHIN: Duration = Duration::from_secs(3);

/// The mind's model is at its usage limit, and nothing of this line was
/// answered: a person who spoke (`heard`) hears so, not that their line was
/// lost, with when it comes back if the service said (`reset`,
/// [`usage_limit::line_at`]). That line is rendered now, as its time can't be
/// known ahead; one that can't be in [`LIMIT_RENDER_WITHIN`] (the voice may be
/// at the same limit) gives way to [`DOWN_LINE_LIMIT`], rendered ahead. Every
/// line let in hears it. As audio only, so it is no answer in the thread.
/// Nothing is done here without the mind: it may have acted before its model
/// was refused. True when the line was said.
async fn say_the_limit(
    shared: &Shared,
    (request, heard): (u64, bool),
    reset: Option<i64>,
) -> Result<bool, Stop> {
    if !heard || !shared.says_the_limit {
        return Ok(false);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    let timed = reset.and_then(|reset| {
        let offset = crate::local_time::offset_here()?;
        usage_limit::line_at(shared.language(), reset, now, offset)
    });
    let mut clip = match &timed {
        Some(line) => {
            tokio::time::timeout(LIMIT_RENDER_WITHIN, render_line(&shared.services, line))
                .await
                .unwrap_or_default()
        }
        None => Vec::new(),
    };
    let with_time = !clip.is_empty();
    if !with_time {
        clip = shared.fixed_kept(DOWN_LINE_LIMIT).unwrap_or_default();
    }
    if clip.is_empty() {
        return Ok(false);
    }
    // Its time counts in what was heard, with no words.
    shared.said_piece(request, None);
    for part in clip.chunks(PACKET_SAMPLES) {
        let audio = ProviderOutput::Audio {
            spoken: false,
            request,
            sequence: shared.sequence.fetch_add(1, Ordering::Relaxed) + 1,
            provider_event_at_us: monotonic_us(),
            source_frames: part.len(),
            source_offset: 0,
            samples: part.to_vec(),
        };
        if !shared.emit(audio).await {
            return Err(Stop::Gone);
        }
        shared.said_samples(request, part.len());
    }
    // After its audio, before the turn's failure, which then says no
    // `turn_lost` over it.
    if !shared.emit(ProviderOutput::DownLineSaid { request }).await {
        return Err(Stop::Gone);
    }
    eprintln!(
        "pai-voice second: request {request} said it has hit its usage limit{}",
        if with_time {
            ", with when it comes back"
        } else {
            ""
        }
    );
    Ok(true)
}

/// The answer cut before what is asked now, in `request`'s turn, and how much
/// of it was heard; or one none of which was played
/// ([`kept_round::unheard_ahead`]), and that it was so.
fn cut_before(shared: &Shared, request: u64) -> (Option<(u64, u32)>, bool) {
    match kept_round::unheard_ahead(shared, request) {
        Some(of) => (Some((of, 0)), true),
        None => {
            let cut = shared.cut_heard.lock().ok().and_then(|cut| *cut);
            (cut, false)
        }
    }
}

async fn stream_reply(
    playback: &Playback<'_>,
    scope: Option<&crate::memory_scope::ScopeLease>,
    asking: Asking,
    tx: mpsc::Sender<(String, Packets)>,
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
    let (chat, unheard) = match asking {
        Asking::Talk(name) => (shared.services.agent_talk(&name), false),
        Asking::Line(said) => {
            let (cut, unheard) = cut_before(shared, request);
            let why = called_why(playback, &said);
            let line = AgentLine {
                request,
                words: said,
                why,
                cut,
                unheard,
                earlier: shared.overtaken.beside(request),
                // Marked before the answer is asked, alone or for a line
                // beside it.
                care: shared
                    .care
                    .as_ref()
                    .is_some_and(|care| care.is_turn(request)),
            };
            (shared.services.agent_chat(line), unheard)
        }
    };
    // Read in a task of its own and kept, so a newer line's start doesn't
    // hang up on the agent before it is known to have words. The playback's
    // own flag says when any of it was heard: then it is never said again
    // in another line's place.
    let mut stream = kept_round::start_answer(shared, (request, unheard), chat, spoke);
    let mut speech = JoinSet::new();
    let mut splitter = Pieces {
        first: shared.first_words,
        ..Pieces::default()
    };
    let mut sounds = sounds::Sounds::default();
    loop {
        let event = stream.next().await;
        if stale() {
            return Err(Stop::Held);
        }
        let text = match event {
            Some(Ok(ChatEvent::Text(text))) => {
                reached(times, |t| &mut t.chat);
                Some(text)
            }
            Some(Ok(ChatEvent::Done)) => None,
            Some(Ok(ChatEvent::Searched | ChatEvent::Reasoning(_))) => continue,
            Some(Ok(ChatEvent::Line(of))) => {
                if !shared.emit(ProviderOutput::Answering { request, of }).await {
                    return Err(Stop::Gone);
                }
                continue;
            }
            Some(Ok(ChatEvent::Withheld)) => {
                kept_nowhere(request);
                continue;
            }
            Some(Ok(ChatEvent::Mark(line, mark))) => {
                sounds.mark(&mark);
                let marked = ProviderOutput::Marked {
                    request,
                    of: line,
                    mark,
                };
                if !shared.emit(marked).await {
                    return Err(Stop::Gone);
                }
                continue;
            }
            Some(Err(e)) => {
                if let net::Error::UsageLimit(reset) = e {
                    let heard = playback.asked == Asker::Spoken;
                    say_the_limit(shared, (request, heard), reset).await?;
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
                sounds.asked(&piece),
                net::Turn { request, heard_at },
            );
            tx.send((piece, packets)).await.map_err(|_| Stop::Gone)?;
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
pub(super) struct Pieces {
    pending: String,
    first: Option<usize>,
}

impl Pieces {
    pub(super) fn push(&mut self, next: Option<char>) -> Result<Option<String>, Stop> {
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

    struct Adapter {
        replies: Mutex<Option<BoxStream<'static, net::Result<ChatEvent>>>>,
        inputs: Mutex<Vec<String>>,
        whys: Mutex<Vec<pai_msgs::CalledWhy>>,
        speech: Mutex<Vec<String>>,
    }

    impl Services for Adapter {
        fn agent_chat(&self, line: AgentLine) -> BoxStream<'static, net::Result<ChatEvent>> {
            self.inputs.lock().unwrap().push(line.words);
            self.whys.lock().unwrap().push(line.why);
            self.replies.lock().unwrap().take().expect("no retry")
        }

        fn agent_talk(&self, name: &str) -> BoxStream<'static, net::Result<ChatEvent>> {
            self.inputs.lock().unwrap().push(format!("talk {name}"));
            self.replies.lock().unwrap().take().expect("no retry")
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
        let mut engine = Engine::new(adapter.clone());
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
        run_as(engine, (7, lease), asked, line).await
    }

    async fn run_as(
        engine: &mut Engine,
        context: (u64, Option<crate::memory_scope::ScopeLease>),
        asked: Asker,
        line: &str,
    ) -> Vec<ProviderOutput> {
        let shared = engine.shared.clone();
        let turn = super::super::answer(
            &shared,
            context,
            line.into(),
            asked,
            Times::new(Instant::now(), false),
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
                    quoted: false,
                    news: false,
                    moment: false,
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

    #[tokio::test]
    async fn a_turn_opened_for_a_talk_says_its_words_and_asks_nothing() {
        let events = ["Rain ", "at four."].map(|words| Ok(ChatEvent::Text(words.into())));
        let line = [Ok(ChatEvent::Line("t-1".into()))];
        let events = line.into_iter().chain(events).chain([Ok(ChatEvent::Done)]);
        let (adapter, mut engine) = fixture(stream::iter(events).boxed());
        engine.submit(ProviderInput::Talk {
            request: 7,
            session: 1,
            privacy_generation: 1,
            name: "t-1".into(),
        });
        let mut named = false;
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                match engine.output.recv().await.unwrap() {
                    ProviderOutput::Answering { request: 7, of } => named = of == "t-1",
                    ProviderOutput::TurnComplete { request: 7, .. } => break,
                    failed @ ProviderOutput::TurnFailed { .. } => panic!("{failed:?}"),
                    _ => {}
                }
            }
        })
        .await
        .unwrap();
        assert!(named);
        assert_eq!(*adapter.inputs.lock().unwrap(), ["talk t-1"]);
        assert_eq!(adapter.speech.lock().unwrap().concat(), "Rain at four.");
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
            quoted: false,
            news: false,
            moment: false,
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
            let mark = pai_msgs::WordMark {
                id: id.into(),
                at,
                voice: None,
            };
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
        // The coordinator's own, in another process on the lamp: it knows
        // only what the route sends it.
        let phrases = crate::phrases::Phrases::default();
        for output in run(&mut engine, Asker::Spoken, "Hi.").await {
            phrases.observe(&output);
        }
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

    /// An answer the mind says no record may have the words of (contract 0.235) is said as any, and
    /// kept in neither the memory here nor the summary; the one before it is kept in both.
    #[tokio::test]
    async fn words_no_record_may_have_are_said_and_kept_nowhere() {
        let kept = |request| {
            (
                crate::remember::kept_out(request),
                crate::care_line::held_from_summary(request),
            )
        };
        for (request, withheld) in [(7_235_001, false), (7_235_002, true)] {
            let mut events = vec![Ok(ChatEvent::Text("One moment. ".into()))];
            events.extend(withheld.then_some(Ok(ChatEvent::Withheld)));
            events.push(Ok(ChatEvent::Text("Type 1 2 3 4.".into())));
            events.push(Ok(ChatEvent::Done));
            let (adapter, mut engine) = fixture(stream::iter(events).boxed());
            run_as(&mut engine, (request, None), Asker::Spoken, "Connect it.").await;
            let said = adapter.speech.lock().unwrap().concat();
            assert_eq!(said, "One moment. Type 1 2 3 4.");
            assert_eq!(kept(request), (withheld, withheld));
        }
    }

    /// The voice is asked for the marked sentence with its sound before it (contract 0.221), and the
    /// lamp's words, as they are told and kept, never have it.
    #[tokio::test]
    async fn a_marks_sound_goes_to_the_voice_and_not_into_the_words() {
        let mark = pai_msgs::WordMark {
            id: "m1".into(),
            at: 13,
            voice: Some("whispers".into()),
        };
        let events = [
            Ok(ChatEvent::Text("Come closer. ".into())),
            Ok(ChatEvent::Mark("line-7".into(), mark)),
            Ok(ChatEvent::Text("I have a secret. It's Tuesday.".into())),
            Ok(ChatEvent::Done),
        ];
        let (adapter, mut engine) = fixture(stream::iter(events).boxed());
        let told: String = run(&mut engine, Asker::Spoken, "Hi.")
            .await
            .into_iter()
            .filter_map(|output| match output {
                ProviderOutput::Transcript { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(
            *adapter.speech.lock().unwrap(),
            [
                "Come closer. ",
                "[whispers] I have a secret. ",
                "It's Tuesday."
            ]
        );
        assert_eq!(told, "Come closer. I have a secret. It's Tuesday.");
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
                Times::new(Instant::now(), false),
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

    /// A written turn of the lamp's own goes to the mind as a computer's, and its answer is spoken.
    #[tokio::test]
    async fn a_written_turn_goes_to_the_mind_as_a_computers_and_is_spoken() {
        let chunks = [
            Ok(ChatEvent::Text("Here's a wiggle! ".into())),
            Ok(ChatEvent::Done),
        ];
        let (adapter, mut engine) = fixture(stream::iter(chunks).boxed());
        let asked = Asker::Written {
            quoted: false,
            news: false,
            moment: false,
        };
        run(&mut engine, asked, "do a happy wiggle").await;
        assert_eq!(*adapter.inputs.lock().unwrap(), ["do a happy wiggle"]);
        assert_eq!(
            *adapter.whys.lock().unwrap(),
            [pai_msgs::CalledWhy::Computer]
        );
        assert_eq!(adapter.speech.lock().unwrap().concat(), "Here's a wiggle! ");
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
