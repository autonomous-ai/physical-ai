//! The engine against scripted services: no network.
use super::*;

mod ahead;
mod care_turn;
mod face_sticky;
mod follow_up_verdicts;
mod guest_words;
mod name_carries;
mod name_near;
mod name_words_rule;
mod person_scope_seen;
mod settled_verdicts;
mod short_sound_name;
mod skill_yes_carry;
mod unplayed_join;
mod wake_not_name;
use futures_util::stream::{self, BoxStream};
use net::ToolCall;
use pai_msgs::CalledWhy;
use serde_json::json;
use settled_verdicts::{afterwards, judged_as};
use std::sync::atomic::AtomicUsize;

/// Scripted services. Speech of a sentence is one 1,500-sample packet
/// whose every sample is the sentence's length, so order can be read
/// back; a sentence containing "FAIL" cannot be spoken.
#[derive(Default)]
struct Script {
    /// Each second reading told to the mind, and whether it is of a care turn.
    read_again: Mutex<Vec<(u64, ReadAgain, bool)>>,
    /// What each line handed to the mind said was cut before it.
    cuts: Mutex<Vec<Option<(u64, u32)>>>,
    /// Whether each was told that none of that answer was played.
    unheard: Mutex<Vec<bool>>,
    /// Whether each line was given to the mind as a care turn.
    care: Mutex<Vec<bool>>,
    recording: Option<Arc<Mutex<Vec<i16>>>>,
    listen_error: Option<net::Error>,
    /// How long each stream takes to open, in the order they are asked for.
    listen_after: Mutex<VecDeque<Option<Duration>>>,
    /// While set, every stream but the first opened refuses each block as
    /// a full queue does.
    later_queues_full: Arc<AtomicBool>,
    /// The samples each stream took, in the order they were asked for.
    samples_each: Mutex<Vec<Arc<AtomicUsize>>>,
    heard: Mutex<VecDeque<net::Result<String>>>,
    samples_heard: Arc<AtomicUsize>,
    chats: Mutex<VecDeque<Vec<net::Result<ChatEvent>>>>,
    asked: Mutex<Vec<Vec<Message>>>,
    /// Each talk whose words a turn was opened for.
    talks: Mutex<Vec<String>>,
    /// The lines that waited for the mind's answer (`Services::answer_lost`).
    waited: Mutex<Vec<u64>>,
    /// How long until each of those answers comes: at once if none.
    answers_after: Option<Duration>,
    /// No answer comes: the mind is gone.
    answers_lost: bool,
    /// Told as words of an answer wait for a turn (`Services::answer_waits`).
    answer_ready: Arc<tokio::sync::Notify>,
    /// A deterministic barrier for tests waiting on a prepared round.
    chat_began: Option<Arc<tokio::sync::Notify>>,
    /// A chat stream that, after its script, never ends.
    hold_chat: bool,
    /// A chat's first event waits this long (on the test's clock).
    first_event_after: Option<Duration>,
    /// Each chat's own first-event wait, in the order asked, before
    /// `first_event_after`.
    round_after: Mutex<VecDeque<Duration>>,
    /// Every sentence's first audio waits this long (on the test's clock).
    speech_after: Option<Duration>,
    /// Each of a chat's events waits this long (on the test's clock), as a
    /// streamed reply's pieces come apart.
    piece_gap: Option<Duration>,
    /// Speech of this sentence starts late.
    slow: Option<&'static str>,
    /// How late `slow` starts: 30 ms unless set.
    slow_by: Option<Duration>,
    /// This sentence's first audio waits for the test to release it.
    speech_hold: Mutex<Option<(&'static str, tokio::sync::oneshot::Receiver<()>)>>,
    /// Each sentence whose speech packet is ready, before it is yielded.
    speech_ready: Option<mpsc::UnboundedSender<String>>,
    /// An empty successful stream, as speech skipped after bounded retries.
    skipped: Option<&'static str>,
    partial_speech: bool,
    /// The same, for each of these sentences the first time it is asked.
    silent_once: Mutex<Vec<&'static str>>,
    /// Every sentence asked of the voice, in order.
    spoken: Mutex<Vec<String>>,
    /// Pieces the voice could not start twice (`services::UNSAID`, #4338).
    unsaid: &'static [&'static str],
    /// Every sentence is refused while this is set, as at a usage limit.
    refusing: AtomicBool,
    /// Speech of this sentence never ends.
    endless: Option<&'static str>,
    /// Speech of this sentence is this many samples, in whole packets: a
    /// line as long as the lamp's voice says it.
    lasting: Option<(&'static str, usize)>,
    /// Held by every live stream: dropped streams let go of it.
    token: Arc<()>,
    /// How many times the voice was asked to make ready ([`Services::warm`]).
    warmed: Arc<AtomicUsize>,
    /// The final words come this long after the line's end, as `Finalize`'s
    /// answer does.
    finish_after: Option<Duration>,
    /// A deterministic pause while this line's final words are in flight.
    finish_gate: Option<Arc<FinishGate>>,
    /// How many listeners were asked for, and whether those made say their
    /// socket has closed ([`Listener::open`]).
    listened: AtomicUsize,
    /// Speech to text is the split (`Services::splits`).
    splits: bool,
    /// Each model a listener was opened for by `listen_as`, in order.
    models: Mutex<Vec<crate::second_config::SttModel>>,
    /// Models whose listener can't be opened, as one down.
    down: Vec<crate::second_config::SttModel>,
    closed: Arc<AtomicBool>,
    /// Each listener's stream drops after this many samples sent, as a
    /// connection lost mid-line does (#1844's D); `None`, never.
    drops_after: Mutex<VecDeque<Option<usize>>>,
    /// The requests a speech socket was asked for ([`Services::open_speech_ahead`]).
    sockets_asked: Mutex<Vec<u64>>,
    /// How many times a listener was asked for its words so far, at a pause
    /// ([`Listener::flush`], `PAI_SECOND_EARLY_FINALIZE`).
    flushed: Arc<AtomicUsize>,
    /// The turns that settled the relay's routes (`Services::turn_begins`).
    turns_begun: AtomicUsize,
    /// Each listener's results' words as they come ([`Listener::said`]).
    said: Mutex<VecDeque<Vec<String>>>,
    /// Whether each of those results was final ([`Listener::said_finals`]);
    /// none told when empty.
    said_finals: Mutex<VecDeque<Vec<bool>>>,
    /// How far each listener's results have listened ([`Listener::listened`]).
    listened_to: Mutex<VecDeque<Vec<net::Listened>>>,
    /// How long before each of those comes: at once if none.
    listened_every: Option<Duration>,
}

#[derive(Default)]
struct FinishGate {
    entered: tokio::sync::Notify,
    resume: tokio::sync::Notify,
}

struct ScriptListener {
    recording: Option<Arc<Mutex<Vec<i16>>>>,
    heard: net::Result<String>,
    samples: Arc<AtomicUsize>,
    finish_after: Option<Duration>,
    finish_gate: Option<Arc<FinishGate>>,
    closed: Arc<AtomicBool>,
    drops_after: Option<usize>,
    sent: AtomicUsize,
    flushed: Arc<AtomicUsize>,
    said: Vec<String>,
    said_finals: Vec<bool>,
    listened_to: Mutex<VecDeque<net::Listened>>,
    listened: Mutex<Option<mpsc::UnboundedSender<net::Listened>>>,
    listened_every: Option<Duration>,
    full: Option<Arc<AtomicBool>>,
    own: Arc<AtomicUsize>,
}
impl Listener for ScriptListener {
    fn said(&mut self) -> Option<mpsc::UnboundedReceiver<String>> {
        let (words, said) = mpsc::unbounded_channel();
        for each in std::mem::take(&mut self.said) {
            let _ = words.send(each);
        }
        Some(said)
    }
    fn said_finals(&mut self) -> Option<mpsc::UnboundedReceiver<(bool, f64)>> {
        if self.said_finals.is_empty() {
            return None;
        }
        let (finals, said_finals) = mpsc::unbounded_channel();
        for finished in std::mem::take(&mut self.said_finals) {
            let _ = finals.send((finished, 0.0));
        }
        Some(said_finals)
    }
    fn listened(&mut self) -> Option<mpsc::UnboundedReceiver<net::Listened>> {
        let (results, listened) = mpsc::unbounded_channel();
        if let Some(every) = self.listened_every {
            let told = std::mem::take(&mut *self.listened_to.lock().unwrap());
            tokio::spawn(async move {
                for each in told {
                    tokio::time::sleep(every).await;
                    let _ = results.send(each);
                }
            });
        } else {
            *self.listened.lock().unwrap() = Some(results);
        }
        Some(listened)
    }
    fn flush(&self) -> net::Result<()> {
        self.flushed.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
    fn open(&self) -> bool {
        !self.closed.load(Ordering::Relaxed)
    }
    fn send(&self, samples: &[i16]) -> net::Result<()> {
        if self
            .full
            .as_ref()
            .is_some_and(|full| full.load(Ordering::SeqCst))
        {
            return Err(net::Error::Protocol("the stream's queue is full"));
        }
        self.own.fetch_add(samples.len(), Ordering::SeqCst);
        let sent = self.sent.fetch_add(samples.len(), Ordering::Relaxed) + samples.len();
        if self.drops_after.is_some_and(|after| sent > after) {
            return Err(net::Error::Transport("speech-to-text stream"));
        }
        if let Some(recording) = &self.recording {
            recording.lock().unwrap().extend_from_slice(samples);
        }
        self.samples.fetch_add(samples.len(), Ordering::Relaxed);
        // A result comes only once the sound it is about was sent.
        let sent = sent as f64 / f64::from(pai_audio::CAPTURE_RATE);
        let mut waiting = self.listened_to.lock().unwrap();
        while let Some(result) = waiting.pop_front_if(|result| result.through <= sent) {
            if let Some(results) = &*self.listened.lock().unwrap() {
                let _ = results.send(result);
            }
        }
        Ok(())
    }
    fn finish(self: Box<Self>, _request: u64) -> BoxFuture<'static, net::Result<String>> {
        Box::pin(async move {
            if let Some(gate) = self.finish_gate {
                gate.entered.notify_one();
                gate.resume.notified().await;
            }
            if let Some(after) = self.finish_after {
                tokio::time::sleep(after).await;
            }
            self.heard
        })
    }
}

impl Script {
    /// The next scripted answer, as the script says it comes.
    fn answer_as_written(&self) -> BoxStream<'static, net::Result<ChatEvent>> {
        if let Some(began) = &self.chat_began {
            began.notify_one();
        }
        let events = self.chats.lock().unwrap().pop_front().unwrap();
        let token = self.token.clone();
        let delay = self
            .round_after
            .lock()
            .unwrap()
            .pop_front()
            .or(self.first_event_after);
        let each = self.piece_gap;
        // Held: the mind isn't done with it, as one whose act waits.
        let held = self.hold_chat
            && !events
                .iter()
                .any(|event| matches!(event, Ok(ChatEvent::Done)));
        let answer = stream::once(async move {
            if let Some(delay) = delay {
                tokio::time::sleep(delay).await;
            }
        })
        .filter_map(|()| async { None })
        .chain(stream::iter(events).then(move |event| async move {
            if let Some(each) = each {
                tokio::time::sleep(each).await;
            }
            event
        }));
        if held {
            answer
                .chain(stream::pending().map(move |never: ()| {
                    let _ = &token;
                    Ok(ChatEvent::Text(format!("{never:?}")))
                }))
                .boxed()
        } else {
            answer.boxed()
        }
    }
}
impl Services for Script {
    fn agent_chat(&self, line: AgentLine) -> BoxStream<'static, net::Result<ChatEvent>> {
        self.cuts.lock().unwrap().push(line.cut);
        self.unheard.lock().unwrap().push(line.unheard);
        self.care.lock().unwrap().push(line.care);
        self.asked
            .lock()
            .unwrap()
            .push(vec![Message::user(line.words)]);
        self.answer_as_written()
    }

    fn agent_talk(&self, name: &str) -> BoxStream<'static, net::Result<ChatEvent>> {
        self.talks.lock().unwrap().push(name.to_owned());
        self.answer_as_written()
    }

    fn answer_lost(&self, request: u64, _sure: bool) -> BoxFuture<'static, Option<String>> {
        self.waited.lock().unwrap().push(request);
        let (after, lost) = (self.answers_after, self.answers_lost);
        Box::pin(async move {
            if let Some(after) = after {
                tokio::time::sleep(after).await;
            }
            crate::hearing::line_of(request).filter(|_| lost)
        })
    }

    fn answer_waits(&self) -> BoxFuture<'static, ()> {
        let ready = self.answer_ready.clone();
        Box::pin(async move { ready.notified().await })
    }

    fn turn_begins(&self) {
        self.turns_begun.fetch_add(1, Ordering::Relaxed);
    }

    fn splits(&self) -> bool {
        self.splits
    }

    fn read_again(&self, request: u64, read: ReadAgain, care: bool) {
        self.read_again.lock().unwrap().push((request, read, care));
    }

    fn listen_as(
        &self,
        model: crate::second_config::SttModel,
    ) -> BoxFuture<'static, net::Result<Box<dyn Listener>>> {
        self.models.lock().unwrap().push(model);
        if self.down.contains(&model) {
            return Box::pin(async { Err(net::Error::Transport("speech-to-text connect")) });
        }
        self.listen()
    }

    fn listen(&self) -> BoxFuture<'static, net::Result<Box<dyn Listener>>> {
        let earlier = self.listened.fetch_add(1, Ordering::Relaxed);
        let after = self.listen_after.lock().unwrap().pop_front().flatten();
        let own = Arc::new(AtomicUsize::new(0));
        self.samples_each.lock().unwrap().push(own.clone());
        let result = match &self.listen_error {
            Some(error) => Err(error.clone()),
            // A listener kept for a line the script never plays hears none.
            None => Ok(Box::new(ScriptListener {
                heard: self
                    .heard
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or_else(|| Ok(String::new())),
                samples: self.samples_heard.clone(),
                recording: self.recording.clone(),
                finish_after: self.finish_after,
                finish_gate: self.finish_gate.clone(),
                closed: self.closed.clone(),
                drops_after: self.drops_after.lock().unwrap().pop_front().flatten(),
                sent: AtomicUsize::new(0),
                flushed: self.flushed.clone(),
                said: self.said.lock().unwrap().pop_front().unwrap_or_default(),
                said_finals: self
                    .said_finals
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or_default(),
                listened_every: self.listened_every,
                listened_to: Mutex::new(
                    self.listened_to
                        .lock()
                        .unwrap()
                        .pop_front()
                        .unwrap_or_default()
                        .into(),
                ),
                listened: Mutex::default(),
                full: (earlier > 0).then(|| self.later_queues_full.clone()),
                own,
            }) as Box<dyn Listener>),
        };
        Box::pin(async move {
            if let Some(after) = after {
                tokio::time::sleep(after).await;
            }
            result
        })
    }

    fn speak(&self, text: String) -> BoxStream<'static, net::Result<Vec<i16>>> {
        self.spoken.lock().unwrap().push(text.clone());
        if self.partial_speech {
            return stream::iter([Ok(vec![7; 64]), Err(net::Error::Status(503))]).boxed();
        }
        if self.skipped == Some(text.as_str()) {
            return stream::empty().boxed();
        }
        {
            let mut once = self.silent_once.lock().unwrap();
            if let Some(at) = once.iter().position(|line| *line == text) {
                once.remove(at);
                return stream::empty().boxed();
            }
        }
        if self.unsaid.contains(&text.as_str()) || self.refusing.load(Ordering::Relaxed) {
            return stream::once(async { Err(net::Error::Timeout(super::services::UNSAID)) })
                .boxed();
        }
        let token = self.token.clone();
        if self.endless == Some(text.as_str()) {
            return stream::repeat_with(move || {
                let _ = &token;
                Ok(vec![7; PACKET_SAMPLES])
            })
            .then(|packet| async move {
                tokio::time::sleep(Duration::from_millis(1)).await;
                packet
            })
            .boxed();
        }
        if let Some((sentence, samples)) = self.lasting
            && sentence == text
        {
            return stream::iter(
                (0..samples.div_ceil(PACKET_SAMPLES))
                    .map(move |at| Ok(vec![7; PACKET_SAMPLES.min(samples - at * PACKET_SAMPLES)])),
            )
            .boxed();
        }
        let delay = if self.slow == Some(text.as_str()) {
            self.slow_by.unwrap_or(Duration::from_millis(30))
        } else {
            Duration::ZERO
        };
        let hold = {
            let mut held = self.speech_hold.lock().unwrap();
            if held.as_ref().is_some_and(|(sentence, _)| *sentence == text) {
                held.take().map(|(_, release)| release)
            } else {
                None
            }
        };
        let ready = self.speech_ready.clone();
        let after = self.speech_after;
        stream::once(async move {
            if let Some(release) = hold {
                let _ = release.await;
            }
            tokio::time::sleep(delay).await;
            if let Some(after) = after {
                tokio::time::sleep(after).await;
            }
            if text.contains("FAIL") {
                Err(net::Error::Status(503))
            } else {
                if let Some(ready) = ready {
                    let _ = ready.send(text.clone());
                }
                Ok(vec![text.len() as i16; 1_500])
            }
        })
        .boxed()
    }

    fn warm(&self) -> BoxFuture<'static, ()> {
        self.warmed.fetch_add(1, Ordering::Relaxed);
        Box::pin(async {})
    }

    fn open_speech_ahead(&self, request: u64) {
        self.sockets_asked.lock().unwrap().push(request);
    }
}

fn text(piece: &str) -> net::Result<ChatEvent> {
    Ok(ChatEvent::Text(piece.to_owned()))
}

fn call(id: &str, name: &str, args: Value) -> ToolCall {
    ToolCall {
        extra: None,
        id: id.into(),
        name: name.into(),
        args,
    }
}

/// An engine on `script`, with a clock the test moves.
fn scripted(script: Arc<Script>) -> (Engine, Arc<Mutex<Instant>>) {
    let now = Arc::new(Mutex::new(Instant::now()));
    let clock = now.clone();
    let engine = Engine::with_clock(script, Arc::new(move || *clock.lock().unwrap()));
    (engine, now)
}

fn start(request: u64) -> ProviderInput {
    ProviderInput::Start {
        request,
        session: 1,
        privacy_generation: 1,
        continues: false,
        continues_cut_off: false,
        over_the_lamp: false,
        after_stop: false,
        follows_on: false,
        over_the_lamps_voice: false,
        heard_of_cut: None,
        soft_lead_us: 0,
    }
}
fn audio(request: u64, sequence: u64) -> ProviderInput {
    ProviderInput::Audio {
        request,
        privacy_generation: 1,
        sequence,
        read_completed_at_us: 1,
        samples: vec![0; pai_audio::CAPTURE_SAMPLES],
    }
}
fn end(request: u64) -> ProviderInput {
    ProviderInput::End {
        request,
        privacy_generation: 1,
        sound: false,
        cut_in: false,
    }
}
/// The turn opened for one of the mind's answers.
fn talk(request: u64) -> ProviderInput {
    ProviderInput::Talk {
        request,
        session: 1,
        privacy_generation: 1,
        name: format!("talk-{request}"),
        answers: true,
    }
}
fn paused(request: u64) -> ProviderInput {
    ProviderInput::Paused {
        request,
        privacy_generation: 1,
    }
}
fn written(request: u64, words: &str) -> ProviderInput {
    ProviderInput::Written {
        moment: false,
        request,
        session: 1,
        privacy_generation: 1,
        text: words.into(),
        quoted: false,
        news: false,
    }
}

/// Every output of the turn, through its last event, as short labels; a
/// run of audio packets is one `audio:<sample>` label. Packets are checked
/// against the coordinator's bound on the way.
async fn turn(engine: &mut Engine) -> Vec<String> {
    turn_within(engine, Duration::from_secs(2)).await
}

