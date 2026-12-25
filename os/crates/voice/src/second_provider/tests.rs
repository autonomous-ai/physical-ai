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
mod remember_speaker;
mod settled_verdicts;
mod setup_input;
mod short_sound_name;
mod skill_yes_carry;
mod unplayed_join;
mod wake_not_name;
use futures_util::stream::{self, BoxStream};
use net::ToolCall;
use serde_json::json;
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

impl Services for Script {
    fn agent_chat(&self, line: AgentLine) -> BoxStream<'static, net::Result<ChatEvent>> {
        self.cuts.lock().unwrap().push(line.cut);
        self.unheard.lock().unwrap().push(line.unheard);
        self.care.lock().unwrap().push(line.care);
        self.asked
            .lock()
            .unwrap()
            .push(vec![Message::user(line.words)]);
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
            ProviderOutput::StepCallHeard { request } => (format!("step_call:{request}"), false),
            ProviderOutput::PersonTranscript { request, .. } => {
                (format!("person_transcript:{request}"), false)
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

#[tokio::test]
async fn a_spoken_turn_is_heard_then_said_sentence_by_sentence_in_order() {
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
        [
            "started:1".to_owned(),
            "heard:What time is it?".into(),
            "said:It is noon. ".into(),
            "audio:12".into(),
            "said:Enjoy lunch!".into(),
            "audio:12".into(),
            "generated".into(),
            "complete".into(),
        ]
    );
    assert_eq!(
        script.samples_heard.load(Ordering::Relaxed),
        3 * pai_audio::CAPTURE_SAMPLES
    );
    assert_eq!(
        script.asked.lock().unwrap()[0],
        [Message::user("What time is it?")]
    );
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

#[tokio::test]
async fn words_the_heed_holds_end_the_turn_unanswered() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Me.".to_owned())].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    type Judged = Vec<(u64, (u64, u64), String)>;
    let judged: Arc<Mutex<Judged>> = Arc::default();
    let seen = judged.clone();
    let mut engine = engine.heeding(Arc::new(move |request, said, heard, _, _| {
        seen.lock().unwrap().push((request, said, heard.to_owned()));
        Some("a busy room")
    }));
    engine.submit(start(1));
    for (sequence, at_us) in [(1, 7_000), (2, 7_010), (3, 7_020)] {
        let ProviderInput::Audio { samples, .. } = audio(1, sequence) else {
            unreachable!()
        };
        engine.submit(ProviderInput::Audio {
            request: 1,
            privacy_generation: 1,
            sequence,
            read_completed_at_us: at_us,
            samples,
        });
    }
    engine.submit(end(1));
    assert_eq!(
        turn(&mut engine).await,
        ["started:1", "heard:Me.", "complete"]
    );
    assert_eq!(
        *judged.lock().unwrap(),
        [(1, (7_000, 7_020), "Me.".to_owned())]
    );
    assert!(script.asked.lock().unwrap().is_empty());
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

/// #1155: a turn the heed holds is told held back, for the Policy's hello,
/// as the journal says it.
#[tokio::test]
async fn a_turn_the_heed_holds_is_told_held_back() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Me.".to_owned())].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let (mut engine, told) = telling(engine.heeding(Arc::new(|_, _, _, _, _| Some("a busy room"))));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    assert_eq!(
        turn(&mut engine).await,
        ["started:1", "heard:Me.", "complete"]
    );
    assert_eq!(
        *told.lock().unwrap(),
        [(1, pai_msgs::TurnVerdict::HeldBack)]
    );
}

/// Second on #1782: the verdict is told before the turn's words leave the
/// engine. When it is told, the turn's start, its words and its end are all
/// still waiting to be taken, so the policy can hear the verdict before the
/// words, and keeps it for them (`pai_policy::hello::Hello::verdict`).
#[tokio::test]
async fn a_held_verdict_is_told_before_its_words_are_taken() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Me.".to_owned())].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let (said, told) = tokio::sync::oneshot::channel();
    let said = Mutex::new(Some(said));
    let mut engine = engine
        .heeding(Arc::new(|_, _, _, _, _| Some("a busy room")))
        .telling_verdicts(Arc::new(move |request, verdict| {
            if let Some(said) = said.lock().unwrap().take() {
                let _ = said.send((request, verdict));
            }
        }));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    let verdict = tokio::time::timeout(Duration::from_secs(2), told)
        .await
        .expect("the verdict is told with nothing taken")
        .unwrap();
    assert_eq!(verdict, (1, pai_msgs::TurnVerdict::HeldBack));
    assert_eq!(
        turn(&mut engine).await,
        ["started:1", "heard:Me.", "complete"]
    );
}

