//! The voice's two asks against the real mind, on a bus of their own, its
//! model scripted: both sides of `mind/hear` and `mind/words`.
use super::*;
use pai_bus::service::{Caller, Server};
use pai_mind::{
    Decision, Decisions, Mind, Senses,
    acts::{Actors, Service},
    bus_door,
    model::{End, Scripted, Turn},
};
use std::{path::PathBuf, sync::atomic::AtomicBool, thread::JoinHandle};

struct Nothing;

impl Senses for Nothing {
    fn world(&self) -> Option<Value> {
        None
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
}

impl Actors for Nothing {
    fn ask(&self, _: Service, _: &str, _: &Value) -> Result<Value, String> {
        Err("not_there".into())
    }
    fn act(&self, _: &pai_msgs::ActRequest) -> Result<pai_msgs::ActAskReply, String> {
        Err("not_there".into())
    }
    fn settings(&self) -> Vec<Value> {
        Vec::new()
    }
}

#[derive(Default)]
struct Kept(Mutex<Vec<Decision>>);

impl Decisions for Kept {
    fn publish(&self, decision: &Decision) {
        self.0.lock().unwrap().push(decision.clone());
    }
}

/// The mind on a bus, its caller named as the voice's service.
struct Lamp {
    root: PathBuf,
    bus: Bus,
    model: Arc<Scripted>,
    kept: Arc<Kept>,
    stop: Arc<AtomicBool>,
    served: Option<JoinHandle<()>>,
    driver: Option<JoinHandle<()>>,
}

impl Lamp {
    fn new(turns: Vec<Turn>) -> Self {
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let bind = |name, stem| {
            let voice = Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-voice.service".into()),
            };
            Server::bind_private_for_test(&bus, name, stem, "mind", &[bus_door::VOICE], voice)
                .unwrap()
        };
        let hear = bind(MindHearRequest::SERVICE, MindHearRequest::STEM);
        let words = bind(MindWordsRequest::SERVICE, MindWordsRequest::STEM);
        let model = Scripted::new(turns);
        let kept = Arc::new(Kept::default());
        let mind = Mind::new(
            model.clone(),
            Arc::new(Nothing),
            kept.clone(),
            Arc::new(Nothing),
        );
        let stop = Arc::new(AtomicBool::new(false));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let handle = runtime.handle().clone();
        let (driven, serving) = (stop.clone(), stop.clone());
        let driver = std::thread::spawn(move || {
            runtime.block_on(async move {
                while !driven.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            });
        });
        let served =
            std::thread::spawn(move || bus_door::serve_on(hear, words, mind, handle, &serving));
        Self {
            root,
            bus,
            model,
            kept,
            stop,
            served: Some(served),
            driver: Some(driver),
        }
    }

    /// `pai-world` says the voice's line `request` was just said, as `line`.
    fn hearing(&self, line: &str, request: u64) {
        let turn = HearingTurn {
            line: line.into(),
            state: pai_msgs::TurnState::Ended,
            since_us: pai_bus::monotonic_us(),
            request: Some(request),
            words: None,
        };
        self.bus
            .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "world")
            .unwrap()
            .publish_json(pai_bus::monotonic_us(), &turn)
            .unwrap();
    }

    /// What the mind says of a line's words, asked by another of the voice's
    /// clients.
    fn still_answering(&self, line: &str) -> bool {
        let mut client =
            client(&self.bus, MindWordsRequest::SERVICE, MindWordsRequest::STEM).unwrap();
        let ask = MindWordsRequest {
            line: line.into(),
            from: 0,
            stop: false,
        };
        match client.call(&own_id(), &json(&ask).unwrap(), Duration::from_secs(3)) {
            Ok(_) => true,
            Err(error) => {
                assert_eq!(error.to_string(), MindWordsRequest::UNKNOWN);
                false
            }
        }
    }
}

