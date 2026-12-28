//! Asks the real mind questions it has to look up, one new lamp each, through the real `pai-search`
//! and `pai-cloud`'s proxy, and writes down what it said, what it looked for and what came
//! (`tools/look-count/README.md`). A desk's tool, never on a lamp: nothing is heard or said aloud.
//!
//! `look_count --bus-root DIR --search-pid PID --second-config FILE --key-file FILE --questions FILE --out FILE`
use pai_bus::Bus;
use pai_bus::sim_units::{TABLE_FILE, Table};
use pai_mind::acts::{Actors, SaidFor, Service};
use pai_mind::bus_door::BusSenses;
use pai_mind::model::{ChatModel, Model};
use pai_mind::moment::quiet;
use pai_mind::{Decision, Decisions, Line, Mind, Own, Sayer, Senses, search};
use pai_msgs::{ActAskReply, ActRequest, MindTalk, RobotOutcome, WordMark};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// One question's wait: past it, it is written down as not over.
const MOST: Duration = Duration::from_secs(60);
/// `pai-act` gives a talk this long to its first words.
const TALK_WITHIN: Duration = Duration::from_secs(3);
/// How long after a turn a look it began is waited for to show.
const SETTLED: Duration = Duration::from_millis(300);
/// The proxy takes 30 searches a minute from a lamp. Asked faster, it refused 6 of 113 (26 Dec), and
/// the answers were counted as wrong.
const A_LOOK: Duration = Duration::from_millis(2_100);

/// How each ask of the voice ended, as the voice tells it: the mind waits for it before the next.
type Ends = Arc<Mutex<BTreeMap<String, Option<String>>>>;

/// What one question came to.
#[derive(Default)]
struct Seen {
    looks: Mutex<Vec<Value>>,
    /// What of itself it read, and what it was told.
    reads: Mutex<Vec<Value>>,
    begun: AtomicUsize,
    looking: Mutex<Vec<pai_msgs::TalkLook>>,
    said: Mutex<Vec<(f64, String)>>,
    /// What the lamp says by itself while the web is asked, once it is said, and what it never got to
    /// say of it.
    meanwhile: Mutex<Option<(Instant, String, String)>>,
}

struct Eyes {
    bus: Arc<BusSenses>,
    area: Option<String>,
    seen: Arc<Seen>,
    began: Instant,
}

impl Senses for Eyes {
    fn world(&self) -> Option<Value> {
        let mut world =
            json!({"here": {"someone": true}, "people_in_view": 1, "people": [{"track": "t-1"}]});
        // As on a lamp whose zone a person has set. Without it, prices came from any country.
        if let Ok(zone) = std::env::var("PAI_LOOK_ZONE") {
            world["zone"] = json!(zone);
        }
        Some(world)
    }
    fn area(&self) -> Option<String> {
        self.area.clone()
    }
    fn recall(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn own_lines(&self) -> Vec<Own> {
        let said = self.seen.meanwhile.lock().unwrap();
        (said.iter())
            .map(|(at, text, unheard)| Own {
                ago: at.elapsed(),
                theirs: false,
                by: Sayer::default(),
                text: text.clone(),
                cut: !unheard.is_empty(),
                as_is: false,
                of: vec!["by-itself".to_owned()],
                unheard: unheard.clone(),
            })
            .collect()
    }
    fn time(&self) -> Option<String> {
        pai_mind::time::told_now()
    }
    fn status(&self, of: &str) -> Value {
        let came = self.bus.status(of);
        let read = json!({"of": of, "came": came});
        self.seen.reads.lock().unwrap().push(read);
        came
    }
    fn agent(&self) -> Option<String> {
        std::env::var("PAI_LOOK_AGENT").ok()
    }
    fn web_search(&self, query: &str) -> Result<Value, &'static str> {
        self.seen.begun.fetch_add(1, Ordering::SeqCst);
        let asked = self.began.elapsed().as_secs_f64();
        let found = self.bus.web_search(query);
        let came = found.clone().unwrap_or_else(|why| json!({"why": why}));
        let took = self.began.elapsed().as_secs_f64() - asked;
        let look = json!({"at_s": asked, "took_s": took, "query": query, "came": came});
        self.seen.looks.lock().unwrap().push(look);
        found
    }
}

struct Hands {
    seen: Arc<Seen>,
    ends: Ends,
    began: Instant,
    turns: mpsc::UnboundedSender<ActRequest>,
}