/// #1155: a turn the heed lets out is told answered. With nothing that
/// judges turns, as on a route with the rule off, no verdict is told, nor
/// for a turn with nothing heard: the hello then counts the turn, as it
/// did before.
#[tokio::test]
async fn a_turn_the_heed_lets_out_is_told_answered_and_one_not_judged_is_not_told() {
    for heed in [true, false] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("What time is it?".to_owned()), Ok(String::new())].into()),
            chats: Mutex::new([vec![text("Noon."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script);
        let engine = if heed {
            engine.heeding(Arc::new(|_, _, _, _, _| None))
        } else {
            engine
        };
        let (mut engine, told) = telling(engine);
        for request in [1, 2] {
            engine.submit(start(request));
            engine.submit(audio(request, 1));
            engine.submit(end(request));
            let labels = turn(&mut engine).await;
            assert_eq!(
                labels.last().map(String::as_str),
                Some("complete"),
                "{labels:?}"
            );
        }
        let answered = [(1, pai_msgs::TurnVerdict::Answered)];
        let expected: &[_] = if heed { &answered } else { &[] };
        assert_eq!(*told.lock().unwrap(), expected, "with a heed: {heed}");
    }
}

/// #1712, the first builder at 16:43: the owner's ten lines at the desk on
/// lamp-4ace (15:56), as heard, five with the lamp's name and five without,
/// each said before the lamp's answer to the one before was out. In a busy
/// room every one is let out: the five without the name as the
/// conversation going on from the owner's last call, though the lamp never
/// got a word out. On the lamp, four of the five were held.
#[tokio::test(start_paused = true)]
async fn the_owners_ten_lines_are_let_out_though_each_answer_was_cut_by_the_next() {
    let _one = crate::provider_worker::tests::one_thread();
    let lines = [
        "Lamp, what time is this?",
        "Hey, Lamp. Watch the weather in Hanoi today.",
        "Set a timer for five minutes.",
        "What's the price of gold?",
        "Lamp, make the lights a bit warmer.",
        "Tell me a short joke.",
        "Lamp, who won the last Formula one race.",
        "Remind me to call the bank as 4.",
        "Lamp. How are you today?",
        "Thank you. Lynn.",
    ];
    *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
    {
        let mut room = crate::room_told::room().lock().unwrap();
        *room = crate::room_told::RoomTold::new();
        room.count_only_talk(true);
        // Three lines of the room's talk left alone a moment ago: busy.
        for request in 201..=203 {
            room.unanswered(request, pai_ipc::monotonic_us());
        }
        assert_eq!(
            room.at(pai_ipc::monotonic_us()),
            crate::room_told::Room::Busy
        );
    }
    let script = Arc::new(Script {
        heard: Mutex::new(lines.iter().map(|line| Ok(line.to_string())).collect()),
        // Every answer still to come when the next line begins.
        chats: Mutex::new(lines.iter().map(|_| vec![]).collect()),
        hold_chat: true,
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let heeding = Arc::new(Mutex::new(super::worker::Heeding::new(
        true, true, None, None,
    )));
    heeding.lock().unwrap().as_the_only_voice(true, false);
    type Verdicts = Arc<Mutex<Vec<(u64, Option<&'static str>)>>>;
    let verdicts: Verdicts = Arc::default();
    let (judge, kept) = (heeding.clone(), verdicts.clone());
    let mut engine = engine.heeding(Arc::new(move |request, said, heard, from, _| {
        let verdict = judge
            .lock()
            .ok()
            .and_then(|mut heeding| heeding.heed(request, said, heard, from));
        kept.lock().unwrap().push((request, verdict));
        verdict
    }));
    for request in 207..207 + lines.len() as u64 {
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        // A second on: its words are judged, and its answer has not begun.
        while let Ok(event) = tokio::time::timeout(Duration::from_secs(1), engine.next()).await {
            super::worker::keep(&event, None);
            assert!(
                !matches!(event, ProviderOutput::Audio { .. }),
                "nothing is said"
            );
        }
    }
    let verdicts = verdicts.lock().unwrap();
    assert_eq!(verdicts.len(), lines.len());
    for (request, verdict) in verdicts.iter() {
        assert_eq!(*verdict, None, "request {request} was held");
    }
    *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
}

/// #7267: a turn whose chat failed says `error` with the fault's
/// category, never its text.
#[tokio::test(start_paused = true)]
async fn a_failed_turn_says_its_fault_as_an_error_code() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What's the weather?".to_owned())].into()),
        chats: Mutex::new([vec![Err(net::Error::Status(429))]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let decided = Arc::new(Mutex::new(Vec::new()));
    let kept = decided.clone();
    let mut engine = engine.telling_decisions(Arc::new(move |decision| {
        kept.lock().unwrap().push(decision);
    }));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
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
        chats: Mutex::new(
            [
                vec![text("Noon."), Ok(ChatEvent::Done)],
                vec![text("Hi."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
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
    let mut slow = waiting(Some(Duration::from_millis(2_000)), answer());
    spoken_turn(&mut slow);
    assert_eq!(
        times_of(&mut slow).await,
        (Some([true, false, true, true]), true)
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
async fn a_speech_to_text_stream_lost_mid_line_fails_that_turn_and_the_next_is_answered() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("never heard whole".to_owned()),
                Ok("What time is it?".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new([vec![text("It is noon."), Ok(ChatEvent::Done)]].into()),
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
    assert!(next.contains(&"said:It is noon.".to_owned()), "{next:?}");
    assert!(
        !next.iter().any(|label| label.starts_with("failed")),
        "{next:?}"
    );
    assert!(
        !script
            .asked
            .lock()
            .unwrap()
            .iter()
            .flatten()
            .any(|message| format!("{message:?}").contains("never heard whole")),
        "nothing of the lost line is asked"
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

/// #8772, `PAI_SHORT_REPLIES_CARRY` (lamp-74ff, 26 Nov 21:00, a doubling
/// game): "Two." after the lamp's "Ready when you are!" ended as a short
/// sound and was held, the lamp's last words no question. With a
/// conversation going on (`carrying_short_sounds_in_conversation`), within
/// the 20 s after the lamp's words, it is judged as a line and answered; a
/// hesitation also counts. A sound stays held with no lamp's words before
/// it, or with no conversation going on (the Reviewer-lead's P2s on #8781).
#[tokio::test]
async fn with_short_replies_carry_a_short_sound_in_a_conversation_is_judged_as_a_line() {
    let run = |going_on: bool, answered_first: bool, sound: &'static str| async move {
        let mut heard = Vec::new();
        let mut chats = Vec::new();
        if answered_first {
            heard.push(Ok("Let's play a doubling game.".to_owned()));
            chats.push(vec![text("Ready when you are!"), Ok(ChatEvent::Done)]);
        }
        heard.push(Ok(sound.to_owned()));
        chats.push(vec![text("Four."), Ok(ChatEvent::Done)]);
        let script = Arc::new(Script {
            heard: Mutex::new(heard.into()),
            chats: Mutex::new(chats.into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        // Told what it did, as the worker is, so its words' end is kept.
        let mut engine = engine
            .checking_sounds(true)
            .telling_what_it_did(Arc::new(|_| {}))
            .answering_the_lamp(Arc::new(|_| false))
            .carrying_short_sounds_in_conversation(Arc::new(move |_| going_on));
        let mut request = 1;
        if answered_first {
            engine.submit(start(request));
            engine.submit(audio(request, 1));
            engine.submit(end(request));
            let first = turn(&mut engine).await;
            assert!(
                first.iter().any(|label| label.starts_with("audio:")),
                "{first:?}"
            );
            engine.retire_through(request);
            request += 1;
        }
        let asked_before = script.asked.lock().unwrap().len();
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(ProviderInput::End {
            request,
            privacy_generation: 1,
            sound: true,
            cut_in: false,
        });
        let labels = turn(&mut engine).await;
        let asked = script.asked.lock().unwrap().len() - asked_before;
        (labels, asked)
    };
    let (labels, asked) = run(true, true, "Two.").await;
    assert!(
        labels.iter().any(|label| label.starts_with("audio:")),
        "{labels:?}"
    );
    assert_eq!(asked, 1, "carried in the window");
    for (going_on, answered_first, sound) in [(false, true, "Two."), (true, false, "Two.")] {
        let (labels, asked) = run(going_on, answered_first, sound).await;
        assert_eq!(asked, 0, "{going_on} {answered_first} {sound}: {labels:?}");
    }
    for hesitation in ["Uh.", "Hmm, um."] {
        let (labels, asked) = run(true, true, hesitation).await;
        assert_eq!(asked, 1, "{hesitation}: {labels:?}");
    }
}

/// #8892, Reviewer-three's P2 (`PAI_SIMPLE_CALL`): a checked short sound
/// with a word in it is judged by the one rule, whose window runs from the
/// end of the lamp's last words to the line's own start, never by the
/// thread's 45 s (`sound_carries`), counted from the first stored answer,
/// which a long answer or a late transcript outlasts. The thread's 45 s over,
/// "Sixty four." begun 19 s after the lamp's words is answered, however late
/// its words come; begun 21 s after them, it is held. A number, not "Yes.",
/// which is a short word's exception.
#[tokio::test]
async fn with_simple_call_a_short_reply_is_judged_by_the_simple_window_not_the_threads() {
    let run = |after_s: u64| async move {
        let script = Arc::new(Script {
            heard: Mutex::new(vec![Ok("Sixty four.".to_owned())].into()),
            chats: Mutex::new(vec![vec![text("Sixty five."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let heeding = Arc::new(Mutex::new(super::worker::Heeding::new(
            true, false, None, None,
        )));
        {
            let mut rule = heeding.lock().unwrap();
            rule.as_the_only_voice(true, false);
            rule.hearing_only_said_to_me();
            rule.taking_simple_calls();
        }
        let judge = heeding.clone();
        let mut engine = engine
            .checking_sounds(true)
            .answering_the_lamp(Arc::new(|_| false))
            // The thread's 45 s, from its first stored answer, is over.
            .carrying_short_sounds_in_conversation(Arc::new(|_| false))
            .taking_simple_calls()
            .heeding(Arc::new(move |request, said, heard, from, lead| {
                judge
                    .lock()
                    .ok()
                    .and_then(|mut rule| rule.heed_led(request, said, heard, from, lead))
            }));
        // The lamp's last words ended `after_s` before the reply's first
        // sound, as the route and the rule both keep it.
        let began_us = monotonic_us();
        let until_us = began_us.saturating_sub(after_s * 1_000_000);
        engine
            .shared
            .said_until_us
            .store(until_us, Ordering::Relaxed);
        heeding.lock().unwrap().lamp_did(Did::Said(1, until_us));
        let request = 2;
        engine.submit(start(request));
        engine.submit(ProviderInput::Audio {
            request,
            privacy_generation: 1,
            sequence: 1,
            read_completed_at_us: began_us,
            samples: vec![0; pai_audio::CAPTURE_SAMPLES],
        });
        engine.submit(ProviderInput::End {
            request,
            privacy_generation: 1,
            sound: true,
            cut_in: false,
        });
        let labels = turn(&mut engine).await;
        let asked = script.asked.lock().unwrap().len();
        (labels, asked)
    };
    let (labels, asked) = run(19).await;
    assert!(
        labels.iter().any(|label| label.starts_with("audio:")),
        "{labels:?}"
    );
    assert_eq!(asked, 1, "19 s after the lamp's words: answered");
    let (labels, asked) = run(21).await;
    assert_eq!(asked, 0, "21 s after the lamp's words: held: {labels:?}");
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

/// Jarvis on #2031 (#1803): onboarding's sentence is count-only. Its words
/// go to the coordinator to be counted, and the model is never asked, so
/// there is no answer to it; a line going on from it does not begin with
/// them.
#[tokio::test]
async fn the_sentence_is_heard_for_its_count_and_never_asked_of_the_model() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("I sit by the zebrafinch window".to_owned()),
                Ok("and the lamp".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new([vec![text("Sure."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(ProviderInput::CountOnly {
        request: 1,
        privacy_generation: 1,
    });
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    assert_eq!(
        turn(&mut engine).await,
        [
            "started:1",
            "heard:I sit by the zebrafinch window",
            "complete"
        ]
    );
    assert!(script.asked.lock().unwrap().is_empty());
    engine.submit(ProviderInput::Start {
        request: 2,
        session: 1,
        privacy_generation: 1,
        continues: false,
        continues_cut_off: true,
        over_the_lamp: false,
        after_stop: false,
        follows_on: false,
        over_the_lamps_voice: false,
        heard_of_cut: None,
        soft_lead_us: 0,
    });
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    turn(&mut engine).await;
    let asked = script.asked.lock().unwrap();
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0]
            .iter()
            .all(|message| !format!("{message:?}").contains("zebrafinch")),
        "{asked:?}"
    );
}

/// A practice call reaches chat, with only the bare name counted for setup.
#[tokio::test]
async fn the_step_measures_only_the_name_and_lets_every_line_reach_chat() {
    for (heard, question) in [
        ("Lamp.", false),
        ("Lamp", false),
        ("Hey Lamp!", false),
        ("Hey Lamp", false),
        ("Hey, Lamp.", false),
        ("Lamp, what time is it?", true),
        ("Hey Lamp, what's the weather?", true),
        ("Lamp is broken.", true),
    ] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(heard.to_owned())].into()),
            chats: Mutex::new([vec![text("Ten past one."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine.submit(start(1));
        engine.submit(ProviderInput::StepCall {
            request: 1,
            privacy_generation: 1,
        });
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        let said = turn(&mut engine).await;
        assert_eq!(said.last().map(String::as_str), Some("complete"), "{heard}");
        assert!(
            !script.asked.lock().unwrap().is_empty(),
            "{heard}: {said:?}"
        );
        assert_eq!(
            said.iter().filter(|s| *s == "step_call:1").count(),
            usize::from(!question),
            "{heard}: {said:?}"
        );
    }
}

/// #3923: a line with no words is never a call by text, a cough or the TV.
/// Only the detector's hearing counts it.
#[tokio::test]
async fn a_line_with_no_words_is_never_told_as_the_steps_call() {
    for called in [false, true] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(String::new())].into()),
            chats: Mutex::new([vec![text("Hm?"), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine.submit(start(1));
        engine.submit(ProviderInput::StepCall {
            request: 1,
            privacy_generation: 1,
        });
        if called {
            engine.submit(ProviderInput::Called {
                request: 1,
                privacy_generation: 1,
            });
        }
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        let said = turn(&mut engine).await;
        assert!(
            !said.iter().any(|label| label.starts_with("step_call")),
            "{called}: {said:?}"
        );
    }
}

/// The reviewer-lead on #2031: onboarding's sentence is not carried into
/// the next line's speech to text by its sound either, whether that line
/// begins within `CARRY_AFTER_END` of it or is marked continuing.
#[tokio::test]
async fn the_sentences_sound_is_not_carried_into_the_next_line() {
    let frame = pai_audio::CAPTURE_SAMPLES;
    for continues in [false, true] {
        let script = Arc::new(Script {
            heard: Mutex::new(
                [
                    Ok("I sit by the zebrafinch window".to_owned()),
                    Ok("what's the weather?".to_owned()),
                ]
                .into(),
            ),
            chats: Mutex::new([vec![text("Sunny."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine.submit(start(1));
        engine.submit(ProviderInput::CountOnly {
            request: 1,
            privacy_generation: 1,
        });
        engine.submit(audio_at(1, 1, 1_000));
        engine.submit(end(1));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        let first = script.samples_heard.load(Ordering::Relaxed);
        assert_eq!(first, frame);
        engine.submit(ProviderInput::Start {
            request: 2,
            session: 1,
            privacy_generation: 1,
            continues,
            continues_cut_off: false,
            over_the_lamp: false,
            after_stop: false,
            follows_on: false,
            over_the_lamps_voice: false,
            heard_of_cut: None,
            soft_lead_us: 0,
        });
        engine.submit(audio_at(2, 1, 9_000));
        engine.submit(end(2));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        assert_eq!(
            script.samples_heard.load(Ordering::Relaxed) - first,
            frame,
            "continues {continues}: only the line's own sound"
        );
        let asked = script.asked.lock().unwrap();
        assert_eq!(asked.len(), 1);
        assert!(
            asked[0]
                .iter()
                .all(|message| !format!("{message:?}").contains("zebrafinch")),
            "{asked:?}"
        );
    }
}

/// The reviewer's probe on #1168: a request given up before its words came
/// leaves the one going on from it to be asked alone, never with an earlier
/// request's words; nor is another session's taken.
#[tokio::test]
async fn a_request_going_on_takes_only_the_words_of_the_one_just_before_it_in_its_session() {
    let begin = |request, session, continues_cut_off| ProviderInput::Start {
        request,
        session,
        privacy_generation: 1,
        continues: false,
        continues_cut_off,
        over_the_lamp: false,
        after_stop: false,
        follows_on: false,
        over_the_lamps_voice: false,
        heard_of_cut: None,
        soft_lead_us: 0,
    };
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("my code is four four one two".to_owned()),
                Ok("is it in Paris".to_owned()),
                Ok("and in Rome".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new(
            [
                vec![text("Noted."), Ok(ChatEvent::Done)],
                vec![text("Nine."), Ok(ChatEvent::Done)],
                vec![text("Nine."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(begin(1, 1, false));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    // Request 2, another session, is given up before any of its words.
    engine.submit(begin(2, 2, false));
    engine.submit(begin(3, 2, true));
    engine.submit(audio(3, 1));
    engine.submit(end(3));
    turn(&mut engine).await;
    // Request 4 goes on from request 3, but in another session.
    engine.submit(begin(4, 3, true));
    engine.submit(audio(4, 1));
    engine.submit(end(4));
    turn(&mut engine).await;
    let asked = script.asked.lock().unwrap();
    assert_eq!(asked[1].last(), Some(&Message::user("is it in Paris")));
    assert_eq!(asked[2].last(), Some(&Message::user("and in Rome")));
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

/// The rule is told which request a turn goes on from (`continues`): the one
/// begun just before it, in its session; in another session, none (the
/// reviewer on #1226).
#[tokio::test]
async fn a_request_going_on_names_the_one_begun_before_it_in_its_session() {
    let begin = |request, session, continues| ProviderInput::Start {
        request,
        session,
        privacy_generation: 1,
        continues,
        continues_cut_off: false,
        over_the_lamp: false,
        after_stop: false,
        follows_on: false,
        over_the_lamps_voice: false,
        heard_of_cut: None,
        soft_lead_us: 0,
    };
    let script = Arc::new(Script {
        heard: Mutex::new(
            std::iter::repeat_with(|| Ok("What time is it?".to_owned()))
                .take(3)
                .collect(),
        ),
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let froms: Arc<Mutex<Vec<Option<u64>>>> = Arc::default();
    let seen = froms.clone();
    let mut engine = engine.heeding(Arc::new(move |_, _, _, from, _| {
        seen.lock().unwrap().push(from);
        Some("held for the test")
    }));
    for (request, session, continues) in [(1, 1, false), (2, 1, true), (3, 2, true)] {
        engine.submit(begin(request, session, continues));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        turn(&mut engine).await;
    }
    assert_eq!(*froms.lock().unwrap(), [None, Some(1), None]);
}

/// The first line after a stop tells the rule of the stop before it is judged.
/// A line not after a stop tells none.
#[tokio::test]
async fn the_first_line_after_a_stop_tells_the_rule_of_it() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Sure.".to_owned()), Ok("And then?".to_owned())].into()),
        chats: Mutex::new(
            [
                vec![text("Okay."), Ok(ChatEvent::Done)],
                vec![text("Then this."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let stops: Arc<Mutex<Vec<usize>>> = Arc::default();
    let seen = stops.clone();
    let lines = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let begun = lines.clone();
    let mut engine = engine.telling_what_it_did(Arc::new(move |did| {
        if did == Did::Stopped {
            seen.lock()
                .unwrap()
                .push(begun.load(std::sync::atomic::Ordering::Relaxed));
        }
    }));
    for (request, after_stop) in [(1, true), (2, false)] {
        lines.store(request as usize, std::sync::atomic::Ordering::Relaxed);
        engine.submit(ProviderInput::Start {
            request,
            session: 1,
            privacy_generation: 1,
            continues: false,
            continues_cut_off: false,
            over_the_lamp: false,
            after_stop,
            follows_on: false,
            over_the_lamps_voice: false,
            heard_of_cut: None,
            soft_lead_us: 0,
        });
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        turn(&mut engine).await;
    }
    assert_eq!(*stops.lock().unwrap(), [1]);
}

/// #1712, the first builder at 19:21: the engine tells when the lamp's
/// words sent will have been played, each packet after the one before, so
/// a conversation goes on from their end, not from when the answer began.
#[tokio::test]
async fn the_end_of_the_lamps_words_is_told_as_they_are_sent() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What time is it?".to_owned())].into()),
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
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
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
        chats: Mutex::new([vec![text("Noon."), Ok(ChatEvent::Done)]].into()),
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
        heard: Mutex::new(
            [
                Ok("What's the weather?".to_owned()),
                Ok("What's the weather?".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new([pieces(), pieces()].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine.cutting_first_words(4);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    let said: Vec<String> = turn(&mut engine)
        .await
        .into_iter()
        .filter(|label| label.starts_with("said:"))
        .collect();
    assert_eq!(said, ["said:It is warm and ", "said:sunny in Hanoi today."]);
    let (mut whole, _) = scripted(script);
    whole.submit(start(2));
    whole.submit(audio(2, 1));
    whole.submit(end(2));
    let said: Vec<String> = turn(&mut whole)
        .await
        .into_iter()
        .filter(|label| label.starts_with("said:"))
        .collect();
    assert_eq!(said, ["said:It is warm and sunny in Hanoi today."]);
}

/// Whether a look's asker is still the one alone at the lamp
/// ([`asker_still_alone`]): the cache must name them now; with the eyes,
/// no other face, known or not, may be in view (none at all when their gap
/// holds them).
#[test]
fn a_looks_asker_is_alone_only_with_no_one_else_in_view() {
    use crate::memory_scope::ScopeSnapshot;
    use crate::speaking_faces::SpeakingFaces;
    let face = |id: &str| pai_msgs::Face {
        pitch: None,
        looking: None,
        id: id.to_owned(),
        xmin: 0.1,
        ymin: 0.1,
        xmax: 0.3,
        ymax: 0.4,
        confidence: 1.0,
        yaw: None,
        facing: None,
        speaking: None,
        follows: None,
    };
    let (a, b, room) = (
        ScopeSnapshot::of("A"),
        ScopeSnapshot::of("B"),
        ScopeSnapshot::room(),
    );
    let from = Instant::now();
    let to = Instant::now();
    // No eyes: the cache alone decides.
    assert!(asker_still_alone(&a, &a, None, from, to));
    assert!(
        !asker_still_alone(&a, &b, None, from, to),
        "someone else known"
    );
    assert!(
        !asker_still_alone(&a, &room, None, from, to),
        "nobody known"
    );
    assert!(asker_still_alone(&room, &b, None, from, to), "a room's ask");
    // A alone in view.
    let eyes = SpeakingFaces::default();
    let from = Instant::now();
    eyes.look(
        Instant::now(),
        Some((
            ("b", 1),
            &pai_msgs::Faces {
                faces: vec![face("f1")],
            },
        )),
    );
    let to = Instant::now();
    assert!(asker_still_alone(
        &a,
        &a,
        Some((&eyes, Some("b/f1"))),
        from,
        to
    ));
    assert!(
        !asker_still_alone(&a, &a, Some((&eyes, None)), from, to),
        "their face not known to the eyes"
    );
    // A face the eyes don't know beside A: the room's.
    eyes.look(
        Instant::now(),
        Some((
            ("b", 2),
            &pai_msgs::Faces {
                faces: vec![face("f1"), face("f9")],
            },
        )),
    );
    let to = Instant::now();
    assert!(!asker_still_alone(
        &a,
        &a,
        Some((&eyes, Some("b/f1"))),
        from,
        to
    ));
    // Held by their gap: no face in view, then an unknown one.
    let held = ScopeSnapshot::held_of("A");
    let eyes = SpeakingFaces::default();
    let from = Instant::now();
    eyes.look(
        Instant::now(),
        Some((("b", 1), &pai_msgs::Faces { faces: vec![] })),
    );
    let to = Instant::now();
    assert!(asker_still_alone(&a, &held, Some((&eyes, None)), from, to));
    eyes.look(
        Instant::now(),
        Some((
            ("b", 2),
            &pai_msgs::Faces {
                faces: vec![face("f9")],
            },
        )),
    );
    let to = Instant::now();
    assert!(!asker_still_alone(&a, &held, Some((&eyes, None)), from, to));
}

/// The reviewers' P2 and P3 on #2265 (the short face hold): a known face's
/// gap is held only for someone the lamp answered aloud. A line the model
/// judged not for the lamp (`not_for_me`) ends its turn but marks no one, so
/// the face lost after it is the room's; a line the lamp answers marks them,
/// so the face lost after it is held.
#[tokio::test]
async fn only_a_turn_the_lamp_answered_aloud_marks_whom_it_was_talking_with() {
    use crate::memory_scope::{FaceCache, GAP};
    let known = crate::remember::person_id("A");
    for (said, held) in [
        (
            // Nothing to say to it.
            vec![Ok(ChatEvent::Done)],
            false,
        ),
        (vec![text("Sure, here it is."), Ok(ChatEvent::Done)], true),
    ] {
        let path =
            std::env::temp_dir().join(format!("twelve-answered-{}-{held}", std::process::id()));
        crate::eyes_known::text(&path, "A");
        let cache = Arc::new(FaceCache::holding_gaps(Some(GAP)));
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("What did I keep?".to_owned())].into()),
            chats: Mutex::new([said].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script);
        let mut engine =
            engine.with_memory_scope(pai_turn_owner::BootId::new([9; 16]).unwrap(), cache.clone());
        engine.memory_camera(true, 1);
        let seen = crate::known_faces::FaceObservation::read(&path).unwrap();
        let until = seen.valid_until();
        cache.replace_seen(cache.begin_refresh(), Some(seen), Some(1));
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        turn(&mut engine).await;
        engine.memory_answered(1, until);
        cache.replace_seen(cache.begin_refresh(), None, Some(0));
        let whose = cache.snapshot(until + Duration::from_secs(1));
        assert_eq!(
            whose.person() == Some(known.as_str()),
            held,
            "answered aloud: {held}"
        );
        crate::eyes_known::nobody(&path);
    }
}

/// The first builder on #1722 (21 Oct, the short face hold): on lamp-c0a4
/// the turn-away's sound came as a request of no words before the question.
/// Admitted while the gap holds, it is held too, but it ends with nothing
/// said, so its turn's end marks no one: the gap still ends 12 s after the
/// answer before it, neither started again nor used up, and the question
/// after it is held and the person's.
#[tokio::test]
async fn a_request_of_no_words_neither_starts_nor_uses_up_a_held_gap() {
    use crate::memory_scope::{FaceCache, GAP};
    let known = crate::remember::person_id("A");
    let path = std::env::temp_dir().join(format!("twelve-gap-sound-{}", std::process::id()));
    crate::eyes_known::text(&path, "A");
    let cache = Arc::new(FaceCache::holding_gaps(Some(GAP)));
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("What did I keep?".to_owned()),
                Ok(String::new()),
                Ok("And what else?".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new(
            [
                vec![text("Your umbrella."), Ok(ChatEvent::Done)],
                vec![text("That's all I have."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine =
        engine.with_memory_scope(pai_turn_owner::BootId::new([9; 16]).unwrap(), cache.clone());
    engine.memory_camera(true, 1);
    let seen = crate::known_faces::FaceObservation::read(&path).unwrap();
    cache.replace_seen(cache.begin_refresh(), Some(seen), Some(1));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    // The answer's end, as the worker marks it on its turn complete.
    let answer_ends = Instant::now();
    engine.memory_answered(1, answer_ends);
    cache.replace_seen(cache.begin_refresh(), None, Some(0));
    // The sound: admitted held, ended with no words and nothing said.
    engine.submit(start(2));
    assert!(engine.memory_lease().unwrap().scope().unwrap().held());
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    assert_eq!(turn(&mut engine).await, ["started:2", "heard:", "complete"]);
    engine.memory_answered(2, Instant::now());
    cache.replace_seen(cache.begin_refresh(), None, Some(0));
    // The window is still the answer's: 9 s on held, 12 s on the room's.
    let at_9 = cache.snapshot(answer_ends + Duration::from_secs(9));
    assert!(at_9.held());
    assert_eq!(at_9.person(), Some(known.as_str()));
    assert_eq!(cache.snapshot(answer_ends + GAP).person(), None, "12 s on");
    // The question after it is held, and the person's.
    engine.submit(start(3));
    let question = engine.memory_lease().unwrap();
    assert!(question.scope().unwrap().held());
    assert_eq!(question.scope().unwrap().person(), Some(known.as_str()));
    engine.submit(audio(3, 1));
    engine.submit(end(3));
    turn(&mut engine).await;
    crate::eyes_known::nobody(&path);
}

/// lamp-52e6, 30 Oct 08:22 (#3769): given `how_you_sound`'s sentence
/// prompt as a note, the model said "The mornings are getting cooler now,
/// wouldn't you say?", and the prompt counted as played. A line the walk
/// owns is said in its exact words and the chat is never asked, however
/// ready the model is with words of its own; told as own words, so its
/// completion ends no refusal.
#[tokio::test(start_paused = true)]
async fn a_walk_owned_onboarding_line_is_said_in_its_words_and_never_asked_of_the_model() {
    let note = crate::onboarding::own_line(crate::onboarding::SENTENCE_FIRST.to_owned());
    let script = Arc::new(Script {
        chats: Mutex::new(
            [vec![
                Ok(ChatEvent::Text(
                    "The mornings are getting cooler now, wouldn't you say?".into(),
                )),
                Ok(ChatEvent::Done),
            ]]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(written(1, &note));
    let labels = turn_within(&mut engine, Duration::from_secs(10)).await;
    let said: Vec<_> = labels
        .iter()
        .filter(|label| label.starts_with("said:"))
        .collect();
    assert_eq!(
        said,
        ["said:Now say any sentence to me, the way you'd talk to me."],
        "{labels:?}"
    );
    assert!(labels.contains(&"own_words:1".to_owned()), "{labels:?}");
    assert!(
        labels.iter().any(|label| label.starts_with("audio:")),
        "{labels:?}"
    );
    assert!(
        labels.ends_with(&["generated".into(), "complete".into()]),
        "{labels:?}"
    );
    assert!(script.asked.lock().unwrap().is_empty());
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

/// #5999 (V2's trap on #6105): the walk's face question, now its own line,
/// is said with no chat, yet still kept in the conversation as the lamp's
/// words, the way the worker keeps a turn (its written note, then each
/// output): the person's "Yes." after it runs the setup save on the name
/// read back (`known_faces::face_agreed_name`, #6013's names window), and
/// the model is told it was said.
#[tokio::test(start_paused = true)]
async fn the_walks_own_face_question_is_kept_as_said_and_its_yes_names_the_face() {
    let _one = crate::provider_worker::tests::one_thread();
    let kept = std::mem::take(
        &mut *crate::thread::THREAD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    );
    let now = Instant::now();
    {
        let mut thread = crate::thread::THREAD.lock().unwrap();
        thread.person("My name is Walter.", true, now);
        thread.lamp(1, "Walter, did I get that right?", now);
        thread.person("Yes. That's my name.", true, now);
        thread.lamp(2, "Yes, that's your name settled, then.", now);
    }
    let note = crate::onboarding::own_line(crate::onboarding::skill::FACE_ASK.to_owned());
    let script = Arc::new(Script {
        chats: Mutex::new([vec![text("Something else."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    crate::thread::THREAD.lock().unwrap().written(3, &note);
    engine.submit(written(3, &note));
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), engine.next())
            .await
            .expect("the turn ends");
        super::worker::keep(&event, None);
        if matches!(
            event,
            ProviderOutput::TurnComplete { .. } | ProviderOutput::TurnFailed { .. }
        ) {
            break;
        }
    }
    assert!(script.asked.lock().unwrap().is_empty());
    let (said, history) = {
        let mut thread = crate::thread::THREAD.lock().unwrap();
        thread.person("Yes.", true, now);
        let said = thread.names_window(crate::known_faces::SAID_EXCHANGES);
        (
            said,
            format!("{:?}", thread.recent(now, Duration::from_secs(600), 10)),
        )
    };
    *crate::thread::THREAD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = kept;
    assert_eq!(
        crate::known_faces::face_agreed_name(&said).as_deref(),
        Some("Walter"),
        "{said:?}"
    );
    assert!(
        history.contains("May I remember your face, so I know you next time?"),
        "{history}"
    );
}

/// #2855 (the first builder, 22 Oct 10:1x): the person's bare "Yes." or
/// "No." right after the lamp asked about their face from a photo is its
/// answer, even in a busy room with the lamp spoken to only by name
/// (`PAI_SPOKEN_TO=on`): the lamp's own question, said to its end, makes
/// the next line go on from it, and asked, a one-word answer isn't held as
/// short. The same "Yes." after a lamp line that asked nothing is held, as
/// talk in the room is. On lamp-0c89 (21 Oct, #1968) both yeses were taken.
#[tokio::test(start_paused = true)]
async fn a_bare_yes_or_no_after_the_photo_question_is_its_answer_in_a_busy_room() {
    let _one = crate::provider_worker::tests::one_thread();
    for (lamp_said, heard, called) in [
        (
            "Someone added your face from a photo, as Lan. Shall I remember you?",
            "Yes.",
            true,
        ),
        (
            "Someone added your face from a photo, as Lan. Shall I remember you?",
            "No.",
            true,
        ),
        ("I'll keep that in mind.", "Yes.", false),
    ] {
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        {
            let mut room = crate::room_told::room().lock().unwrap();
            *room = crate::room_told::RoomTold::new();
            room.count_only_talk(true);
            for request in 201..=203 {
                room.unanswered(request, pai_ipc::monotonic_us());
            }
            assert_eq!(
                room.at(pai_ipc::monotonic_us()),
                crate::room_told::Room::Busy
            );
        }
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(heard.to_owned())].into()),
            // The ask is the lamp's own line: no chat for it (#5907).
            chats: Mutex::new([vec![text("Okay."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let heeding = Arc::new(Mutex::new(super::worker::Heeding::new(
            true, true, None, None,
        )));
        heeding.lock().unwrap().as_the_only_voice(true, false);
        type Verdicts = Arc<Mutex<Vec<(u64, Option<&'static str>)>>>;
        let verdicts: Verdicts = Arc::default();
        let (judge, kept) = (heeding.clone(), verdicts.clone());
        let mut engine = engine.heeding(Arc::new(move |request, said, heard, from, _| {
            let verdict = judge
                .lock()
                .ok()
                .and_then(|mut heeding| heeding.heed(request, said, heard, from));
            kept.lock().unwrap().push((request, verdict));
            verdict
        }));
        // The lamp asks, as the coordinator has it say the photo's ask.
        let photo = match called {
            true => crate::photo_faces::turn("Lan", None),
            false => crate::onboarding::said_as_is(lamp_said).unwrap(),
        };
        assert_eq!(crate::onboarding::own_words(&photo), Some(lamp_said));
        let drain = async |engine: &mut Engine| {
            while let Ok(event) = tokio::time::timeout(Duration::from_secs(3), engine.next()).await
            {
                super::worker::keep(&event, None);
            }
        };
        engine.submit(written(1, &photo));
        drain(&mut engine).await;
        // Their answer, a moment after the question's end.
        engine.submit(start(2));
        engine.submit(audio(2, 1));
        engine.submit(end(2));
        drain(&mut engine).await;
        let verdicts = verdicts.lock().unwrap().clone();
        match called {
            true => assert_eq!(verdicts, [(2, None)], "{heard}: let out"),
            false => {
                assert_eq!(verdicts.len(), 1, "{verdicts:?}");
                assert!(
                    verdicts[0].1.is_some(),
                    "a bare yes after no question: held"
                );
            }
        }
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    }
    *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
}

/// The words a turn's labels say.
fn said_in(labels: &[String]) -> Vec<&str> {
    labels
        .iter()
        .filter_map(|label| label.strip_prefix("said:"))
        .collect()
}

#[tokio::test]
async fn memory_scope_is_bound_before_answer_and_revoked_with_the_turn() {
    use crate::memory_scope::FaceCache;
    let path = std::env::temp_dir().join(format!(
        "sixth-scope-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    crate::eyes_known::text(&path, "A");
    let cache = Arc::new(FaceCache::default());
    cache.replace(
        cache.begin_refresh(),
        crate::known_faces::FaceObservation::read(&path),
    );
    let (engine, _) = scripted(Arc::new(Script::default()));
    let mut engine =
        engine.with_memory_scope(pai_turn_owner::BootId::new([9; 16]).unwrap(), cache.clone());
    engine.memory_camera(true, 1);
    cache.replace(
        cache.begin_refresh(),
        crate::known_faces::FaceObservation::read(&path),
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
    assert_eq!(
        lease.scope().unwrap().person(),
        Some(crate::remember::person_id("A").as_str())
    );
    // No answer or tool has run yet. A later observation cannot rename this turn.
    crate::eyes_known::text(&path, "B");
    cache.replace(
        cache.begin_refresh(),
        crate::known_faces::FaceObservation::read(&path),
    );
    engine.submit(end(1));
    assert!(lease.is_current(), "End closes input, not tool authority");
    assert_eq!(
        lease.scope().unwrap().person(),
        Some(crate::remember::person_id("A").as_str())
    );
    engine.submit(start(2));
    assert!(
        !lease.is_current(),
        "replacement revokes detached tool leases"
    );
    let next = engine
        .turn
        .as_ref()
        .unwrap()
        .memory_scope
        .as_ref()
        .unwrap()
        .lease();
    assert_eq!(
        next.scope().unwrap().person(),
        Some(crate::remember::person_id("B").as_str())
    );
    engine.memory_camera(true, 3);
    assert!(
        !next.is_current(),
        "coalesced camera close/reopen revokes identity"
    );
    assert_eq!(cache.snapshot(std::time::Instant::now()).person(), None);
    engine.retire_through(2);
    assert!(!next.is_current());
    crate::eyes_known::nobody(&path);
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

/// #1712: a line let out for the lamp is answered itself, and the words it
/// cut short are let go: the person has moved on.
#[tokio::test]
async fn words_cut_short_by_a_line_let_out_are_let_go() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("What's the weather?".to_owned()),
                Ok("Lamp, what time is it?".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new([vec![], vec![text("It's noon."), Ok(ChatEvent::Done)]].into()),
        hold_chat: true,
        ..Script::default()
    });
    let mut engine = Engine::with_clock(script.clone(), Arc::new(Instant::now));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    loop {
        if !script.asked.lock().unwrap().is_empty() {
            break;
        }
        let _ = tokio::time::timeout(Duration::from_millis(20), engine.next()).await;
    }
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    let mut said = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), engine.next())
            .await
            .expect("the turn ends");
        match event {
            ProviderOutput::Transcript {
                request: Some(2),
                text,
                ..
            } if !text.is_empty() => said.push(text),
            ProviderOutput::TurnComplete { request: 2, .. } => break,
            _ => {}
        }
    }
    assert_eq!(said, ["It's noon."]);
    assert_eq!(
        script.asked.lock().unwrap()[1].last().unwrap(),
        &Message::user("Lamp, what time is it?")
    );
}

/// A line answered is never chained into the next: "What time is it?"
/// answered, then "And the weather?" 1 s after it ended, is asked alone,
/// whatever tells one person said both.
#[tokio::test]
async fn a_line_already_answered_is_never_chained_into_the_next() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("What time is it?".to_owned()),
                Ok("And the weather?".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new(
            [
                vec![text("It's noon."), Ok(ChatEvent::Done)],
                vec![text("Sunny."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let now = Arc::new(Mutex::new(Instant::now()));
    let clock = now.clone();
    let mut engine = Engine::with_clock(script.clone(), Arc::new(move || *clock.lock().unwrap()))
        .heeding(Arc::new(|_, _, _, _, _| None))
        .joining_cut_words(Arc::new(|_, _| Joined::Same("the same voice said both")));
    for request in 1..=2 {
        if request == 2 {
            *now.lock().unwrap() += Duration::from_millis(1_000);
        }
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        loop {
            let event = tokio::time::timeout(Duration::from_secs(2), engine.next())
                .await
                .expect("the line's turn ends");
            if matches!(event, ProviderOutput::TurnComplete { request: done, .. } if done == request)
            {
                break;
            }
        }
    }
    assert_eq!(
        script.asked.lock().unwrap()[1].last().unwrap(),
        &Message::user("And the weather?")
    );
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

/// #1712, the owner on lamp-4ace at 16:37: "Lamp, … what's the weather?"
/// came as two lines of about 1.3 s, each its own speech-to-text stream,
/// and the one with the name got no words. A line begun right after one
/// not answered, in the same session, has that line's sound sent first.
/// Its window begins at its own first sound when no name was heard in the
/// carried one (#4226), the words then calling the lamp themselves. Not
/// after 2 s, and not after a line that was answered.
#[tokio::test]
async fn a_line_going_on_from_one_unanswered_hears_its_sound_first() {
    let frame = pai_audio::CAPTURE_SAMPLES;
    let run = |first: &'static str, gap: Duration| async move {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(first.to_owned()), Ok("what's the weather?".to_owned())].into()),
            chats: Mutex::new(
                [
                    vec![text("Noon."), Ok(ChatEvent::Done)],
                    vec![text("Sunny."), Ok(ChatEvent::Done)],
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, now) = scripted(script.clone());
        let windows: Arc<Mutex<Vec<(u64, u64)>>> = Arc::default();
        let seen = windows.clone();
        let mut engine = engine.heeding(Arc::new(move |request, window, _, _, _| {
            seen.lock().unwrap().push((request, window.0));
            None
        }));
        engine.submit(start(1));
        engine.submit(audio_at(1, 1, 1_000));
        engine.submit(end(1));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        *now.lock().unwrap() += gap;
        engine.submit(start(2));
        engine.submit(audio_at(2, 1, 9_000));
        engine.submit(end(2));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        let heard = script.samples_heard.load(Ordering::Relaxed);
        let window = windows
            .lock()
            .unwrap()
            .iter()
            .find(|(of, _)| *of == 2)
            .map(|(_, from)| *from);
        (heard, window)
    };
    // No words in the first line: the name's piece, unanswered.
    assert_eq!(
        run("", Duration::from_millis(500)).await,
        (3 * frame, Some(9_000)),
        "its sound, then this line's, and its window from its own start"
    );
    assert_eq!(
        run("", Duration::from_secs(3)).await,
        (2 * frame, Some(9_000)),
        "too late"
    );
    assert_eq!(
        run("What time is it?", Duration::from_millis(500)).await,
        (2 * frame, Some(9_000)),
        "the first line was answered"
    );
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
            chats: Mutex::new([vec![text("Sunny."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        // The first piece is held, so it is never answered.
        let mut engine = engine.heeding(Arc::new(|request, _, _, _, _| {
            (request == 1).then_some("not said to the lamp")
        }));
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
    // Two wordless pieces of 4 s, then the line that is answered, with the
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
            chats: Mutex::new([vec![text("Sunny."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        // The first two pieces are held, so they are never answered.
        let mut engine = engine.heeding(Arc::new(|request, _, _, _, _| {
            (request <= 2).then_some("not said to the lamp")
        }));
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
            chats: Mutex::new([vec![text("Sunny."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let windows: Arc<Mutex<Vec<(u64, u64)>>> = Arc::default();
        let seen = windows.clone();
        let asked_from: Arc<Mutex<Vec<u64>>> = Arc::default();
        let asked = asked_from.clone();
        let mut engine = engine
            .heeding(Arc::new(move |request, window, _, _, _| {
                seen.lock().unwrap().push((request, window.0));
                None
            }))
            .knowing_the_name_heard(Arc::new(move |from_us| {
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
        let window = windows
            .lock()
            .unwrap()
            .iter()
            .find(|(of, _)| *of == 2)
            .map(|(_, from)| *from);
        let asked = asked_from.lock().unwrap().clone();
        (script.samples_heard.load(Ordering::Relaxed), window, asked)
    };
    assert_eq!(
        run(true).await,
        (2 * frame, Some(1_000), vec![1_000]),
        "the name heard: its time, not its sound"
    );
    assert_eq!(
        run(false).await,
        (3 * frame, Some(9_000), vec![1_000]),
        "no name heard: its sound goes again, the line dated from its own start (#4226)"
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
            chats: Mutex::new([vec![text("Noon."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let windows: Arc<Mutex<Vec<(u64, u64)>>> = Arc::default();
        let seen = windows.clone();
        let mut engine = engine
            .taking_simple_calls()
            .heeding(Arc::new(move |request, window, _, _, _| {
                seen.lock().unwrap().push((request, window.0));
                None
            }))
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
        let window = windows
            .lock()
            .unwrap()
            .iter()
            .find(|(of, _)| *of == 2)
            .map(|(_, from)| *from);
        (script.samples_heard.load(Ordering::Relaxed), window)
    };
    let (named, window) = run(true).await;
    assert_eq!(window, Some(1_000), "dated from the piece, name and all");
    let (unnamed, window) = run(false).await;
    assert_eq!(window, Some(9_000));
    assert_eq!(named, unnamed, "the piece's sound goes first either way");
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

/// #4473 (Tests' P3 on #4723): with an owner's language, the answer to a
/// stop that ends a run while the lamp is quiet is in it, its words and its
/// clip, never English, and the model is still not asked.
#[tokio::test]
async fn a_stop_that_ends_a_run_is_answered_in_the_owners_language() {
    // It may close the voice's conversation: hold the thread and leave it new.
    let _thread = thread_held();
    use crate::language::{Language, fixed_in};
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Stop.".to_owned())].into()),
        chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let mut engine = built
        .in_language(Some(Language::Japanese))
        .ending_spoken_stops(true);
    crate::made_run::ran_here("photo-booth", std::time::Instant::now());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    let out = turn(&mut engine).await;
    let words = fixed_in(Some(Language::Japanese), crate::spoken_stop::LINE);
    // The scripted voice's audio carries its text's length.
    assert_ne!(words.len(), crate::spoken_stop::LINE.len());
    assert!(out.contains(&format!("said:{words}")), "{out:?}");
    assert!(out.contains(&format!("audio:{}", words.len())), "{out:?}");
    assert!(
        !out.iter().any(|o| o.contains(crate::spoken_stop::LINE)),
        "{out:?}"
    );
    assert!(script.asked.lock().unwrap().is_empty());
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

/// #9697: exercise both a simple hold and an admitted stop after recognition. Over a
/// reply the coordinator has cut the audio already, but still needs
/// StopAnswered to retire a ring. With nothing running the hold stands.
#[tokio::test]
async fn simple_call_stops_active_work_with_or_without_a_hold() {
    let _thread = thread_held();
    // A sound or ring can start with no preceding conversation. In that
    // case the simple rule can hold the line even without a voice print.
    for (hold, paused) in [
        (None, false),
        (Some(super::SIMPLE_HELD), false),
        // Judged a pause by `pai-call`, "Hold on." is no stop.
        (Some(super::SIMPLE_HELD), true),
    ] {
        for (over, ago, running, words, stop) in [
            (false, 1, true, "Stop.", true),
            (false, 8, true, "Stop.", true),
            (true, 0, false, "Stop.", true),
            (true, 0, false, "Hold on.", true),
            (false, 8, true, "Quiet.", false),
            (false, 1, true, "Wait.", false),
            (false, 8, true, "Hold on.", false),
            (false, 8, true, "That is the story, wait.", false),
            (false, 1, true, "The stop.", false),
            (false, 8, true, "Tom, stop it.", false),
            (false, 1, false, "Stop.", false),
            (false, 8, false, "Stop.", false),
            (false, 1, true, "Don't stop.", false),
            (false, 1, true, "Wait, what time is it?", false),
        ] {
            // The wider held-stop vocabulary and suppression only apply to held lines.
            if hold.is_none() && (!stop || words != "Stop.") {
                continue;
            }
            if paused {
                if words != "Hold on." || !over {
                    continue;
                }
                crate::pause_in::judged_at(pai_bus::monotonic_us());
            }
            let stop = stop && !paused;
            let script = Arc::new(Script {
                heard: Mutex::new([Ok(words.to_owned())].into()),
                ..Script::default()
            });
            let (engine, _) = scripted(script.clone());
            let mut engine = engine
                .taking_simple_calls()
                .ending_spoken_stops(true)
                .heeding(Arc::new(move |_, _, _, _, _| hold));
            if running {
                crate::made_run::ran_here("photo-booth", std::time::Instant::now());
            }
            let until = 10_000_000;
            engine.shared.said_until_us.store(until, Ordering::Relaxed);
            engine.submit(start_marked(1, over, false, false));
            let mut sample = audio(1, 1);
            if let ProviderInput::Audio {
                read_completed_at_us,
                ..
            } = &mut sample
            {
                *read_completed_at_us = until + ago * 1_000_000;
            }
            engine.submit(sample);
            engine.submit(end(1));
            let out = turn(&mut engine).await;
            assert_eq!(
                out.contains(&"stop:1".to_owned()),
                stop,
                "{hold:?} {over} {ago} {running} {words} {out:?}"
            );
            assert!(script.asked.lock().unwrap().is_empty());
            crate::made_run::quiet_stop_taken("Stop.", false, false, std::time::Instant::now());
        }
    }
}

/// #9697 row 7, the one exception to "a held line gets no reply" (the PM's
/// ruling, c7651887640): stopping something the lamp is doing must never
/// need a call. A run can move the lamp or act for the person, and "Hey
/// Lamp, stop" is too slow when it matters; the stop line confirms an
/// action, it answers no talk. So with `PAI_SIMPLE_CALL`, a bare "Stop."
/// the one rule holds (no name, no conversation going on) still ends a
/// skill run the voice asked (#8475's quiet stop) and says the stop line.
/// Its cost is narrow: only while such a run is under way, and only for a
/// line that is nothing but a stop.
#[tokio::test]
async fn with_simple_call_a_held_stop_still_ends_a_run_under_way_and_says_the_stop_line() {
    // A stop may close the voice's conversation: hold the thread.
    let _thread = thread_held();
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Stop.".to_owned())].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine
        .taking_simple_calls()
        .ending_spoken_stops(true)
        // No call in its sound, no conversation going on: held.
        .heeding(Arc::new(|_, _, _, _, _| Some(super::SIMPLE_HELD)));
    // The voice asked a made skill to run a moment ago: under way.
    let ran_at = std::time::Instant::now();
    crate::made_run::ran_here("photo-booth", ran_at);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    let out = turn(&mut engine).await;
    assert!(
        out.contains(&"stop:1".to_owned()),
        "a held stop still asks the coordinator to stop the run: {out:?}"
    );
    assert!(
        out.iter()
            .any(|label| label == &format!("said:{}", crate::spoken_stop::LINE)),
        "a held stop still says the stop line: {out:?}"
    );
    assert!(
        !crate::made_run::still_under_way("photo-booth", ran_at, std::time::Instant::now()),
        "the run is taken as stopped: {out:?}"
    );
    assert!(
        script.asked.lock().unwrap().is_empty(),
        "nor is the model asked"
    );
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

/// lamp-06c1, 30 Oct 15:53:43 (#4710): "Okay, I'll stop there." was
/// written but never heard. It was rendered only after the cut, whole,
/// before any of it played, and the voice was slow; 5 s later a wordless
/// line replaced its turn. Now it is rendered as the worker starts and
/// played at once from that clip, even with the voice stuck, as the lamp's
/// words (its first answer audio journalled), never a wait sound.
#[tokio::test]
async fn the_stop_line_rendered_ahead_plays_at_once_though_the_voice_is_stuck() {
    // It closes the voice's conversation and takes a run: hold the thread.
    let _thread = thread_held();
    let line = crate::spoken_stop::LINE;
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Stop.".to_owned())].into()),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let mut engine = built.ending_spoken_stops(true);
    engine.render_lines();
    tokio::time::timeout(Duration::from_secs(2), async {
        while engine.shared.fixed_clips.kept(line).is_none() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the stop line is rendered ahead");
    // The voice now never answers the line: rendering it after the cut, as
    // before, leaves the turn silent until something else replaces it.
    let (_release, stuck) = tokio::sync::oneshot::channel::<()>();
    *script.speech_hold.lock().unwrap() = Some((line, stuck));
    crate::made_run::ran_here("photo-booth", std::time::Instant::now());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    let out = turn(&mut engine).await;
    let said = format!("said:{line}");
    let at = out
        .iter()
        .position(|o| *o == said)
        .expect("the line is said");
    assert_eq!(out[at + 1], format!("audio:{}", line.len()), "{out:?}");
    assert_eq!(&out[out.len() - 2..], ["generated", "complete"], "{out:?}");
    assert!(script.asked.lock().unwrap().is_empty());
}

/// Not rendered ahead, the line is said as the turn's piece as it comes;
/// a voice that gives it no sound is asked once more, never a silent turn.
#[tokio::test]
async fn a_fixed_line_with_no_sound_is_asked_once_more() {
    // It closes the voice's conversation and takes a run: hold the thread.
    let _thread = thread_held();
    let line = crate::spoken_stop::LINE;
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Stop.".to_owned())].into()),
        silent_once: Mutex::new(vec![line, line]),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let mut engine = built.ending_spoken_stops(true);
    crate::made_run::ran_here("photo-booth", std::time::Instant::now());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    let out = turn(&mut engine).await;
    // The Start's own render ahead and the turn's first ask came to
    // nothing; the turn's second ask is played.
    assert!(out.contains(&format!("audio:{}", line.len())), "{out:?}");
    assert!(script.asked.lock().unwrap().is_empty());
    assert!(
        script
            .spoken
            .lock()
            .unwrap()
            .iter()
            .filter(|said| *said == line)
            .count()
            >= 2
    );
}

/// Sixth's item 6 on #4710: a stop is always a stop. Over
/// the answer, or begun within `spoken_stop::JUST_AFTER` of its end, "Stop",
/// "Stop Lamp" and "Lamp, stop" end it and nothing is said; "Don't stop", a long
/// line with "stop" in it, or a stop long after the answer go to the model.
#[tokio::test]
async fn a_stop_over_or_just_after_the_answer_is_silent() {
    // `until_ago`: how long before the stop's line began the answer's last
    // sound played; none for no answer played.
    async fn asked(words: &str, over: bool, until_ago: Option<Duration>) -> bool {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(words.to_owned())].into()),
            chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (built, _) = scripted(script.clone());
        let (mut engine, told) = telling(built.ending_spoken_stops(true));
        // The line's first sound read at 100 s on the monotonic clock.
        const BEGAN_US: u64 = 100_000_000;
        if let Some(ago) = until_ago {
            engine
                .shared
                .said_until_us
                .store(BEGAN_US - ago.as_micros() as u64, Ordering::Relaxed);
        }
        engine.submit(start_marked(1, over, false, false));
        engine.submit(ProviderInput::Audio {
            request: 1,
            privacy_generation: 1,
            sequence: 1,
            read_completed_at_us: BEGAN_US,
            samples: vec![0; pai_audio::CAPTURE_SAMPLES],
        });
        engine.submit(end(1));
        let labels = turn(&mut engine).await;
        let asked = !script.asked.lock().unwrap().is_empty();
        // A stop answered here tells the coordinator, so a ring it cut is
        // held (the Reviewer-lead's P2 on #5351); a line asked of the
        // model doesn't.
        assert_eq!(
            labels.iter().any(|label| label == "stop:1"),
            !asked,
            "{words}: {labels:?}"
        );
        assert_eq!(says_anything(&labels), asked, "{words}: {labels:?}");
        // The stop's verdict is told, once, so its line is over at once
        // (hear-m2, #12464, 24 Dec); a line nothing judged has none.
        let verdicts = if asked {
            vec![]
        } else {
            vec![(1, pai_msgs::TurnVerdict::Answered)]
        };
        assert_eq!(*told.lock().unwrap(), verdicts, "{words}");
        asked
    }
    let second = Some(Duration::from_secs(1));
    for stop in ["Stop.", "Stop Lamp.", "Lamp, stop.", "Lamp stop"] {
        assert!(!asked(stop, true, None).await, "{stop} over the answer");
        assert!(!asked(stop, false, second).await, "{stop} just after it");
    }
    // No caller hold: these interruptions still go to the model (#4004).
    for words in ["Wait.", "Hold on.", "Quiet.", "Pause."] {
        assert!(asked(words, true, None).await, "{words}");
    }
    assert!(asked("Don't stop.", true, None).await);
    assert!(asked("Don't stop.", false, second).await);
    assert!(
        asked(
            "I had to stop at the shop on the way home today.",
            true,
            None
        )
        .await
    );
    // Past the window, or with no answer played, it is the model's.
    assert!(asked("Stop.", false, Some(Duration::from_secs(5))).await);
    assert!(asked("Stop.", false, None).await);
}

/// The product owner's session, 23 Dec: a stop ended the lamp's words, and
/// "Stop." again 11 s later, the lamp quiet, was answered as a follow-up. It
/// is the same stop: nothing said, the model not asked. Anything else said
/// there is still answered.
#[tokio::test]
async fn a_stop_said_again_to_a_lamp_a_stop_made_quiet_is_silent() {
    let _thread = thread_held();
    const STOPPED_US: u64 = 100_000_000;
    for (words, silent) in [("Stop.", true), ("What time is it?", false)] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("Stop.".to_owned()), Ok(words.to_owned())].into()),
            chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (built, _) = scripted(script.clone());
        let mut engine = built.ending_spoken_stops(true);
        engine
            .shared
            .said_until_us
            .store(STOPPED_US, Ordering::Relaxed);
        for (request, over, began_us) in [
            (1, true, STOPPED_US - 1_000_000),
            (2, false, STOPPED_US + 11_000_000),
        ] {
            engine.submit(start_marked(request, over, false, false));
            engine.submit(ProviderInput::Audio {
                request,
                privacy_generation: 1,
                sequence: request,
                read_completed_at_us: began_us,
                samples: vec![0; pai_audio::CAPTURE_SAMPLES],
            });
            engine.submit(end(request));
            let out = turn(&mut engine).await;
            let quiet = request == 1 || silent;
            assert_eq!(says_anything(&out), !quiet, "{request} {words}: {out:?}");
            assert_eq!(
                out.contains(&format!("stop:{request}")),
                quiet,
                "{request} {words}: {out:?}"
            );
        }
        assert_eq!(script.asked.lock().unwrap().is_empty(), silent, "{words}");
    }
}

/// On a lamp on 29 Nov, "Hey, Lamp. Stop that task." said within 3 s of
/// the lamp's "I'm still getting ready; I'll start in a moment." was
/// answered "Okay, I'll stop there.", the model never asked, and the task
/// kept working. A stop that names the agent's work goes to the model,
/// which has `stop_agent_task`, just after the answer and over it, while
/// there is a tasks part and work handed over may be
/// going; "Stop it." there is still the voice's own. Without the tool, or
/// with no work going, it is a stop as any (the Reviewer-lead's P2 on
/// #8996): the line, the conversation closed.
#[tokio::test]
async fn a_stop_that_names_the_agents_work_just_after_the_answer_reaches_the_model() {
    // It may close the voice's conversation: hold the thread and leave it new.
    let _thread = crate::provider_worker::tests::one_thread();
    let _closes = crate::thread::closes_for_test();
    // What a turn did: its labels, whether the model was asked, whether the
    // conversation closed.
    async fn run(words: &str, over: bool, task_stops: bool) -> (Vec<String>, bool, bool) {
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(words.to_owned())].into()),
            chats: Mutex::new([vec![text("Okay."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (built, _) = scripted(script.clone());
        let mut engine = built
            .ending_spoken_stops(true)
            .offering_task_stops(task_stops);
        const BEGAN_US: u64 = 100_000_000;
        // The answer's last sound played 1 s before the line began.
        engine
            .shared
            .said_until_us
            .store(BEGAN_US - 1_000_000, Ordering::Relaxed);
        engine.submit(start_marked(1, over, false, false));
        engine.submit(ProviderInput::Audio {
            request: 1,
            privacy_generation: 1,
            sequence: 1,
            read_completed_at_us: BEGAN_US,
            samples: vec![0; pai_audio::CAPTURE_SAMPLES],
        });
        engine.submit(end(1));
        let out = turn(&mut engine).await;
        let asked = !script.asked.lock().unwrap().is_empty();
        let closed = crate::thread::THREAD.lock().unwrap().closed_at().is_some();
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        (out, asked, closed)
    }
    let fixed = |work: &str, over: bool, done: &(Vec<String>, bool, bool)| {
        let (out, asked, closed) = done;
        assert!(!asked, "{work} (over {over}): {out:?}");
        assert!(!says_anything(out), "{work} (over {over}): {out:?}");
        assert!(out.iter().any(|o| o == "stop:1"), "{work}: {out:?}");
        assert!(closed, "{work} (over {over}): not closed");
    };
    // No tasks part: no stop tool, so the fixed path, work going or
    // not ("Stop the agent." while the lamp asks its agent).
    crate::agent_tasks::handed_over("w3", "Look up solar panels", None, String::new());
    for over in [false, true] {
        for work in ["Stop the agent.", "Stop the solar battery task."] {
            fixed(work, over, &run(work, over, false).await);
        }
    }
    // With it and work going: the model's, the work's name with words
    // between too (the Reviewer's P2 4 on #8996).
    for work in [
        "Hey, Lamp. Stop that task.",
        "Stop the task.",
        "Stop the research.",
        "Stop the agent.",
        "Stop the task now.",
        "Stop the solar battery task.",
        "Stop the solar battery one.",
    ] {
        for over in [false, true] {
            let (out, asked, ..) = run(work, over, true).await;
            assert!(asked, "{work} (over {over}): {out:?}");
            assert!(!out.iter().any(|o| o == "stop:1"), "{work}: {out:?}");
        }
    }
    // A stop that names no work is the line's, tool or not: "that one"
    // alone names nothing in particular.
    for plain in ["Stop it.", "Stop that one.", "Stop telling the story."] {
        let done = run(plain, false, true).await;
        fixed(plain, false, &done);
    }
    // With it and nothing handed over: the fixed path.
    crate::agent_tasks::forget_handed("w3");
    for over in [false, true] {
        fixed(
            "Stop that task.",
            over,
            &run("Stop that task.", over, true).await,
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

/// The main test lamp, 22 Dec 00:09 (tests-9674 on #11876): request 538's
/// answer from the mind stopped at word 9 of 22 for a line of no words, and
/// the lamp went quiet. The mind is asked what is said now, with no words and
/// how much of its answer was heard, and the voice says none of it itself:
/// the mind's next words, or nothing when it writes none.
#[tokio::test]
async fn a_wordless_cut_of_the_minds_answer_is_the_minds_to_answer() {
    for next in ["The keeper lit it.", ""] {
        let mut reply = vec![Ok(ChatEvent::Done)];
        if !next.is_empty() {
            reply.insert(0, text(next));
        }
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("Tell me a story.".to_owned()), Ok(String::new())].into()),
            chats: Mutex::new(
                [
                    vec![
                        text("Once upon a time. The keeper lit the lamp."),
                        Ok(ChatEvent::Done),
                    ],
                    reply,
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        turn(&mut engine).await;
        assert_eq!(engine.shared.words_whole.load(Ordering::Relaxed), 1);
        let first = first_piece_sent(&mut engine, 1).await;
        engine.submit(start_cutting(2, 1, first + 1));
        engine.submit(audio(2, 1));
        engine.submit(end(2));
        assert_eq!(said_by(&mut engine, 2).await.concat(), next);
        // "Once upon a time." has 14 characters, spaces left out.
        assert_eq!(*script.cuts.lock().unwrap(), [None, Some((1, 14))]);
        assert_eq!(
            script.asked.lock().unwrap()[1],
            [Message::user(String::new())]
        );
    }
}

/// "Wait" over the mind's answer goes to the mind with how much of the answer
/// was heard, as the line after it does, and the voice says nothing of its
/// own.
#[tokio::test]
async fn a_pause_goes_to_the_mind_with_how_much_was_heard() {
    let _thread = thread_held();
    let script = Arc::new(Script {
        heard: Mutex::new(
            ["Tell me a story.", "Wait.", "Go on."]
                .map(|words| Ok(words.to_owned()))
                .into(),
        ),
        chats: Mutex::new(
            [
                vec![
                    text("Once upon a time. The keeper lit the lamp."),
                    Ok(ChatEvent::Done),
                ],
                vec![Ok(ChatEvent::Done)],
                vec![text("The keeper lit the lamp."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let mut engine = built.ending_spoken_stops(true);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    let first = engine.shared.said.lock().unwrap().1[0].samples;
    crate::pause_in::judged_at(pai_bus::monotonic_us());
    let out = wordless_cut_of(&mut engine, 2, 1, first + 1).await;
    assert!(
        !out.iter().any(|label| label.starts_with("said:")),
        "{out:?}"
    );
    engine.submit(start(3));
    engine.submit(audio(3, 1));
    engine.submit(end(3));
    turn(&mut engine).await;
    // "Once upon a time." has 14 characters, spaces left out.
    assert_eq!(
        *script.cuts.lock().unwrap(),
        [None, Some((1, 14)), Some((1, 14))]
    );
}

/// #11514 (Kai, 18 Dec 09:26: a 70 ms sound in a pause of the answer cut
/// it after 7 of its 20 words, came back with no words, and the lamp went
/// quiet): a line with no words that cut the answer mid-play has the rest
/// said, from the start of the piece it was cut in, busy room or quiet, the
/// model not asked and the wordless question not put. At most once: a line
/// with no words that cuts the rest leaves it cut. Never for an answer
/// none of which played, one played whole, one not yet written whole or
/// not a spoken line's, after a Stop, for a line not begun over the lamp's
/// voice, one with words on the way, or a line with words.
#[tokio::test]
async fn a_wordless_cut_says_the_rest_of_the_answer_once() {
    let rest = ["said:The keeper lit the lamp.", "said: Then a ship came."];
    let said = |out: &[String]| -> Vec<String> {
        out.iter()
            .filter(|label| label.starts_with("said:"))
            .cloned()
            .collect()
    };
    for busy in [true, false] {
        let script = Arc::new(Script::default());
        let (built, _) = scripted(script.clone());
        let mut engine = built.judging_busy(Arc::new(move |_| busy));
        story_sent(&engine, 1);
        let out = wordless_cut_of(&mut engine, 2, 1, 1_500).await;
        assert_eq!(said(&out), rest, "busy {busy}: {out:?}");
        assert!(
            out.iter().any(|label| label.starts_with("audio:")),
            "{out:?}"
        );
        assert_eq!(out.last().map(String::as_str), Some("complete"), "{out:?}");
        // The rest, cut in turn by a line with no words: left cut.
        let out = wordless_cut_of(&mut engine, 3, 2, 500).await;
        assert!(said(&out).is_empty(), "busy {busy}: {out:?}");
        // A new answer is said again when cut.
        story_sent(&engine, 4);
        let out = wordless_cut_of(&mut engine, 5, 4, 2_000).await;
        assert_eq!(said(&out), ["said:Then a ship came."], "{out:?}");
        assert!(script.asked.lock().unwrap().is_empty());
    }
    // The mind's own line (`voice/say`), which this route never spoke: its
    // rest is said too, once, and not after a Stop.
    for after_stop in [false, true] {
        let (built, _) = scripted(Arc::new(Script::default()));
        let phrases = Arc::new(crate::phrases::Phrases::default());
        let mut engine = built
            .judging_busy(Arc::new(|_| true))
            .phrasing(phrases.clone());
        phrases.line_cut(1, vec!["Then the rain came.".into()]);
        let mut start = start_cutting(2, 1, 1_500);
        if let ProviderInput::Start {
            after_stop: stop, ..
        } = &mut start
        {
            *stop = after_stop;
        }
        engine.submit(start);
        engine.submit(audio(2, 1));
        engine.submit(end(2));
        let out = turn(&mut engine).await;
        if after_stop {
            assert!(said(&out).is_empty(), "{out:?}");
            continue;
        }
        assert_eq!(said(&out), ["said:Then the rain came."], "{out:?}");
        let out = wordless_cut_of(&mut engine, 3, 2, 500).await;
        assert!(!out.iter().any(|label| label.contains("rain")), "{out:?}");
    }
    // None of it played, all of it played, after a Stop, not begun over the
    // lamp's voice (a Stop's cut handed on, or only the wait sound), or an
    // answer not written whole (still being made, or a fixed line): nothing
    // said again.
    for (samples, after_stop, over, whole) in [
        (0, false, true, true),
        (3_000, false, true, true),
        (1_500, true, true, true),
        (1_500, false, false, true),
        (1_500, false, true, false),
    ] {
        let (built, _) = scripted(Arc::new(Script::default()));
        let mut engine = built.judging_busy(Arc::new(|_| true));
        story_sent(&engine, 1);
        if !whole {
            engine.shared.words_whole.store(0, Ordering::Relaxed);
        }
        let mut start = start_cutting(2, 1, samples);
        if let ProviderInput::Start {
            after_stop: stop,
            over_the_lamps_voice,
            over_the_lamp,
            ..
        } = &mut start
        {
            *stop = after_stop;
            *over_the_lamps_voice = over;
            *over_the_lamp = over;
        }
        engine.submit(start);
        engine.submit(audio(2, 1));
        engine.submit(end(2));
        let out = turn(&mut engine).await;
        assert!(
            said(&out).is_empty(),
            "{samples} {after_stop} {over} {whole}: {out:?}"
        );
    }
    // Words on the way, the final empty: a person trying to cut in, never
    // talked over with the rest (read with `PAI_SPOKEN_STOP_ENDS`, on in
    // the product).
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new())].into()),
        said: Mutex::new([vec!["Wait no".to_owned()]].into()),
        ..Script::default()
    });
    let (built, _) = scripted(script);
    let mut engine = built
        .ending_spoken_stops(true)
        .judging_busy(Arc::new(|_| true));
    story_sent(&engine, 1);
    let out = wordless_cut_of(&mut engine, 2, 1, 1_500).await;
    assert!(!out.iter().any(|label| label.contains("keeper")), "{out:?}");
    // A line with words is answered by the model, the rest not said.
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What about the ship?".to_owned())].into()),
        chats: Mutex::new([vec![text("It sailed."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let mut engine = built;
    story_sent(&engine, 1);
    let out = wordless_cut_of(&mut engine, 2, 1, 1_500).await;
    assert!(!out.iter().any(|label| label.contains("keeper")), "{out:?}");
    assert_eq!(script.asked.lock().unwrap().len(), 1, "{out:?}");
}

/// #5076 (lamp-52e6, 4 Nov 14:16 and 18:31): "Stop, Lamp." over a story
/// committed before the stop words had any, and the cut-in's own words came
/// back empty or as "Start land.", so the lamp went quiet. The stop words'
/// "Stop, Lamp.", told before its End (`PAI_STOP_WORDS_COMMIT_WAITS`), are
/// its words: a stop, the model not asked. Without them, or with
/// the cut-in's own words a stop already, as before.
#[tokio::test]
async fn a_cut_ins_stop_words_heard_after_its_commit_end_it() {
    // The stop closes the conversation: the shared thread is held, as
    // by the other tests that close it.
    let _thread = crate::provider_worker::tests::one_thread();
    let _closes = crate::thread::closes_for_test();
    *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
    let stops = "stop:1".to_owned();
    async fn run(own: &str, told: Option<&str>) -> (Vec<String>, usize) {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(own.to_owned())].into()),
            chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (built, _) = scripted(script.clone());
        let mut engine = built.ending_spoken_stops(true);
        engine.submit(start_marked(1, true, false, false));
        engine.submit(audio(1, 1));
        if let Some(words) = told {
            engine.submit(ProviderInput::StopWords {
                request: 1,
                privacy_generation: 1,
                words: words.to_owned(),
            });
        }
        engine.submit(end(1));
        let out = turn(&mut engine).await;
        let asked = script.asked.lock().unwrap().len();
        (out, asked)
    }
    for own in ["", "Start land."] {
        let (out, asked) = run(own, Some("Stop, Lamp.")).await;
        assert!(
            out.contains(&stops) && !says_anything(&out),
            "{own:?}: {out:?}"
        );
        assert_eq!(asked, 0, "{own:?}");
        let (out, _) = run(own, None).await;
        assert!(!out.contains(&stops), "{own:?}: {out:?}");
    }
    let (out, asked) = run("Tell me more.", None).await;
    assert!(!out.contains(&stops), "{out:?}");
    assert_eq!(asked, 1);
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

/// The same through `spoken` (`PAI_SECOND_UNFINISHED_WAIT` on, a write
/// waiting for its read-back's answer, the line's final words empty): the
/// line's words on the way, not its last segment, are judged. "Yes." alone
/// is taken as said and the chat asked; "Wait, not that one." then "Okay."
/// is thrown away, nothing asked.
#[tokio::test]
async fn an_empty_final_takes_the_whole_lines_words_on_the_way_not_its_last_segment() {
    async fn run(on_the_way: &[&str]) -> (Vec<String>, usize) {
        crate::services::pending_for_test(Some(crate::services::Pending {
            began_clear: true,
            service: "gmail".to_owned(),
            ..crate::services::Pending::new("id", 0, Instant::now(), "Send a mail.", "ann")
        }));
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(String::new())].into()),
            said: Mutex::new([on_the_way.iter().map(|w| (*w).to_owned()).collect()].into()),
            chats: Mutex::new([vec![text("Sent."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (built, _) = scripted(script.clone());
        let mut engine = built.telling_unfinished_words(true);
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        let out = turn(&mut engine).await;
        let asked = script.asked.lock().unwrap().len();
        crate::services::pending_for_test(None);
        (out, asked)
    }
    let (out, asked) = run(&["Yes", "Yes."]).await;
    assert!(out.contains(&"heard:Yes.".to_owned()), "{out:?}");
    assert_eq!(asked, 1, "{out:?}");
    let (out, asked) = run(&["Wait, not that one.", "Okay."]).await;
    assert!(
        !out.iter().any(|label| label.starts_with("heard:Okay")),
        "{out:?}"
    );
    assert_eq!(asked, 0, "{out:?}");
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

/// #9697 (lamp-dbda, 11 Dec): a line pai-name heard called at its start
/// whose final words came back empty is answered on its words on the way;
/// the same line with no such hearing throws them away, as before (#6840).
#[tokio::test]
async fn an_empty_final_on_a_called_line_takes_its_words_on_the_way() {
    async fn run(heard: Option<f32>) -> (Vec<String>, usize) {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(String::new())].into()),
            said: Mutex::new(
                [vec![
                    "Hey Lamp, what".to_owned(),
                    "Hey Lamp, what time is it?".to_owned(),
                ]]
                .into(),
            ),
            chats: Mutex::new([vec![text("It's ten."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (built, _) = scripted(script.clone());
        let mut engine = built
            .telling_unfinished_words(true)
            .knowing_the_name_in_a_line(Arc::new(move |_| heard));
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        let out = turn(&mut engine).await;
        let asked = script.asked.lock().unwrap().len();
        (out, asked)
    }
    let (out, asked) = run(Some(0.9)).await;
    assert!(
        out.contains(&"heard:Hey Lamp, what time is it?".to_owned()),
        "{out:?}"
    );
    assert_eq!(asked, 1, "{out:?}");
    for heard in [None, Some(crate::called::LEAST_SCORE - 0.01)] {
        let (out, asked) = run(heard).await;
        assert!(
            !out.iter().any(|label| label.starts_with("heard:Hey Lamp")),
            "{heard:?}: {out:?}"
        );
        assert_eq!(asked, 0, "{heard:?}: {out:?}");
    }
}

/// The same on the agent route (the main test lamp, 21 Dec 09:53:05, request
/// 15: called at 0.977, its final words empty, its words on the way taken,
/// and the mind never asked): the agent is asked with the words on the way.
#[tokio::test]
async fn an_empty_final_on_a_called_line_asks_the_agent_with_its_words_on_the_way() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new())].into()),
        said: Mutex::new(
            [vec![
                "Hey Lamp, what".to_owned(),
                "Hey Lamp, what time is it?".to_owned(),
            ]]
            .into(),
        ),
        chats: Mutex::new([vec![text("It's ten."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let mut engine = built
        .telling_unfinished_words(true)
        .knowing_the_name_in_a_line(Arc::new(|_| Some(0.977)));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    let out = turn(&mut engine).await;
    assert!(out.contains(&"said:It's ten.".to_owned()), "{out:?}");
    assert_eq!(
        *script.asked.lock().unwrap(),
        [vec![Message::user("Hey Lamp, what time is it?".to_owned())]],
        "{out:?}"
    );
}

/// #9697 (lamp-dbda, 11 Dec: in an office of people talking, answers cut by
/// wordless lines before they played): a line whose round 1 a wordless line
/// cut is answered in that line's place from the round already under way,
/// not a new one. One chat asked, and its words said.
#[tokio::test]
async fn a_round_cut_by_a_wordless_line_is_answered_from_itself_in_its_place() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What time is it?".to_owned()), Ok(String::new())].into()),
        chats: Mutex::new([vec![text("It's ten."), Ok(ChatEvent::Done)]].into()),
        first_event_after: Some(Duration::from_millis(300)),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    // Its round asked, none of it back yet.
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while script.asked.lock().unwrap().is_empty() {
        assert!(
            std::time::Instant::now() < until,
            "request 1's round is asked"
        );
        let _ = tokio::time::timeout(Duration::from_millis(10), engine.next()).await;
    }
    // A sound with no words takes the turn.
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    let mut said = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(3), engine.next())
            .await
            .expect("request 2's turn ends");
        match event {
            ProviderOutput::Transcript {
                request: Some(2),
                text,
                ..
            } if !text.is_empty() => said.push(text),
            ProviderOutput::TurnComplete { request: 2, .. }
            | ProviderOutput::TurnFailed { request: 2, .. } => break,
            _ => {}
        }
    }
    assert_eq!(script.asked.lock().unwrap().len(), 1, "no round of its own");
    assert_eq!(said.concat(), "It's ten.");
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

/// The main test lamp, 21 Dec 09:50 to 10:40: 11 of 74 answers were dropped
/// before a sound for a next line of room sound with no words. The agent's
/// answer, asked and not back yet, is read on past the newer line's start,
/// and that line, ending with no words, says it in its place: the agent
/// asked once, never again (it already did what the answer says).
#[tokio::test]
async fn an_agents_answer_cut_by_a_wordless_line_before_a_sound_is_said_in_its_place() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("Set a timer for five minutes.".to_owned()),
                Ok(String::new()),
            ]
            .into(),
        ),
        chats: Mutex::new([vec![text("Your timer is set."), Ok(ChatEvent::Done)]].into()),
        first_event_after: Some(Duration::from_millis(300)),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    until_the_agent_asked(&mut engine, &script, 1).await;
    // A sound with no words takes the turn before the answer is back.
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    assert_eq!(said_by(&mut engine, 2).await.concat(), "Your timer is set.");
    assert_eq!(script.asked.lock().unwrap().len(), 1, "never asked again");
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
        chats: Mutex::new([vec![text("Sunny."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    until_the_agent_asked(&mut engine, &script, 1).await;
    assert_eq!(
        *script.models.lock().unwrap(),
        [SttModel::Parakeet, SttModel::Nova],
        "Parakeet heard it, Nova re-read it"
    );
    assert_eq!(
        script.asked.lock().unwrap()[0],
        vec![Message::user("What's the weather?".to_owned())],
        "the mind is asked with Nova's words"
    );
    let told = |script: &Script| script.read_again.lock().unwrap().clone();
    let better = ReadAgain {
        words: "What's the weather?".to_owned(),
        none_heard: false,
    };
    let once = [(1, better, false)];
    assert_eq!(told(&script), once, "told once, though the turn ends");

    let script = Arc::new(Script {
        splits: true,
        heard: Mutex::new([Ok("And tomorrow?".to_owned())].into()),
        chats: Mutex::new([vec![text("Rain."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine
        .shared
        .said_until_us
        .store(monotonic_us(), Ordering::Relaxed);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    until_the_agent_asked(&mut engine, &script, 1).await;
    assert_eq!(
        *script.models.lock().unwrap(),
        [SttModel::Nova],
        "no re-read"
    );
    assert_eq!(
        script.asked.lock().unwrap()[0],
        vec![Message::user("And tomorrow?".to_owned())]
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
            chats: Mutex::new([vec![text("Hm?"), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        until_the_agent_asked(&mut engine, &script, 1).await;
        let asked = script.asked.lock().unwrap()[0].clone();
        assert_eq!(asked, vec![Message::user("Yeah.".to_owned())]);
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
        heard: Mutex::new(
            [
                Ok("Tell me a story.".to_owned()),
                Ok(String::new()),
                Ok(String::new()),
            ]
            .into(),
        ),
        chats: Mutex::new(
            [
                vec![
                    text("Once upon a time. The keeper lit the lamp."),
                    Ok(ChatEvent::Done),
                ],
                vec![Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    // Numbers no other test here has: what a line is told is kept by them.
    let (story, cut, noise) = (78_110, 78_111, 78_112);
    engine.submit(start(story));
    engine.submit(audio(story, 1));
    engine.submit(end(story));
    turn(&mut engine).await;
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
    assert_eq!(script.asked.lock().unwrap().len(), 2);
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
                [
                    vec![
                        text("Once upon a time. The keeper lit the lamp."),
                        Ok(ChatEvent::Done),
                    ],
                    vec![Ok(ChatEvent::Done)],
                ]
                .into(),
            ),
            heard: Mutex::new([Ok("Tell me a story.".to_owned())].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        // Numbers no other test here has: what a line is told is kept by them.
        let (story, cut) = (78_120 + 2 * at, 78_121 + 2 * at);
        engine.submit(start(story));
        engine.submit(audio(story, 1));
        engine.submit(end(story));
        turn(&mut engine).await;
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
    let mut engine = engine
        .heeding(Arc::new(|_, _, _, _, _| Some("no name")))
        .keeping_a_listener_ready(true);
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
        chats: Mutex::new(
            [
                vec![text("Hello."), Ok(ChatEvent::Done)],
                vec![text("Good."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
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
    assert_eq!(models(), [Parakeet, Nova, Nova], "the last one is kept");
    // In the window: it goes to the one kept, and opens the next.
    let lamps_words_end = &engine.shared.said_until_us;
    lamps_words_end.store(monotonic_us(), Ordering::Relaxed);
    line(&mut engine, 2);
    turn(&mut engine).await;
    assert_eq!(models(), [Parakeet, Nova, Nova, Nova]);
    let heard = script.asked.lock().unwrap()[1].last().cloned();
    assert_eq!(heard, Some(Message::user("And you?")));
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
            chats: Mutex::new([vec![text("Yes."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine
            .shared
            .said_until_us
            .store(monotonic_us() - ago_us, Ordering::Relaxed);
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        until_the_agent_asked(&mut engine, &script, 1).await;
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
            chats: Mutex::new([vec![text("Done."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        let read_us = 5_000_000;
        engine.submit(start(request));
        engine.submit(audio_at(request, 1, read_us));
        engine.submit(audio_at(request, 2, read_us + 10_000));
        engine.submit(end(request));
        until_the_agent_asked(&mut engine, &script, 1).await;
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
        chats: Mutex::new([vec![text("Five."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    until_the_agent_asked(&mut engine, &script, 1).await;
    assert_eq!(
        *script.models.lock().unwrap(),
        [SttModel::Parakeet, SttModel::Nova],
        "Parakeet down: Nova hears it, and no re-read"
    );
    assert_eq!(
        script.asked.lock().unwrap()[0],
        vec![Message::user("What time is it?".to_owned())]
    );

    let script = Arc::new(Script {
        splits: true,
        down: vec![SttModel::Nova],
        heard: Mutex::new([Ok("And tomorrow?".to_owned())].into()),
        chats: Mutex::new([vec![text("Rain."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine
        .shared
        .said_until_us
        .store(monotonic_us(), Ordering::Relaxed);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    until_the_agent_asked(&mut engine, &script, 1).await;
    assert_eq!(
        *script.models.lock().unwrap(),
        [SttModel::Nova, SttModel::Parakeet, SttModel::Nova],
        "Nova down: Parakeet hears it, and its re-read finds Nova down too"
    );
    assert_eq!(
        script.asked.lock().unwrap()[0],
        vec![Message::user("And tomorrow?".to_owned())]
    );
}

/// Under the split, a re-read that hears nothing (or Nova down) leaves Parakeet's words to
/// answer: the line is never held up or dropped for it.
#[tokio::test]
async fn under_the_split_a_reread_that_hears_nothing_leaves_parakeets_words() {
    let script = Arc::new(Script {
        splits: true,
        heard: Mutex::new([Ok("Set a timer.".to_owned()), Ok(String::new())].into()),
        chats: Mutex::new([vec![text("Done."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    until_the_agent_asked(&mut engine, &script, 1).await;
    assert_eq!(
        script.asked.lock().unwrap()[0],
        vec![Message::user("Set a timer.".to_owned())]
    );
}

/// tests-9674 on #11876 (the main test lamp, 22 Dec 02:06, request 611): a
/// newer line whose final words came back empty, its words on the way
/// thrown away (#6840), is not answered, and says the kept answer in its
/// place; it used to let it go with no word in the journal.
#[tokio::test]
async fn an_agents_answer_cut_by_a_line_whose_words_were_thrown_away_is_said_in_its_place() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What time is it?".to_owned()), Ok(String::new())].into()),
        said: Mutex::new([Vec::new(), vec!["Uh, the".to_owned()]].into()),
        chats: Mutex::new([vec![text("It's ten."), Ok(ChatEvent::Done)]].into()),
        first_event_after: Some(Duration::from_millis(300)),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let mut engine = built.telling_unfinished_words(true);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    until_the_agent_asked(&mut engine, &script, 1).await;
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    assert_eq!(said_by(&mut engine, 2).await.concat(), "It's ten.");
    assert_eq!(script.asked.lock().unwrap().len(), 1, "never asked again");
}

/// Scholes's P2-a on #12151 (pass 29's "look": 250 dropping 249): a newer
/// line with words that is held back, as not said to the lamp, says the
/// kept answer in its place once it is judged, the agent asked once; a held
/// line that says stop or never mind lets it go.
#[tokio::test]
async fn an_agents_answer_cut_by_a_line_held_back_is_said_in_its_place_unless_it_says_stop() {
    for (words, kept) in [
        ("Did you see the game last night?", true),
        ("Never mind.", false),
    ] {
        let script = Arc::new(Script {
            heard: Mutex::new(
                [
                    Ok("Take a look at my desk.".to_owned()),
                    Ok(words.to_owned()),
                ]
                .into(),
            ),
            chats: Mutex::new([vec![text("It looks tidy."), Ok(ChatEvent::Done)]].into()),
            first_event_after: Some(Duration::from_millis(300)),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        // Request 2 is someone in the room, not talking to the lamp.
        let mut engine = engine.heeding(Arc::new(|request, _, _, _, _| {
            (request == 2).then_some("not said to the lamp")
        }));
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        until_the_agent_asked(&mut engine, &script, 1).await;
        engine.submit(start(2));
        engine.retire_through(1);
        engine.submit(audio(2, 1));
        engine.submit(end(2));
        let said = said_by(&mut engine, 2).await.concat();
        assert_eq!(said, if kept { "It looks tidy." } else { "" }, "{words}");
        assert_eq!(script.asked.lock().unwrap().len(), 1, "{words}");
        assert!(
            engine.shared.kept_answer.lock().unwrap().is_none(),
            "{words}"
        );
    }
}

/// tests-9674 on #11876 (the main test lamp, 21 Dec 22:46, build 13): the
/// line that cut the agent's answer, a sound with no words, went on into
/// the next with its name heard there, and that next line dropped the
/// answer as not the line just before. A line going on from the cutting
/// line's sound says it in its place, the agent asked once.
#[tokio::test]
async fn an_agents_answer_cut_by_a_line_that_went_on_into_the_next_is_said_by_that_one() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("Set a timer for five minutes.".to_owned()),
                Ok(String::new()),
                Ok(String::new()),
            ]
            .into(),
        ),
        chats: Mutex::new([vec![text("Your timer is set."), Ok(ChatEvent::Done)]].into()),
        first_event_after: Some(Duration::from_millis(300)),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    until_the_agent_asked(&mut engine, &script, 1).await;
    // Request 2, a sound with no words, cuts it, and request 3 goes on from
    // its sound before request 2 is judged.
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    engine.submit(ProviderInput::Start {
        request: 3,
        session: 1,
        privacy_generation: 1,
        continues: true,
        continues_cut_off: false,
        over_the_lamp: false,
        after_stop: false,
        follows_on: false,
        over_the_lamps_voice: false,
        heard_of_cut: None,
        soft_lead_us: 0,
    });
    engine.retire_through(2);
    engine.submit(audio(3, 1));
    engine.submit(end(3));
    assert_eq!(said_by(&mut engine, 3).await.concat(), "Your timer is set.");
    assert_eq!(script.asked.lock().unwrap().len(), 1, "never asked again");
}

/// tests-9674 on #11876 (the main test lamp, 22 Dec 08:29, request 1005):
/// the kept answer, being said in a wordless line's place, was cut before
/// any of its sound by another line of no words, and nothing more was said.
/// That line says it in turn, the agent asked once.
#[tokio::test]
async fn a_kept_answer_cut_again_before_a_sound_is_said_by_the_next_wordless_line() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("Set a timer for five minutes.".to_owned()),
                Ok(String::new()),
                Ok(String::new()),
            ]
            .into(),
        ),
        chats: Mutex::new([vec![text("Your timer is set."), Ok(ChatEvent::Done)]].into()),
        first_event_after: Some(Duration::from_millis(1_000)),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    until_the_agent_asked(&mut engine, &script, 1).await;
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    // Request 2 begins saying it in its place, none of it sent yet.
    let until = std::time::Instant::now() + Duration::from_secs(2);
    while engine.shared.kept_said.lock().unwrap().is_none() {
        assert!(std::time::Instant::now() < until, "request 2 says it");
        let _ = tokio::time::timeout(Duration::from_millis(10), engine.next()).await;
    }
    engine.submit(start(3));
    engine.retire_through(2);
    engine.submit(audio(3, 1));
    engine.submit(end(3));
    assert_eq!(said_by(&mut engine, 3).await.concat(), "Your timer is set.");
    assert_eq!(script.asked.lock().unwrap().len(), 1, "never asked again");
}

/// The main test lamp, 23 Dec 11:32: a story from the agent, its first piece
/// sent and the rest still being written, was cut three times in 10 s by
/// lines of no words with "0 of its answer's 4 words" played, and nothing
/// was said. What counts as heard is what was played, not what was sent:
/// the next line with no words says it from its start, whichever of that
/// line's Start and the older turn's end comes first, and again when that
/// saying is cut unheard too. Once some of it was played, what is said now is
/// the agent's to choose.
#[tokio::test]
async fn an_agents_answer_sent_but_not_heard_is_said_by_the_next_wordless_line() {
    for (ended_first, played, again) in [
        (false, 0, false),
        (true, 0, false),
        (true, 0, true),
        (false, u64::MAX, false),
        (true, u64::MAX, false),
    ] {
        let case = format!("ended first {ended_first}, played {played}, again {again}");
        let script = Arc::new(Script {
            heard: Mutex::new(
                [
                    Ok("Tell me a story.".to_owned()),
                    Ok(String::new()),
                    Ok(String::new()),
                ]
                .into(),
            ),
            // Still being written at the cut: 300 ms for each part of it.
            chats: Mutex::new(
                [vec![
                    text("Once upon a time. The "),
                    text("keeper lit the lamp."),
                    text(" Then a ship came."),
                    Ok(ChatEvent::Done),
                ]]
                .into_iter()
                .chain((played > 0).then(|| vec![text("Where was I?"), Ok(ChatEvent::Done)]))
                .collect(),
            ),
            piece_gap: Some(Duration::from_millis(300)),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        sound_sent(&mut engine, 1).await;
        let cut_by = |engine: &mut Engine, line: u64, samples: u64| {
            if ended_first {
                engine.retire_through(line - 1);
            }
            engine.submit(start_cutting(line, line - 1, samples));
            engine.retire_through(line - 1);
            engine.submit(audio(line, 1));
            engine.submit(end(line));
        };
        cut_by(&mut engine, 2, played);
        let mut by = 2;
        if again {
            sound_sent(&mut engine, 2).await;
            cut_by(&mut engine, 3, 0);
            by = 3;
        }
        let said = said_by(&mut engine, by).await.concat();
        if played > 0 {
            assert_eq!(said, "Where was I?", "{case}");
            assert_eq!(script.asked.lock().unwrap().len(), 2, "{case}");
            continue;
        }
        assert!(said.starts_with("Once upon a time."), "{case}: {said:?}");
        assert!(said.ends_with("Then a ship came."), "{case}: {said:?}");
        assert_eq!(
            script.asked.lock().unwrap().len(),
            1,
            "{case}: never asked again"
        );
    }
}

/// The main test lamp, 23 Dec 23:31 and 24 Dec 00:03: two stories from the
/// agent, each cut in its middle by a line of no words, were never said on.
/// The agent is asked after each such cut, told how much of the answer that
/// was cut was heard, and what it writes then is an answer as any: cut in its
/// turn, it is told of that one. After a Stop nothing is asked or said.
#[tokio::test]
async fn each_wordless_cut_in_the_middle_of_a_story_is_asked_of_the_agent() {
    for stopped in [false, true] {
        let script = Arc::new(Script {
            heard: Mutex::new(
                ["Tell me a story.", "", ""]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            chats: Mutex::new(
                [
                    vec![text("One came. Two came. Three came."), Ok(ChatEvent::Done)],
                    vec![text("Two came. Three came."), Ok(ChatEvent::Done)],
                    vec![Ok(ChatEvent::Done)],
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        // Cut just into the second sentence of what the line before said.
        for (line, next) in [(2, "Two came. Three came."), (3, "")] {
            let first = first_piece_sent(&mut engine, line - 1).await;
            let mut start = start_cutting(line, line - 1, first + 1);
            if let ProviderInput::Start { after_stop, .. } = &mut start {
                *after_stop = stopped;
            }
            engine.submit(start);
            engine.retire_through(line - 1);
            engine.submit(audio(line, 1));
            engine.submit(end(line));
            let said = said_by(&mut engine, line).await.concat();
            if stopped {
                assert_eq!(said, "");
                break;
            }
            assert_eq!(said, next, "{line}");
        }
        let heard = "Onecame.".len() as u32;
        let cuts = [None, Some((1, heard)), Some((2, heard))];
        let asked = if stopped { 1 } else { 3 };
        assert_eq!(*script.cuts.lock().unwrap(), cuts[..asked]);
    }
}

/// What the agent goes on with after a line of no words, cut before any of it
/// is heard by another, is said by that one, the agent not asked again. A Stop
/// over it lets it go, and the agent is told how much was heard of its own
/// answer, not of the line it was said in the place of (Reviewers 1 and 4 on
/// #12464, 24 Dec).
#[tokio::test]
async fn a_story_gone_on_with_is_kept_unheard_and_told_as_the_agents_own_when_stopped() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            ["Tell me a story.", "", "", ""]
                .map(|words| Ok(words.to_owned()))
                .into(),
        ),
        chats: Mutex::new(
            [
                vec![text("One came. Two came. Three came."), Ok(ChatEvent::Done)],
                vec![text("Two came. Three came."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    let first = first_piece_sent(&mut engine, 1).await;
    for (line, samples) in [(2, first + 1), (3, 0)] {
        engine.submit(start_cutting(line, line - 1, samples));
        engine.retire_through(line - 1);
        engine.submit(audio(line, 1));
        engine.submit(end(line));
        assert_eq!(
            said_by(&mut engine, line).await.concat(),
            "Two came. Three came.",
            "{line}"
        );
    }
    let first = first_piece_sent(&mut engine, 3).await;
    super::kept_round::let_go(&engine.shared);
    let mut start = start_cutting(4, 3, first + 1);
    if let ProviderInput::Start { after_stop, .. } = &mut start {
        *after_stop = true;
    }
    engine.submit(start);
    let heard = "Twocame.".len() as u32;
    assert_eq!(*engine.shared.cut_heard.lock().unwrap(), Some((2, heard)));
    engine.retire_through(3);
    engine.submit(audio(4, 1));
    engine.submit(end(4));
    assert_eq!(said_by(&mut engine, 4).await.concat(), "");
    assert_eq!(script.asked.lock().unwrap().len(), 2, "not asked again");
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

/// A newer line with words of its own lets the kept answer go: its own
/// answer is said, never the older one's (barge-in, as built).
#[tokio::test]
async fn an_agents_answer_cut_by_a_line_with_words_is_let_go() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("Set a timer for five minutes.".to_owned()),
                Ok("No, ten.".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new(
            [
                vec![text("Five minutes, set."), Ok(ChatEvent::Done)],
                vec![text("Ten minutes, set."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        first_event_after: Some(Duration::from_millis(300)),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    until_the_agent_asked(&mut engine, &script, 1).await;
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    assert_eq!(said_by(&mut engine, 2).await.concat(), "Ten minutes, set.");
    assert_eq!(script.asked.lock().unwrap().len(), 2);
    // Request 1's answer is let go: only request 2's own may be kept.
    assert!(
        engine
            .shared
            .kept_answer
            .lock()
            .unwrap()
            .as_ref()
            .is_none_or(|kept| kept.request() == 2)
    );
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

/// A sound with no words cuts a line before the mind has said it is at its
/// usage limit: the sound's turn says so in the line's place, as it would an
/// answer, never silence, the limit told to an earlier line or not.
#[tokio::test]
async fn the_minds_usage_limit_told_after_a_wordless_cut_is_said_in_the_lines_place() {
    let limited = || {
        vec![
            Ok(ChatEvent::Line("line-1".to_owned())),
            Err(net::Error::UsageLimit(None)),
        ]
    };
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("Lamp, what time is it?".to_owned()),
                Ok("Lamp, turn the light off.".to_owned()),
                Ok(String::new()),
            ]
            .into(),
        ),
        chats: Mutex::new([limited(), limited()].into()),
        first_event_after: Some(Duration::from_millis(300)),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine.saying_the_limit();
    let limit = format!("audio:{}", DOWN_LINE_LIMIT.len());
    assert!(sent_with_down(&mut engine, 1).await.contains(&limit));
    engine.submit(start(2));
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    until_the_agent_asked(&mut engine, &script, 2).await;
    engine.retire_through(2);
    let mut sent = sent_with_down(&mut engine, 3).await;
    sent.dedup();
    assert_eq!(sent, [limit, "down".to_owned(), "complete".to_owned()]);
    assert_eq!(script.asked.lock().unwrap().len(), 2, "never asked again");
}

#[tokio::test]
async fn a_worded_call_is_asked_as_said() {
    let worded = asked_with("Lamp", |engine| engine, start(1), true, false).await;
    assert_eq!(worded[0].last(), Some(&Message::user("Lamp")));
    let asked = "Lamp, what time is it?";
    let whole = asked_with(asked, |engine| engine, start(1), true, false).await;
    assert_eq!(whole[0].last(), Some(&Message::user(asked)));
}

#[tokio::test]
async fn a_wordless_call_between_a_read_back_and_its_yes_keeps_the_write() {
    use crate::services::{NOTHING_WAITING, Pending, Turn, WRITE};
    let now = std::time::Instant::now();
    let waiting = |lines: u32| Pending {
        began_clear: true,
        service: "gmail".to_owned(),
        lines,
        ..Pending::new("s1", 0, now, "Send a mail.", "ann")
    };
    let yes = Turn {
        heard: true,
        owner: Some("ann"),
        sends: true,
        seen_owner: true,
        ..Turn::default()
    };
    let send = pai_gemini::ToolCall {
        id: "c1".to_owned(),
        name: WRITE.to_owned(),
        args: json!({"service": "gmail", "send_id": "s1"}),
    };
    let sends = |said: &str| {
        crate::services::lamp_said(1, said, now);
        let mut pending = crate::services::pending_for_test_take();
        crate::services::gate(&mut pending, &send, 2, &yes, now)
    };
    // The call neither discloses the pending write to the mind nor
    // replaces a real answer. A subsequent yes can still send.
    crate::services::pending_for_test(Some(waiting(0)));
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new())].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(ProviderInput::Called {
        request: 1,
        privacy_generation: 1,
    });
    engine.submit(end(1));
    turn(&mut engine).await;
    assert!(script.asked.lock().unwrap().is_empty());
    assert!(crate::services::awaits_an_answer());
    assert!(sends("").is_ok(), "the yes after the call sends");
    // Two lines since, so no answer awaited: still the yes after it sends.
    crate::services::pending_for_test(Some(waiting(2)));
    let asked = asked_with("", |engine| engine, start(1), true, false).await;
    assert!(asked.is_empty(), "no words to ask: {asked:?}");
    assert!(sends("Yes?").is_ok(), "the yes after a wordless call sends");
    // A worded line answered with no send drops it, as before.
    crate::services::pending_for_test(Some(waiting(0)));
    let asked = asked_with("What time is it?", |engine| engine, start(1), false, false).await;
    assert_eq!(asked.len(), 1);
    let refused = sends("It's three.").unwrap_err();
    assert_eq!(refused["error"], NOTHING_WAITING);
}

/// #1895 on the second route (the first builder, 19:49): B's first line,
/// said just after A's while the eyes' count would still say A, reaches
/// the memory as B's. Its memory call runs with B's admitted scope and its
/// chat is told for B, never for A. Deepgram and DeepSeek are the script.
#[tokio::test]
async fn b_first_line_after_a_is_admitted_as_bs() {
    use crate::memory_scope::FaceCache;
    let path = std::env::temp_dir().join(format!(
        "sixth-b-first-line-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let observe = |cache: &FaceCache, name: &str| {
        crate::eyes_known::text(&path, name);
        cache.replace(
            cache.begin_refresh(),
            crate::known_faces::FaceObservation::read(&path),
        );
    };
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("Lamp, remember that my test code is 417.".to_owned()),
                Ok("Lamp, remember that my test code is 2580.".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new(
            [
                vec![text("Got it."), Ok(ChatEvent::Done)],
                vec![text("Got it."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let cache = Arc::new(FaceCache::default());
    let mut engine = engine.with_memory_scope(
        pai_turn_owner::BootId::new([13; 16]).unwrap(),
        cache.clone(),
    );
    engine.memory_camera(true, 1);
    let mut scopes: Vec<Option<String>> = Vec::new();
    observe(&cache, "A");
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    scopes.push(
        engine
            .memory_lease()
            .unwrap()
            .scope()
            .unwrap()
            .person()
            .map(str::to_owned),
    );
    // B steps in; A's line is just over.
    observe(&cache, "B");
    engine.submit(start(2));
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    turn(&mut engine).await;
    scopes.push(
        engine
            .memory_lease()
            .unwrap()
            .scope()
            .unwrap()
            .person()
            .map(str::to_owned),
    );
    let a = crate::remember::person_id("A");
    let b = crate::remember::person_id("B");
    assert_eq!(scopes, [Some(a.clone()), Some(b.clone())]);
    crate::eyes_known::nobody(&path);
}

/// Seeing someone speak (`PAI_SECOND_SPEAKING_FACE=on`, the first builder
/// on #1722, 00:08 and 00:23): A is known at the lamp with face `f1`. A line
/// that `f2` is seen speaking through is told as the room's, and its memory
/// call runs with the room's scope; a line A's own face speaks stays A's;
/// one both faces speak through is the room's (Third on #2008).
/// Deepgram and DeepSeek are the script; the eyes are a feeder thread.
#[tokio::test]
async fn a_line_another_face_spoke_is_the_rooms_and_the_known_faces_stays_theirs() {
    use crate::memory_scope::FaceCache;
    use crate::speaking_faces::SpeakingFaces;
    use std::sync::atomic::{AtomicBool, Ordering};
    let path = std::env::temp_dir().join(format!(
        "ten-speaking-face-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    crate::eyes_known::name(&path, "A", None);
    crate::eyes_known::face(&path, Some("f1"));
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("Lamp, remember that my test code is 417.".to_owned()),
                Ok("Lamp, remember that my test code is 417.".to_owned()),
                Ok("Lamp, remember that my test code is 417.".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new(
            [
                vec![text("Got it."), Ok(ChatEvent::Done)],
                vec![text("Got it."), Ok(ChatEvent::Done)],
                vec![text("Got it."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let cache = Arc::new(FaceCache::default());
    let eyes = Arc::new(SpeakingFaces::default());
    let mut engine = engine
        .with_memory_scope(
            pai_turn_owner::BootId::new([14; 16]).unwrap(),
            cache.clone(),
        )
        .seeing_who_speaks(eyes.clone(), path.clone());
    engine.memory_camera(true, 1);
    let mut scopes: Vec<Option<String>> = Vec::new();
    cache.replace(
        cache.begin_refresh(),
        crate::known_faces::FaceObservation::read(&path),
    );
    for (line, speaking) in [(1, &["f2"][..]), (2, &["f1"]), (3, &["f1", "f2"])] {
        // The eyes, while the line is said: one face speaking, one not.
        let done = Arc::new(AtomicBool::new(false));
        let feeder = {
            let (eyes, done) = (eyes.clone(), done.clone());
            std::thread::spawn(move || {
                let mut frame = 0u64;
                while !done.load(Ordering::Acquire) {
                    let faces = pai_msgs::Faces {
                        faces: ["f1", "f2"]
                            .map(|id| pai_msgs::Face {
                                pitch: None,
                                looking: None,
                                id: id.to_owned(),
                                xmin: 0.1,
                                ymin: 0.1,
                                xmax: 0.3,
                                ymax: 0.4,
                                confidence: 1.0,
                                yaw: None,
                                facing: None,
                                speaking: Some(pai_msgs::Speaking {
                                    state: if speaking.contains(&id) {
                                        pai_msgs::SpeakingState::Yes
                                    } else {
                                        pai_msgs::SpeakingState::No
                                    },
                                    score: 0.9,
                                    from: None,
                                }),
                                follows: None,
                            })
                            .into(),
                    };
                    frame += 1;
                    eyes.look(Instant::now(), Some((("eyes", frame), &faces)));
                    std::thread::sleep(Duration::from_millis(2));
                }
            })
        };
        engine.submit(start(line));
        engine.submit(audio(line, 1));
        tokio::time::sleep(Duration::from_millis(40)).await;
        engine.submit(end(line));
        turn(&mut engine).await;
        scopes.push(
            engine
                .memory_lease()
                .unwrap()
                .scope()
                .unwrap()
                .person()
                .map(str::to_owned),
        );
        done.store(true, Ordering::Release);
        feeder.join().unwrap();
    }
    let a = crate::remember::person_id("A");
    assert_eq!(scopes, [None, Some(a.clone()), None]);
    crate::eyes_known::nobody(&path);
}

/// The reviewer on #2008: the control for
/// `a_line_another_face_spoke_is_the_rooms_and_the_known_faces_stays_theirs`.
/// The same `f2` line, with the eyes seeing it, but without
/// `PAI_SECOND_SPEAKING_FACE` (no `seeing_who_speaks`), stays A's, as
/// before: told for A, its memory call in A's scope.
#[tokio::test]
async fn without_the_switch_a_line_another_face_spoke_stays_the_known_persons() {
    use crate::memory_scope::FaceCache;
    use crate::speaking_faces::SpeakingFaces;
    let path = std::env::temp_dir().join(format!(
        "ten-speaking-face-off-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    crate::eyes_known::name(&path, "A", None);
    crate::eyes_known::face(&path, Some("f1"));
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Lamp, remember that my test code is 417.".to_owned())].into()),
        chats: Mutex::new([vec![text("Got it."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let cache = Arc::new(FaceCache::default());
    let mut engine = engine.with_memory_scope(
        pai_turn_owner::BootId::new([17; 16]).unwrap(),
        cache.clone(),
    );
    engine.memory_camera(true, 1);
    let mut scopes: Vec<Option<String>> = Vec::new();
    cache.replace(
        cache.begin_refresh(),
        crate::known_faces::FaceObservation::read(&path),
    );
    // The eyes see f2 speaking all through the line; nothing reads them.
    let eyes = SpeakingFaces::default();
    let speaking = pai_msgs::Faces {
        faces: vec![pai_msgs::Face {
            pitch: None,
            looking: None,
            id: "f2".into(),
            xmin: 0.1,
            ymin: 0.1,
            xmax: 0.3,
            ymax: 0.4,
            confidence: 1.0,
            yaw: None,
            facing: None,
            speaking: Some(pai_msgs::Speaking {
                state: pai_msgs::SpeakingState::Yes,
                score: 0.9,
                from: None,
            }),
            follows: None,
        }],
    };
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    for frame in 0..10u64 {
        eyes.look(Instant::now(), Some((("eyes", frame), &speaking)));
        tokio::time::sleep(Duration::from_millis(4)).await;
    }
    engine.submit(end(1));
    turn(&mut engine).await;
    scopes.push(
        engine
            .memory_lease()
            .unwrap()
            .scope()
            .unwrap()
            .person()
            .map(str::to_owned),
    );
    let a = crate::remember::person_id("A");
    assert_eq!(scopes, [Some(a.clone())]);
    crate::eyes_known::nobody(&path);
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
            chats: Mutex::new(
                lines
                    .iter()
                    .map(|_| vec![text("Sure."), Ok(ChatEvent::Done)])
                    .collect(),
            ),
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
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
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
    // Each line was heard as its own words, in order.
    let firsts: Vec<Option<Message>> = kept
        .asked
        .lock()
        .unwrap()
        .iter()
        .map(|asked| asked.last().cloned())
        .collect();
    assert_eq!(firsts[0], Some(Message::user("What time is it?")));
    assert_eq!(firsts[1], Some(Message::user("And tomorrow?")));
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
            chats: Mutex::new(
                [
                    vec![text("Hi."), Ok(ChatEvent::Done)],
                    vec![text("Hello."), Ok(ChatEvent::Done)],
                ]
                .into(),
            ),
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
        chats: Mutex::new(
            lines
                .iter()
                .map(|_| vec![text("Sure."), Ok(ChatEvent::Done)])
                .collect(),
        ),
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
    assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
    // The first line took it, and opened only the next line's.
    assert_eq!(listened(&played), 2);
    assert_eq!(
        played.asked.lock().unwrap()[0].last(),
        Some(&Message::user("What time is it?"))
    );
    // Listening stopped and allowed again: opened anew, and taken.
    engine.listening(false, 1);
    engine.listening(true, 1);
    assert_eq!(listened(&played), 3);
    tokio::task::yield_now().await;
    engine.submit(start(2));
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
    assert_eq!(listened(&played), 4);
    // The one kept after line 1 went with listening, its scripted words
    // with it; line 2 is heard on the one opened after.
    assert_eq!(
        played.asked.lock().unwrap()[1].last(),
        Some(&Message::user("Thanks."))
    );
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

/// #2135 (the first builder on #1722 at 02:16; the worker always asks for
/// it): a line whose words end before a name is not answered until
/// [`OPEN_NAME_WITHIN`] (2.5 s) after its end. The name said as the next line in
/// that time goes on from it, and the two are asked as one; with none, it is
/// asked as it is. A line that gives its name, or an engine not asked to
/// wait ([`Engine::waiting_for_a_name`]), is asked at once.
#[tokio::test(start_paused = true)]
async fn a_line_ending_before_its_name_waits_for_it() {
    let begin = |request, continues_cut_off| ProviderInput::Start {
        request,
        session: 1,
        privacy_generation: 1,
        continues: false,
        continues_cut_off,
        over_the_lamp: false,
        after_stop: false,
        follows_on: false,
        over_the_lamps_voice: false,
        heard_of_cut: None,
        soft_lead_us: 0,
    };
    let script = |heard: &[&str]| {
        Arc::new(Script {
            heard: Mutex::new(heard.iter().map(|line| Ok((*line).to_owned())).collect()),
            chats: Mutex::new(
                heard
                    .iter()
                    .map(|_| vec![text("Nice to meet you."), Ok(ChatEvent::Done)])
                    .collect(),
            ),
            ..Script::default()
        })
    };
    let asked = |script: &Script| -> Vec<Option<Message>> {
        script
            .asked
            .lock()
            .unwrap()
            .iter()
            .map(|asked| asked.last().cloned())
            .collect()
    };
    // The name goes on from it, 2 s after its end (past the 1.5 s of
    // `CARRY_AFTER_END`, as at 05:53): asked once, as one line.
    let played = script(&["Hey Lamp, my name is", "Jim. Please remember it."]);
    let (engine, _) = scripted(played.clone());
    let mut engine = engine.waiting_for_a_name(true);
    engine.submit(begin(1, false));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    tokio::time::sleep(Duration::from_millis(2_000)).await;
    assert!(asked(&played).is_empty(), "nothing asked before the name");
    engine.submit(begin(2, true));
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    let heard = turn(&mut engine).await;
    assert_eq!(heard.last().unwrap(), "complete", "{heard:?}");
    assert_eq!(
        asked(&played),
        [Some(Message::user("Jim. Please remember it."))]
    );
    // No name comes: asked as it is, 2.5 s after its end, not before.
    let alone = script(&["Hey Lamp, my name is"]);
    let (engine, _) = scripted(alone.clone());
    let mut engine = engine.waiting_for_a_name(true);
    engine.submit(begin(1, false));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    tokio::time::sleep(Duration::from_millis(2_400)).await;
    assert!(asked(&alone).is_empty(), "still waiting at 2.4 s");
    assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
    assert_eq!(asked(&alone), [Some(Message::user("Hey Lamp, my name is"))]);
    // A line that gives its name, or the switch off: asked at once.
    for (on, line) in [
        (true, "Hey Lamp, my name is Jim."),
        (false, "Hey Lamp, my name is"),
    ] {
        let at_once = script(&[line]);
        let (engine, _) = scripted(at_once.clone());
        let mut engine = engine.waiting_for_a_name(on);
        engine.submit(begin(1, false));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(asked(&at_once), [Some(Message::user(line))], "{line}");
        turn(&mut engine).await;
    }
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
        heard: Mutex::new(
            [
                Ok("What time is it".to_owned()),
                Ok("And tomorrow".to_owned()),
            ]
            .into(),
        ),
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
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    turn(&mut engine).await;
    let said = engine.shared.lamp_said.lock().unwrap().clone();
    assert_eq!(said.0, 1);
    assert!(said.1.contains("It's four."), "{said:?}");
    engine.submit(start(2));
    engine.submit(audio(2, 1));
    engine.submit(end(2));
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
        heard: Mutex::new([Ok("What time is it?".to_owned())].into()),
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
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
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
            script: Arc::new(Script {
                chats: Mutex::new(
                    [
                        vec![text("One."), Ok(ChatEvent::Done)],
                        vec![text("Two."), Ok(ChatEvent::Done)],
                    ]
                    .into(),
                ),
                ..Default::default()
            }),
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
            assert_eq!(
                script.script.asked.lock().unwrap()[index].last(),
                Some(&Message::user(lines[index]))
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
            script: Arc::new(Script {
                chats: Mutex::new(
                    [
                        vec![text("One."), Ok(ChatEvent::Done)],
                        vec![text("Two."), Ok(ChatEvent::Done)],
                    ]
                    .into(),
                ),
                ..Default::default()
            }),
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
        assert_eq!(
            script.script.asked.lock().unwrap()[1].last(),
            Some(&Message::user(lines[1]))
        );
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

/// #2997 (`PAI_SECOND_OWN_ECHO`): on lamp-4ace on 22 Oct, 5 of the 8
/// lines mostly of the lamp's own words were answered. With the switch, its
/// answer heard back over its voice is held, and its own words leading a
/// person's line over it are not sent to the model; without, both are asked
/// as heard, as before. The hearing is told the same words, the person's
/// alone (`Engine::telling_every_line`, contract 0.114).
#[tokio::test(start_paused = true)]
async fn the_lamps_own_words_heard_back_are_held_or_taken_out_only_with_the_switch() {
    for on in [false, true] {
        let script = Arc::new(Script {
            heard: Mutex::new(
                [
                    Ok("What time is it?".to_owned()),
                    Ok("It's four in the morning.".to_owned()),
                    Ok("in the morning set an alarm for seven please".to_owned()),
                ]
                .into(),
            ),
            chats: Mutex::new(
                [
                    vec![text("It's four in the morning."), Ok(ChatEvent::Done)],
                    vec![text("Good night."), Ok(ChatEvent::Done)],
                    vec![text("Done."), Ok(ChatEvent::Done)],
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let told: Arc<Mutex<Vec<(u64, String)>>> = Arc::default();
        let every = told.clone();
        let mut engine =
            engine
                .holding_own_echo(on)
                .telling_every_line(Arc::new(move |request, words| {
                    every.lock().unwrap().push((request, words.to_owned()));
                }));
        spoken_turn(&mut engine);
        turn(&mut engine).await;
        // Its own answer, heard back over its voice.
        engine.submit(start_over(2));
        engine.submit(audio(2, 1));
        engine.submit(end(2));
        let echo = turn(&mut engine).await;
        if on {
            assert_eq!(
                echo,
                ["started:2", "heard:It's four in the morning.", "complete"],
                "on"
            );
        } else {
            assert!(echo.contains(&"said:Good night.".to_owned()), "{echo:?}");
        }
        // A person's line over it, led by three of its words.
        engine.submit(start_over(3));
        engine.submit(audio(3, 1));
        engine.submit(end(3));
        let mixed = turn(&mut engine).await;
        assert!(
            mixed.contains(&"heard:in the morning set an alarm for seven please".to_owned()),
            "{mixed:?}"
        );
        let asked = script.asked.lock().unwrap();
        assert_eq!(asked.len(), if on { 2 } else { 3 }, "on {on}");
        let (echo, mixed) = if on {
            ("", "set an alarm for seven please")
        } else {
            (
                "It's four in the morning.",
                "in the morning set an alarm for seven please",
            )
        };
        assert_eq!(
            *told.lock().unwrap(),
            [(1, "What time is it?"), (2, echo), (3, mixed)]
                .map(|(request, words)| (request, words.to_owned())),
            "on {on}"
        );
    }
}

/// A waiting read-back's own words returned by the room never send it (App
/// Only's and Thirteen's P1s on #6009). The read-back ends by asking, "Shall
/// I send it?", so a line with a word of the person's begun after it is an
/// answer to the lamp's question and reaches the model whole: "Yes, send
/// it.", "Um, yes, send it.". (Nothing but the lamp's own words there is
/// held: [`a_read_backs_own_words_in_its_tail_are_held_and_never_sent`].)
/// Begun in the tail with the lamp's words ("send it" is in both), it is
/// marked (Thirteen's option 1), and the model's send on it goes only in the
/// asker's voice: the lamp's own, or no print twice, never sends. A "Yes."
/// or a line past the tail is anyone's agreement, as the owner settled.
#[tokio::test(start_paused = true)]
async fn the_lamps_own_send_phrase_heard_back_never_agrees_for_the_person() {
    const READ_BACK: &str = "Send an email to Bob saying hi. Shall I send it?";
    // The line's first sound read at 100 s on the monotonic clock.
    const BEGAN_US: u64 = 100_000_000;
    for (heard, after_tail, marked) in [
        ("Okay, yes, send it.", false, true),
        ("Um, yes, send it.", false, true),
        ("Yes, send it.", false, true),
        ("Yes.", false, false),
        ("Yes, send it.", true, false),
        ("Send it.", true, false),
        ("Yes.", true, false),
    ] {
        let why = format!("{heard} after the tail {after_tail}");
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("Email Bob hi.".to_owned()), Ok(heard.to_owned())].into()),
            chats: Mutex::new(
                [
                    vec![text(READ_BACK), Ok(ChatEvent::Done)],
                    vec![text("Sent."), Ok(ChatEvent::Done)],
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let mut engine = engine.holding_own_echo(true);
        spoken_turn(&mut engine);
        turn(&mut engine).await;
        let mut kept = crate::services::Pending::new(
            "s1",
            1,
            std::time::Instant::now(),
            "Send an email to Bob saying hi.",
            "ann",
        );
        kept.service = "gmail".to_owned();
        kept.spoken_from = Some(std::time::Instant::now() - Duration::from_secs(60));
        crate::services::pending_for_test(Some(kept));
        // The read-back played to its end 0.3 s before the line began, or
        // 3 s before it: past the 1.5 s tail.
        let ended_ago_us = if after_tail { 3_000_000 } else { 300_000 };
        engine
            .shared
            .said_until_us
            .store(BEGAN_US - ended_ago_us, Ordering::Relaxed);
        engine.submit(start(2));
        engine.submit(ProviderInput::Audio {
            request: 2,
            privacy_generation: 1,
            sequence: 1,
            read_completed_at_us: BEGAN_US,
            samples: vec![0; pai_audio::CAPTURE_SAMPLES],
        });
        engine.submit(end(2));
        let labels = turn(&mut engine).await;
        let asked = script.asked.lock().unwrap().len();
        assert_eq!(asked, 2, "{why}: {labels:?}");
        let last = format!("{:?}", script.asked.lock().unwrap()[1].last());
        assert!(last.contains(heard), "{why}: {last}");
        assert!(
            labels.contains(&"said:Sent.".to_owned()),
            "{why}: {labels:?}"
        );
        // The model's send on it, judged as `services::run` judges it: the
        // line's mark as the waiting write holds it, and the voice's likeness
        // to the asker's (the lamp's own sounds unlike it, or gives no print).
        let pending = crate::services::pending_for_test_take();
        let in_echo_tail = pending.as_ref().is_some_and(|kept| kept.in_echo_tail(2));
        assert_eq!(in_echo_tail, marked, "{why}");
        let send_on = |mut pending: Option<crate::services::Pending>, alike, request| {
            let send = pai_gemini::ToolCall {
                id: "c".to_owned(),
                name: crate::services::WRITE.to_owned(),
                args: json!({"service": "gmail", "send_id": "s1"}),
            };
            let turn = crate::services::Turn {
                heard: true,
                owner: Some("ann"),
                sends: true,
                seen_owner: true,
                in_echo_tail,
                alike,
                other_seen: false,
                asker_seen: false,
                plain_yes: false,
                run_owner_likeness: None,
            };
            let told = crate::services::gate(
                &mut pending,
                &send,
                request,
                &turn,
                std::time::Instant::now(),
            );
            (told, pending)
        };
        if !marked {
            // Any voice, or none known.
            for alike in [None, Some(0.1), Some(0.9)] {
                let (told, _) = send_on(pending.clone(), alike, 2);
                assert_eq!(told.expect(&why).args["said"], "send", "{why}");
            }
            continue;
        }
        // The lamp's own voice, unlike the asker's: cancelled.
        let (told, left) = send_on(pending.clone(), Some(0.3), 2);
        assert_eq!(
            told.unwrap_err()["error"],
            crate::services::OTHER_VOICE,
            "{why}"
        );
        assert_eq!(left, None, "{why}: cancelled");
        // No print: not sent, one more try; no print again: cancelled.
        let (told, left) = send_on(pending.clone(), None, 2);
        assert_eq!(
            told.unwrap_err()["error"],
            crate::services::NO_PRINT_YET,
            "{why}"
        );
        let (told, _) = send_on(left, None, 3);
        assert_eq!(
            told.unwrap_err()["error"],
            crate::services::OTHER_VOICE,
            "{why}"
        );
        // The asker's voice, and the private room's 1.0: sent.
        for alike in [0.9, 1.0] {
            let (told, left) = send_on(pending.clone(), Some(alike), 2);
            let sent = told.expect(&why);
            assert_eq!(sent.args["send_id"], "s1", "{why}");
            assert_eq!(sent.args["said"], "send", "{why}");
            assert_eq!(left, None, "{why}: sent once");
        }
    }
}

/// App Only's and Thirteen's P1s on #6206, in the private room, where a
/// send's voice is never judged (`alike` 1.0): a read-back ends on a
/// question, and a late piece of its tail heard back reads as a yes ("send
/// it.", "go ahead.", "Gửi nhé."). Begun in its tail, a line of nothing but
/// its words is held as its echo: the model never hears it, so nothing is
/// sent, and the write still waits for the person's own yes. "Yes, send it."
/// there, with a word of the person's, still reaches the model, marked as in
/// the tail with the lamp's words.
#[tokio::test(start_paused = true)]
async fn a_read_backs_own_words_in_its_tail_are_held_and_never_sent() {
    // The line's first sound read at 100 s on the monotonic clock, 0.3 s
    // after the read-back would have played to its end.
    const BEGAN_US: u64 = 100_000_000;
    crate::person::set_private_room_for_test(Some(true));
    for (read_back, heard, held) in [
        (
            "Send an email to Bob saying hi. Shall I send it?",
            "send it.",
            true,
        ),
        (
            "Send an email to Bob saying hi. Shall I send it?",
            "Shall I send it?",
            true,
        ),
        (
            "Add Dentist at six to your calendar. Shall I go ahead?",
            "go ahead.",
            true,
        ),
        ("Gửi thư cho Bob: chào bạn. Gửi nhé?", "Gửi nhé.", true),
        ("Gửi thư cho Bob: chào bạn. Gửi không?", "Gửi không.", true),
        (
            "Send an email to Bob saying hi. Shall I send it?",
            "Yes, send it.",
            false,
        ),
    ] {
        let why = format!("{heard} after {read_back}");
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("Email Bob hi.".to_owned()), Ok(heard.to_owned())].into()),
            chats: Mutex::new(
                [
                    vec![text(read_back), Ok(ChatEvent::Done)],
                    vec![text("Sent."), Ok(ChatEvent::Done)],
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let mut engine = engine.holding_own_echo(true);
        spoken_turn(&mut engine);
        turn(&mut engine).await;
        let mut kept = crate::services::Pending::new(
            "s1",
            1,
            std::time::Instant::now(),
            "Send an email to Bob saying hi.",
            "ann",
        );
        kept.service = "gmail".to_owned();
        kept.spoken_from = Some(std::time::Instant::now() - Duration::from_secs(60));
        crate::services::pending_for_test(Some(kept));
        engine
            .shared
            .said_until_us
            .store(BEGAN_US - 300_000, Ordering::Relaxed);
        engine.submit(start(2));
        engine.submit(ProviderInput::Audio {
            request: 2,
            privacy_generation: 1,
            sequence: 1,
            read_completed_at_us: BEGAN_US,
            samples: vec![0; pai_audio::CAPTURE_SAMPLES],
        });
        engine.submit(end(2));
        let labels = turn(&mut engine).await;
        let asked = script.asked.lock().unwrap().len();
        let pending = crate::services::pending_for_test_take();
        if held {
            // The model never hears it: no send is called on it, and the
            // write still waits, the line not counted as the person's.
            assert_eq!(asked, 1, "{why}: {labels:?}");
            assert!(
                !labels.contains(&"said:Sent.".to_owned()),
                "{why}: {labels:?}"
            );
            let kept = pending.expect(&why);
            assert!(!kept.in_echo_tail(2), "{why}");
            assert_eq!(kept.echoes, 1, "{why}");
            continue;
        }
        assert_eq!(asked, 2, "{why}: {labels:?}");
        let last = format!("{:?}", script.asked.lock().unwrap()[1].last());
        assert!(last.contains(heard), "{why}: {last}");
        assert!(
            pending.expect(&why).in_echo_tail(2),
            "{why}: marked in the tail with the lamp's words"
        );
    }
    crate::person::set_private_room_for_test(None);
}

/// #4004 (the Reviewer-lead's P2): the lamp's own "Stop it!" heard back over
/// its voice, with `PAI_SPOKEN_STOP_ENDS` on, is never answered "Okay, I'll
/// stop there.": its words are the lamp's own answer's.
#[tokio::test(start_paused = true)]
async fn the_lamps_own_stop_heard_back_is_held_not_answered_as_a_stop() {
    // It may close the voice's conversation: hold the thread and leave it new.
    let _thread = thread_held();
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("Tell me about the ogre.".to_owned()),
                Ok("Stop it!".to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new(
            [
                vec![text("Stop it!"), Ok(ChatEvent::Done)],
                vec![text("Mm."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine.holding_own_echo(true).ending_spoken_stops(true);
    spoken_turn(&mut engine);
    turn(&mut engine).await;
    engine.submit(start_over(2));
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    let echo = turn(&mut engine).await;
    // Too short for the own-echo rule, so asked as before this switch,
    // never answered with the stop line.
    assert!(
        !echo
            .iter()
            .any(|line| line.contains(crate::spoken_stop::LINE)),
        "{echo:?}"
    );
    assert_eq!(script.asked.lock().unwrap().len(), 2);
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
            chats: Mutex::new([vec![text("Sounds good."), Ok(ChatEvent::Done)]].into()),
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
        assert!(
            labels.contains(&"said:Sounds good.".to_owned()),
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
            chats: Mutex::new([vec![text("Done."), Ok(ChatEvent::Done)]].into()),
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
        assert!(labels.contains(&"said:Done.".to_owned()), "{labels:?}");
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
async fn a_line_ending_on_a_filler_is_told_and_the_filler_never_reaches_the_model() {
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
            chats: Mutex::new([vec![text("Added both."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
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
        let asked = script.asked.lock().unwrap();
        assert_eq!(asked.len(), 1, "one line, one chat; on {on}");
        assert_eq!(asked[0].last(), Some(&Message::user(words)), "on {on}");
    }
}

/// #2807: right after a restart the face cache holds nobody yet, so a
/// remembered face's first line is admitted as the room's. With its turn
/// told by its own scope (as every lamp's is) its keep looks again and
/// finds the face the eyes name by then; its reads stay the room's.
/// Without a scoped builder, or with the camera closed, it never looks.
#[tokio::test]
async fn the_first_line_after_a_restart_keeps_for_the_face_the_eyes_name_later() {
    use crate::memory_scope::FaceCache;
    let path = std::env::temp_dir().join(format!(
        "keep-late-engine-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    crate::eyes_known::text(&path, "A");
    let a = crate::remember::person_id("A");
    let lease_of = |engine: &Engine| {
        engine
            .turn
            .as_ref()
            .unwrap()
            .memory_scope
            .as_ref()
            .unwrap()
            .lease()
    };
    for camera in [true, false] {
        let cache = Arc::new(FaceCache::default());
        let (engine, _) = scripted(Arc::new(Script::default()));
        let mut engine =
            engine.with_memory_scope(pai_turn_owner::BootId::new([9; 16]).unwrap(), cache.clone());
        engine.memory_camera(camera, 1);
        engine.submit(start(1));
        let lease = lease_of(&engine);
        assert_eq!(
            lease.scope().unwrap().person(),
            None,
            "admitted as the room's"
        );
        cache.replace(
            cache.begin_refresh(),
            crate::known_faces::FaceObservation::read(&path),
        );
        // The line's end, as `spoken` decides it.
        lease.record_keeper(lease.face_at_end(Instant::now()));
        let keeper = lease.keeper_within(std::time::Duration::ZERO);
        if camera {
            assert_eq!(keeper.as_deref(), Some(a.as_str()));
        } else {
            assert_eq!(keeper, None, "camera {camera}");
        }
        assert_eq!(
            lease.scope().unwrap().person(),
            None,
            "reads stay the room's"
        );
    }
    crate::eyes_known::nobody(&path);
}

/// Eighth's P1 and P2 on #3108, through the second voice's own line end:
/// after a restart the face cache holds nobody, so each first line is
/// admitted as the room's. A (face `f1`) is named while the line is said.
/// - Unknown B (`f2`) is seen speaking the line while A sits in view: the
///   keep is not A's, it stays the room's.
/// - A is seen speaking it alone: the keep is A's.
/// - Nobody is named by the line's end plus `KEEPER_WAIT`; A walks in while
///   the lamp answers, before the keep: the keep is not A's.
/// - reviewer-three's P2: the final words come back 600 ms after the end,
///   past `KEEPER_WAIT`: the keeper is still named as of the end.
/// - El's P2: a warm cache (cold long ago, it named nobody since) arms no
///   late look: A first cached mid-line, nobody seen speaking (an unknown
///   voice off camera), the keep stays the room's.
/// - The #2807 run on lamp-c0a4 at `39a68c91b`: a restart 1 s before the
///   line and a refresh naming nobody since: still cold (`COLD_FOR`), so A
///   named mid-line is the keeper. And a warm cache whose eyes' known set is
///   rewritten by another writer (a face remembered through the eyes' own
///   socket) just before the line: cold again, A is the keeper.
/// - The #2807 run on lamp-c0a4 at 05:13 on 23 October: warm as the line
///   began; the eyes' known answer changed mid-line (cold, naming nobody), then
///   A was named, before the line's end plus `KEEPER_WAIT`: A is the keeper,
///   A's face (`f1`) in view since before the line and named beside the
///   known answer (`PAI_EYES_SPEAKING`). El's walk-in: the same, A's face
///   first in view as the known set changes: the keep stays the room's. And
///   with the eyes' speaking off, a mid-line change keeps for nobody.
#[tokio::test]
async fn a_late_looks_keeper_is_the_face_seen_speaking_by_the_lines_end() {
    use crate::memory_scope::{FaceCache, KEEPER_WAIT};
    use crate::speaking_faces::SpeakingFaces;
    use std::sync::atomic::{AtomicBool, Ordering};
    let directory = std::env::temp_dir().join(format!(
        "keep-late-speaking-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("known");
    crate::eyes_known::name(&path, "A", None);
    crate::eyes_known::face(&path, Some("f1"));
    let a = crate::remember::person_id("A");
    // (what, the face speaking the line, A named during the line or only
    // after its end and the wait, when the final words come back after the
    // line's end, the keeper the keep is given). Words back 600 ms after the
    // end, past `KEEPER_WAIT`, as is common on a lamp (reviewer-three's P2).
    // A warm cache answered nobody before the line began (El's P2); every
    // other case is cold, as right after a restart.
    let late = Some(Duration::from_millis(600));
    for (what, speaking, during, finish_after, expected) in [
        ("B speaks, A in view", "f2", true, None, None),
        ("A speaks alone", "f1", true, None, Some(a.clone())),
        ("A walks in during the answer", "f1", false, None, None),
        (
            "A speaks alone, words late",
            "f1",
            true,
            late,
            Some(a.clone()),
        ),
        ("B speaks, A in view, words late", "f2", true, late, None),
        (
            "warm: nobody seen speaking, A cached mid-line",
            "",
            true,
            None,
            None,
        ),
        (
            "restart 1 s ago, nobody named since, A named mid-line",
            "",
            true,
            None,
            Some(a.clone()),
        ),
        (
            "known set rewritten by another writer, A named mid-line",
            "",
            true,
            None,
            Some(a.clone()),
        ),
        (
            "known file named A then nobody, A named mid-line",
            "",
            true,
            None,
            Some(a.clone()),
        ),
        (
            "warm, the known set changes mid-line, A named after",
            "",
            true,
            None,
            Some(a.clone()),
        ),
        (
            "warm, the known set changes mid-line, A walks in",
            "",
            true,
            None,
            None,
        ),
        (
            "warm, the known set changes mid-line, the eyes' speaking off",
            "",
            true,
            None,
            None,
        ),
    ] {
        let warm = what.starts_with("warm");
        let mid_line = what.starts_with("warm, the known set");
        // Seen first as the known set changes, not before the line.
        let walks_in = what.ends_with("A walks in");
        // `PAI_EYES_SPEAKING` off: no passing id beside the known answer.
        let sight = mid_line && !what.ends_with("speaking off");
        let a_in_view = Arc::new(AtomicBool::new(!walks_in));
        let lamp = what.starts_with("restart") || what.starts_with("known");
        // Fresh for this case: the eyes name A, on `f1`, for 4 s from now.
        crate::eyes_known::name(&path, "A", None);
        crate::eyes_known::face(&path, Some("f1"));
        let script = Arc::new(Script {
            finish_after,
            heard: Mutex::new(
                [Ok(
                    "Lamp, remember my sister's wedding is Saturday.".to_owned()
                )]
                .into(),
            ),
            chats: Mutex::new([vec![text("Got it."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script);
        let cache = Arc::new(FaceCache::default());
        let eyes = Arc::new(SpeakingFaces::default());
        let mut engine = engine
            .with_memory_scope(
                pai_turn_owner::BootId::new([28; 16]).unwrap(),
                cache.clone(),
            )
            .seeing_who_speaks(eyes.clone(), path.clone());
        if sight {
            engine = engine.confirming_forgets_by_sight(eyes.clone(), path.clone());
        }
        engine.memory_camera(true, 1);
        let long_ago = Instant::now()
            .checked_sub(crate::memory_scope::COLD_FOR + Duration::from_secs(1))
            .unwrap();
        if warm {
            // Cold long ago (past `COLD_FOR`), and a refresh since named
            // nobody, before the line.
            cache.cold_since(long_ago);
            assert!(cache.replace(cache.begin_refresh(), None));
        }
        // A refresh as the worker's: the known answer's mark, then its
        // observation.
        let refresh = || {
            let mut token = cache.begin_refresh();
            let changed = cache.known_file_read(
                &mut token,
                crate::known_faces::KnownMark::read(&path),
                Instant::now(),
            );
            cache.replace(token, crate::known_faces::FaceObservation::read(&path));
            changed
        };
        if what.starts_with("restart") {
            // The voice restarted 1 s ago; a refresh since named nobody.
            cache.cold_since(Instant::now() - Duration::from_secs(1));
            crate::eyes_known::nobody(&path);
            assert!(!refresh());
        }
        if what.starts_with("known set") {
            // Warm, nobody known; then the eyes remember A through their own
            // socket and rewrite their names file, which the next refresh
            // reads, naming nobody yet.
            cache.cold_since(long_ago);
            crate::eyes_known::nobody(&path);
            assert!(!refresh(), "the first read sets the mark");
            assert!(!cache.is_cold(Instant::now()), "{what}: warm");
            crate::eyes_known::names_changed(&path);
            assert!(refresh(), "{what}: the known set changed");
        }
        if what.starts_with("known file") {
            // Warm; the eyes name A (a face remembered through their own
            // socket), then A looks away and the file names nobody.
            cache.cold_since(long_ago);
            assert!(!refresh(), "the first read sets the mark");
            crate::eyes_known::nobody(&path);
            assert!(refresh(), "{what}: A no longer named");
        }
        if mid_line {
            // Warm and nobody named as the line begins: the first read sets
            // the mark.
            crate::eyes_known::nobody(&path);
            assert!(!refresh(), "{what}: the first read sets the mark");
            assert!(!cache.is_cold(Instant::now()), "{what}: warm");
        }
        if lamp {
            assert!(cache.is_cold(Instant::now()), "{what}: cold");
            // A named during the line, by the eyes.
            crate::eyes_known::name(&path, "A", None);
            crate::eyes_known::face(&path, Some("f1"));
        }
        let done = Arc::new(AtomicBool::new(false));
        let feeder = {
            let (eyes, done, a_in_view) = (eyes.clone(), done.clone(), a_in_view.clone());
            std::thread::spawn(move || {
                let mut frame = 0u64;
                while !done.load(Ordering::Acquire) {
                    // A's face (`f1`) in view only once it is.
                    let in_view = a_in_view.load(Ordering::Acquire);
                    let faces = pai_msgs::Faces {
                        faces: ["f1", "f2"]
                            .into_iter()
                            .filter(|id| in_view || *id != "f1")
                            .map(|id| pai_msgs::Face {
                                pitch: None,
                                looking: None,
                                id: id.to_owned(),
                                xmin: 0.1,
                                ymin: 0.1,
                                xmax: 0.3,
                                ymax: 0.4,
                                confidence: 1.0,
                                yaw: None,
                                facing: None,
                                speaking: Some(pai_msgs::Speaking {
                                    state: if id == speaking {
                                        pai_msgs::SpeakingState::Yes
                                    } else {
                                        pai_msgs::SpeakingState::No
                                    },
                                    score: 0.9,
                                    from: None,
                                }),
                                follows: None,
                            })
                            .collect(),
                    };
                    frame += 1;
                    eyes.look(Instant::now(), Some((("eyes", frame), &faces)));
                    std::thread::sleep(Duration::from_millis(2));
                }
            })
        };
        if mid_line {
            // The eyes' looks before the line begins: what was in view then.
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        engine.submit(start(1));
        let lease = engine
            .turn
            .as_ref()
            .unwrap()
            .memory_scope
            .as_ref()
            .unwrap()
            .lease();
        assert_eq!(lease.scope().unwrap().person(), None, "{what}: the room's");
        assert!(lease.may_look_later(), "{what}");
        assert_eq!(lease.looks_later(), !warm, "{what}");
        if mid_line {
            // Mid-line the eyes remember A through their own socket: the
            // next refresh reads the changed known set, naming nobody yet
            // (cold), and the one after names A, their passing id `f1`
            // written beside it by these eyes. Walking in, A's face comes
            // into view only now (El's P2 on #3108).
            if walks_in {
                a_in_view.store(true, Ordering::Release);
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            crate::eyes_known::names_changed(&path);
            assert!(refresh(), "{what}: the known set changed mid-line");
            assert!(cache.is_cold(Instant::now()), "{what}: cold mid-line");
            assert!(lease.looks_later(), "{what}: armed mid-line");
            crate::eyes_known::name(&path, "A", None);
            crate::eyes_known::face(&path, Some("f1"));
            refresh();
            assert!(!cache.is_cold(Instant::now()), "{what}: A named");
        } else if during {
            // The eyes name A while the line is said.
            cache.replace(
                cache.begin_refresh(),
                crate::known_faces::FaceObservation::read(&path),
            );
        }
        engine.submit(audio(1, 1));
        tokio::time::sleep(Duration::from_millis(40)).await;
        engine.submit(end(1));
        turn(&mut engine).await;
        done.store(true, Ordering::Release);
        feeder.join().unwrap();
        if !during {
            // Past the line's end and the wait: A comes into view only now.
            tokio::time::sleep(KEEPER_WAIT + Duration::from_millis(150)).await;
            cache.replace(
                cache.begin_refresh(),
                crate::known_faces::FaceObservation::read(&path),
            );
        }
        let keeper = tokio::task::spawn_blocking(move || lease.keeper_within(KEEPER_WAIT))
            .await
            .unwrap();
        assert_eq!(keeper, expected, "{what}");
    }
    std::fs::remove_dir_all(&directory).unwrap();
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

/// #9697, GOAL-RUN 1's request 483 (the PM's c7646297919): on the
/// product's own settings (`PAI_SIMPLE_CALL`, the words rule off), a line
/// the rule holds is talk nobody said to the lamp, and a later request with
/// no words of its own never answers that held line's words: not when it
/// begins after the held line's verdict, and not when it cuts the held line
/// short. The PM's ruling over #1712's carry: a held line's words are never
/// answered by a later request.
#[tokio::test]
async fn with_simple_call_a_held_lines_words_are_never_answered_by_a_later_wordless_request() {
    const TALK: &str = "We should move the budget review to next week then.";
    for cut in [false, true] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(TALK.to_owned()), Ok(String::new())].into()),
            chats: Mutex::new([vec![text("Sure, next week."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let mut engine = engine
            .taking_simple_calls()
            // In talk the rule holds every line: neither is a call, and no
            // conversation is going on.
            .heeding(Arc::new(|_, _, _, _, _| {
                Some("not \"Hey Lamp\", and no conversation going on (PAI_SIMPLE_CALL)")
            }));
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        if cut {
            // The next line begins before the held line's turn is over.
            engine.submit(start(2));
            engine.retire_through(1);
        } else {
            loop {
                let event = tokio::time::timeout(Duration::from_secs(2), engine.next())
                    .await
                    .expect("the held line's turn ends");
                if matches!(event, ProviderOutput::TurnComplete { request: 1, .. }) {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(1_200)).await;
            engine.submit(start(2));
        }
        engine.submit(audio(2, 1));
        engine.submit(end(2));
        loop {
            let event = tokio::time::timeout(Duration::from_secs(5), engine.next())
                .await
                .expect("the wordless line's turn ends");
            if matches!(event, ProviderOutput::TurnComplete { request: 2, .. }) {
                break;
            }
        }
        let asked = script.asked.lock().unwrap().clone();
        assert!(
            asked.is_empty(),
            "cut {cut}: a later request answered the held line's words: {asked:?}"
        );
    }
}

#[tokio::test]
async fn with_simple_call_a_line_let_out_never_takes_the_sound_of_a_line_the_rule_holds() {
    let script = Arc::new(Script {
        chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine
        .taking_simple_calls()
        // The first line is held as talk; the second is let out.
        .heeding(Arc::new(|request, _, _, _, _| {
            (request == 1)
                .then_some("not \"Hey Lamp\", and no conversation going on (PAI_SIMPLE_CALL)")
        }));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    // The rule must actually hold the first line before the next
    // one starts. A fragment cut before judgment is tested below.
    turn(&mut engine).await;
    assert_eq!(*engine.shared.held_last.lock().unwrap(), Some(1));
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), engine.next())
            .await
            .expect("the second line's turn ends");
        if matches!(event, ProviderOutput::TurnComplete { request: 2, .. }) {
            break;
        }
    }
    let took = script
        .samples_each
        .lock()
        .unwrap()
        .last()
        .map(|own| own.load(Ordering::SeqCst))
        .expect("the second line was heard");
    assert_eq!(
        took,
        pai_audio::CAPTURE_SAMPLES,
        "the second line's stream took the held line's sound first"
    );
}

#[tokio::test]
async fn a_cut_fragment_and_its_question_need_only_one_call() {
    let script = Arc::new(Script {
        chats: Mutex::new([vec![text("Sunny."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine
        .taking_simple_calls()
        .heeding(Arc::new(|_, _, _, _, _| None));
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), engine.next())
            .await
            .expect("the second line's turn ends");
        if matches!(event, ProviderOutput::TurnComplete { request: 2, .. }) {
            break;
        }
    }
    let took = script
        .samples_each
        .lock()
        .unwrap()
        .last()
        .map(|own| own.load(Ordering::SeqCst))
        .expect("the second line was heard");
    assert_eq!(
        took,
        2 * pai_audio::CAPTURE_SAMPLES,
        "the called line's sound went first"
    );
}

#[tokio::test]
async fn agent_reply_admitted_speech_and_written_words_each_reach_the_adapter_once() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Set a timer.".to_owned())].into()),
        chats: Mutex::new(
            [
                vec![text("One moment."), Ok(ChatEvent::Done)],
                vec![text("[soft] Checking."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine;
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    let spoken = turn(&mut engine).await;
    assert!(spoken.iter().any(|s| s == "said:One moment."), "{spoken:?}");
    engine.submit(written(2, "List reminders."));
    let written_reply = turn(&mut engine).await;
    assert!(
        written_reply.iter().any(|s| s == "said:[soft] Checking."),
        "{written_reply:?}"
    );
    assert_eq!(
        *script.asked.lock().unwrap(),
        [
            vec![Message::user("Set a timer.".to_owned())],
            vec![Message::user("List reminders.".to_owned())],
        ]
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