impl Drop for Lamp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for thread in [self.served.take(), self.driver.take()] {
            let _ = thread.map(JoinHandle::join);
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Each test's requests are of this file's own block, 9_600 on: the lines'
/// ids are kept for the whole process ([`crate::hearing::line_of`]), and
/// another test's line under the same number would be taken for this one's.
fn line(request: u64, words: &str) -> AgentLine {
    AgentLine {
        request,
        words: words.into(),
        why: CalledWhy::Name,
        cut: None,
        unheard: false,
        earlier: Vec::new(),
        care: false,
        was: None,
    }
}

/// The line an answer says it is of, its first event.
async fn line_of(answer: &mut BoxStream<'static, net::Result<ChatEvent>>) -> String {
    match answer.next().await {
        Some(Ok(ChatEvent::Line(line))) => line,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_line_goes_to_the_mind_and_its_answer_comes_back_as_it_is_written() {
    let lamp = Lamp::new(vec![
        // Never ends: an answer waited for whole would never begin.
        Turn::says(&["Hello ", "there."]).ending(End::Hang),
        Turn::says(&["It is ", "sunny."]),
    ]);
    lamp.hearing("world-line-3", 9_603);
    let ask = MindAsk::on(&lamp.root).unwrap();
    // Asked before its final `hearing/line`, as words of self-harm are: named
    // by the id its turn has, the one the mind decides it under.
    let mut first = ask.send(line(9_603, "hey lamp"));
    assert_eq!(line_of(&mut first).await, "world-line-3");
    for piece in ["Hello ", "there."] {
        let event = first.next().await;
        assert!(matches!(event, Some(Ok(ChatEvent::Text(text))) if text == piece));
    }
    drop(first);

    lamp.hearing("world-line-4", 9_604);
    let mut second = ask.send(line(9_604, " what's the weather? "));
    assert_eq!(line_of(&mut second).await, "world-line-4");
    for piece in ["It is ", "sunny."] {
        let event = second.next().await;
        assert!(matches!(event, Some(Ok(ChatEvent::Text(text))) if text == piece));
    }
    assert!(matches!(second.next().await, Some(Ok(ChatEvent::Done))));
    assert!(second.next().await.is_none());
    // The words went whole, and each decision is of the line as it was heard.
    assert_eq!(lamp.model.asked()[1].words, "what's the weather?");
    let decided = lamp.kept.0.lock().unwrap().clone();
    assert_eq!(decided[0].cause_id, "world-line-3");
    assert!(decided.iter().any(|d| d.cause_id == "world-line-4"));
}

/// The answer cut last is named by the line it answered, as the mind knows it,
/// with how much of it was heard; one the mind was never handed is not named.
#[test]
fn a_cut_answer_is_named_by_its_line() {
    let lamp = Lamp::new(vec![]);
    let ask = MindAsk::on(&lamp.root).unwrap();
    let asked = |request, id: &str, cut| {
        lamp.hearing(id, request);
        let line = AgentLine {
            cut,
            ..line(request, "go on")
        };
        ask.request(&lamp.bus, &line).unwrap().cut
    };
    assert_eq!(asked(9_603, "world-line-3", None), None);
    assert_eq!(
        asked(9_604, "world-line-4", Some((9_603, 41))),
        Some(pai_msgs::CutHeard {
            line: "world-line-3".into(),
            heard: 41,
            unheard: false
        })
    );
    assert_eq!(asked(9_605, "world-line-5", Some((9_602, 7))), None);
}

/// A sound that cut the mind's answer and brought no words reaches its model,
/// with what was heard of that answer; one that cut no answer is no ask.
#[tokio::test]
async fn a_sound_that_cut_the_minds_answer_is_asked_of_its_model() {
    let lamp = Lamp::new(vec![
        Turn::says(&["One came. ", "Two came."]),
        Turn::says(&["Two came."]),
    ]);
    let ask = MindAsk::on(&lamp.root).unwrap();
    lamp.hearing("world-line-3", 9_603);
    let events: Vec<_> = ask.send(line(9_603, "tell me a story")).collect().await;
    assert!(matches!(events.last(), Some(Ok(ChatEvent::Done))));
    lamp.hearing("world-line-4", 9_604);
    let sound = AgentLine {
        cut: Some((9_603, "Onecame.".len() as u32)),
        ..line(9_604, "")
    };
    let events: Vec<_> = ask.send(sound).collect().await;
    assert!(
        matches!(&events[..], [Ok(ChatEvent::Line(_)), Ok(ChatEvent::Text(text)), Ok(ChatEvent::Done)] if text == "Two came.")
    );
    let asked = lamp.model.asked();
    assert!(asked[1].words.contains("They heard: \"One came.\""));
    assert!(ask.request(&lamp.bus, &line(9_605, "")).is_err());
}

/// A line typed at a computer, or one the person has already followed with
/// another, is not the line `hearing/turn` keeps: it never takes its id.
#[tokio::test]
async fn a_line_never_goes_under_another_lines_id() {
    let lamp = Lamp::new(vec![Turn::says(&["Yes."])]);
    lamp.hearing("world-line-9", 9_609);
    let ask = MindAsk::on(&lamp.root).unwrap();
    let mut answer = ask.send(line(9_608, "turn the light on"));
    let named = line_of(&mut answer).await;
    assert!(matches!(answer.next().await, Some(Ok(ChatEvent::Text(_)))));
    assert!(matches!(answer.next().await, Some(Ok(ChatEvent::Done))));
    let decided = lamp.kept.0.lock().unwrap().clone();
    assert!(!decided.is_empty());
    assert!(named.starts_with("voice-"));
    assert!(decided.iter().all(|d| d.cause_id == named));
}

/// The lamp talked over drops the stream: the mind stops, and the next line
/// is not held up by it.
#[tokio::test]
async fn a_stream_dropped_stops_the_minds_answer() {
    let long = Turn::says(&["and "; 40]).every(Duration::from_millis(250));
    let lamp = Lamp::new(vec![long]);
    lamp.hearing("world-line-1", 9_601);
    let ask = MindAsk::on(&lamp.root).unwrap();
    let mut answer = ask.send(line(9_601, "count to forty"));
    line_of(&mut answer).await;
    assert!(matches!(answer.next().await, Some(Ok(ChatEvent::Text(_)))));
    assert!(lamp.still_answering("world-line-1"));
    drop(answer);
    // Well before the mind would take a silent caller for gone.
    let dropped = Instant::now();
    let most = Duration::from_millis(u64::from(MindWordsRequest::GONE_MS) - 500);
    while lamp.still_answering("world-line-1") {
        assert!(dropped.elapsed() < most, "the mind was not told");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn the_models_usage_limit_is_told_with_when_it_ends() {
    let lamp = Lamp::new(vec![
        Turn::says(&[]).ending(End::UsageLimit(1_794_873_600)),
        Turn::says(&["hello"]),
    ]);
    let ask = MindAsk::on(&lamp.root).unwrap();
    let mut limited = ask.send(line(1, "hello"));
    line_of(&mut limited).await;
    assert!(matches!(
        limited.next().await,
        Some(Err(net::Error::UsageLimit(Some(1_794_873_600))))
    ));
    // The next line is asked as any other.
    let mut back = ask.send(line(2, "hello again"));
    line_of(&mut back).await;
    assert!(matches!(back.next().await, Some(Ok(ChatEvent::Text(_)))));
}

#[tokio::test]
async fn a_failed_answer_and_an_absent_mind_are_failures_at_once() {
    let lamp = Lamp::new(vec![
        Turn::says(&[]).ending(End::Failed),
        Turn::says(&["I was "]).ending(End::Failed),
        Turn::says(&[]),
        Turn::says(&[]).ending(End::UsageLimit(1_794_873_600)),
    ]);
    let ask = MindAsk::on(&lamp.root).unwrap();
    // No line heard on the bus: each goes under an id of the voice's own.
    let mut nothing = ask.send(line(9_601, "hello"));
    line_of(&mut nothing).await;
    assert!(matches!(
        nothing.next().await,
        Some(Err(net::Error::Status(502)))
    ));
    let mut broken = ask.send(line(9_602, "where were you"));
    line_of(&mut broken).await;
    assert!(matches!(broken.next().await, Some(Ok(ChatEvent::Text(_)))));
    assert!(matches!(
        broken.next().await,
        Some(Err(net::Error::Protocol(_)))
    ));
    // Nothing to say is an answer: the lamp stays quiet, with no failure line.
    let mut quiet = ask.send(line(9_603, "thanks"));
    line_of(&mut quiet).await;
    assert!(matches!(quiet.next().await, Some(Ok(ChatEvent::Done))));
    // The model's usage limit is a failed line as any other.
    let mut limit = ask.send(line(9_604, "are you there"));
    line_of(&mut limit).await;
    assert!(matches!(
        limit.next().await,
        Some(Err(net::Error::Status(502)))
    ));

    let root = lamp.root.clone();
    drop(lamp);
    let gone = MindAsk::on(&root).unwrap();
    let asked = Instant::now();
    let mut unheard = gone.send(line(9_601, "hello"));
    line_of(&mut unheard).await;
    assert!(matches!(
        unheard.next().await,
        Some(Err(net::Error::Transport(_)))
    ));
    assert!(asked.elapsed() < TAKEN_WITHIN);
    let nowhere = MindAsk::default().send(line(9_601, "hello")).next().await;
    assert!(matches!(nowhere, Some(Err(net::Error::Transport(_)))));
    let _ = std::fs::remove_dir_all(&root);
}

/// The lines called before it and never asked go beside it, each as itself.
#[test]
fn an_overtaken_line_goes_beside_the_newer_one() {
    let lamp = Lamp::new(vec![]);
    let ask = MindAsk::on(&lamp.root).unwrap();
    crate::hearing::line_is(9_611, Some("world-line-9611"));
    crate::hearing::line_is(9_612, Some("world-line-9612"));
    let newer = AgentLine {
        earlier: vec![Overtook {
            request: 9_611,
            words: "tell me a story".to_owned(),
            why: CalledWhy::Name,
            harm: false,
        }],
        ..line(9_612, "a long one")
    };
    let asked = ask.request(&lamp.bus, &newer).unwrap();
    assert_eq!(asked.line, "world-line-9612");
    assert_eq!(asked.words, "a long one");
    assert!(!asked.care);
    let care = AgentLine {
        care: true,
        ..line(9_612, "a long one")
    };
    assert!(ask.request(&lamp.bus, &care).unwrap().care);
    // What `pai-call` settled of it goes with it, for a stop the mind finds in the words (0.122).
    let was = pai_msgs::LineWas {
        over: vec![pai_msgs::OverWhat::Words],
        stop_sound: true,
        ended_us: Some(77),
    };
    let over = AgentLine {
        was: Some(was.clone()),
        ..line(9_402, "be quiet")
    };
    assert_eq!(ask.request(&lamp.bus, &over).unwrap().was, Some(was));
    let [earlier] = &asked.earlier[..] else {
        panic!("{:?}", asked.earlier);
    };
    assert_eq!(earlier.line, "world-line-9611");
    assert_eq!(earlier.words, "tell me a story");
    assert_eq!(earlier.called.why, Some(CalledWhy::Name));
}