impl Actors for Hands {
    fn ask(&self, _: Service, _: &str, _: &Value) -> Result<Value, String> {
        Err("not_there".into())
    }
    fn act(&self, _: &ActRequest) -> Result<ActAskReply, String> {
        Err("not_there".into())
    }
    fn settings(&self) -> Vec<Value> {
        pai_mind::acts::settings()
    }
    fn request(&self, request: &ActRequest) {
        // A mark in what it says ("[feel curious]") asks its own of the body: only a find is a turn here.
        if request.id.starts_with("found-") {
            let _ = self.turns.send(request.clone());
        }
    }
    fn say(
        &self,
        id: &str,
        _: &str,
        text: &str,
        _: &[WordMark],
        _: SaidFor,
        _: Duration,
    ) -> Result<String, String> {
        let at = self.began.elapsed().as_secs_f64();
        self.seen.said.lock().unwrap().push((at, text.to_owned()));
        self.ends.lock().unwrap().insert(id.to_owned(), None);
        Ok(id.to_owned())
    }
    fn outcome(&self, ask: &str, _: Instant) -> Option<RobotOutcome> {
        let why = self.ends.lock().unwrap().get(ask)?.clone();
        let went = if why.is_none() { "did" } else { "dropped" };
        let end = json!({"ask": ask, "who": "voice", "what": "talk", "at_us": 1, "took_ms": 1,
            "outcome": went, "why": why});
        serde_json::from_value(end).ok()
    }
}

impl Decisions for Seen {
    fn publish(&self, _: &Decision) {}
    fn talk(&self, state: &pai_msgs::TalkState) {
        self.looking.lock().unwrap().clone_from(&state.looking);
    }
}