/// [`turn`], each event awaited at most `wait`.
async fn turn_within(engine: &mut Engine, wait: Duration) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    loop {
        let event = tokio::time::timeout(wait, engine.next())
            .await
            .expect("the turn ends");
        let (label, last) = match event {
            ProviderOutput::Started { request, .. } => (format!("started:{request}"), false),
            ProviderOutput::Transcript {
                request: None,
                text,
                finished,
            } => {
                assert!(finished);
                (format!("heard:{text}"), false)
            }
            // The words' end (`finished`) and the request's times, each
            // checked by its own test.
            ProviderOutput::Transcript {
                request: Some(_),
                text,
                finished: true,
            } if text.is_empty() => continue,
            ProviderOutput::Stages { .. } => continue,
            // Which of the voice's own lines it is, for `voice/line` alone.
            ProviderOutput::OwnLine { .. } => continue,
            ProviderOutput::Transcript {
                request: Some(_),
                text,
                ..
            } => (format!("said:{text}"), false),
            ProviderOutput::Audio {
                samples,
                source_frames,
                source_offset,
                ..
            } => {
                assert!(!samples.is_empty() && samples.len() <= PACKET_SAMPLES);
                assert_eq!((source_frames, source_offset), (samples.len(), 0));
                (format!("audio:{}", samples[0]), false)
            }
            ProviderOutput::GenerationComplete { .. } => ("generated".into(), false),
            ProviderOutput::TurnComplete { idle, .. } => {
                assert!(idle);
                ("complete".into(), true)
            }
            ProviderOutput::TurnFailed { stage, reason, .. } => {
                (format!("failed:{stage:?}:{reason:?}"), true)
            }
            ProviderOutput::Unclear {
                request,
                why,
                cut_in,
            } => (format!("unclear:{request}:{why}:{cut_in}"), false),
            ProviderOutput::NewsAnswered { request, key } => {
                (format!("news:{request}:{key}"), false)
            }
            ProviderOutput::WordsEnd { unfinished, .. } => {
                (format!("words_end:{unfinished:?}"), false)
            }
            ProviderOutput::AnswerReady { request, ready, .. } => {
                (format!("answer_ready:{request}:{ready}"), false)
            }
            ProviderOutput::OwnWordsSaid { request } => (format!("own_words:{request}"), false),
            ProviderOutput::StopAnswered { request } => (format!("stop:{request}"), false),
            ProviderOutput::StayedQuiet { request } => (format!("stayed_quiet:{request}"), false),
            ProviderOutput::MadeRunNow { skill, .. } => (format!("made_run:{skill}"), false),

            other => panic!("the second route never sends {other:?}"),
        };
        if labels.last() != Some(&label) || !label.starts_with("audio:") {
            labels.push(label);
        }
        if last {
            return labels;
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_slow_second_speech_piece_keeps_order_until_release_or_retirement() {
    for retire in [false, true] {
        let (mut release, held) = tokio::sync::oneshot::channel();
        let (ready, mut speech_ready) = mpsc::unbounded_channel();
        let script = Arc::new(Script {
            chats: Mutex::new(
                [vec![
                    text("Yes. Let me explain. Third piece."),
                    Ok(ChatEvent::Done),
                ]]
                .into(),
            ),
            speech_hold: Mutex::new(Some(("Let me explain. ", held))),
            speech_ready: Some(ready),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let mut engine = engine;
        engine.submit(written(1, "Explain in three pieces."));

        let mut events = Vec::new();
        // The first packet must be delivered without releasing the second.
        // This is the paused runtime's clock, not an acoustic latency limit.
        tokio::time::timeout(Duration::from_millis(50), async {
            loop {
                let event = engine.next().await;
                let waiting_for_second = matches!(
                    &event,
                    ProviderOutput::Transcript { request: Some(1), text, finished: false }
                        if text == "Let me explain. "
                );
                events.push(event);
                if waiting_for_second {
                    break;
                }
            }
        })
        .await
        .expect("the first piece is delivered while the second is held");
        let first_samples: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                ProviderOutput::Audio { samples, .. } => Some(samples.as_slice()),
                _ => None,
            })
            .flatten()
            .copied()
            .collect();
        assert_eq!(first_samples, vec![5; 1_500]);

        // The third packet really is ready; absence of output below is not
        // explained by another slow service or by serial speech requests.
        let mut ready = Vec::new();
        for _ in 0..2 {
            ready.push(
                tokio::time::timeout(Duration::from_millis(50), speech_ready.recv())
                    .await
                    .expect("the first and third pieces are ready")
                    .unwrap(),
            );
        }
        ready.sort();
        assert_eq!(ready, ["Third piece.", "Yes. "]);
        assert!(script.speech_hold.lock().unwrap().is_none());
        assert!(!release.is_closed());
        // Match the reported slow piece's scale without waiting in real
        // time. Neither later audio/text nor either completion may pass it.
        assert!(
            tokio::time::timeout(Duration::from_millis(2_970), engine.next())
                .await
                .is_err(),
            "a ready third piece and completion must wait for the second"
        );

        if retire {
            engine.retire_through(1);
            tokio::time::timeout(Duration::from_millis(50), release.closed())
                .await
                .expect("retirement drops the held speech stream");
            assert!(release.send(()).is_err());
            assert!(engine.try_output().is_none());
            assert!(matches!(
                speech_ready.try_recv(),
                Err(mpsc::error::TryRecvError::Empty)
            ));
            continue;
        }

        release.send(()).unwrap();
        loop {
            let event = tokio::time::timeout(Duration::from_millis(50), engine.next())
                .await
                .expect("release completes the second and third pieces");
            let complete = matches!(&event, ProviderOutput::TurnComplete { .. });
            events.push(event);
            if complete {
                break;
            }
        }
        assert_eq!(speech_ready.try_recv().unwrap(), "Let me explain. ");
        assert!(matches!(
            speech_ready.try_recv(),
            Err(mpsc::error::TryRecvError::Empty)
        ));

        let mut sequence = 0;
        let labels: Vec<_> = events
            .into_iter()
            .map(|event| match event {
                ProviderOutput::Started { request: 1, .. } => "started".to_owned(),
                ProviderOutput::Transcript {
                    request: Some(1),
                    text,
                    finished,
                } => {
                    format!("said:{finished}:{text}")
                }
                ProviderOutput::Audio {
                    request: 1,
                    sequence: actual,
                    samples,
                    source_frames,
                    source_offset,
                    ..
                } => {
                    sequence += 1;
                    assert_eq!(actual, sequence);
                    assert_eq!((source_frames, source_offset), (samples.len(), 0));
                    assert!(samples.iter().all(|sample| *sample == samples[0]));
                    format!("audio:{}:{}", samples[0], samples.len())
                }
                ProviderOutput::GenerationComplete { request: 1 } => "generated".into(),
                ProviderOutput::Stages { .. } => "stages".into(),
                ProviderOutput::TurnComplete {
                    request: 1,
                    idle: true,
                } => "complete".into(),
                other => panic!("unexpected output: {other:?}"),
            })
            .collect();
        assert_eq!(
            labels,
            [
                "started",
                "said:false:Yes. ",
                "audio:5:960",
                "audio:5:540",
                "said:false:Let me explain. ",
                "audio:16:960",
                "audio:16:540",
                "said:false:Third piece.",
                "audio:12:960",
                "audio:12:540",
                "said:true:",
                "generated",
                "stages",
                "complete",
            ]
        );
        assert!(engine.try_output().is_none());
    }
}

/// A line's turn ends as its words go out. The answer has a turn of its own,
/// and is said sentence by sentence in order.
#[tokio::test]
async fn a_line_is_heard_and_its_answer_said_sentence_by_sentence_in_order() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What time is it?".to_owned())].into()),
        chats: Mutex::new(
            [vec![
                text("It is "),
                text("noon. Enjoy "),
                text("lunch!"),
                Ok(ChatEvent::Done),
            ]]
            .into(),
        ),
        // The first sentence's speech comes after the second's: still first.
        slow: Some("It is noon. "),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    for sequence in 1..=3 {
        engine.submit(audio(1, sequence));
    }
    engine.submit(end(1));
    assert_eq!(
        turn(&mut engine).await,
        ["started:1", "heard:What time is it?", "complete"]
    );
    assert_eq!(
        script.samples_heard.load(Ordering::Relaxed),
        3 * pai_audio::CAPTURE_SAMPLES
    );
    assert!(script.talks.lock().unwrap().is_empty());
    engine.submit(talk(2));
    assert_eq!(
        turn(&mut engine).await,
        [
            "started:2".to_owned(),
            "said:It is noon. ".into(),
            "audio:12".into(),
            "said:Enjoy lunch!".into(),
            "audio:12".into(),
            "generated".into(),
            "complete".into(),
        ]
    );
    assert_eq!(*script.talks.lock().unwrap(), ["talk-2"]);
    assert!(script.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_written_turn_is_answered_without_listening() {
    let script = Arc::new(Script {
        chats: Mutex::new([vec![text("Here you are."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(written(4, "Say something."));
    assert_eq!(
        turn(&mut engine).await,
        [
            "started:4".to_owned(),
            "said:Here you are.".into(),
            "audio:13".into(),
            "generated".into(),
            "complete".into(),
        ]
    );
    assert_eq!(
        script.asked.lock().unwrap()[0][0],
        Message::user("Say something.")
    );
}

#[test]
fn only_words_that_ask_to_forget_let_a_forget_run() {
    for asks in [
        "Please forget my name.",
        "Forget it.",
        "Can you delete my face?",
        "Erase that.",
        "stop remembering that",
        "Quên tên tôi đi.",
        "Que\u{302}n tên tôi đi.",
        "Xóa nó.",
        "Scratch that.",
        "Get rid of that, please.",
        "Don't keep that.",
        "Take that off your list.",
    ] {
        assert!(crate::remember::asks_to_forget(asks), "{asks}");
    }
    for not in [
        "What's my name?",
        "Remember my face.",
        "I don't remember.",
        "Forgetful me.",
        "Rất vui được làm quen.",
        "Xoa đầu nó đi.",
        "I keep forgetting my keys.",
        "She forgets everything.",
        "",
    ] {
        assert!(!crate::remember::asks_to_forget(not), "{not}");
    }
}

/// Each judged turn's verdict, as the engine tells it (#1155).
type TurnsTold = Arc<Mutex<Vec<(u64, pai_msgs::TurnVerdict)>>>;

fn telling(engine: Engine) -> (Engine, TurnsTold) {
    let told: TurnsTold = Arc::default();
    let seen = told.clone();
    let engine = engine.telling_verdicts(Arc::new(move |request, verdict| {
        seen.lock().unwrap().push((request, verdict));
    }));
    (engine, told)
}

/// #7267: a turn whose chat failed says `error` with the fault's
/// category, never its text.
#[tokio::test(start_paused = true)]
async fn a_failed_turn_says_its_fault_as_an_error_code() {
    let script = Arc::new(Script {
        chats: Mutex::new([vec![Err(net::Error::Status(429))]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let decided = Arc::new(Mutex::new(Vec::new()));
    let kept = decided.clone();
    let mut engine = engine.telling_decisions(Arc::new(move |decision| {
        kept.lock().unwrap().push(decision);
    }));
    engine.submit(talk(1));
    turn(&mut engine).await;
    let decided = decided.lock().unwrap().clone();
    assert_eq!(decided.len(), 1, "{decided:?}");
    assert_eq!(decided[0].kind, pai_msgs::DecisionKind::Error);
    assert!(decided[0].check().is_ok(), "{decided:?}");
}

#[test]
fn first_piece_length_depends_on_the_voice() {
    assert_eq!(first_words_for(false), 4);
    assert_eq!(first_words_for(true), 6);
}

fn waiting(first_event_after: Option<Duration>, chats: Vec<Vec<net::Result<ChatEvent>>>) -> Engine {
    let hold = chats.iter().all(Vec::is_empty);
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What time is it?".to_owned())].into()),
        chats: Mutex::new(chats.into()),
        first_event_after,
        hold_chat: hold,
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    engine
}

/// `PAI_SECOND_EARLY_FINALIZE` (the first builder on #1722, 07:20): a
/// pause the coordinator tells asks the line's listener for its words so
/// far, once, and the line goes on; one told for another request asks
/// nothing; a line with no pause asks nothing.
#[tokio::test]
async fn a_pause_asks_the_lines_listener_for_its_words_so_far() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What time is it?".to_owned()), Ok("Hello.".to_owned())].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(paused(2));
    engine.submit(paused(1));
    engine.submit(audio(1, 2));
    engine.submit(end(1));
    turn(&mut engine).await;
    assert_eq!(script.flushed.load(Ordering::Relaxed), 1);
    assert_eq!(
        script.samples_heard.load(Ordering::Relaxed),
        2 * pai_audio::CAPTURE_SAMPLES,
        "the sound after the pause still went"
    );
    spoken_turn_as(&mut engine, 3);
    turn(&mut engine).await;
    assert_eq!(
        script.flushed.load(Ordering::Relaxed),
        1,
        "no pause, no ask"
    );
}

fn spoken_turn_as(engine: &mut Engine, request: u64) {
    engine.submit(start(request));
    engine.submit(audio(request, 1));
    engine.submit(end(request));
}

fn spoken_turn(engine: &mut Engine) {
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
}

/// A Start begun over the lamp's sound, as the coordinator tells one.
fn start_over(request: u64) -> ProviderInput {
    match start(request) {
        ProviderInput::Start {
            request,
            session,
            privacy_generation,
            continues,
            continues_cut_off,
            over_the_lamp,
            after_stop,
            follows_on,
            heard_of_cut,
            ..
        } => ProviderInput::Start {
            request,
            session,
            privacy_generation,
            continues,
            continues_cut_off,
            over_the_lamp,
            after_stop,
            follows_on,
            over_the_lamps_voice: true,
            heard_of_cut,
            soft_lead_us: 0,
        },
        _ => unreachable!(),
    }
}

/// `PAI_FIRST_SECONDS_QUIET` (lamp-c0a4's run 1 on #3864): every line the
/// listener opened is told as it ends, with when it was said, whatever its
/// words: a line of no words, the lamp's hum heard back, included.
#[tokio::test(start_paused = true)]
async fn every_line_heard_is_told_as_it_ends_words_or_none() {
    let told = Arc::new(Mutex::new(Vec::new()));
    let kept = told.clone();
    let mut engine = waiting(None, vec![vec![], vec![]]).telling_lines_heard(Arc::new(
        move |request, window| kept.lock().unwrap().push((request, window)),
    ));
    engine.submit(start(1));
    assert!(told.lock().unwrap().is_empty(), "not before its end");
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    spoken_turn_as(&mut engine, 2);
    assert_eq!(*told.lock().unwrap(), [(1, (1, 1)), (2, (1, 1))]);
}

fn written_turn(request: u64, words: &str) -> ProviderInput {
    written(request, words)
}

/// The first builder, 19 Oct: an A/B is scored on each request's first
/// answer audio, never its wait cue. Every request sends its times before
/// its end: one that waited with a sound has its words, its cue, its chat's
/// first event and its answer's first audio; one whose chat never began
/// has its words and its cue and nothing after; a written one no words.
#[tokio::test(start_paused = true)]
async fn each_request_sends_its_times_before_its_end() {
    async fn times_of(engine: &mut Engine) -> (Option<[bool; 4]>, bool) {
        let mut times = None;
        loop {
            match tokio::time::timeout(Duration::from_secs(30), engine.next())
                .await
                .expect("the turn ends")
            {
                ProviderOutput::Stages {
                    words_ms,
                    cue_ms,
                    chat_ms,
                    audio_ms,
                    ..
                } => {
                    times = Some([
                        words_ms.is_some(),
                        cue_ms.is_some(),
                        chat_ms.is_some(),
                        audio_ms.is_some(),
                    ])
                }
                ProviderOutput::TurnComplete { .. } | ProviderOutput::TurnFailed { .. } => {
                    return (times, true);
                }
                _ => {}
            }
        }
    }
    let answer = || vec![vec![text("It is noon."), Ok(ChatEvent::Done)]];
    let mut line = waiting(None, Vec::new());
    spoken_turn(&mut line);
    assert_eq!(
        times_of(&mut line).await,
        (Some([true, false, false, false]), true)
    );
    let mut slow = waiting(Some(Duration::from_millis(2_000)), answer());
    slow.submit(talk(1));
    assert_eq!(
        times_of(&mut slow).await,
        (Some([false, false, true, true]), true)
    );
    let mut written = waiting(Some(Duration::from_millis(100)), answer());
    written.submit(written_turn(2, "What time is it?"));
    assert_eq!(
        times_of(&mut written).await,
        (Some([false, false, true, true]), true)
    );
}

/// #8615 item 3: each spoken piece is journalled with its audio's length
/// once all of it went to the speaker, so a row can tell the reply's gaps
/// from its pieces.
#[test]
fn a_spoken_piece_is_journalled_with_its_audio_length() {
    assert_eq!(
        piece_audio_line(7, 2, 36_000),
        "pai-voice second: request 7 piece 2 handed to the speaker: 1500 ms of audio"
    );
}

#[tokio::test]
async fn nothing_heard_is_a_quiet_complete_turn() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new())].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(end(1));
    assert_eq!(turn(&mut engine).await, ["started:1", "heard:", "complete"]);
    assert!(script.asked.lock().unwrap().is_empty());
}

/// A routine's optional exact speech is a Say written turn. The second
/// route sends its instruction to chat and its answer to speech; it never
/// opens STT.
#[tokio::test]
async fn bedtime_words_use_the_second_routes_written_path() {
    for words in ["Good evening.", "Good morning."] {
        let script = Arc::new(Script {
            chats: Mutex::new([vec![text(words), Ok(ChatEvent::Done)]].into()),
            // A written turn must never ask this empty STT script.
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        let request = crate::say::parse(
            &json!({
                "skill": "bedtime-morning",
                "text": words,
                "priority": 8,
                "expires_in_ms": 3_600_000,
            })
            .to_string(),
        )
        .expect("the routine's exact-word Say request");
        let instruction = request.words.turn().expect("a written turn");
        assert_eq!(instruction, format!("{} {words}", crate::say::AS_WRITTEN));
        engine.submit(written(1, &instruction));
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(3), turn(&mut engine))
                .await
                .expect("the routine's written turn completes"),
            [
                "started:1".to_owned(),
                format!("said:{words}"),
                format!("audio:{}", words.len()),
                "generated".into(),
                "complete".into(),
            ],
            "words={words}"
        );
        assert_eq!(
            script.asked.lock().unwrap()[0].last(),
            Some(&Message::user(&instruction))
        );
        assert_eq!(script.samples_heard.load(Ordering::Relaxed), 0);
        assert_eq!(script.listened.load(Ordering::Relaxed), 0);
    }
}

#[tokio::test]
async fn a_turn_spoken_over_stops_its_speech_and_sends_nothing_more() {
    let script = Arc::new(Script {
        chats: Mutex::new([vec![text("Long story. ")]].into()),
        hold_chat: true,
        endless: Some("Long story."),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(written(1, "Tell me a story."));
    loop {
        if let ProviderOutput::Audio { request: 1, .. } = engine.next().await {
            break;
        }
    }
    engine.retire_through(1);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(engine.try_output().is_none());
    // The speech download was dropped; the mind's answer is read on, kept for
    // a line that turns out to have no words ([`kept_round`]).
    assert_eq!(Arc::strong_count(&script.token), 2);
}

#[tokio::test]
async fn each_failing_service_fails_the_turn_at_its_stage() {
    // Speech-to-text cannot be opened while the person is talking.
    let script = Arc::new(Script {
        listen_error: Some(net::Error::Transport("speech-to-text connect")),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    assert_eq!(
        turn(&mut engine).await,
        ["started:1", "failed:InputOpen:Transport"]
    );

    // No final transcript after the end.
    let script = Arc::new(Script {
        heard: Mutex::new([Err(net::Error::Timeout("speech-to-text final transcript"))].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script);
    engine.submit(start(1));
    engine.submit(end(1));
    assert_eq!(
        turn(&mut engine).await,
        ["started:1", "failed:AwaitingResponse:ResponseTimeout"]
    );

    // The mind refuses.
    let script = Arc::new(Script {
        chats: Mutex::new([vec![Err(net::Error::Status(429))]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script);
    engine.submit(written(1, "Hello?"));
    assert_eq!(
        turn(&mut engine).await,
        ["started:1", "failed:AwaitingResponse:RateLimited"]
    );

    // Speech fails, none of the answer heard.
    let script = Arc::new(Script {
        chats: Mutex::new([vec![text("This will FAIL."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script);
    engine.submit(written(1, "Hello?"));
    assert_eq!(
        turn(&mut engine).await,
        [
            "started:1".to_owned(),
            "said:This will FAIL.".into(),
            "failed:AwaitingResponse:ServerUnavailable".into(),
        ]
    );
}

/// Wherever speech to text fails on a line, its words are told as not known
/// (contract 0.165), before they are told as none: as its stream opens, while
/// the person still talks, and at its end. A line with no word in it isn't.
#[tokio::test]
async fn a_line_says_its_words_are_not_known_wherever_speech_to_text_failed() {
    let lost = || net::Error::Transport("speech-to-text stream");
    let not_opened = Script {
        listen_error: Some(lost()),
        ..Script::default()
    };
    let broken = Script {
        heard: Mutex::new([Ok("never heard whole".to_owned())].into()),
        drops_after: Mutex::new([Some(pai_audio::CAPTURE_SAMPLES)].into()),
        ..Script::default()
    };
    let no_answer = Script {
        heard: Mutex::new([Err(lost())].into()),
        ..Script::default()
    };
    let no_word = Script {
        heard: Mutex::new([Ok(String::new())].into()),
        ..Script::default()
    };
    for (request, script, unknown) in [
        (9_171, not_opened, true),
        (9_172, broken, true),
        (9_173, no_answer, true),
        (9_174, no_word, false),
    ] {
        let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
        let (engine, _) = scripted(Arc::new(script));
        let mut engine = engine.telling_every_line(Arc::new(move |request, words| {
            let unknown = crate::hearing::take_unknown(request);
            let _ = tell.send((request, words.to_owned(), unknown));
        }));
        engine.submit(start(request));
        for sequence in 1..=3 {
            engine.submit(audio(request, sequence));
        }
        engine.submit(end(request));
        let line = async {
            loop {
                tokio::select! {
                    line = told.recv() => break line,
                    _ = engine.next() => {}
                }
            }
        };
        let line = tokio::time::timeout(Duration::from_secs(2), line)
            .await
            .expect("each line's words are told");
        assert_eq!(line, Some((request, String::new(), unknown)));
    }
}

/// How a person's line ends when the mind's answer to it is `error`.
pub(crate) async fn failed_by_the_mind(error: net::Error) -> (FailedStage, Fault) {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What time is it?".to_owned())].into()),
        chats: Mutex::new([vec![Err(error)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    loop {
        match tokio::time::timeout(Duration::from_secs(10), engine.next())
            .await
            .expect("the turn ends")
        {
            ProviderOutput::TurnFailed { stage, reason, .. } => return (stage, reason),
            ProviderOutput::TurnComplete { .. } => panic!("the line ended as answered"),
            _ => {}
        }
    }
}

/// #1844's D: speech to text's stream lost mid-line fails that turn where
/// it was (`InputOpen`, `Transport`, which #1942's link check takes up), and
/// the next line opens a stream of its own and is answered: nothing of the
/// lost one is kept.
#[tokio::test]
async fn a_speech_to_text_stream_lost_mid_line_fails_that_turn_and_the_next_is_heard() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("never heard whole".to_owned()),
                Ok("What time is it?".to_owned()),
            ]
            .into(),
        ),
        drops_after: Mutex::new([Some(pai_audio::CAPTURE_SAMPLES), None].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(audio(1, 2));
    engine.submit(audio(1, 3));
    assert_eq!(
        turn(&mut engine).await,
        ["started:1", "failed:InputOpen:Transport"]
    );
    engine.submit(start(2));
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    let next = turn(&mut engine).await;
    assert!(
        next.contains(&"heard:What time is it?".to_owned()),
        "{next:?}"
    );
    assert!(
        !next.iter().any(|label| label.starts_with("failed")),
        "{next:?}"
    );
}

/// #2882 (reviewer-two's P2 on #2919): every turn the engine begins,
/// spoken or written, settles the relay's routes once, as it begins; a
/// retired request's settles none.
#[tokio::test]
async fn every_turn_begun_settles_the_routes_once() {
    let script = Arc::new(Script::default());
    let (mut engine, _) = scripted(script.clone());
    let begun = || script.turns_begun.load(Ordering::Relaxed);
    engine.submit(start(1));
    assert_eq!(begun(), 1);
    engine.submit(written(2, "Hello"));
    assert_eq!(begun(), 2);
    engine.retire_through(5);
    engine.submit(start(4));
    engine.submit(written(5, "Hello"));
    assert_eq!(begun(), 2);
}

/// #9373 (`PAI_LAMP_LINES_OWNER`): a skill's say, a nudge and task news
/// are admitted in the owner's scope, sticky (no forget or yes runs
/// on it), with an owner; with none, or the camera closed to memory, or the
/// switch off, the room's as before. A line going on from a person's (the
/// ask again) stays the room's.
#[tokio::test]
async fn the_lamps_own_lines_are_admitted_in_the_owners_scope() {
    use crate::memory_scope::FaceCache;
    let engine_with = |camera: bool| {
        let (engine, _) = scripted(Arc::new(Script::default()));
        let mut engine = engine.with_memory_scope(
            pai_turn_owner::BootId::new([9; 16]).unwrap(),
            Arc::new(FaceCache::default()),
        );
        engine.memory_camera(camera, 1);
        engine
    };
    let kinds = || {
        [
            written(1, "(A skill says: the plants on the desk need water.)"),
            written(2, "(Sip of water: suggest a glass of water.)"),
            written(
                3,
                "(Your agent finished the task: the report is in your folder.)",
            ),
        ]
    };
    let admitted = |engine: &Engine| {
        let lease = engine.memory_lease().unwrap();
        let scope = lease.scope().unwrap();
        (scope.person().map(str::to_owned), scope.sticky())
    };
    // The desk held (`PAI_DESK_OWNER_HOLD`), nobody at it.
    let _desk = crate::lamp_lines_owner::desk_held_for_test();
    crate::lamp_lines_owner::set_on_for_test(true);
    crate::known_faces::owner_for_test(Some(Some("Ann".into())));
    let owner = crate::known_faces::owner_snapshot()
        .and_then(|owner| owner.person)
        .unwrap();
    let mut engine = engine_with(true);
    for input in kinds() {
        engine.submit(input);
        assert_eq!(admitted(&engine), (Some(owner.clone()), true));
    }
    engine.submit(written(5, crate::speak_up::ASK_AGAIN_NOTE));
    assert_eq!(admitted(&engine), (None, false), "the ask again");
    // The camera closed to memory: the room's.
    let mut engine = engine_with(false);
    for input in kinds() {
        engine.submit(input);
        assert_eq!(admitted(&engine), (None, false));
    }
    // No owner: the room's, as today.
    crate::known_faces::owner_for_test(Some(None));
    let mut engine = engine_with(true);
    for input in kinds() {
        engine.submit(input);
        assert_eq!(admitted(&engine), (None, false));
    }
    // Off: the room's, owner or not.
    crate::lamp_lines_owner::set_on_for_test(false);
    crate::known_faces::owner_for_test(Some(Some("Ann".into())));
    let mut engine = engine_with(true);
    for input in kinds() {
        engine.submit(input);
        assert_eq!(admitted(&engine), (None, false));
    }
    crate::known_faces::owner_for_test(None);
    crate::at_desk::set_on_for_test(false);
}

/// A spoken turn whose end is marked as a short sound let through, heard as
/// `heard`, with sounds `checked` or not: its outputs, and how many times
/// the chat was asked.
async fn sound_turn(checked: bool, marked: bool, heard: &str) -> (Vec<String>, usize) {
    sound_turn_asked(checked, marked, heard, None).await
}

/// [`sound_turn`], the engine told whether the lamp has just asked
/// something (`answering_the_lamp`), if it is.
async fn sound_turn_asked(
    checked: bool,
    marked: bool,
    heard: &str,
    asked: Option<bool>,
) -> (Vec<String>, usize) {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(heard.to_owned())].into()),
        chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine.checking_sounds(checked);
    if let Some(asked) = asked {
        engine = engine.answering_the_lamp(Arc::new(move |request| {
            assert_eq!(request, 1);
            asked
        }));
    }
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(ProviderInput::End {
        request: 1,
        privacy_generation: 1,
        sound: marked,
        cut_in: false,
    });
    let labels = turn(&mut engine).await;
    let asked = script.asked.lock().unwrap().len();
    (labels, asked)
}

/// #800 on this route (the reviewer on #818, 20:11): with sounds checked, a
/// short sound heard as "¿Qué?" ends quietly after its words and the chat
/// is never asked; heard as "Yes." it is answered; and with sounds not
/// checked, or an end not marked as a sound, "¿Qué?" is answered as before.
#[tokio::test]
async fn a_short_sound_not_heard_as_a_short_word_is_held_when_sounds_are_checked() {
    let (held, asked) = sound_turn(true, true, "¿Qué?").await;
    assert_eq!(held, ["started:1", "heard:¿Qué?", "complete"]);
    assert_eq!(asked, 0);
    for (checked, marked, heard) in [
        (true, true, "Yes."),
        (false, true, "¿Qué?"),
        (true, false, "¿Qué?"),
    ] {
        let (labels, asked) = sound_turn(checked, marked, heard).await;
        assert!(
            labels.iter().any(|label| label.starts_with("audio:")),
            "{checked} {marked} {heard}: {labels:?}"
        );
        assert_eq!(asked, 1, "{checked} {marked} {heard}");
    }
}

/// #7834: on lamp-9adf on 19 Nov "Lamp, put it back." ended as a short
/// sound and was held 2 times in 5, `PAI_ENDPOINT_PAUSE_JOIN` being off
/// there. A line begun with the lamp's name set off is never held as a
/// short sound, with any switch; one without the name still is.
#[tokio::test]
async fn a_short_sound_begun_with_the_lamps_name_is_answered_when_sounds_are_checked() {
    for named in ["Lamp, put it back.", "Lamp, stop.", "Lamp, lights off."] {
        let (labels, asked) = sound_turn(true, true, named).await;
        assert!(
            labels.iter().any(|label| label.starts_with("audio:")),
            "{named}: {labels:?}"
        );
        assert_eq!(asked, 1, "{named}");
    }
    let (held, asked) = sound_turn(true, true, "Put it back.").await;
    assert_eq!(held, ["started:1", "heard:Put it back.", "complete"]);
    assert_eq!(asked, 0);
}

/// #5553: on lamp-9adf on 6 Nov, with nobody in view, "Send." after a
/// read-back was held as a short sound, and "Cancel." on 10 Nov (#5958).
/// While a write waits, any answer is the model's to judge (the owner, 10
/// Nov: no word lists): asked, never said by the lamp itself; with none
/// waiting it is held.
#[tokio::test]
async fn a_checked_sound_is_answered_while_a_waiting_write_asks_for_an_answer() {
    let waiting = || crate::services::Pending {
        began_clear: true,
        service: "gmail".to_owned(),
        ..crate::services::Pending::new("id", 8, std::time::Instant::now(), "Send a mail.", "ann")
    };
    for heard in ["Send.", "Cancel.", "Yes, send it."] {
        crate::services::pending_for_test(Some(waiting()));
        let (labels, asked) = sound_turn(true, true, heard).await;
        assert!(
            labels.iter().any(|label| label.starts_with("audio:")),
            "{heard}: {labels:?}"
        );
        assert!(!labels.contains(&"own_words:1".to_owned()), "{labels:?}");
        assert_eq!(asked, 1, "{heard}");
    }
    crate::services::pending_for_test(None);
    assert_eq!(sound_turn(true, true, "Send.").await.1, 0);
}

/// #7698 (lamp-06c1, 18 Nov): a short sound with a word in it, not heard as
/// a short word, said while the lamp waits for a yes or no of its own
/// asking (`a_yes_held`; here a task read back), is the person's reply and
/// is judged as a line, whatever its words. With nothing waiting it is
/// held as before.
#[tokio::test]
async fn a_short_sound_while_the_lamp_waits_for_a_yes_is_judged_as_a_line() {
    let reply = "Yes, and Ada too";
    crate::agent_tasks::awaits_yes_here(Some(std::time::Instant::now()));
    let (labels, asked) = sound_turn(true, true, reply).await;
    crate::agent_tasks::awaits_yes_here(None);
    assert!(
        labels.iter().any(|label| label.starts_with("audio:")),
        "a yes waits: {labels:?}"
    );
    assert_eq!(asked, 1);
    assert_eq!(sound_turn(true, true, reply).await.1, 0, "nothing waits");
}

/// #5962: on lamp-3e83 on 10 Nov "ok, go ahead" after a read-back got "go
/// ahead with what?". The owner, 10 Nov: a natural agreement sends. The
/// lamp says no line of its own for it ("Say 'send it'" is gone): the chat
/// is asked, told the waiting write, and its `service_write` sends it; a
/// bare "Yes." is no short sound while a write waits.
#[tokio::test]
async fn a_go_ahead_after_a_read_back_goes_to_the_chat_with_no_nudge() {
    let now = std::time::Instant::now();
    let mut kept = crate::services::Pending {
        began_clear: true,
        service: "gmail".to_owned(),
        ..crate::services::Pending::new("id", 8, now, "Send a mail.", "ann")
    };
    kept.spoken = "Send a mail. Shall I send it?".to_owned();
    kept.spoken_from = Some(now - std::time::Duration::from_secs(4));
    kept.spoken_at = Some(now - std::time::Duration::from_secs(3));
    for (marked, heard) in [(false, "Ok, go ahead."), (true, "Yes.")] {
        crate::services::pending_for_test(Some(kept.clone()));
        let (labels, asked) = sound_turn(true, marked, heard).await;
        assert_eq!(asked, 1, "{heard}: {labels:?}");
        assert!(!labels.contains(&"own_words:1".to_owned()), "{labels:?}");
        assert!(
            crate::services::waiting_note(9, Some("ann"), now).is_some(),
            "{heard}: still waits for the chat's send"
        );
    }
    crate::services::pending_for_test(None);
}

/// The Live route's case of 17 October on this route: "Yes. Please start
/// it." to the lamp's "Shall I start it?" ended after "Yes." as a short
/// sound heard as "bien". Checked, with the lamp having just asked, it is
/// answered; not having asked, or with no word heard, it is held as before.
#[tokio::test]
async fn a_checked_sound_with_a_word_right_after_the_lamps_question_is_answered() {
    let (labels, asked) = sound_turn_asked(true, true, "bien", Some(true)).await;
    assert!(
        labels.iter().any(|label| label.starts_with("audio:")),
        "{labels:?}"
    );
    assert_eq!(asked, 1);
    for (heard, lamp_asked) in [("bien", Some(false)), ("bien", None), ("¿?", Some(true))] {
        let (labels, asked) = sound_turn_asked(true, true, heard, lamp_asked).await;
        assert_eq!(
            labels,
            ["started:1", &format!("heard:{heard}"), "complete"],
            "{heard} {lamp_asked:?}"
        );
        assert_eq!(asked, 0, "{heard} {lamp_asked:?}");
    }
}

/// #7346: the usage-limit line is said in each of the owner's languages,
/// as the other down lines are.
#[test]
fn the_usage_limit_line_has_each_language() {
    use crate::language::{Language, fixed_in};
    for language in [
        Language::Vietnamese,
        Language::Japanese,
        Language::Chinese,
        Language::Korean,
        Language::French,
        Language::Danish,
        Language::Spanish,
    ] {
        assert_ne!(
            fixed_in(Some(language), DOWN_LINE_LIMIT),
            DOWN_LINE_LIMIT,
            "{language:?}"
        );
    }
}

/// Reviewer-three's P2 on #4723: a down line longer than the old 4 s bound
/// is kept whole, so it is never cut before "ask me again". The Japanese
/// line is about 6 s (5.97 s in the macOS voice); lamp-c0a4 logged the
/// English at 4000 ms on 30 Oct, the old bound exactly. A voice that never
/// ends is still stopped at the bound.
#[tokio::test(start_paused = true)]
async fn a_down_line_of_six_seconds_is_kept_whole() {
    use crate::language::{Language, fixed_in};
    let line = fixed_in(Some(Language::Japanese), DOWN_LINE);
    let samples = 6 * 24_000;
    assert!(samples > 4 * 24_000);
    let lasting: Arc<dyn Services> = Arc::new(Script {
        lasting: Some((line, samples)),
        ..Script::default()
    });
    assert_eq!(render_line(&lasting, line).await.len(), samples);
    let endless: Arc<dyn Services> = Arc::new(Script {
        endless: Some(line),
        ..Script::default()
    });
    assert_eq!(
        render_line(&endless, line).await.len(),
        DOWN_LINE_MOST_SAMPLES
    );
}

/// #1712, the first builder at 19:21: the engine tells when the lamp's
/// words sent will have been played, each packet after the one before, so
/// a conversation goes on from their end, not from when the answer began.
#[tokio::test]
async fn the_end_of_the_lamps_words_is_told_as_they_are_sent() {
    let script = Arc::new(Script {
        chats: Mutex::new([vec![text("Noon. It is sunny."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let said: Arc<Mutex<Vec<u64>>> = Arc::default();
    let seen = said.clone();
    let mut engine = engine.telling_what_it_did(Arc::new(move |did| {
        if let Did::Said(_, until_us) = did {
            seen.lock().unwrap().push(until_us);
        }
    }));
    let before = pai_ipc::monotonic_us();
    engine.submit(talk(1));
    assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
    let after = pai_ipc::monotonic_us();
    let said = said.lock().unwrap().clone();
    // Each of the script's packets is 1,500 samples: 62.5 ms at 24 kHz,
    // played after the one before, though all are sent at once.
    assert!(!said.is_empty());
    for pair in said.windows(2) {
        assert!(pair[1] >= pair[0] + 62_500, "{said:?}");
    }
    let last = *said.last().unwrap();
    assert!(last >= before + 62_500 * said.len() as u64, "{said:?}");
    assert!(last <= after + 62_500 * said.len() as u64, "{said:?}");
}

/// #1712: the voice is asked to make ready as each spoken line begins, while
/// the person speaks, not when the answer's first sentence is cut.
#[tokio::test]
async fn the_voice_makes_ready_as_a_line_begins() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What time is it?".to_owned())].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    tokio::task::yield_now().await;
    assert_eq!(script.warmed.load(Ordering::Relaxed), 1);
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
    assert_eq!(script.warmed.load(Ordering::Relaxed), 1);
}

/// #3754: the voice is asked to make ready as the route starts, before any
/// line or written turn, so the first turn after a start (an onboarding
/// invitation 3 s after the second route started over, on lamp-29e7) does
/// not open the chat's connection inside its first round's bound.
#[tokio::test]
async fn the_voice_makes_ready_as_the_route_starts() {
    let script = Arc::new(Script::default());
    let (engine, _) = scripted(script.clone());
    assert_eq!(script.warmed.load(Ordering::Relaxed), 0);
    engine.warm_ahead();
    tokio::task::yield_now().await;
    assert_eq!(script.warmed.load(Ordering::Relaxed), 1);
}

/// #1712: with the first words cut, the answer's first piece is said once
/// that many words have come, before its sentence ends; the rest of the
/// sentence follows. Without it, the whole sentence.
#[tokio::test]
async fn the_first_words_are_said_before_the_first_sentence_ends() {
    let pieces = || {
        vec![
            text("It is warm "),
            text("and sunny in "),
            text("Hanoi today."),
            Ok(ChatEvent::Done),
        ]
    };
    let script = Arc::new(Script {
        chats: Mutex::new([pieces(), pieces()].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine.cutting_first_words(4);
    engine.submit(talk(1));
    let said: Vec<String> = turn(&mut engine)
        .await
        .into_iter()
        .filter(|label| label.starts_with("said:"))
        .collect();
    assert_eq!(said, ["said:It is warm and ", "said:sunny in Hanoi today."]);
    let (mut whole, _) = scripted(script);
    whole.submit(talk(2));
    let said: Vec<String> = turn(&mut whole)
        .await
        .into_iter()
        .filter(|label| label.starts_with("said:"))
        .collect();
    assert_eq!(said, ["said:It is warm and sunny in Hanoi today."]);
}

/// lamp-52e6, 10 Nov, S3 (#5907): the photo's ask, a written turn the
/// model wrote from the thread, came out as "I didn't catch that. Try once
/// more when I stop talking.", naming neither the person nor the photo. The
/// ask is the lamp's own line: said in its words, the chat never asked,
/// however ready the model is with a line from before.
#[tokio::test(start_paused = true)]
async fn the_photo_ask_is_said_in_its_words_never_a_line_the_model_has_ready() {
    let script = Arc::new(Script {
        chats: Mutex::new(
            [vec![
                text("I didn't catch that. Try once more when I stop talking."),
                Ok(ChatEvent::Done),
            ]]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(written(1, &crate::photo_faces::turn("Walter", None)));
    let labels = turn_within(&mut engine, Duration::from_secs(10)).await;
    assert_eq!(
        said_in(&labels),
        ["Someone added your face from a photo, as Walter. Shall I remember you?"],
        "{labels:?}"
    );
    assert!(labels.contains(&"own_words:1".to_owned()), "{labels:?}");
    assert!(script.asked.lock().unwrap().is_empty());
}

/// The words a turn's labels say.
fn said_in(labels: &[String]) -> Vec<&str> {
    labels
        .iter()
        .filter_map(|label| label.strip_prefix("said:"))
        .collect()
}

#[tokio::test]
async fn dropping_engine_revokes_memory_scope_even_when_task_holds_a_lease() {
    let (engine, _) = scripted(Arc::new(Script::default()));
    let mut engine = engine.with_memory_scope(
        pai_turn_owner::BootId::new([10; 16]).unwrap(),
        Arc::default(),
    );
    engine.submit(start(1));
    let lease = engine
        .turn
        .as_ref()
        .unwrap()
        .memory_scope
        .as_ref()
        .unwrap()
        .lease();
    assert_eq!(lease.scope().unwrap().person(), None);
    drop(engine);
    assert!(!lease.is_current());
}

/// A frame of the line's sound read at `at_us`.
fn audio_at(request: u64, sequence: u64, at_us: u64) -> ProviderInput {
    ProviderInput::Audio {
        request,
        privacy_generation: 1,
        sequence,
        read_completed_at_us: at_us,
        samples: vec![0; pai_audio::CAPTURE_SAMPLES],
    }
}

/// #1712, the first builder at 18:56: only a piece that came back with no
/// words carries its sound, and at most its last 1.5 s. A piece whose words
/// came back, even held, carries nothing; a long wordless piece carries its
/// last 1.5 s alone.
#[tokio::test]
async fn only_a_wordless_piece_carries_and_only_its_last_moments() {
    let frame = pai_audio::CAPTURE_SAMPLES;
    let run = |first: &'static str, frames: u64| async move {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(first.to_owned()), Ok("what's the weather?".to_owned())].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine.submit(start(1));
        for sequence in 1..=frames {
            engine.submit(audio_at(1, sequence, 1_000));
        }
        engine.submit(end(1));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        engine.submit(start(2));
        engine.submit(audio_at(2, 1, 9_000));
        engine.submit(end(2));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        script.samples_heard.load(Ordering::Relaxed) - frames as usize * frame
    };
    // The second line's own stream: with a wordless first piece, its sound
    // first, then its own frame.
    assert_eq!(run("", 1).await, 2 * frame, "a wordless piece carries");
    assert_eq!(
        run("Okay yeah sure.", 1).await,
        frame,
        "words came back: nothing carried"
    );
    let long = 200; // 2 s of sound
    assert_eq!(
        run("", long).await,
        KEPT_SAMPLES + frame,
        "its last 1.5 s, then its own"
    );
}

thread_local! {
    /// `PAI_CARRY_UNANSWERED_SOUND` for a test on this thread.
    pub(super) static LONG_FOR_TEST: std::cell::Cell<Option<bool>> =
        const { std::cell::Cell::new(None) };
}

/// #7939 (lamp-9adf, 19 Nov): a line cut in three pieces none of which came
/// back with words loses its opening when each piece goes on with only the
/// last 1.5 s. With `PAI_CARRY_UNANSWERED_SOUND` the chain keeps up to 6 s
/// of it; off, as before. A piece whose words came back carries nothing
/// either way, so a heard line costs the same.
#[tokio::test]
async fn a_chain_of_wordless_pieces_keeps_its_opening_only_with_the_switch() {
    let frame = pai_audio::CAPTURE_SAMPLES;
    // Two wordless pieces of 4 s, then a line with words, with the
    // words of the second back or not.
    let run = |long: bool, second: &'static str| async move {
        LONG_FOR_TEST.with(|test| test.set(Some(long)));
        let pieces = 400u64;
        let script = Arc::new(Script {
            heard: Mutex::new(
                [
                    Ok(String::new()),
                    Ok(second.to_owned()),
                    Ok("what's the weather?".to_owned()),
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        for request in 1..=2u64 {
            engine.submit(start(request));
            for sequence in 1..=pieces {
                engine.submit(audio_at(request, sequence, 1_000));
            }
            engine.submit(end(request));
            assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        }
        engine.submit(start(3));
        engine.submit(audio_at(3, 1, 9_000));
        engine.submit(end(3));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        let heard = script.samples_heard.load(Ordering::Relaxed);
        LONG_FOR_TEST.with(|test| test.set(None));
        // What the third line was sent besides its own frame: all heard,
        // less the two pieces' own sound, the first's carried into the
        // second and the second's own frames.
        let own = 2 * pieces as usize * frame;
        let first_carried = most_kept(long).min(pieces as usize * frame);
        heard - own - first_carried - frame
    };
    // Both pieces wordless: the second piece carries the first's tail then
    // its own, to the cap; the third line is sent that.
    assert_eq!(run(false, "").await, KEPT_SAMPLES, "off: the last 1.5 s");
    assert_eq!(
        run(true, "").await,
        KEPT_SAMPLES_LONG,
        "on: up to 6 s, the opening kept"
    );
    // The second piece's words came back: nothing is carried into the third.
    assert_eq!(run(true, "Okay yeah sure.").await, 0, "words back: nothing");
    assert_eq!(KEPT_SAMPLES_LONG, 6 * 16_000);
    assert!(!matches!(most_kept(false), KEPT_SAMPLES_LONG));
}

/// The sound kept across pieces is bounded: whatever is added, at most the
/// cap, the oldest dropped.
#[test]
fn the_kept_sound_is_bounded_and_keeps_the_newest() {
    let mut kept = VecDeque::new();
    for round in 0..50i16 {
        keep_sound(&mut kept, &vec![round; 16_000], KEPT_SAMPLES_LONG);
        assert!(kept.len() <= KEPT_SAMPLES_LONG);
    }
    assert_eq!(kept.len(), KEPT_SAMPLES_LONG);
    assert_eq!(*kept.back().unwrap(), 49);
    assert_eq!(*kept.front().unwrap(), 44);
    assert_eq!(most_kept(false), KEPT_SAMPLES);
    assert_eq!(most_kept(true), KEPT_SAMPLES_LONG);
}

/// #1712, the first builder at 19:21: a wordless piece whose name pai-name
/// heard gives the next line its time, so the name counts, but not its
/// sound, which held the words back about 2 s. Without the name heard, the
/// sound goes again for speech to text to find it.
#[tokio::test]
async fn a_wordless_piece_with_the_name_heard_lends_its_time_not_its_sound() {
    let frame = pai_audio::CAPTURE_SAMPLES;
    let run = |name_heard: bool| async move {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(String::new()), Ok("what's the weather?".to_owned())].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let asked_from: Arc<Mutex<Vec<u64>>> = Arc::default();
        let asked = asked_from.clone();
        let mut engine = engine.knowing_the_name_heard(Arc::new(move |from_us| {
            asked.lock().unwrap().push(from_us);
            name_heard
        }));
        engine.submit(start(1));
        engine.submit(audio_at(1, 1, 1_000));
        engine.submit(end(1));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        engine.submit(start(2));
        engine.submit(audio_at(2, 1, 9_000));
        engine.submit(end(2));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        let asked = asked_from.lock().unwrap().clone();
        (script.samples_heard.load(Ordering::Relaxed), asked)
    };
    assert_eq!(
        run(true).await,
        (2 * frame, vec![1_000]),
        "the name heard: not its sound"
    );
    assert_eq!(
        run(false).await,
        (3 * frame, vec![1_000]),
        "no name heard: its sound goes again"
    );
}

/// A test lamp, 21 Dec, requests 143 and 144: "Hey Lamp, what time is it?"
/// cut at a short pause, the next line begun before the first's words were
/// back. The name heard in the first calls the second, dated from it, and its
/// sound still goes first: it has more in it than the name.
#[tokio::test]
async fn a_name_heard_in_a_piece_whose_words_are_not_back_lends_its_time_and_its_sound() {
    let run = |name_heard: bool| async move {
        let script = Arc::new(Script {
            heard: Mutex::new(
                [
                    Ok("What time is it?".to_owned()),
                    Ok("What time is it?".to_owned()),
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let mut engine = engine
            .taking_simple_calls()
            .knowing_the_name_heard(Arc::new(move |_| name_heard));
        engine.submit(start(1));
        engine.submit(audio_at(1, 1, 1_000));
        engine.submit(end(1));
        engine.submit(start(2));
        engine.retire_through(1);
        engine.submit(audio_at(2, 1, 9_000));
        engine.submit(end(2));
        loop {
            let event = tokio::time::timeout(Duration::from_secs(5), engine.next())
                .await
                .expect("the second line's turn ends");
            if matches!(event, ProviderOutput::TurnComplete { request: 2, .. }) {
                break;
            }
        }
        script.samples_heard.load(Ordering::Relaxed)
    };
    let named = run(true).await;
    assert_eq!(
        named,
        run(false).await,
        "the piece's sound goes first either way"
    );
    assert!(named >= 2 * pai_audio::CAPTURE_SAMPLES);
}

/// A Start marked as the coordinator marks it: begun over the lamp's
/// audible answer, the first after a stop, soon after the lamp spoke.
fn start_marked(
    request: u64,
    over_the_voice: bool,
    after_stop: bool,
    follows_on: bool,
) -> ProviderInput {
    ProviderInput::Start {
        request,
        session: 1,
        privacy_generation: 1,
        continues: false,
        continues_cut_off: false,
        over_the_lamp: over_the_voice,
        after_stop,
        follows_on,
        over_the_lamps_voice: over_the_voice,
        heard_of_cut: None,
        soft_lead_us: 0,
    }
}

/// The Reviewer-lead's P3s on #5609: a Start over the lamp's voice or
/// after a Stop marks the read-back before it cut, and a yes in a later
/// request reads it so; a plain Start marks nothing.
#[test]
fn a_start_over_the_lamps_voice_or_after_a_stop_marks_the_read_back_cut() {
    let ask = "Claude Code will write a poem. Shall I start it?";
    let now = Instant::now();
    for (over, after_stop, cut) in [
        (false, false, false),
        (true, false, true),
        (false, true, true),
    ] {
        let mut thread = crate::thread::Thread::new();
        thread.person("Ask Claude Code for a poem", true, now);
        thread.lamp(1, ask, now);
        super::worker::mark_cut_read_back(&mut thread, &start_marked(2, over, after_stop, false));
        thread.person("Yes.", true, now);
        assert_eq!(thread.answered_last_but_cut(3, now).unwrap().2, cut);
    }
}

/// One spoken line heard as `words` and its chat's messages, with `marks`
/// sent as the coordinator sends them, before its audio and End.
async fn asked_with(
    words: &str,
    engine: impl FnOnce(Engine) -> Engine,
    start: ProviderInput,
    called: bool,
    sound: bool,
) -> Vec<Vec<Message>> {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(words.to_owned())].into()),
        chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let mut engine = engine(built);
    engine.submit(start);
    engine.submit(audio(1, 1));
    if called {
        engine.submit(ProviderInput::Called {
            request: 1,
            privacy_generation: 1,
        });
    }
    engine.submit(ProviderInput::End {
        request: 1,
        privacy_generation: 1,
        sound,
        cut_in: false,
    });
    turn(&mut engine).await;
    script.asked.lock().unwrap().clone()
}

/// Holds the voice's process-wide thread for a test whose stop may close its
/// conversation (`Thread::close_conversation_with`), and leaves it new when
/// the test ends, so no other test reads it closed.
struct ThreadHeld(#[allow(dead_code)] crate::provider_worker::tests::OneThread);

impl Drop for ThreadHeld {
    fn drop(&mut self) {
        if let Ok(mut thread) = crate::thread::THREAD.lock() {
            *thread = crate::thread::Thread::new();
        }
    }
}

fn thread_held() -> ThreadHeld {
    ThreadHeld(crate::provider_worker::tests::one_thread())
}

/// #3985 (`PAI_SPOKEN_STOP_ENDS`): on lamp-29e7 "Stop" heard as "Stop
/// them." over a story was asked of the model ("Stop who?"). A short stop
/// said over the lamp's answer is answered with the fixed line and the model
/// is not asked; without the switch, not over the lamp's voice, or asking
/// more than a stop, it is asked as before.
#[tokio::test]
async fn a_stop_said_over_the_lamps_answer_is_answered_without_the_model() {
    // It may close the voice's conversation: hold the thread and leave it new.
    let _thread = thread_held();
    for stop in [
        "Stop them.",
        "Stop telling story.",
        "That's enough.",
        "Okay, enough.",
    ] {
        let asked = asked_with(
            stop,
            |engine| engine.ending_spoken_stops(true),
            start_marked(1, true, false, false),
            false,
            false,
        )
        .await;
        assert!(asked.is_empty(), "{stop}: {asked:?}");
    }
    let off = asked_with(
        "Stop them.",
        |engine| engine,
        start_marked(1, true, false, false),
        false,
        false,
    )
    .await;
    assert_eq!(off.len(), 1, "{off:?}");
    let quiet = asked_with(
        "Stop them.",
        |engine| engine.ending_spoken_stops(true),
        start_marked(1, false, false, false),
        false,
        false,
    )
    .await;
    assert_eq!(quiet.len(), 1, "{quiet:?}");
    let more = asked_with(
        "Stop, and tell me what the weather is like tomorrow.",
        |engine| engine.ending_spoken_stops(true),
        start_marked(1, true, false, false),
        false,
        false,
    )
    .await;
    assert_eq!(more.len(), 1, "{more:?}");
}

/// The local leader (4 Nov): a stop said over the lamp's answer, answered
/// "Okay, I'll stop there.", closes the conversation, as the button's Stop
/// does: the line stays in the thread but keeps no conversation going. A
/// stop asked of the model (the switch off) closes nothing.
#[tokio::test]
async fn a_stop_said_over_the_lamps_answer_closes_the_conversation() {
    let _thread = crate::provider_worker::tests::one_thread();
    let _closes = crate::thread::closes_for_test();
    *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
    let asked = asked_with(
        "Stop them.",
        |engine| engine.ending_spoken_stops(true),
        start_marked(1, true, false, false),
        false,
        false,
    )
    .await;
    assert!(asked.is_empty(), "{asked:?}");
    assert!(crate::thread::THREAD.lock().unwrap().closed_at().is_some());
    *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
    let off = asked_with(
        "Stop them.",
        |engine| engine,
        start_marked(1, true, false, false),
        false,
        false,
    )
    .await;
    assert_eq!(off.len(), 1, "{off:?}");
    assert!(crate::thread::THREAD.lock().unwrap().closed_at().is_none());
    *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
}

/// Whether the lamp said or sounded anything in a turn's outputs.
fn says_anything(out: &[String]) -> bool {
    out.iter()
        .any(|label| label.starts_with("said:") || label.starts_with("audio:"))
}

/// What the rule is told as a stop said aloud is taken, with
/// `PAI_SIMPLE_CALL` or without it: `words` said over a long answer
/// (request 1, begun 5 s before the stop and sent 40 s ahead, so the words
/// sent would play until 35 s after it), as request 2. Each tell in order,
/// with when it came, goes on to `rule` too when one is given, as the long
/// answer's words do; with the turn's outputs and the clock before the line
/// and after its turn.
async fn told_at_a_spoken_stop(
    words: &str,
    simple: bool,
    rule: Option<Arc<Mutex<super::worker::Heeding>>>,
) -> (Vec<(Did, u64)>, Vec<String>, u64, u64) {
    const S: u64 = 1_000_000;
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(words.to_owned())].into()),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let built = if simple {
        built.taking_simple_calls()
    } else {
        built
    };
    let told: Arc<Mutex<Vec<(Did, u64)>>> = Arc::default();
    let seen = told.clone();
    let forward = rule.clone();
    let mut engine = built
        .ending_spoken_stops(true)
        .telling_what_it_did(Arc::new(move |did| {
            seen.lock().unwrap().push((did, pai_ipc::monotonic_us()));
            if let Some(rule) = &forward {
                rule.lock().unwrap().lamp_did(did);
            }
        }));
    let before = pai_ipc::monotonic_us();
    // The long answer's words sent so far, as the route and the rule keep
    // them: 40 s of them from its start 5 s ago.
    let sent_until = before.saturating_sub(5 * S) + 40 * S;
    engine
        .shared
        .said_until_us
        .store(sent_until, Ordering::Relaxed);
    if let Some(rule) = &rule {
        rule.lock().unwrap().lamp_did(Did::Said(1, sent_until));
    }
    engine.submit(start_marked(2, true, false, false));
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    let out = turn(&mut engine).await;
    let after = pai_ipc::monotonic_us();
    assert!(
        out.contains(&"stop:2".to_owned()) && !says_anything(&out),
        "{words}, {simple}: {out:?}"
    );
    assert!(
        script.asked.lock().unwrap().is_empty(),
        "{words}, {simple}: the model is not asked"
    );
    let told = told.lock().unwrap().clone();
    (told, out, before, after)
}

/// #9697, 494 in GOAL-RUN 1's meeting leg (gd, 12 Dec; Quiet's c 13:4x):
/// an answer let out and sent, then cut while the lamp was still listening,
/// before any of it reached the speaker, kept the 20 s window open to the
/// end of words nobody heard, and the room's next line, 21.5 s after the
/// lamp's last heard words, was let in. Only words heard move the window:
/// a cut whose `heard_of_cut` says none of the cut answer was handed to the
/// speaker takes the window back to where it stood before that answer.
#[tokio::test]
async fn an_answer_cut_before_it_sounded_moves_the_window_nothing() {
    const S: u64 = 1_000_000;
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Thanks.".to_owned())].into()),
        chats: Mutex::new([vec![text("You're welcome."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (built, _) = scripted(script);
    let rule = Arc::new(Mutex::new(super::worker::Heeding::new(
        true, false, None, None,
    )));
    rule.lock().unwrap().taking_simple_calls();
    let forward = rule.clone();
    let mut engine = built
        .taking_simple_calls()
        .telling_what_it_did(Arc::new(move |did| forward.lock().unwrap().lamp_did(did)));
    let before = pai_ipc::monotonic_us();
    // The lamp's last words heard ended a second ago.
    rule.lock()
        .unwrap()
        .lamp_did(Did::Said(1, before.saturating_sub(S)));
    // Request 2's answer, sent as the route sends it: its words would end
    // 8 s from now, had they played.
    let sent_until = before + 8 * S;
    engine
        .shared
        .said_until_us
        .store(sent_until, Ordering::Relaxed);
    rule.lock().unwrap().lamp_did(Did::Said(2, sent_until));
    // Request 3 begins with the lamp still listening: it cuts request 2's
    // answer, none of which was handed to the speaker.
    engine.submit(ProviderInput::Start {
        request: 3,
        session: 1,
        privacy_generation: 1,
        continues: false,
        continues_cut_off: false,
        over_the_lamp: false,
        after_stop: false,
        follows_on: true,
        over_the_lamps_voice: false,
        heard_of_cut: Some(crate::said_as_heard::HeardOfCut {
            request: 2,
            samples: 0,
        }),
        soft_lead_us: 0,
    });
    engine.submit(audio(3, 1));
    engine.submit(end(3));
    let _ = turn(&mut engine).await;
    let after = pai_ipc::monotonic_us();
    // Whatever request 3's own answer told since, the lamp's words end by
    // now and that answer's few samples: never at request 2's unplayed end.
    let ended = rule.lock().unwrap().said_ended_ago(after + S);
    assert!(
        ended.is_some_and(|ago| ago > std::time::Duration::ZERO),
        "the window runs from words heard, not from request 2's unplayed end {} s on: ended {ended:?} before {} s from now",
        (sent_until - before) / S,
        (after + S - before) / S
    );
}

/// `PAI_SIMPLE_CALL` (the Reviewer-lead's P2 on #8892): a stop said aloud,
/// "never mind", "stop" or "enough", tells the rule the lamp stopped
/// ([`Did::Stopped`]), as a hand's Stop does at the next line's start: once,
/// at the stop, and of no words of the lamp's after it, as a stop says
/// nothing (the product owner, 23 Dec). Without the switch, as before: the
/// rule hears of no stop said aloud.
#[tokio::test]
async fn with_simple_call_a_spoken_stop_tells_the_rule_it_stopped() {
    let _thread = thread_held();
    for words in ["Okay, okay, never mind.", "Stop.", "That's enough."] {
        let (told, _, _, _) = told_at_a_spoken_stop(words, true, None).await;
        let stops: Vec<usize> = told
            .iter()
            .enumerate()
            .filter(|(_, (did, _))| *did == Did::Stopped)
            .map(|(at, _)| at)
            .collect();
        assert_eq!(stops, [0], "{words}: once, first: {told:?}");
        assert!(
            !told.iter().any(|(did, _)| matches!(did, Did::Said(..))),
            "{words}: no words of the lamp's: {told:?}"
        );
        let (told, _, _, _) = told_at_a_spoken_stop(words, false, None).await;
        assert!(
            !told.iter().any(|(did, _)| *did == Did::Stopped),
            "{words}, off: {told:?}"
        );
    }
}

/// `PAI_SIMPLE_CALL`: a line begun over the lamp's voice cuts it (the
/// coordinator cuts the answer to take the line), so the route's own end of
/// the lamp's words is brought back to the cut, never left at the end of an
/// answer sent 40 s ahead, and what the lamp says next counts from there. A
/// line begun with the lamp quiet ends nothing. Without the switch, as
/// before: the words sent count.
#[tokio::test]
async fn with_simple_call_a_line_begun_over_the_lamps_voice_ends_its_words() {
    const S: u64 = 1_000_000;
    let _thread = thread_held();
    for simple in [true, false] {
        let (built, _) = scripted(Arc::new(Script::default()));
        let mut engine = if simple {
            built.taking_simple_calls()
        } else {
            built
        };
        let before = pai_ipc::monotonic_us();
        let sent_until = before.saturating_sub(5 * S) + 40 * S;
        engine
            .shared
            .said_until_us
            .store(sent_until, Ordering::Relaxed);
        // Begun in the clear: nothing cut.
        engine.submit(start_marked(2, false, false, false));
        assert_eq!(
            engine.shared.said_until_us.load(Ordering::Relaxed),
            sent_until,
            "{simple}: in the clear"
        );
        // Begun over the lamp's voice: cut.
        engine.submit(start_marked(3, true, false, false));
        let after = pai_ipc::monotonic_us();
        let until = engine.shared.said_until_us.load(Ordering::Relaxed);
        if simple {
            assert!(
                before <= until && until <= after,
                "cut at {until}, between {before} and {after}"
            );
        } else {
            assert_eq!(until, sent_until, "off: as before");
        }
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    }
}

/// `PAI_SIMPLE_CALL` (the Reviewer-lead's P2 on #8892): a long answer sent
/// 40 s ahead, stopped 5 s in by "Okay, okay, never mind.": what was sent
/// ahead and never played counts for nothing, and the window runs from the
/// stop, as the rule is told by the route. A follow-up 19 s later is answered. A room
/// line 21 s later is held even though the unplayed tail would admit it.
#[tokio::test]
async fn with_simple_call_after_a_stop_the_window_runs_from_the_stop() {
    const S: u64 = 1_000_000;
    let _thread = thread_held();
    let rule = Arc::new(Mutex::new(super::worker::Heeding::new(
        true, false, None, None,
    )));
    {
        let mut rule = rule.lock().unwrap();
        rule.as_the_only_voice(true, false);
        rule.hearing_only_said_to_me();
        rule.taking_simple_calls();
    }
    let (_, _, _, after) =
        told_at_a_spoken_stop("Okay, okay, never mind.", true, Some(rule.clone())).await;
    // Stopped by then at the latest.
    let played_until = after;
    let mut rule = rule.lock().unwrap();
    let mut heed = |request: u64, began_us: u64, heard: &str| {
        let verdict = rule.heed(request, (began_us, began_us + 2_200_000), heard, None);
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
        verdict
    };
    assert_eq!(
        heed(3, played_until + 5 * S, "So which one is bigger?"),
        None,
        "5 s after the stop"
    );
    assert_eq!(
        heed(4, played_until + 19 * S, "What about the other one?"),
        None
    );
    assert_eq!(
        heed(5, played_until + 21 * S, "And then we went to the market."),
        Some(SIMPLE_HELD),
        "21 s after the stop"
    );
}

/// A room line said `after_s` after a hand or head stop, in the second
/// route with `PAI_SIMPLE_CALL` and the rule wired as the product wires it
/// (Reviewer-three's regression on #8892): an answer sent to play 40 s past
/// the stop, the stop delivered as the authority with no owner
/// (`Engine::stop_through`, as the worker's guard calls it), then the line,
/// told of the stop on its Start or not. Its sound is dated by its own read
/// time, so no real wait is needed. How many chats were asked, and the
/// route's and the rule's ends of the lamp's words read just after the stop,
/// with the time the stop was delivered.
async fn room_line_after_a_hand_stop(
    after_s: u64,
    told: bool,
) -> (usize, u64, Option<Duration>, u64) {
    const S: u64 = 1_000_000;
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("The meeting with our colleagues is tomorrow.".into())].into()),
        chats: Mutex::new(vec![vec![text("Okay."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let rule = Arc::new(Mutex::new(super::worker::Heeding::new(
        true, false, None, None,
    )));
    {
        let mut rule = rule.lock().unwrap();
        rule.as_the_only_voice(true, false);
        rule.hearing_only_said_to_me();
        rule.taking_simple_calls();
    }
    let judge = rule.clone();
    let forward = rule.clone();
    let mut engine = built
        .taking_simple_calls()
        .telling_what_it_did(Arc::new(move |did| forward.lock().unwrap().lamp_did(did)))
        .heeding(Arc::new(move |request, said, heard, from, lead| {
            judge
                .lock()
                .unwrap()
                .heed_led(request, said, heard, from, lead)
        }));
    let stopped_at = pai_ipc::monotonic_us();
    let sent_until = stopped_at + 40 * S;
    engine
        .shared
        .said_until_us
        .store(sent_until, Ordering::Relaxed);
    rule.lock().unwrap().lamp_did(Did::Said(1, sent_until));
    // The stop, as the authority with no owner delivers it.
    engine.stop_through(1);
    let delivered = pai_ipc::monotonic_us();
    let route_until = engine.shared.said_until_us.load(Ordering::Relaxed);
    // Read 1 s on: ended by the stop, they ended at least 1 s before.
    let rule_ended = rule.lock().unwrap().said_ended_ago(delivered + S);
    let began = stopped_at + after_s * S;
    engine.submit(start_marked(2, false, told, false));
    engine.submit(ProviderInput::Audio {
        request: 2,
        privacy_generation: 1,
        sequence: 1,
        read_completed_at_us: began,
        samples: vec![0; pai_audio::CAPTURE_SAMPLES],
    });
    engine.submit(end(2));
    turn(&mut engine).await;
    *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    let asked = script.asked.lock().unwrap().len();
    (asked, route_until, rule_ended, delivered)
}

/// How many chats a line with no name asked, begun `after_s` after the lamp
/// was last heard saying a line of its own, `told` of it as the coordinator
/// tells it or not, with the rule wired as the product wires it.
async fn reply_to_an_own_line(after_s: u64, told: bool) -> usize {
    const S: u64 = 1_000_000;
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("It's a new guitar.".into())].into()),
        chats: Mutex::new(vec![vec![text("Nice."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let rule = Arc::new(Mutex::new(super::worker::Heeding::new(
        true, false, None, None,
    )));
    {
        let mut rule = rule.lock().unwrap();
        rule.as_the_only_voice(true, false);
        rule.hearing_only_said_to_me();
        rule.taking_simple_calls();
    }
    let judge = rule.clone();
    let mut engine = built
        .taking_simple_calls()
        .telling_what_it_did(Arc::new(move |did| rule.lock().unwrap().lamp_did(did)))
        .heeding(Arc::new(move |request, said, heard, from, lead| {
            judge
                .lock()
                .unwrap()
                .heed_led(request, said, heard, from, lead)
        }));
    let until_us = pai_ipc::monotonic_us();
    engine.submit(start_marked(2, false, false, false));
    if told {
        engine.submit(ProviderInput::LampSaid {
            request: 2,
            privacy_generation: 1,
            until_us,
        });
    }
    engine.submit(ProviderInput::Audio {
        request: 2,
        privacy_generation: 1,
        sequence: 1,
        read_completed_at_us: until_us + after_s * S,
        samples: vec![0; pai_audio::CAPTURE_SAMPLES],
    });
    engine.submit(end(2));
    turn(&mut engine).await;
    *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    script.asked.lock().unwrap().len()
}

/// `PAI_SIMPLE_CALL` (the product owner at the desk, 23 Dec 2026, #12464):
/// the lamp says something unprompted, and the person's answer needs no
/// name, as after any words of the lamp's: 5 s and 19 s after it answered,
/// 21 s after it held. Untold of its own line, it held the answer.
#[tokio::test]
async fn with_simple_call_a_reply_to_the_lamps_own_line_needs_no_name() {
    let _thread = thread_held();
    assert_eq!(reply_to_an_own_line(5, true).await, 1, "5 s after");
    assert_eq!(reply_to_an_own_line(19, true).await, 1, "19 s after");
    assert_eq!(reply_to_an_own_line(21, true).await, 0, "21 s after");
    assert_eq!(reply_to_an_own_line(5, false).await, 0, "untold");
}

/// `PAI_SIMPLE_CALL` (Reviewer-three's P2 on #8892): a hand or head stop
/// ends the lamp's words when it is delivered, in the route and in the rule,
/// never when a later line begins. With an answer sent to play 40 s past
/// the stop, the first room line 21 s after it, with no name, is held,
/// whether its Start is told of the stop or not (`PAI_STOP_TOLD` keeps a
/// stop for 120 s: capped at that line's start, it began a fresh 20 s and
/// was answered); one 19 s after the stop is still answered.
#[tokio::test]
async fn with_simple_call_a_hand_stop_ends_the_lamps_words_when_it_is_delivered() {
    let _thread = thread_held();
    for told in [false, true] {
        let (asked, route_until, rule_ended, delivered) =
            room_line_after_a_hand_stop(21, told).await;
        assert!(
            route_until <= delivered,
            "told {told}: the route's end at the stop, not 40 s on: {route_until} > {delivered}"
        );
        assert!(
            rule_ended.is_some_and(|ago| ago >= Duration::from_secs(1)),
            "told {told}: the rule's end at the stop, read 1 s on: {rule_ended:?}"
        );
        assert_eq!(
            asked, 0,
            "told {told}: the room line 21 s after the stop is held"
        );
        let (asked, _, _, _) = room_line_after_a_hand_stop(19, told).await;
        assert_eq!(
            asked, 1,
            "told {told}: a line 19 s after the stop is answered"
        );
    }
}

/// A line that cut request `cut`'s answer after `samples` of it played,
/// begun over the lamp's voice (`PAI_SAID_AS_HEARD`'s `heard_of_cut`).
fn start_cutting(request: u64, cut: u64, samples: u64) -> ProviderInput {
    ProviderInput::Start {
        request,
        session: 1,
        privacy_generation: 1,
        continues: false,
        continues_cut_off: false,
        over_the_lamp: true,
        after_stop: false,
        follows_on: false,
        over_the_lamps_voice: true,
        heard_of_cut: Some(crate::said_as_heard::HeardOfCut {
            request: cut,
            samples,
        }),
        soft_lead_us: 0,
    }
}

/// Request `answer`'s story as sent, three sentences of 1,000 samples each,
/// its chat rounds over: the answer to a spoken line, written whole.
fn story_sent(engine: &Engine, answer: u64) {
    for words in [
        "Once upon a time.",
        " The keeper lit the lamp.",
        " Then a ship came.",
    ] {
        engine.shared.said_piece(answer, Some(words));
        engine.shared.said_samples(answer, 1_000);
    }
    engine.shared.words_whole.store(answer, Ordering::Relaxed);
}

/// A wordless cut-in `request`, its line over the lamp's voice, cutting
/// `cut`'s answer after `samples`.
async fn wordless_cut_of(engine: &mut Engine, request: u64, cut: u64, samples: u64) -> Vec<String> {
    engine.submit(start_cutting(request, cut, samples));
    engine.submit(audio(request, 1));
    engine.submit(end(request));
    turn(engine).await
}

/// The stop words' own hearing of a cut-in ("Stop, Lamp.", told before its End)
/// stands as its words when speech to text found none (lamp-52e6, 4 Nov 14:16).
/// What they ask for is `pai-call`'s to say.
#[tokio::test]
async fn a_cut_ins_stop_words_are_its_words_when_it_has_no_others() {
    for (own, stop_words, told) in [
        ("", Some("Stop, Lamp."), "Stop, Lamp."),
        ("", None, ""),
        ("Tell me more.", Some("Stop, Lamp."), "Tell me more."),
    ] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(own.to_owned())].into()),
            ..Script::default()
        });
        let (mut engine, lines) = judged_as(&script, |_| (None, None));
        engine.submit(start_marked(1, true, false, false));
        engine.submit(audio(1, 1));
        if let Some(words) = stop_words {
            engine.submit(ProviderInput::StopWords {
                request: 1,
                privacy_generation: 1,
                words: words.to_owned(),
            });
        }
        engine.submit(end(1));
        turn(&mut engine).await;
        assert_eq!(*lines.lock().unwrap(), [(1, told.to_owned())], "{own:?}");
    }
}

#[test]
fn words_on_the_way_count_only_for_an_empty_cut_in() {
    let some = || Some("Stop".to_owned());
    assert_eq!(
        super::words_on_the_way("", some(), true).as_deref(),
        Some("Stop")
    );
    assert_eq!(
        super::words_on_the_way("  ", some(), true).as_deref(),
        Some("Stop")
    );
    assert_eq!(super::words_on_the_way("Stop.", some(), true), None);
    assert_eq!(super::words_on_the_way("", some(), false), None);
    assert_eq!(super::words_on_the_way("", None, true), None);
    assert_eq!(
        super::words_on_the_way("", Some(" ".to_owned()), true),
        None
    );
}

/// #6840: a "Yes." in the clear whose final words came back empty, with
/// "Yes" on the way, while a read-back awaits its answer, is taken as said;
/// a plain no too. With no answer awaited, words on the way that are no
/// plain yes or no, or final words of its own, nothing changes, and the
/// cut-in's stop path over the lamp's voice is as before.
#[test]
fn an_empty_final_with_a_yes_on_the_way_answers_an_awaited_read_back() {
    let on = |words: &str| Some(words.to_owned());
    assert_eq!(
        super::answer_on_the_way("", on("Yes."), true).as_deref(),
        Some("Yes.")
    );
    assert_eq!(
        super::answer_on_the_way(" ", on("No, don't."), true).as_deref(),
        Some("No, don't.")
    );
    assert_eq!(super::answer_on_the_way("", on("Yes."), false), None);
    assert_eq!(
        super::answer_on_the_way("", on("What's the weather?"), true),
        None
    );
    assert_eq!(super::answer_on_the_way("Yes.", on("Yes."), true), None);
    assert_eq!(super::answer_on_the_way("", None, true), None);
    // Over the lamp's voice, as before: the clear-line path takes no part.
    assert_eq!(
        super::words_on_the_way("", on("Stop"), true).as_deref(),
        Some("Stop")
    );
    assert_eq!(super::words_on_the_way("", on("Yes."), false), None);
}

/// Heron's P2 on #6992: speech to text sends each result's own words, one
/// segment at a time, so the line's words on the way are all its results',
/// an interim that only grows the one before standing in its place. "Wait,
/// not that one." then "Okay." is no answer, though "Okay." alone is a
/// plain yes; "Yes." then "please." is the yes "Yes. please.".
#[test]
fn an_empty_finals_answer_on_the_way_is_judged_on_all_the_lines_words() {
    let line = |results: &[&str]| {
        let mut line = Vec::new();
        for words in results {
            super::add_line_words(&mut line, words);
        }
        Some(line.join(" ")).filter(|words| !words.is_empty())
    };
    // Each segment once: interims growing to their final stand in place.
    assert_eq!(
        line(&["Wait", "Wait, not", "Wait, not that one.", "Okay", "Okay."]).as_deref(),
        Some("Wait, not that one. Okay.")
    );
    assert_eq!(
        line(&["No", "No, don't", "No, don't send it."]).as_deref(),
        Some("No, don't send it.")
    );
    assert_eq!(line(&["", " "]), None);
    // Two segments, the last a plain yes: no answer.
    let two = line(&["Wait, not that one.", "Okay."]);
    assert_eq!(super::answer_on_the_way("", two, true), None);
    // Two segments, both yes: the line's yes.
    let both = line(&["Yes.", "please."]);
    assert_eq!(
        super::answer_on_the_way("", both, true).as_deref(),
        Some("Yes. please.")
    );
    // One segment growing to its final: as said.
    assert_eq!(
        super::answer_on_the_way("", line(&["Yes", "Yes."]), true).as_deref(),
        Some("Yes.")
    );
}

/// #9697: a hearing of the name counts for a line's start only within "Hey
/// Lamp"'s reach of its beginning, at the call's least score, and only for
/// a line begun clear of the lamp's own voice.
#[test]
fn a_call_at_its_start_is_a_sure_enough_hearing_near_the_lines_beginning() {
    let windows: Arc<Mutex<Vec<(u64, u64)>>> = Arc::default();
    let seen = Arc::clone(&windows);
    let best: wordless_call::BestHeard = Arc::new(move |window| {
        seen.lock().unwrap().push(window);
        Some(0.9)
    });
    assert_eq!(
        called_at_its_start(Some(&best), (10_000_000, 30_000_000), true),
        Some(0.9)
    );
    assert_eq!(
        windows.lock().unwrap()[0],
        (
            10_000_000,
            10_000_000 + crate::attention::HEY_AT_THE_START_US
        ),
        "only the line's start is asked, never a mention 17 s in"
    );
    assert_eq!(called_at_its_start(Some(&best), (1, 2), false), None);
    assert_eq!(called_at_its_start(None, (1, 2), true), None);
    let weak: wordless_call::BestHeard = Arc::new(|_| Some(crate::called::LEAST_SCORE - 0.01));
    assert_eq!(called_at_its_start(Some(&weak), (1, 2), true), None);
    let none: wordless_call::BestHeard = Arc::new(|_| None);
    assert_eq!(called_at_its_start(Some(&none), (1, 2), true), None);
}

/// The words request 2's turn says, until its turn ends.
async fn said_by(engine: &mut Engine, request: u64) -> Vec<String> {
    let mut said = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(3), engine.next())
            .await
            .expect("the line's turn ends");
        match event {
            ProviderOutput::Transcript {
                request: Some(of),
                text,
                ..
            } if of == request && !text.is_empty() => said.push(text),
            ProviderOutput::TurnComplete { request: of, .. }
            | ProviderOutput::TurnFailed { request: of, .. }
                if of == request =>
            {
                break;
            }
            _ => {}
        }
    }
    said
}

/// The engine's turns run until the agent was asked `asked` times.
async fn until_the_agent_asked(engine: &mut Engine, script: &Script, asked: usize) {
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while script.asked.lock().unwrap().len() < asked {
        assert!(std::time::Instant::now() < until, "the agent is asked");
        let _ = tokio::time::timeout(Duration::from_millis(10), engine.next()).await;
    }
}

/// The speech split (the PM's 15:26 on #12464): a line nobody was talking with the lamp in is
/// heard by Parakeet, and once it is answered (so called), Nova reads its kept sound again and
/// the mind is asked with Nova's words; a line in a conversation (after the lamp's words) is
/// Nova's from its first sound, with no re-read.
#[tokio::test]
async fn under_the_split_a_called_parakeet_line_is_reread_by_nova_and_a_conversations_is_novas() {
    use crate::second_config::SttModel;
    let script = Arc::new(Script {
        splits: true,
        heard: Mutex::new(
            [
                Ok("what's the whether".to_owned()),
                Ok("What's the weather?".to_owned()),
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, _) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    afterwards(&mut engine).await;
    assert_eq!(
        *script.models.lock().unwrap(),
        [SttModel::Parakeet, SttModel::Nova],
        "Parakeet heard it, Nova re-read it"
    );
    let told = |script: &Script| script.read_again.lock().unwrap().clone();
    let better = ReadAgain {
        words: "What's the weather?".to_owned(),
        none_heard: false,
    };
    let once = [(1, better, false)];
    assert_eq!(told(&script), once, "told once, with Nova's words");

    let script = Arc::new(Script {
        splits: true,
        heard: Mutex::new([Ok("And tomorrow?".to_owned())].into()),
        ..Script::default()
    });
    let (mut engine, _) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
    engine
        .shared
        .said_until_us
        .store(monotonic_us(), Ordering::Relaxed);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    afterwards(&mut engine).await;
    assert_eq!(
        *script.models.lock().unwrap(),
        [SttModel::Nova],
        "no re-read"
    );
    assert_eq!(told(&script), [], "none is made, so none is waited for");
    // A turn that ends before its line is read again says so: the mind waits
    // for it.
    drop(ReadingOwed {
        shared: engine.shared.clone(),
        request: 9,
        told: false,
        novas: false,
        none_heard: false,
    });
    assert_eq!(told(&script), [(9, ReadAgain::default(), false)]);
}

/// Under the split a near silence in which the first reader wrote a word is asked with that word,
/// and the mind is told when Nova read the whole of it and found none; one Nova couldn't read is
/// told as not read.
#[tokio::test]
async fn under_the_split_a_reading_that_found_no_words_is_told_apart_from_none_made() {
    let failed = || Err(net::Error::Transport("speech-to-text stream"));
    for (nova, none_heard) in [(Ok(String::new()), true), (failed(), false)] {
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new([Ok("Yeah.".to_owned()), nova].into()),
            ..Script::default()
        });
        let (mut engine, lines) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        turn(&mut engine).await;
        afterwards(&mut engine).await;
        assert_eq!(*lines.lock().unwrap(), [(1, "Yeah.".to_owned())]);
        let words = String::new();
        let read = ReadAgain { words, none_heard };
        assert_eq!(*script.read_again.lock().unwrap(), [(1, read, false)]);
    }
}

/// The sound with no words that cut the mind's answer says on its line that it
/// did, as its turn waits for what the mind says now; the noise after it, and a
/// line with words, don't.
#[tokio::test]
async fn only_the_sound_that_cut_the_minds_answer_says_so() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new()), Ok(String::new())].into()),
        chats: Mutex::new(
            [vec![
                text("Once upon a time. The keeper lit the lamp."),
                Ok(ChatEvent::Done),
            ]]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    // Numbers no other test here has: what a line is told is kept by them.
    let (story, cut, noise) = (78_110, 78_111, 78_112);
    engine.submit(talk(story));
    let first = first_piece_sent(&mut engine, story).await;
    engine.submit(start_cutting(cut, story, first + 1));
    engine.submit(audio(cut, 1));
    engine.submit(end(cut));
    assert_eq!(said_by(&mut engine, cut).await.concat(), "");
    engine.submit(start(noise));
    engine.submit(audio(noise, 1));
    engine.submit(end(noise));
    turn(&mut engine).await;
    let said = [story, cut, noise].map(crate::hearing::take_cut_answer);
    assert_eq!(said, [false, true, false]);
}

/// Under the split a sound that cuts the mind's answer is Nova's, and with no words of Nova's it
/// has none. Heard by Parakeet alone, which misses a faint "stop", its words are not known.
#[tokio::test]
async fn under_the_split_only_nova_says_a_sound_that_cut_an_answer_had_no_words() {
    use crate::second_config::SttModel;
    for (at, down) in [(0, vec![]), (1, vec![SttModel::Nova])] {
        let unknown = !down.is_empty();
        let script = Arc::new(Script {
            splits: true,
            down,
            chats: Mutex::new(
                [vec![
                    text("Once upon a time. The keeper lit the lamp."),
                    Ok(ChatEvent::Done),
                ]]
                .into(),
            ),
            heard: Mutex::new([Ok(String::new())].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        // Numbers no other test here has: what a line is told is kept by them.
        let (story, cut) = (78_120 + 2 * at, 78_121 + 2 * at);
        engine.submit(talk(story));
        let first = first_piece_sent(&mut engine, story).await;
        engine.submit(start_cutting(cut, story, first + 1));
        engine.submit(audio(cut, 1));
        engine.submit(end(cut));
        assert_eq!(said_by(&mut engine, cut).await.concat(), "");
        assert!(crate::hearing::take_cut_answer(cut), "{unknown}");
        assert_eq!(crate::hearing::take_unknown(cut), unknown);
    }
}

/// Under the split a spare socket never makes a room line a conversation's: with one asked for,
/// room lines one after the other are each Parakeet's, and Nova is never opened.
#[tokio::test]
async fn under_the_split_a_spare_socket_never_makes_a_room_line_novas() {
    use crate::second_config::SttModel;
    let script = Arc::new(Script {
        splits: true,
        heard: Mutex::new(
            ["one", "two", "three"]
                .map(|words| Ok(words.to_owned()))
                .into(),
        ),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine.keeping_a_listener_ready(true);
    engine.listening(true, 1);
    for request in [1, 2, 3] {
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        turn(&mut engine).await;
    }
    assert_eq!(*script.models.lock().unwrap(), [SttModel::Parakeet; 3]);
}

/// Under the split Nova's socket is opened as the lamp begins to speak, for the line that follows on:
/// that line takes it, a room line after the window leaves it, and none is opened while listening is
/// not allowed.
#[tokio::test]
async fn under_the_split_novas_socket_is_open_once_the_lamp_speaks() {
    use crate::second_config::SttModel::{Nova, Parakeet};
    let script = Arc::new(Script {
        splits: true,
        // The call, its re-read, the one kept, then the next line's own kept.
        heard: Mutex::new(
            ["Hey Lamp.", "Hey Lamp, hello.", "And you?", "Fine."]
                .map(|words| Ok(words.to_owned()))
                .into(),
        ),
        ..Script::default()
    });
    let (engine, lines) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
    let mut engine = engine.keeping_a_listener_ready(true);
    let models = || script.models.lock().unwrap().clone();
    let line = |engine: &mut Engine, request| {
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
    };
    engine.listening(true, 1);
    assert!(models().is_empty(), "nothing is open for the room");
    line(&mut engine, 1);
    turn(&mut engine).await;
    afterwards(&mut engine).await;
    // As the lamp's voice begins its answer.
    keep_novas_listener(&engine.shared);
    tokio::task::yield_now().await;
    assert_eq!(models(), [Parakeet, Nova, Nova], "the last one is kept");
    // In the window: it goes to the one kept, and opens the next.
    let lamps_words_end = &engine.shared.said_until_us;
    lamps_words_end.store(monotonic_us(), Ordering::Relaxed);
    line(&mut engine, 2);
    turn(&mut engine).await;
    assert_eq!(models(), [Parakeet, Nova, Nova, Nova]);
    assert_eq!(lines.lock().unwrap()[1], (2, "And you?".to_owned()));
    // Long after it, a room line is Parakeet's, and the one kept stays.
    let past = monotonic_us() - crate::follows_on::WITHIN_US - 1_000_000;
    engine.shared.said_until_us.store(past, Ordering::Relaxed);
    engine.submit(start(3));
    engine.submit(audio(3, 1));
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(models()[4..], [Parakeet]);
    assert!(engine.shared.spare.lock().unwrap().is_some());
    // Muted, it goes, and no other is opened.
    engine.listening(false, 1);
    keep_novas_listener(&engine.shared);
    assert!(engine.shared.spare.lock().unwrap().is_none());
}

/// Under the split a line begun in the reply window of the lamp's words is Nova's from its first
/// sound, with no re-read; one begun after the window is Parakeet's.
#[tokio::test]
async fn under_the_split_a_line_in_the_reply_window_is_novas() {
    use crate::second_config::SttModel;
    let within = crate::follows_on::WITHIN_US;
    for (ago_us, models) in [
        (within / 2, vec![SttModel::Nova]),
        (within + 1_000_000, vec![SttModel::Parakeet, SttModel::Nova]),
    ] {
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new(
                ["and now?", "And now?"]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            ..Script::default()
        });
        let (mut engine, _) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
        engine
            .shared
            .said_until_us
            .store(monotonic_us() - ago_us, Ordering::Relaxed);
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        turn(&mut engine).await;
        afterwards(&mut engine).await;
        assert_eq!(*script.models.lock().unwrap(), models, "{ago_us} us after");
    }
}

/// Under the split `voice/stt` says each model as it opens and closes, and of a re-read when its
/// sound began, how long it took and whether its words answer: not when it heard nothing.
#[tokio::test]
async fn under_the_split_each_models_use_is_told_as_it_opens_and_closes() {
    use pai_msgs::{HeardBy, SttWhy};
    for (request, reread, used) in [(7_301, "Set a timer.", true), (7_302, "", false)] {
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new(
                ["Set a time.", reread]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            ..Script::default()
        });
        let (mut engine, _) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
        let read_us = 5_000_000;
        engine.submit(start(request));
        engine.submit(audio_at(request, 1, read_us));
        engine.submit(audio_at(request, 2, read_us + 10_000));
        engine.submit(end(request));
        turn(&mut engine).await;
        afterwards(&mut engine).await;
        let uses = crate::hearing::stt_uses_of(request);
        assert!(uses.iter().all(|said| said.check().is_ok()), "{uses:?}");
        let told: Vec<_> = uses
            .iter()
            .map(|said| (said.model, said.why, said.open, said.used))
            .collect();
        assert_eq!(
            told,
            [
                (HeardBy::Parakeet, SttWhy::Line, true, None),
                (HeardBy::Parakeet, SttWhy::Line, false, None),
                (HeardBy::Nova, SttWhy::Reread, true, None),
                (HeardBy::Nova, SttWhy::Reread, false, Some(used)),
            ]
        );
        let length_us =
            pai_audio::CAPTURE_SAMPLES as u64 * 1_000_000 / u64::from(pai_audio::CAPTURE_RATE);
        assert_eq!(
            uses[3].from_us,
            Some(read_us - length_us),
            "the first sound"
        );
    }
}

/// Under the split, one model down (rows 10 and 11 of the table): with Parakeet down, a line
/// nobody was talking in is Nova's from its start, with no re-read; with Nova down, a line in a
/// conversation is Parakeet's, and its re-read failing too, Parakeet's words answer. Nothing
/// waits on the model missing.
#[tokio::test]
async fn under_the_split_one_model_down_the_other_hears_the_line() {
    use crate::second_config::SttModel;
    let script = Arc::new(Script {
        splits: true,
        down: vec![SttModel::Parakeet],
        heard: Mutex::new([Ok("What time is it?".to_owned())].into()),
        ..Script::default()
    });
    let (mut engine, lines) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    afterwards(&mut engine).await;
    assert_eq!(
        *script.models.lock().unwrap(),
        [SttModel::Parakeet, SttModel::Nova],
        "Parakeet down: Nova hears it, and no re-read"
    );
    assert_eq!(*lines.lock().unwrap(), [(1, "What time is it?".to_owned())]);

    let script = Arc::new(Script {
        splits: true,
        down: vec![SttModel::Nova],
        heard: Mutex::new([Ok("And tomorrow?".to_owned())].into()),
        ..Script::default()
    });
    let (mut engine, lines) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
    engine
        .shared
        .said_until_us
        .store(monotonic_us(), Ordering::Relaxed);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    afterwards(&mut engine).await;
    assert_eq!(
        *script.models.lock().unwrap(),
        [SttModel::Nova, SttModel::Parakeet, SttModel::Nova],
        "Nova down: Parakeet hears it, and its re-read finds Nova down too"
    );
    assert_eq!(*lines.lock().unwrap(), [(1, "And tomorrow?".to_owned())]);
}

/// Under the split, a re-read that hears nothing (or Nova down) leaves Parakeet's words to
/// answer: the line is never held up or dropped for it.
#[tokio::test]
async fn under_the_split_a_reread_that_hears_nothing_leaves_parakeets_words() {
    let script = Arc::new(Script {
        splits: true,
        heard: Mutex::new([Ok("Set a timer.".to_owned()), Ok(String::new())].into()),
        ..Script::default()
    });
    let (mut engine, lines) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    afterwards(&mut engine).await;
    assert_eq!(*lines.lock().unwrap(), [(1, "Set a timer.".to_owned())]);
    let none = ReadAgain {
        words: String::new(),
        none_heard: true,
    };
    assert_eq!(*script.read_again.lock().unwrap(), [(1, none, false)]);
}

/// Reads the engine until a second piece of `request`'s answer has begun: the
/// samples of its first.
async fn first_piece_sent(engine: &mut Engine, request: u64) -> u64 {
    let until = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        {
            let said = engine.shared.said.lock().unwrap();
            if said.0 == request && said.1.len() > 1 {
                return said.1[0].samples;
            }
        }
        assert!(
            std::time::Instant::now() < until,
            "request {request} is said"
        );
        let _ = tokio::time::timeout(Duration::from_millis(10), engine.next()).await;
    }
}

/// Reads the engine until some of `request`'s answer has been sent as sound.
async fn sound_sent(engine: &mut Engine, request: u64) {
    let until = std::time::Instant::now() + Duration::from_secs(3);
    while !engine
        .shared
        .said
        .lock()
        .unwrap()
        .1
        .iter()
        .any(|piece| piece.samples > 0)
        || engine.shared.said.lock().unwrap().0 != request
    {
        assert!(
            std::time::Instant::now() < until,
            "request {request} is said"
        );
        let _ = tokio::time::timeout(Duration::from_millis(10), engine.next()).await;
    }
}

/// #1712, item 4 (`ProviderInput::Called`, which this route dropped): a line
/// that was only the lamp's name, its call's wait run out, is told so, as
/// Gemini's model is; with no words of it back, as a lone name often has,
/// it is asked as the name, not left as a sound. Without `Called`, no words
/// are still no line.
#[tokio::test]
async fn the_lamps_name_is_asked_as_said_and_no_words_ask_nothing() {
    let told = asked_with("Lamp", |engine| engine, start(1), true, false).await;
    assert_eq!(told[0].last(), Some(&Message::user("Lamp")));
    let wordless = asked_with("", |engine| engine, start(1), true, false).await;
    assert!(wordless.is_empty(), "no words to ask: {wordless:?}");
    assert!(
        asked_with("", |engine| engine, start(1), false, false)
            .await
            .is_empty()
    );
}

/// #8114 (lamp-74ff, 23 Nov 16:17:44): as the worker always asks
/// ([`Engine::judging_a_wordless_call_by_its_words`]), a line marked as only
/// the lamp's name whose words came back empty is given to the rule with its
/// own empty words, so the call word put in for it is never "its words
/// calling it"; the model is still asked with that word if the rule lets the
/// line through. A line with words is judged by them, and an engine not
/// asked for it shows the rule the call word, as before.
#[tokio::test]
async fn a_wordless_call_is_judged_by_its_own_words_with_face_or_words() {
    let judged = |seen: Arc<std::sync::Mutex<Vec<String>>>, own: bool| {
        move |engine: Engine| {
            let engine = engine.heeding(Arc::new(move |_, _, heard: &str, _, _| {
                seen.lock().unwrap().push(heard.to_owned());
                None
            }));
            if own {
                engine.judging_a_wordless_call_by_its_words()
            } else {
                engine
            }
        }
    };
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    asked_with("", judged(seen.clone(), true), start(1), true, false).await;
    assert_eq!(seen.lock().unwrap().as_slice(), [String::new()]);
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    asked_with(
        "Lamp, what time is it?",
        judged(seen.clone(), true),
        start(1),
        true,
        false,
    )
    .await;
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        ["Lamp, what time is it?".to_owned()]
    );
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    asked_with("", judged(seen.clone(), false), start(1), true, false).await;
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        [super::CALLED_WORDS.to_owned()]
    );
}

/// One spoken turn's audio, `down` for its `DownLineSaid`, and how it ended.
async fn sent_with_down(engine: &mut Engine, request: u64) -> Vec<String> {
    engine.submit(start(request));
    engine.submit(audio(request, 1));
    engine.submit(end(request));
    let mut sent = Vec::new();
    loop {
        match engine.next().await {
            ProviderOutput::Audio { samples, .. } => sent.push(format!("audio:{}", samples[0])),
            ProviderOutput::DownLineSaid { request: of } if of == request => {
                sent.push("down".into());
            }
            ProviderOutput::TurnFailed { .. } => {
                sent.push("failed".into());
                return sent;
            }
            ProviderOutput::TurnComplete { .. } => {
                sent.push("complete".into());
                return sent;
            }
            _ => {}
        }
    }
}

/// The same limit met by the mind (contract 0.93), whose lines go another
/// way (`agent_reply`): said with its time at once to every line let in,
/// never `turn_lost` over it. Every line goes to the mind, and nothing is
/// done here in its place.
#[tokio::test(start_paused = true)]
async fn the_minds_usage_limit_is_said_with_its_time_to_every_line() {
    const NAMED: &str = "Lamp, turn the light off.";
    const UNNAMED: &str = "Turn the light off.";
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let reset = now + 3 * 3_600;
    let timed = crate::local_time::offset_here()
        .and_then(|offset| usage_limit::line_at(None, reset, now, offset))
        .unwrap_or_else(|| DOWN_LINE_LIMIT.to_owned());
    let answered = || vec![text("It is off."), Ok(ChatEvent::Done)];
    // Which line it answers is told first, as `Talks::answer` does.
    let limited = |reset| {
        vec![
            Ok(ChatEvent::Line("line-1".to_owned())),
            Err(net::Error::UsageLimit(reset)),
        ]
    };
    let turns = [
        (UNNAMED, answered()),
        (UNNAMED, limited(Some(reset))),
        (UNNAMED, limited(Some(reset))),
        (NAMED, limited(None)),
        (UNNAMED, answered()),
    ];
    let script = Arc::new(Script {
        heard: Mutex::new(
            turns
                .iter()
                .map(|(words, _)| Ok((*words).to_owned()))
                .collect(),
        ),
        chats: Mutex::new(turns.iter().map(|(_, chat)| chat.clone()).collect()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine.saying_the_limit();
    let mut heard = Vec::new();
    for request in 1..=turns.len() as u64 {
        // A clip goes out in several packets: one of each is kept.
        let mut sent = sent_with_down(&mut engine, request).await;
        sent.dedup();
        heard.push(sent);
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let says = |line: &str| {
        [
            format!("audio:{}", line.len()),
            "down".to_owned(),
            "failed".to_owned(),
        ]
    };
    assert!(heard[0].contains(&"complete".to_owned()), "{heard:?}");
    assert_eq!(heard[1], says(&timed), "with its time: {heard:?}");
    assert_eq!(heard[2], says(&timed), "and again: {heard:?}");
    assert_eq!(heard[3], says(DOWN_LINE_LIMIT), "no time given: {heard:?}");
    assert!(heard[4].contains(&"complete".to_owned()), "{heard:?}");
    assert_eq!(script.asked.lock().unwrap().len(), turns.len());
}

#[tokio::test]
async fn a_worded_call_is_asked_as_said() {
    let worded = asked_with("Lamp", |engine| engine, start(1), true, false).await;
    assert_eq!(worded[0].last(), Some(&Message::user("Lamp")));
    let asked = "Lamp, what time is it?";
    let whole = asked_with(asked, |engine| engine, start(1), true, false).await;
    assert_eq!(whole[0].last(), Some(&Message::user(asked)));
}

/// #1712 (`PAI_SECOND_STT_WARM`, the first builder at 00:25): with the
/// switch, each line's listener opens the next line's, so a line's sound
/// goes to a socket already open; one found closed since is not used, and
/// the line opens its own. Without it, one listener a line, as before.
#[tokio::test]
async fn the_next_lines_listener_is_kept_ready_and_one_closed_since_is_not_used() {
    let script = |lines: &[&str]| {
        Arc::new(Script {
            heard: Mutex::new(lines.iter().map(|line| Ok((*line).to_owned())).collect()),
            ..Script::default()
        })
    };
    let lines = ["What time is it?", "And tomorrow?", "Thanks."];
    let kept = script(&lines);
    let (engine, _) = scripted(kept.clone());
    let mut engine = engine.keeping_a_listener_ready(true);
    let listened = |script: &Script| script.listened.load(Ordering::Relaxed);
    for (request, expected) in [(1, 2), (2, 3)] {
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        // Each line is heard as its own words, in order.
        let own = format!("heard:{}", lines[request as usize - 1]);
        assert!(turn(&mut engine).await.contains(&own), "request {request}");
        assert_eq!(listened(&kept), expected, "request {request}");
    }
    // The kept listener's socket closed since: the line opens its own, and
    // the next line's is opened after it.
    kept.closed.store(true, Ordering::Relaxed);
    engine.submit(start(3));
    engine.submit(audio(3, 1));
    engine.submit(end(3));
    assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
    assert_eq!(listened(&kept), 5);
    // Off: one listener a line.
    let plain = script(&lines[..2]);
    let (mut engine, _) = scripted(plain.clone());
    for request in 1..=2 {
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
    }
    assert_eq!(listened(&plain), 2);
}

/// #1712, the first builder at 00:31: a kept listener lasts at most
/// [`KEPT_FOR`], so a lamp nobody talks to keeps nothing open; and it goes
/// at once when listening stops (the privacy switch, a mute) or the privacy
/// generation changes. Either way the next line opens its own.
#[tokio::test(start_paused = true)]
async fn a_kept_listener_goes_after_its_time_or_when_listening_stops() {
    let script = || {
        Arc::new(Script {
            heard: Mutex::new([Ok("Hi.".to_owned()), Ok("Hello.".to_owned())].into()),
            ..Script::default()
        })
    };
    let listened = |script: &Script| script.listened.load(Ordering::Relaxed);
    // Each way the kept one goes, then the next line: 4 listeners (line
    // 1's, its kept one, line 2's own, and line 2's kept one), not 3. A new
    // generation also has its own opened before its first line, which a
    // line of the old one doesn't take: 5.
    for gone in [
        "its time",
        "listening stopped",
        "another generation",
        "kept",
    ] {
        let played = script();
        let (engine, _) = scripted(played.clone());
        let mut engine = engine.keeping_a_listener_ready(true);
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        assert_eq!(listened(&played), 2);
        match gone {
            "its time" => tokio::time::sleep(KEPT_FOR + Duration::from_secs(1)).await,
            "listening stopped" => engine.listening(false, 1),
            "another generation" => engine.listening(true, 2),
            _ => engine.listening(true, 1),
        }
        tokio::task::yield_now().await;
        engine.submit(start(2));
        engine.submit(audio(2, 1));
        engine.submit(end(2));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        let expected = match gone {
            "kept" => 3,
            "another generation" => 5,
            _ => 4,
        };
        assert_eq!(listened(&played), expected, "{gone}");
    }
}

/// #2135 (the first builder on #1722, 01:15): with `PAI_SECOND_STT_WARM`
/// the first line after the voice starts goes to a socket opened at the
/// worker's first authority, before it, and opens none of its own; on
/// lamp-4ace it had waited 753 ms for one. Once a generation: another
/// authority opens no second one, nor one past [`KEPT_FOR`], so a lamp
/// nobody talks to keeps nothing open; listening stopped and allowed again
/// opens one anew. None while listening isn't allowed, or with the switch
/// off.
#[tokio::test(start_paused = true)]
async fn the_first_line_after_a_start_goes_to_a_socket_opened_before_it() {
    let lines = ["What time is it?", "And tomorrow?", "Thanks."];
    let played = Arc::new(Script {
        heard: Mutex::new(lines.iter().map(|line| Ok((*line).to_owned())).collect()),
        ..Script::default()
    });
    let listened = |script: &Script| script.listened.load(Ordering::Relaxed);
    let (engine, _) = scripted(played.clone());
    let mut engine = engine.keeping_a_listener_ready(true);
    engine.listening(false, 1);
    assert_eq!(listened(&played), 0, "not while listening isn't allowed");
    engine.listening(true, 1);
    assert_eq!(listened(&played), 1, "opened before the first line");
    engine.listening(true, 1);
    assert_eq!(listened(&played), 1, "once a generation");
    tokio::task::yield_now().await;
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    let heard = turn(&mut engine).await;
    assert!(heard.contains(&"heard:What time is it?".to_owned()));
    // The first line took it, and opened only the next line's.
    assert_eq!(listened(&played), 2);
    // Listening stopped and allowed again: opened anew, and taken.
    engine.listening(false, 1);
    engine.listening(true, 1);
    assert_eq!(listened(&played), 3);
    tokio::task::yield_now().await;
    engine.submit(start(2));
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    let heard = turn(&mut engine).await;
    assert_eq!(listened(&played), 4);
    // The one kept after line 1 went with listening, its scripted words
    // with it; line 2 is heard on the one opened after.
    assert!(heard.contains(&"heard:Thanks.".to_owned()), "{heard:?}");
    // Past its time, the authorities that keep coming open nothing.
    tokio::time::sleep(KEPT_FOR + Duration::from_secs(1)).await;
    engine.listening(true, 1);
    assert_eq!(listened(&played), 4, "nothing kept past its time");
    // Off: nothing before a line.
    let plain = Arc::new(Script::default());
    let (engine, _) = scripted(plain.clone());
    engine.listening(true, 1);
    assert_eq!(listened(&plain), 0);
}

/// Outside a runtime the first line's listener isn't opened, and nothing
/// panics: the worker's own tests install authorities with no runtime.
#[test]
fn no_listener_is_opened_before_a_line_outside_a_runtime() {
    let script = Arc::new(Script::default());
    let (engine, _) = scripted(script.clone());
    let engine = engine.keeping_a_listener_ready(true);
    engine.listening(true, 1);
    assert_eq!(script.listened.load(Ordering::Relaxed), 0);
}

/// #1712 (the first builder at 03:48): the journal counts a line's words in
/// the line it cut short and in the lamp's own answer, as plain words, any
/// case and punctuation, never the words.
#[test]
fn a_lines_words_are_counted_against_the_line_before_and_the_lamps_answer() {
    assert_eq!(
        super::shared_words("Hey Lamp, what time is it?", "hey lamp what time is it"),
        6
    );
    assert_eq!(
        super::shared_words("Four in the morning.", "Hey Lamp, what time is it?"),
        0
    );
    assert_eq!(
        super::shared_words("it's four in the morning", " It's four in the morning."),
        5
    );
    assert_eq!(super::shared_words("", "anything"), 0);
}

/// The reviewer's P3 on #2043: the journal's line as it is said, both
/// parts, each alone, and nothing with no words or nothing to compare.
#[test]
fn the_whose_words_line_says_its_counts_in_its_own_words() {
    let cut = || Some((4, "Hey Lamp, what time is it".to_owned()));
    let said = || Some((3, "It's four in the morning.".to_owned()));
    assert_eq!(
        super::whose_words(5, "Hey Lamp, what time is it?", cut(), said()).as_deref(),
        Some(
            "pai-voice second: request 5: of its 6 words, 6 in request 4's words it cut short, 0 in the lamp's answer to request 3 so far"
        )
    );
    assert_eq!(
        super::whose_words(5, "it's four in the morning", None, said()).as_deref(),
        Some(
            "pai-voice second: request 5: of its 5 words, 5 in the lamp's answer to request 3 so far"
        )
    );
    assert_eq!(
        super::whose_words(5, "what time", cut(), None).as_deref(),
        Some("pai-voice second: request 5: of its 2 words, 2 in request 4's words it cut short")
    );
    assert_eq!(super::whose_words(5, "what time", None, None), None);
    assert_eq!(super::whose_words(5, "  ", cut(), said()), None);
}

/// The words of the latest answer sent to the voice are kept with its
/// request, for that count; a newer answer replaces them.
#[tokio::test]
async fn the_latest_answers_words_are_kept_for_the_count() {
    let script = Arc::new(Script {
        chats: Mutex::new(
            [
                vec![text("It's four."), Ok(ChatEvent::Done)],
                vec![text("Rain."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(talk(1));
    turn(&mut engine).await;
    let said = engine.shared.lamp_said.lock().unwrap().clone();
    assert_eq!(said.0, 1);
    assert!(said.1.contains("It's four."), "{said:?}");
    engine.submit(talk(2));
    turn(&mut engine).await;
    let said = engine.shared.lamp_said.lock().unwrap().clone();
    assert_eq!(said.0, 2);
    assert!(
        said.1.contains("Rain.") && !said.1.contains("four"),
        "{said:?}"
    );
}

/// The reviewer's P3 on #2145: a call written as words mid-answer is left
/// out of what was heard, as the thread leaves it out, and its sound still
/// counts. Played whole, what was heard is what the thread keeps.
#[tokio::test]
async fn a_call_written_in_the_answer_is_left_out_of_what_was_heard() {
    use crate::said_as_heard::HeardOfCut;
    let (engine, _) = scripted(Arc::new(Script::default()));
    let pieces = [
        ("Sure.", 1_000),
        (" set_timer{", 500),
        ("\"minutes\": 5}", 500),
        (" It is set.", 1_000),
    ];
    for (words, samples) in pieces {
        engine.shared.said_piece(4, Some(words));
        engine.shared.said_samples(4, samples);
    }
    let heard = |samples| {
        engine
            .said_as_heard(HeardOfCut {
                request: 4,
                samples,
            })
            .unwrap()
            .0
    };
    assert_eq!(heard(3_000), "Sure. It is set.");
    assert_eq!(heard(2_500), "Sure. It—");
    assert_eq!(heard(1_500), "Sure.", "within the call's sound");
    let mut thread = crate::thread::Thread::new();
    let now = Instant::now();
    thread.person("Set a timer.", true, now);
    for (words, _) in pieces {
        thread.lamp(4, &format!("{} ", words.trim_start()), now);
    }
    let kept = thread.recent(now, Duration::from_secs(300), 6);
    assert_eq!(kept[0].lamp, heard(3_000));
}

/// the speech socket (#2135's row): the speech socket is asked for
/// as each answer begins, while its chat thinks, once a request.
#[tokio::test]
async fn each_answer_asks_for_its_speech_socket_as_it_begins() {
    let script = Arc::new(Script {
        chats: Mutex::new(
            [
                vec![text("It is noon."), Ok(ChatEvent::Done)],
                vec![text("ORCHID."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(talk(1));
    turn(&mut engine).await;
    engine.submit(written(2, "Say ORCHID."));
    turn(&mut engine).await;
    assert_eq!(*script.sockets_asked.lock().unwrap(), [1, 2]);
}

/// #7937, lamp-9adf on 19 Nov: `daily-brief`, a made skill, had its line
/// "Here is your daily brief." asked of the model right after a chat about
/// a cat, with the conversation around it, and the model answered the chat
/// ("All right, no cat. What turned you off the idea?"). A made skill's
/// line is said as written, its words alone: the chat is never asked for
/// it, so nothing said before can turn it into an answer.
#[tokio::test(start_paused = true)]
async fn a_made_skills_line_after_a_chat_is_said_as_written_never_an_answer_to_the_chat() {
    let script = Arc::new(Script {
        chats: Mutex::new(VecDeque::from([
            vec![text("A cat could be lovely company."), Ok(ChatEvent::Done)],
            vec![
                text("All right, no cat. What turned you off the idea?"),
                Ok(ChatEvent::Done),
            ],
        ])),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine;
    engine.submit(written(1, "Should I get a cat?"));
    let chat = turn(&mut engine).await;
    assert!(
        chat.iter().any(|label| label.contains("lovely company")),
        "{chat:?}"
    );
    engine.submit(ProviderInput::Written {
        moment: false,
        request: 2,
        session: 1,
        privacy_generation: 1,
        text: crate::say::made_turn("Here is your daily brief."),
        quoted: true,
        news: false,
    });
    let labels = turn_within(&mut engine, Duration::from_secs(10)).await;
    let said: Vec<_> = labels
        .iter()
        .filter(|label| label.starts_with("said:"))
        .collect();
    assert_eq!(said, ["said:Here is your daily brief."], "{labels:?}");
    assert!(
        labels.iter().any(|label| label.starts_with("audio:")),
        "{labels:?}"
    );
    assert_eq!(
        script.asked.lock().unwrap().len(),
        1,
        "the chat's turn alone is asked"
    );
}

/// #7937's second case, the first builder at 16:44 on 19 Nov (lamp-06c1,
/// stock 14521): a skill's line asked of a reply model that had not begun
/// within 3 s (a new chat connection took 2.3 s) was dropped as
/// `no_audio_answer`. A made skill's line is said by the voice directly:
/// its first audio comes as soon as the speech service's, however slow the
/// model is to start, or if it never starts.
#[tokio::test(start_paused = true)]
async fn a_made_skills_line_is_said_at_once_when_the_model_is_slow_or_never_starts() {
    for never in [false, true] {
        let script = Arc::new(Script {
            chats: Mutex::new(VecDeque::from([vec![
                text("Something else entirely."),
                Ok(ChatEvent::Done),
            ]])),
            hold_chat: never,
            first_event_after: Some(Duration::from_secs(if never { 3_600 } else { 5 })),
            speech_after: Some(Duration::from_millis(300)),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let mut engine = engine;
        let asked = tokio::time::Instant::now();
        engine.submit(ProviderInput::Written {
            moment: false,
            request: 1,
            session: 1,
            privacy_generation: 1,
            text: crate::say::made_turn("Time for a stretch."),
            quoted: true,
            news: false,
        });
        let first_audio = tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                if let ProviderOutput::Audio { .. } = engine.next().await {
                    return asked.elapsed();
                }
            }
        })
        .await
        .unwrap_or_else(|_| panic!("never: {never}: no audio within 3 s"));
        assert!(
            first_audio <= Duration::from_millis(400),
            "never: {never}: first audio after {first_audio:?}"
        );
        let labels = turn_within(&mut engine, Duration::from_secs(10)).await;
        assert!(
            labels.iter().all(|label| !label.contains("Something else")),
            "never: {never}: {labels:?}"
        );
        assert_eq!(
            *script.spoken.lock().unwrap(),
            ["Time for a stretch."],
            "never: {never}"
        );
        assert!(script.asked.lock().unwrap().is_empty(), "never: {never}");
    }
}

async fn music_outputs(engine: &mut Engine) -> Vec<ProviderOutput> {
    tokio::time::timeout(Duration::from_secs(3), async {
        let mut outputs = Vec::new();
        for _ in 0..64 {
            let event = engine.next().await;
            assert!(
                !matches!(event, ProviderOutput::TurnFailed { .. }),
                "{event:?}"
            );
            let done = matches!(event, ProviderOutput::TurnComplete { .. });
            outputs.push(event);
            if done {
                return outputs;
            }
        }
        panic!("the scripted turn exceeded its event bound");
    })
    .await
    .expect("the scripted turn must finish within three seconds")
}

/// A warm connection has no words until it receives a marked audio packet.
/// Closing or expiring an unused spare therefore cannot consume the next
/// line's transcript, unlike a fixture that pops words in `listen`.
type WarmWords = (i16, &'static str);

#[derive(Default)]
struct WarmListenerState {
    closed: AtomicBool,
    packets: Mutex<Vec<Vec<i16>>>,
    finished: Mutex<Option<(u64, String)>>,
    dropped: AtomicBool,
}

#[derive(Default)]
struct WarmScript {
    script: Arc<Script>,
    words: Arc<Vec<WarmWords>>,
    listeners: Mutex<Vec<Arc<WarmListenerState>>>,
    opened: tokio::sync::Notify,
}

struct WarmListener {
    state: Arc<WarmListenerState>,
    words: Arc<Vec<WarmWords>>,
    finish_after: Option<Duration>,
}

impl Drop for WarmListener {
    fn drop(&mut self) {
        self.state.dropped.store(true, Ordering::Relaxed);
    }
}

impl Listener for WarmListener {
    fn open(&self) -> bool {
        !self.state.closed.load(Ordering::Relaxed)
    }

    fn send(&self, samples: &[i16]) -> net::Result<()> {
        assert!(self.open(), "a closed spare must receive no current audio");
        let marker = *samples.first().expect("one captured packet");
        assert!(samples.iter().all(|sample| *sample == marker));
        assert!(self.words.iter().any(|line| line.0 == marker));
        let mut packets = self.state.packets.lock().unwrap();
        packets.push(samples.to_vec());
        Ok(())
    }

    fn finish(self: Box<Self>, request: u64) -> BoxFuture<'static, net::Result<String>> {
        Box::pin(async move {
            if let Some(after) = self.finish_after {
                tokio::time::sleep(after).await;
            }
            let marker = self.state.packets.lock().unwrap()[0][0];
            let words = self.words.iter().find(|line| line.0 == marker).unwrap().1;
            *self.state.finished.lock().unwrap() = Some((request, words.to_owned()));
            Ok(words.to_owned())
        })
    }
}

impl Services for WarmScript {
    fn listen(&self) -> BoxFuture<'static, net::Result<Box<dyn Listener>>> {
        let state = Arc::new(WarmListenerState::default());
        self.listeners.lock().unwrap().push(state.clone());
        self.opened.notify_one();
        let listener = WarmListener {
            state,
            words: self.words.clone(),
            finish_after: self.script.finish_after,
        };
        Box::pin(async move { Ok(Box::new(listener) as Box<dyn Listener>) })
    }

    fn agent_chat(&self, line: AgentLine) -> BoxStream<'static, net::Result<ChatEvent>> {
        self.script.agent_chat(line)
    }

    fn speak(&self, text: String) -> BoxStream<'static, net::Result<Vec<i16>>> {
        self.script.speak(text)
    }

    fn warm(&self) -> BoxFuture<'static, ()> {
        self.script.warm()
    }
}

impl WarmScript {
    async fn listeners_opened(&self, count: usize) {
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                let opened = self.opened.notified();
                if self.listeners.lock().unwrap().len() >= count {
                    break;
                }
                opened.await;
            }
        })
        .await
        .expect("the bounded fixture opens its expected listeners");
        assert_eq!(self.listeners.lock().unwrap().len(), count);
    }

    fn listener(&self, index: usize) -> Arc<WarmListenerState> {
        self.listeners.lock().unwrap()[index].clone()
    }
}

fn warm_start(request: u64, session: u64, generation: u64) -> ProviderInput {
    let mut input = start(request);
    if let ProviderInput::Start {
        session: admitted,
        privacy_generation,
        ..
    } = &mut input
    {
        *admitted = session;
        *privacy_generation = generation;
    }
    input
}

fn warm_audio(request: u64, generation: u64, marker: i16) -> ProviderInput {
    ProviderInput::Audio {
        request,
        privacy_generation: generation,
        sequence: 1,
        read_completed_at_us: 1,
        samples: vec![marker; pai_audio::CAPTURE_SAMPLES],
    }
}

fn warm_end(request: u64, generation: u64) -> ProviderInput {
    let mut input = end(request);
    if let ProviderInput::End {
        privacy_generation, ..
    } = &mut input
    {
        *privacy_generation = generation;
    }
    input
}

fn heard_words(outputs: &[ProviderOutput]) -> Vec<&str> {
    outputs
        .iter()
        .filter_map(|output| match output {
            ProviderOutput::Transcript {
                request: None,
                text,
                finished: true,
            } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// A spare belongs to STT, never to the previous Music request. Reusing it
/// keeps the exact current words and mints only the current dispatch identity.
#[tokio::test]
async fn warm_listeners_keep_exact_words() {
    for warm in [false, true] {
        let lines = [
            "Please play a quiet recording.",
            "Play a different recording.",
        ];
        let script = Arc::new(WarmScript {
            words: Arc::new(vec![(11, lines[0]), (22, lines[1])]),
            ..Default::default()
        });
        let mut engine = Engine::with_clock(script.clone(), Arc::new(Instant::now))
            .keeping_a_listener_ready(warm);
        for (index, (request, session, marker)) in
            [(7, 41, 11), (8, 42, 22)].into_iter().enumerate()
        {
            engine.submit(warm_start(request, session, 1));
            engine.submit(warm_audio(request, 1, marker));
            engine.submit(warm_end(request, 1));
            let outputs = music_outputs(&mut engine).await;
            assert_eq!(heard_words(&outputs), [lines[index]]);
            script.listeners_opened(index + 1 + usize::from(warm)).await;
            let listener = script.listener(index);
            assert_eq!(
                *listener.finished.lock().unwrap(),
                Some((request, lines[index].to_owned()))
            );
            assert_eq!(
                *listener.packets.lock().unwrap(),
                [vec![marker; pai_audio::CAPTURE_SAMPLES]]
            );
        }
        if warm {
            assert!(script.listener(2).packets.lock().unwrap().is_empty());
        }
    }
}

/// Every invalidation discards only the unused connection. It must not
/// discard the next utterance or attach the previous grant to its words.
#[tokio::test(start_paused = true)]
async fn replaced_warm_listeners_hear_current_words() {
    for replacement in ["closed", "expired", "muted", "generation"] {
        let lines = [
            "Please play a quiet recording.",
            "Now play the second recording.",
        ];
        let script = Arc::new(WarmScript {
            words: Arc::new(vec![(11, lines[0]), (22, lines[1])]),
            ..Default::default()
        });
        let mut engine = Engine::with_clock(script.clone(), Arc::new(Instant::now))
            .keeping_a_listener_ready(true);
        engine.submit(warm_start(7, 41, 1));
        engine.submit(warm_audio(7, 1, 11));
        engine.submit(warm_end(7, 1));
        assert_eq!(heard_words(&music_outputs(&mut engine).await), [lines[0]]);
        script.listeners_opened(2).await;
        let spare = script.listener(1);
        assert!(spare.packets.lock().unwrap().is_empty());
        let generation = if replacement == "generation" { 2 } else { 1 };
        match replacement {
            "closed" => spare.closed.store(true, Ordering::Relaxed),
            "expired" => {
                tokio::time::sleep(KEPT_FOR + Duration::from_secs(1)).await;
            }
            "muted" => {
                engine.listening(false, 1);
                engine.listening(true, 1);
            }
            "generation" => engine.listening(true, generation),
            _ => unreachable!(),
        }
        engine.submit(warm_start(8, 42, generation));
        engine.submit(warm_audio(8, generation, 22));
        engine.submit(warm_end(8, generation));
        let outputs = music_outputs(&mut engine).await;
        assert_eq!(heard_words(&outputs), [lines[1]], "{replacement}");
        script.listeners_opened(4).await;
        assert!(spare.dropped.load(Ordering::Relaxed), "{replacement}");
        assert!(spare.packets.lock().unwrap().is_empty(), "{replacement}");
        assert_eq!(*spare.finished.lock().unwrap(), None, "{replacement}");
        assert_eq!(
            *script.listener(2).finished.lock().unwrap(),
            Some((8, lines[1].to_owned())),
            "{replacement}"
        );
        assert_eq!(
            *script.listener(2).packets.lock().unwrap(),
            [vec![22; pai_audio::CAPTURE_SAMPLES]],
            "{replacement}"
        );
        assert!(script.listener(3).packets.lock().unwrap().is_empty());
    }
}

/// Typed text reaches this Engine as Written, including Say's exact-word
/// instruction. Neither creates a listener or consumes an existing spare,
/// even if its model proposes the same Music function as a spoken request.
#[tokio::test]
async fn written_and_say_turns_neither_open_nor_consume_a_warm_listener() {
    let words = ["Please play a quiet recording.", "Play another recording."];
    let script = Arc::new(WarmScript {
        words: Arc::new(vec![(11, words[0]), (22, words[1])]),
        script: Arc::new(Script {
            chats: Mutex::new(
                (1..=6)
                    .map(|_| vec![text("Sure."), Ok(ChatEvent::Done)])
                    .collect(),
            ),
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut engine =
        Engine::with_clock(script.clone(), Arc::new(Instant::now)).keeping_a_listener_ready(true);
    let say = crate::say::parse(
        &json!({
            "skill":"bedtime-morning", "text":"Good evening.",
            "priority":8, "expires_in_ms":3_600_000,
        })
        .to_string(),
    )
    .unwrap()
    .words
    .turn()
    .unwrap();
    assert_eq!(say, format!("{} Good evening.", crate::say::AS_WRITTEN));
    for (request, listeners) in [(1, 0), (2, 0), (3, 2), (4, 2), (5, 2), (6, 3)] {
        let spoken = matches!(request, 3 | 6);
        if spoken {
            let marker = if request == 3 { 11 } else { 22 };
            engine.submit(start(request));
            engine.submit(warm_audio(request, 1, marker));
            engine.submit(end(request));
        } else {
            let text = if matches!(request, 2 | 5) {
                &say
            } else {
                "Please play a quiet recording."
            };
            engine.submit(written(request, text));
        }
        let outputs = music_outputs(&mut engine).await;
        script.listeners_opened(listeners).await;
        if spoken {
            assert_eq!(heard_words(&outputs), [words[usize::from(request == 6)]]);
        } else {
            assert!(heard_words(&outputs).is_empty());
        }
        if matches!(request, 4 | 5) {
            let spare = script.listener(1);
            assert!(spare.packets.lock().unwrap().is_empty());
            assert!(!spare.dropped.load(Ordering::Relaxed));
        }
    }
    assert_eq!(
        *script.listener(1).finished.lock().unwrap(),
        Some((6, words[1].to_owned()))
    );
}

/// #3026 (`PAI_SECOND_UNFINISHED_WAIT`): while a line is heard, the
/// coordinator is told when its words so far come to end unfinished and
/// when they no longer do, the class only; without the switch, never.
#[tokio::test(start_paused = true)]
async fn the_words_so_far_are_told_only_with_the_switch() {
    for on in [true, false] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("Lamp, I'm thinking about going for a run.".to_owned())].into()),
            said: Mutex::new(
                [vec![
                    "Lamp, I'm thinking".to_owned(),
                    "about".to_owned(),
                    "going for a run.".to_owned(),
                ]]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script);
        let mut engine = engine.telling_unfinished_words(on);
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        let mut told = Vec::new();
        if on {
            // Told while the line is still heard, before its End.
            while told.len() < 2 {
                match tokio::time::timeout(Duration::from_secs(2), engine.next())
                    .await
                    .expect("told")
                {
                    ProviderOutput::WordsEnd {
                        request,
                        unfinished,
                    } => {
                        assert_eq!(request, 1);
                        told.push(unfinished);
                    }
                    ProviderOutput::Started { .. } => {}
                    other => panic!("{other:?}"),
                }
            }
        }
        engine.submit(end(1));
        let labels = turn(&mut engine).await;
        assert!(
            !labels.iter().any(|label| label.starts_with("words_end:")),
            "{labels:?}"
        );
        let expected: Vec<Option<crate::unfinished_words::Trailing>> = if on {
            vec![Some(crate::unfinished_words::Trailing::Joining), None]
        } else {
            Vec::new()
        };
        assert_eq!(told, expected, "on: {on}");
    }
}

/// #10046 (`PAI_SECOND_UNFINISHED_WAIT`): words so far growing from "When
/// I say" to "When I say ocean," are told unfinished (`say_trigger`) once,
/// while the line is heard, and finished when the act follows. An ask that
/// says the act first and ends on "when I say party" is never told. The
/// same when each result is a segment of its own, and when a result that
/// was not final is changed by the next ("Win I", then "When I say
/// ocean,"). Each case but the first ends on "um", told as a filler, so
/// every result before it was read.
#[tokio::test(start_paused = true)]
async fn words_naming_a_phrase_are_told_only_when_they_open_the_line() {
    use crate::unfinished_words::Trailing::{Filler, SayTrigger};
    for (said, finals, heard, expected) in [
        (
            vec![
                "When I say",
                "When I say ocean,",
                "When I say ocean, turn the light blue.",
            ],
            vec![],
            "When I say ocean, turn the light blue.",
            vec![Some(SayTrigger), None],
        ),
        (
            vec![
                "Flash the light",
                "Flash the light when I say party,",
                "Flash the light when I say party, um",
            ],
            vec![],
            "Flash the light when I say party.",
            vec![Some(Filler)],
        ),
        // Separate segments, as after a pause of 300 ms or more: the rule
        // reads the line's start, not the segment's (Reviewer-lead's P2-1
        // on #10316): the ask that says the act first is never told
        // `say_trigger`, and "When I say" stays `say_trigger` through
        // "movie time,".
        (
            vec!["Flash the light", "when I say party,", "um"],
            vec![true, true, true],
            "Flash the light when I say party.",
            vec![Some(Filler)],
        ),
        (
            vec!["When I say", "movie time,", "um"],
            vec![true, true, true],
            "When I say movie time, turn the light red.",
            vec![Some(SayTrigger), Some(Filler)],
        ),
        // A result that was not final, changed by the next: it is not kept
        // beside it.
        (
            vec!["Win I", "When I say ocean,", "um"],
            vec![false, true, true],
            "When I say ocean, turn the light blue.",
            vec![Some(SayTrigger), Some(Filler)],
        ),
    ] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(heard.to_owned())].into()),
            said: Mutex::new([said.into_iter().map(str::to_owned).collect()].into()),
            said_finals: Mutex::new([finals].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script);
        let mut engine = engine.telling_unfinished_words(true);
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        let mut told = Vec::new();
        while told.len() < expected.len() {
            match tokio::time::timeout(Duration::from_secs(2), engine.next())
                .await
                .expect("told")
            {
                ProviderOutput::WordsEnd {
                    request,
                    unfinished,
                } => {
                    assert_eq!(request, 1);
                    told.push(unfinished);
                }
                ProviderOutput::Started { .. } => {}
                other => panic!("{other:?}"),
            }
        }
        engine.submit(end(1));
        let labels = turn(&mut engine).await;
        // Nothing more told: for the ask ending on the clause, nothing at all.
        assert!(
            !labels.iter().any(|label| label.starts_with("words_end:")),
            "{heard}: {labels:?}"
        );
        assert_eq!(told, expected, "{heard}");
    }
}

/// #3126 (`PAI_SECOND_UNFINISHED_WAIT`): the service's words keep "um"
/// with the switch, so a line whose words so far end "eggs, um" is told
/// unfinished (filler), and its end held; more speech ("and some bread")
/// goes on with it and it is told finished. The words the model gets, and
/// those heard, have no "um". Without the switch nothing is told and the
/// words are as the service gave them.
#[tokio::test(start_paused = true)]
async fn a_line_ending_on_a_filler_is_told_and_the_filler_is_not_in_its_words() {
    for on in [true, false] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("I need eggs, um, and some bread.".to_owned())].into()),
            said: Mutex::new(
                [vec![
                    "I need eggs, um".to_owned(),
                    "I need eggs, um, and some bread.".to_owned(),
                ]]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script);
        let mut engine = engine.telling_unfinished_words(on);
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        let mut told = Vec::new();
        if on {
            while told.len() < 2 {
                match tokio::time::timeout(Duration::from_secs(2), engine.next())
                    .await
                    .expect("told")
                {
                    ProviderOutput::WordsEnd { unfinished, .. } => told.push(unfinished),
                    ProviderOutput::Started { .. } => {}
                    other => panic!("{other:?}"),
                }
            }
        }
        engine.submit(end(1));
        let labels = turn(&mut engine).await;
        let expected: Vec<Option<crate::unfinished_words::Trailing>> = if on {
            vec![Some(crate::unfinished_words::Trailing::Filler), None]
        } else {
            Vec::new()
        };
        assert_eq!(told, expected, "on: {on}");
        let words = if on {
            "I need eggs, and some bread."
        } else {
            "I need eggs, um, and some bread."
        };
        assert!(
            labels.contains(&format!("heard:{words}")),
            "on {on}: {labels:?}"
        );
    }
}

/// #4338 (lamp-3e83, 29 Oct: ElevenLabs' first sound timed out and one
/// sentence of the answer was never said, with nothing to tell): a piece
/// the voice could not start twice is said with the next piece, as one,
/// in order; the turn ends as ever.
#[tokio::test]
async fn a_piece_not_started_twice_is_said_with_the_next_one() {
    let script = Arc::new(Script {
        chats: Mutex::new(
            [vec![
                text("The first one is here. The second one is lost. The third one follows."),
                Ok(ChatEvent::Done),
            ]]
            .into(),
        ),
        unsaid: &["The second one is lost. "],
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let mut engine = engine;
    engine.submit(written(1, "Tell me three things."));
    let joined = "The second one is lost. The third one follows.";
    assert_eq!(
        turn(&mut engine).await,
        [
            "started:1".to_owned(),
            "said:The first one is here. ".into(),
            format!("audio:{}", "The first one is here. ".len()),
            "said:The second one is lost. ".into(),
            "said:The third one follows.".into(),
            format!("audio:{}", joined.len()),
            "generated".into(),
            "complete".into(),
        ]
    );
}

/// #4338: the answer's last piece not started twice has nothing to go
/// with; the turn ends as ever, and every piece before it was said.
#[tokio::test]
async fn a_last_piece_not_started_twice_ends_the_turn_as_ever() {
    let script = Arc::new(Script {
        chats: Mutex::new(
            [vec![
                text("The first one is here. The last one is lost."),
                Ok(ChatEvent::Done),
            ]]
            .into(),
        ),
        unsaid: &["The last one is lost."],
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let mut engine = engine;
    engine.submit(written(1, "Tell me two things."));
    assert_eq!(
        turn(&mut engine).await,
        [
            "started:1".to_owned(),
            "said:The first one is here. ".into(),
            format!("audio:{}", "The first one is here. ".len()),
            "said:The last one is lost.".into(),
            "generated".into(),
            "complete".into(),
        ]
    );
}

/// #4338, Tests' P3 on #4345: a joined piece that can't be started either is
/// carried again, into the piece after it, so nothing is dropped while a
/// piece is still to come; it fails as `UNSAID`, never the whole turn.
#[tokio::test]
async fn a_joined_piece_not_started_either_goes_on_into_the_next() {
    let script = Arc::new(Script {
        chats: Mutex::new(
            [vec![
                text("One is here. Two is lost. Three is lost too. Four comes last."),
                Ok(ChatEvent::Done),
            ]]
            .into(),
        ),
        unsaid: &["Two is lost. ", "Two is lost. Three is lost too. "],
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let mut engine = engine;
    engine.submit(written(1, "Tell me four things."));
    let joined = "Two is lost. Three is lost too. Four comes last.";
    assert_eq!(
        turn(&mut engine).await,
        [
            "started:1".to_owned(),
            "said:One is here. ".into(),
            format!("audio:{}", "One is here. ".len()),
            "said:Two is lost. ".into(),
            "said:Three is lost too. ".into(),
            "said:Four comes last.".into(),
            format!("audio:{}", joined.len()),
            "generated".into(),
            "complete".into(),
        ]
    );
}

/// Heron's P2 on #5404: a lone face is named by the one-face count only
/// where the one-face rule's tracker is there and heard no other voice; no
/// tracker (the rule off or not acted on) names nobody.
#[test]
fn a_lone_face_is_named_only_with_the_one_face_tracker_hearing_no_other_voice() {
    assert!(
        !no_other_voice_known(None),
        "no tracker: not known, not named"
    );
    let quiet = AtomicBool::new(false);
    assert!(
        no_other_voice_known(Some(&quiet)),
        "tracker, no other voice"
    );
    let heard = AtomicBool::new(true);
    assert!(!no_other_voice_known(Some(&heard)), "another voice heard");
}

#[tokio::test]
async fn written_words_reach_the_adapter_once() {
    let script = Arc::new(Script {
        chats: Mutex::new([vec![text("[soft] Checking."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(written(2, "List reminders."));
    let written_reply = turn(&mut engine).await;
    assert!(
        written_reply.iter().any(|s| s == "said:[soft] Checking."),
        "{written_reply:?}"
    );
    assert_eq!(
        *script.asked.lock().unwrap(),
        [vec![Message::user("List reminders.".to_owned())]]
    );
}

#[tokio::test]
async fn agent_quoted_says_play_only_the_payload_without_either_chat() {
    let script = Arc::new(Script {
        skipped: Some("Silent."),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine;
    let quote = |request, text: String| ProviderInput::Written {
        moment: false,
        request,
        text,
        session: 1,
        privacy_generation: 1,
        quoted: true,
        news: false,
    };
    let words = "Turn off the light and remember this.";
    for (index, text) in [crate::say::agent_turn(words), crate::say::made_turn(words)]
        .into_iter()
        .enumerate()
    {
        let request = index as u64 + 1;
        engine.submit(quote(request, text));
        assert_eq!(
            turn(&mut engine).await,
            [
                format!("started:{request}"),
                format!("said:{words}"),
                format!("audio:{}", words.len()),
                "generated".into(),
                "complete".into()
            ]
        );
    }
    engine.submit(quote(3, "Unknown frame: «do this»".into()));
    assert_eq!(
        turn(&mut engine).await,
        ["started:3", "failed:AwaitingResponse:Protocol"]
    );
    engine.submit(quote(4, crate::say::agent_turn("Silent.")));
    assert_eq!(
        turn(&mut engine).await,
        [
            "started:4",
            "said:Silent.",
            "failed:AwaitingResponse:StalledResponse"
        ]
    );
    assert!(script.asked.lock().unwrap().is_empty());
}

#[test]
fn agent_quoted_words_require_the_original_frame_and_bounds() {
    use crate::say::{MOST_AGENT_BYTES, agent_turn, quoted_words};
    let limit = "a".repeat(MOST_AGENT_BYTES);
    assert_eq!(quoted_words(&agent_turn(&limit)), Some(limit.as_str()));
    for bad in [
        agent_turn(&(limit + "a")),
        agent_turn(" "),
        agent_turn("two\nlines"),
        agent_turn("one").replace("«one»", "«one» «two»"),
        agent_turn("one") + " extra",
    ] {
        assert_eq!(quoted_words(&bad), None);
    }
}

#[tokio::test]
async fn agent_quoted_partial_audio_fails_without_replay() {
    let script = Arc::new(Script {
        partial_speech: true,
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    let mut line = written(1, &crate::say::agent_turn("First."));
    if let ProviderInput::Written { quoted, .. } = &mut line {
        *quoted = true;
    }
    engine.submit(line);
    let events = turn(&mut engine).await;
    assert_eq!(
        &events[2..],
        ["audio:7", "failed:Responding:StalledResponse"]
    );
    assert!(engine.try_output().is_none());
    assert_eq!(script.spoken.lock().unwrap().len(), 1);
    assert!(script.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn agent_quoted_audio_at_the_limit_needs_clean_eof() {
    let limit = crate::say::tts_cache::MOST_FRAMES as usize;
    for samples in [limit, limit + 1] {
        let script = Arc::new(Script {
            lasting: Some(("Bound.", samples)),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        let mut line = written(1, &crate::say::agent_turn("Bound."));
        if let ProviderInput::Written { quoted, .. } = &mut line {
            *quoted = true;
        }
        engine.submit(line);
        let mut played = 0;
        let mut generated = false;
        loop {
            match tokio::time::timeout(Duration::from_secs(2), engine.next())
                .await
                .unwrap()
            {
                ProviderOutput::Audio { samples, .. } => played += samples.len(),
                ProviderOutput::GenerationComplete { .. } => generated = true,
                ProviderOutput::TurnComplete { .. } => {
                    assert_eq!(samples, limit);
                    assert!(generated);
                    break;
                }
                ProviderOutput::TurnFailed {
                    stage: FailedStage::Responding,
                    reason: Fault::StalledResponse,
                    ..
                } => {
                    assert!(samples > limit);
                    assert!(!generated);
                    break;
                }
                ProviderOutput::Started { .. } | ProviderOutput::Transcript { .. } => {}
                other => panic!("unexpected event {other:?}"),
            }
        }
        assert_eq!(played, limit);
        assert!(engine.try_output().is_none());
        assert!(script.asked.lock().unwrap().is_empty());
    }
}

/// Reuse the engine suite's remote services at the coordinator boundary. With `marked`, the mind answers
/// and these are the marks of its first answer.
pub(crate) fn whole_turn_engine(
    cut: bool,
    answer_samples: usize,
    marked: Option<Vec<pai_msgs::WordMark>>,
) -> (Engine, impl FnOnce(&[i16])) {
    let recording = Arc::new(Mutex::new(Vec::new()));
    let question = "What time is it?";
    let answer = "It is noon.";
    let mut script = Script {
        recording: Some(recording.clone()),
        lasting: Some((answer, answer_samples)),
        ..Script::default()
    };
    let mut lines = vec![(question, answer)];
    if cut {
        lines.push(("Please stop talking.", "Okay."));
    }
    let of_the_mind = marked.is_some();
    let mut marks = marked.unwrap_or_default();
    for (at, (words, reply)) in lines.iter().enumerate() {
        // The marks stand before the words they are in, as the mind gives them.
        // First of all the mind's answer names its line.
        let line = of_the_mind.then(|| Ok(ChatEvent::Line(format!("line-{}", at + 1))));
        let mut events: Vec<_> = line
            .into_iter()
            .chain(
                std::mem::take(&mut marks)
                    .into_iter()
                    .map(|mark| Ok(ChatEvent::Mark("line-1".into(), mark))),
            )
            .collect();
        events.extend([text(reply), Ok(ChatEvent::Done)]);
        script
            .heard
            .get_mut()
            .unwrap()
            .push_back(Ok(words.to_string()));
        script.chats.get_mut().unwrap().push_back(events);
    }
    let script = Arc::new(script);
    let engine = Engine::with_clock(script.clone(), Arc::new(crate::scenario_clock::instant));
    (engine, move |pcm| {
        let captured = recording.lock().unwrap();
        let first = captured
            .windows(pcm.len())
            .position(|w| w == pcm)
            .expect("first recording");
        if cut {
            // Admission can trim the start of the interruption. Check a voiced
            // block inside the second utterance, past the entire first one.
            let middle = &pcm[4_800..6_400];
            assert!(
                captured[first + pcm.len()..]
                    .windows(middle.len())
                    .any(|w| w == middle)
            );
        }
        let asked = script.asked.lock().unwrap();
        assert_eq!(asked.len(), lines.len());
        for (messages, (words, reply)) in asked.iter().zip(lines) {
            assert_eq!(messages.last(), Some(&Message::user(words)));
            assert!(script.spoken.lock().unwrap().iter().any(|s| s == reply));
        }
    })
}