/// One question, asked of a lamp that has heard nothing before it, and says `meanwhile` by itself once
/// it has answered that it looks.
async fn asked(
    bus: &Bus,
    model: Arc<dyn Model>,
    area: Option<String>,
    n: usize,
    words: &str,
    meanwhile: Option<(&str, &str)>,
) -> Value {
    let (seen, began) = (Arc::new(Seen::default()), Instant::now());
    let (turns, mut turn) = mpsc::unbounded_channel();
    let ends = Ends::default();
    let mind = Mind::new(
        model.clone(),
        Arc::new(Eyes {
            bus: Arc::new(BusSenses::new(bus.clone())),
            area,
            seen: seen.clone(),
            began,
        }),
        seen.clone(),
        Arc::new(Hands {
            seen: seen.clone(),
            ends: ends.clone(),
            began,
            turns,
        }),
    );
    let line = Line {
        line: format!("count-{n}"),
        words: words.to_owned(),
        why: None,
        note: false,
        who: None,
        face: Some("t-1".into()),
        start_us: pai_mind::clock::now_us(),
        cut: None,
        earlier: Vec::new(),
        care: false,
        was: None,
        early: false,
        first_heard: None,
        voice: None,
    };
    let (out, mut pieces) = mpsc::channel(16);
    let said = seen.clone();
    let gather = async move {
        while let Some(text) = pieces.recv().await {
            let at = began.elapsed().as_secs_f64();
            said.said.lock().unwrap().push((at, text));
        }
    };
    let (heard, ()) = tokio::join!(mind.hear(line, out), gather);
    *seen.meanwhile.lock().unwrap() =
        meanwhile.map(|(text, unheard)| (Instant::now(), text.to_owned(), unheard.to_owned()));
    let (mut told, mut quiets) = (0, Vec::new());
    let mut had = Vec::new();
    let telling = async {
        loop {
            tokio::time::sleep(SETTLED).await;
            // Asking which place is a turn too, even though nothing went to the web.
            let pending = seen
                .looking
                .lock()
                .unwrap()
                .iter()
                .any(|look| look.ask.as_ref().is_none_or(|id| !had.contains(id)));
            if !pending && seen.begun.load(Ordering::SeqCst) <= told {
                return;
            }
            let Some(request) = turn.recv().await else {
                return;
            };
            // Asked for a few times a second until its end is told.
            if had.contains(&request.id) {
                continue;
            }
            let talk = json!({"id": request.id, "what": request.action.what});
            let talk: MindTalk = serde_json::from_value(talk).expect("a talk");
            let by = Instant::now() + TALK_WITHIN;
            let ended = mind.talk_by(mind.talk_of(&talk), by, |_| {}).await;
            had.push(request.id.clone());
            told += usize::from(ended.quiet.as_deref() != Some(quiet::SUPERSEDED));
            ends.lock().unwrap().insert(request.id, ended.quiet.clone());
            quiets.push(ended.quiet);
        }
    };
    // The lamp's own loop, which asks for the turn a few times a second.
    let stop = Arc::new(AtomicBool::new(false));
    let (on, its_bus, its_mind) = (stop.clone(), bus.clone(), mind.clone());
    let runtime = tokio::runtime::Handle::current();
    let asks =
        std::thread::spawn(move || pai_mind::owed::serve(&its_bus, &its_mind, &runtime, &on));
    let over = tokio::time::timeout(MOST, telling).await.is_ok();
    stop.store(true, Ordering::SeqCst);
    if let Ok(Err(error)) = asks.join() {
        eprintln!("look_count: schedule/due: {error}");
    }
    let said: Vec<Value> = (seen.said.lock().unwrap().iter())
        .map(|(at, text)| json!({"at_s": at, "text": text}))
        .collect();
    let looks = seen.looks.lock().unwrap().clone();
    let reads = seen.reads.lock().unwrap().clone();
    json!({"n": n, "asked": words, "at": pai_mind::clock::wall_ms(), "over": over, "ended": heard.ended,
        "said": said, "looks": looks, "reads": reads,
        "model": model.name(), "turns_quiet": quiets})
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut given = std::env::args().skip(1);
    let mut named = BTreeMap::new();
    while let (Some(name), Some(value)) = (given.next(), given.next()) {
        named.insert(name, PathBuf::from(value));
    }
    let named = |name: &str| named.get(name).ok_or(format!("{name} is needed"));
    let root = named("--bus-root")?;
    // Each side checks who the other is by the parts' table: this process is the mind.
    let search = named("--search-pid")?.to_string_lossy().parse()?;
    let mut table = Table::at(root.join(TABLE_FILE))?;
    table.started(std::process::id(), "pai-mind.service", "pai")?;
    table.started(search, "pai-search.service", "pai")?;
    let bus = Bus::new(root)?;
    let model = Arc::new(ChatModel::from_config_keyed(
        named("--second-config")?,
        Some(named("--key-file")?),
    )?);
    let area = std::env::var("PAI_LOOK_AREA").ok();
    let questions: Vec<Value> = serde_json::from_slice(&std::fs::read(named("--questions")?)?)?;
    let mut out = std::fs::File::create(named("--out")?)?;
    eprintln!(
        "look_count: {} questions, {} results of {} characters told",
        questions.len(),
        search::RESULTS,
        search::TEXT_CHARS
    );
    for (n, question) in questions.iter().enumerate() {
        let words = question["ask"].as_str().ok_or("a question with no `ask`")?;
        let began = Instant::now();
        let unheard = question["unheard"].as_str().unwrap_or_default();
        let meanwhile = question["meanwhile"].as_str().map(|text| (text, unheard));
        let mut row = asked(&bus, model.clone(), area.clone(), n + 1, words, meanwhile).await;
        row["kind"] = question["kind"].clone();
        row["meanwhile"] = question["meanwhile"].clone();
        writeln!(out, "{row}")?;
        let looks = row["looks"].as_array().map_or(0, Vec::len);
        eprintln!("{}: {looks} looked, over {}", n + 1, row["over"]);
        tokio::time::sleep_until((began + A_LOOK * looks as u32).into()).await;
    }
    Ok(())
}

#[tokio::test]
async fn a_local_search_with_no_area_waits_for_the_question_about_place() {
    use pai_mind::model::{Scripted, Turn};

    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(
            search::NAME,
            json!({"query":"rain", "say":"One moment.", "here":true}),
        ),
        Turn::says(&["Which town?"]),
    ]);
    let row = asked(&bus, model, None, 1, "Will it rain here?", None).await;
    assert_eq!(row["over"], true, "{row}");
    assert_eq!(row["looks"], json!([]));
    assert_eq!(row["turns_quiet"], json!([null]), "{row}");
    assert!(
        row["said"]
            .as_array()
            .unwrap()
            .iter()
            .any(|piece| piece["text"]
                .as_str()
                .unwrap_or_default()
                .contains("Which town")),
        "{row}"
    );
}

#[tokio::test]
async fn a_direct_answer_has_no_follow_up_turn() {
    use pai_mind::model::{Scripted, Turn};

    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let model = Scripted::new(vec![Turn::says(&["Four."])]);
    let row = asked(&bus, model, None, 1, "What's two plus two?", None).await;
    assert_eq!(row["over"], true, "{row}");
    assert_eq!(row["looks"], json!([]));
    assert_eq!(row["turns_quiet"], json!([]), "{row}");
    assert_eq!(row["said"][0]["text"], "Four.", "{row}");
}
