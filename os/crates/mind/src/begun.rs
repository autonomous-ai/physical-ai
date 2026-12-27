//! The talk begun beside the question "was it said to me?" (`docs/mind.md`), so that a yes costs the
//! person no second wait. While the model is asked whom a line was said to, the talker's first ask of
//! its own model goes out too, made of what it would be made of after the yes. That is at a pause in the
//! line already, where the same is asked of the words so far (`docs/call.md`). It only reads: nothing
//! is said, done, kept or let go for it. The settled verdict decides. On a yes the answer goes on
//! from what the model has written by then; anything else drops the call, and the journal says why.
//! A yes to a room that has changed meanwhile drops it too, and the line is asked anew.

use crate::acts::{self, SkillFunction};
use crate::aloud::Stands;
use crate::asked_first::{Asked, For, Judging};
use crate::held::{self, Cut};
use crate::model::{A_TALK, A_WORD, Ask, By, Piece};
use crate::remembered::{Found, Remembered};
use crate::whose::Several;
use crate::{
    Answer, LINES_KEPT, Line, Mind, Own, READS, SEES_NOTHING, all_said, app_tools, aware_note,
    care, clock, early_note, over_note, person_of, prompt_remembering, repair, rules, set_note,
    sign_in, status, tasks, timed, timers, who_note, work,
};
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// What the talker reads before its first ask of the model.
struct Read {
    speech: String,
    world: Option<Value>,
    /// Memory's id of who said the line, as the world had them when it came.
    person: Option<String>,
    forgot_us: u64,
    time: Option<String>,
    recalled: Found,
    remembered: Remembered,
    /// Of who was here lately ([`crate::stays`]).
    names: crate::stays::Names,
    settings: Vec<Value>,
    skills: Vec<SkillFunction>,
    paged: Vec<tasks::Paged>,
    places: Vec<String>,
    turnable: Vec<(String, String)>,
    skill_states: Vec<acts::SkillState>,
    pause_clock: Option<acts::PauseClock>,
    search: Value,
    running: Vec<pai_msgs::AppsTools>,
    /// The running apps' own phrases, and the installed ones' help ([`crate::app_phrases`]).
    phrases: Vec<pai_msgs::AppsTriggers>,
    helps: Vec<pai_msgs::AppsHelp>,
    aware: Option<String>,
    own: Vec<Own>,
    learned: String,
    took: [Duration; READS.len()],
}

/// The first ask of the model for a line, and what its answer is then held to.
pub(crate) struct First {
    pub ask: Ask,
    pub settings: Vec<Value>,
    pub skills: Vec<SkillFunction>,
    pub apps: Vec<app_tools::Offered>,
    /// Every page there is, whatever a care turn narrowed the offer to (the door's own check).
    pub paged: Vec<tasks::Paged>,
    pub world: Option<Value>,
    pub work_read: Option<Arc<pai_msgs::TasksProgress>>,
    /// The places its work can go to, as they are offered.
    pub places: Vec<String>,
    /// Who said the line ([`Answer::person`]).
    pub person: Option<String>,
    /// The lines it is to, where they may be of more than one ([`Answer::several`]).
    pub several: Several,
    /// The newest forget as that was read.
    pub forgot_us: u64,
    /// The kept things it tells, by memory's number.
    pub kept: Vec<(u64, String)>,
    /// Each wish it tells, in its order.
    pub wishes: Vec<crate::remembered::Wish>,
    pub before: Vec<pai_msgs::TaskExchange>,
    /// What it tells that no record may have.
    pub unwritten: String,
    /// Which of the first reads gave nothing.
    pub missing: [bool; 3],
    pub took: [Duration; READS.len()],
}

/// What the line before leaves for this one: told of it once, so taking it changes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Left {
    /// The person cut in on the last words.
    cut: bool,
    /// What they heard of them, and what they did not.
    held: Option<Cut>,
    /// The lines whose answer nobody heard: they wait for theirs still.
    open: Vec<held::StillOpen>,
    /// The work going, when somebody was asked which to stop, and who says this line.
    which: Option<(tasks::AskedWhich, Option<String>)>,
    /// What they were asked that is still open ([`crate::asked_first`]), the one this line can answer first.
    questions: Vec<Asked>,
    /// The question of their agent's that this line has just answered.
    answered: Option<work::Answered>,
    /// What is said by itself behind this answer: the talk is told nothing of its words.
    follows: Option<crate::rest::Rest>,
}

/// What the line is told of the last answer: a "wait", or else the lines whose answer nobody heard, or else any other
/// cut.
fn either(cut: Option<Cut>, open: Vec<held::StillOpen>) -> (Option<Cut>, Vec<held::StillOpen>) {
    match cut {
        None | Some(Cut::Off { .. }) if !open.is_empty() => (None, open),
        cut => (cut, Vec::new()),
    }
}

/// The first ask for a line, and what it is made of.
pub(crate) struct Asking {
    pub first: First,
    left: Left,
    care: String,
    /// Its pieces, when it was begun beside the question.
    pub pieces: Option<mpsc::Receiver<Piece>>,
    /// Which model took it, then.
    pub by: By,
    /// What the line is to the question that waits, when that was asked beside it.
    pub judging: Option<Judging>,
    /// Whether they want the rest of what was cut, when that was asked beside it ([`crate::rest`]).
    pub rest: Option<crate::rest::Asking>,
}

/// Whether `line` is told of `cut`: a program's note, such as a timer that rings, is nobody's word to go on.
fn for_this(cut: &Cut, line: &Line) -> bool {
    !(line.is_note() && matches!(cut, Cut::Paused(_)))
}

/// Whose line it is, as far as its answer goes by it: memory's id of them, and what the model is told
/// of who said it.
type Whose = (Option<String>, &'static str);

fn whose(line: &Line, world: Option<&Value>) -> Whose {
    let told = who_note(&line.line, line.face.as_deref(), line.why, world);
    (person_of(line, world), told)
}

/// Whether `one` calls somebody else than `other` does, or the lamp at another place of its words. The request may be the
/// same, but an answer begun for another addressee can greet them by the wrong name.
fn called_otherwise(one: &Line, other: &Line) -> bool {
    crate::call::opening(&one.words).names != crate::call::opening(&other.words).names
        || one.call_within() != other.call_within()
}

/// One face in view, and memory's id of whom it knows by it.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct InView {
    face: Option<u64>,
    known: Option<String>,
}

/// What the model was told of the room, as the world keeps it and not in words: a light has a "since"
/// and a timer an hour it is due, so that time alone changes nothing here. How far up the lamp is on its
/// way, its own small moves, which way they look and what its eyes noticed last change all the time, and
/// what was begun outlives them.
#[derive(Debug, PartialEq, Eq)]
struct Room {
    speech: String,
    /// Without when it came to be so, and of which ask.
    light: Option<pai_msgs::WorldLight>,
    timers: Option<pai_msgs::ScheduleNext>,
    work: Option<Vec<pai_msgs::TaskWork>>,
    sign_in: Option<pai_msgs::TaskSignIn>,
    set: Vec<(&'static str, bool)>,
    /// How many are in view, and which faces these are, with memory's id of those it knows.
    people: (Option<u64>, Vec<InView>),
    /// Up, or on its way there; folded, or on its way there.
    up: Option<bool>,
    /// What it does because a person asked: who carries it out, and what.
    asked: Vec<(String, String)>,
    /// A hand pushes its body, and whether one is on its head, as far as anybody can say.
    hand: (bool, Option<bool>),
    /// Whether its eyes and ears are shut in, as the world says it.
    privacy: Option<Value>,
}

impl Room {
    fn of(world: Option<&Value>, set: Vec<(&'static str, bool)>, speech: String) -> Self {
        let light = world.and_then(crate::light_of);
        let faces = world.and_then(|world| world["people"].as_array());
        let mut faces: Vec<_> = (faces.into_iter().flatten())
            .map(|person| {
                let known = person["person"].as_str().map(str::to_owned);
                InView {
                    face: person["face"]["n"].as_u64(),
                    known,
                }
            })
            .collect();
        faces.sort();
        let body = world.map(crate::now::Now::of).unwrap_or_default();
        let asked = body.doing.into_iter().filter(|(.., asked)| *asked);
        Self {
            light: light.map(|light| pai_msgs::WorldLight {
                since_us: None,
                ask: None,
                // Whether somebody asked for it is told, who it was not.
                asked_by: light.asked_by.map(|_| String::new()),
                drawn: true,
                ..light
            }),
            timers: world.and_then(timers::of),
            work: world.and_then(work::of),
            sign_in: world.and_then(sign_in::of),
            set,
            speech,
            people: (
                world.and_then(|world| world["people_in_view"].as_u64()),
                faces,
            ),
            up: (body.posture).map(|body| matches!(&*body.stand, "standing" | "rising")),
            asked: asked.map(|(who, what, ..)| (who, what)).collect(),
            hand: (
                body.hand.is_some(),
                world.and_then(|world| world["signals"]["head"]["hand"].as_bool()),
            ),
            privacy: world.and_then(|world| world.get("privacy").cloned()),
        }
    }

    /// Which part of it is no longer so in the room `now`, as the journal names it.
    fn told_otherwise(&self, now: &Self) -> Option<&'static str> {
        let Self {
            light,
            timers,
            work,
            sign_in,
            set,
            speech,
            people,
            up,
            asked,
            hand,
            privacy,
        } = self;
        [
            ("the_light", *light != now.light),
            ("a_timer", *timers != now.timers),
            ("the_work", *work != now.work),
            ("a_sign_in", *sign_in != now.sign_in),
            ("a_setting", *set != now.set || *speech != now.speech),
            ("who_is_in_view", *people != now.people),
            ("how_it_stands", *up != now.up),
            ("what_was_asked_of_it", *asked != now.asked),
            ("a_hand", *hand != now.hand),
            ("its_privacy", *privacy != now.privacy),
        ]
        .into_iter()
        .find_map(|(what, changed)| changed.then_some(what))
    }
}

/// Whether an answer begun for a line's words as first heard answers its better reading too. By its
/// letters 90 of 136 were thrown away, 50 of them for nothing but the lamp's name misheard (the test
/// lamp, 26 Dec; #12964).
const SAME_ASK: &str = "Somebody said one thing to a small lamp called Lamp, and it was written down twice by ear, \
first roughly and then better. Do both say the same request, so that whoever answers the \
first has answered the second too? How they called the lamp at the beginning is often \
misheard and doesn't matter. A different number, name, day, place, thing, colour or wish \
does, and so does a word that turns the sense round, or anything asked for in only one of \
them: when, how much, for whom, on what condition. Answer with one word: yes or no.";

/// What an answer is told besides the line, and what may change while it is begun.
struct Around {
    forgot_us: u64,
    /// How many calls the answers had made ([`held::Held::calls`]).
    calls: u64,
    whose: Whose,
    room: Room,
    /// The jobs handed over that the room doesn't show yet: being prepared, or not answered by the task service. One that
    /// comes to nothing there leaves the room as it was.
    jobs: Vec<String>,
    /// The skills that are off or paused.
    paused: Vec<crate::acts::SkillState>,
}

impl Around {
    /// What of it is no longer so, `now`, as the journal names it.
    fn told_otherwise(&self, now: &Self) -> Option<&'static str> {
        if self.forgot_us != now.forgot_us {
            Some("a_forget")
        } else if self.whose != now.whose {
            Some("who_said_it")
        } else if self.calls != now.calls {
            // The answer before did something behind its words since ([`crate::undone`]): told without it, this one would do
            // it again.
            Some("something_done")
        } else if self.jobs != now.jobs {
            Some("a_job")
        } else if self.paused != now.paused {
            Some("a_skill")
        } else {
            self.room.told_otherwise(&now.room)
        }
    }
}

/// `came`, and then what `rest` still brings.
pub(crate) fn after(
    came: impl IntoIterator<Item = Piece>,
    mut rest: mpsc::Receiver<Piece>,
) -> mpsc::Receiver<Piece> {
    let (out, pieces) = mpsc::channel(rest.max_capacity());
    let came: Vec<_> = came.into_iter().collect();
    tokio::spawn(async move {
        for piece in came {
            if out.send(piece).await.is_err() {
                return;
            }
        }
        loop {
            let next = tokio::select! {
                piece = rest.recv() => piece,
                () = out.closed() => return,
            };
            let Some(piece) = next else { return };
            if out.send(piece).await.is_err() {
                return;
            }
        }
    });
    pieces
}

/// A first ask already with the model.
struct Begun {
    line: Line,
    at: Instant,
    left: Left,
    care: String,
    own: Vec<Own>,
    around: Around,
    first: First,
    pieces: mpsc::Receiver<Piece>,
    by: By,
    /// What the line is to the question that waits for an answer, asked beside it.
    judging: Option<Judging>,
    /// Whether it leaves them wanting the rest of what was cut.
    rest: Option<crate::rest::Asking>,
}

/// Only the current search of one undecided line. A replacement draft can
/// pick it up even while the old model call is being abandoned. The speaker,
/// all the words, the last forget and any action since are part of the key.
#[derive(Default, Clone)]
struct LineRecall(Arc<std::sync::Mutex<Option<Search>>>);

struct Search {
    asked: crate::remembered::Asked,
    forgot_us: u64,
    calls: u64,
    found: tokio::sync::watch::Receiver<Progress>,
}

#[derive(Default)]
struct Progress {
    found: Found,
    complete: bool,
}

impl LineRecall {
    async fn read(&self, mind: &Mind, asked: crate::remembered::Asked, forgot_us: u64) -> Found {
        let found = self
            .for_question(mind.senses.clone(), asked, forgot_us, mind.held.calls())
            .await;
        if mind.senses.forgot_us() == forgot_us {
            found
        } else {
            Found::default()
        }
    }

    async fn for_question(
        &self,
        senses: Arc<dyn crate::Senses>,
        asked: crate::remembered::Asked,
        forgot_us: u64,
        calls: u64,
    ) -> Found {
        let mut answer = {
            let mut current = self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(search) = current.as_ref()
                && search.forgot_us == forgot_us
                && search.calls == calls
                && search.asked == asked
                // A closed sender without a final answer means a failed
                // search. The next draft gets to ask memory again.
                && (search.found.has_changed().is_ok() || search.found.borrow().complete)
            {
                eprintln!("pai-mind: reused the line's recall");
                search.found.clone()
            } else {
                let (send, receive) = tokio::sync::watch::channel(Progress::default());
                *current = Some(Search {
                    asked: asked.clone(),
                    forgot_us,
                    calls,
                    found: receive.clone(),
                });
                tokio::task::spawn_blocking(move || {
                    let keep = || !send.is_closed();
                    let words = |found| {
                        let _ = send.send(Progress {
                            found,
                            complete: false,
                        });
                    };
                    if keep()
                        && let Some(found) = senses.find_line(&asked, &words, &keep)
                    {
                        let _ = send.send(Progress {
                            found,
                            complete: true,
                        });
                    }
                });
                receive
            }
        };
        // The wait belongs to this draft. Memory may still finish for
        // another draft after this one has gone on with just the words.
        let _ = tokio::time::timeout(crate::RECALL_WITHIN, answer.wait_for(|p| p.complete)).await;
        answer.borrow().found.clone()
    }
}

/// One on its way, or waiting for its line's verdict. Dropped, its call of the model ends.
pub(crate) struct Beginning {
    line: Line,
    at: Instant,
    around: Around,
    recall: LineRecall,
    task: JoinHandle<Begun>,
}

impl Beginning {
    /// Why it gives way to one begun for `line`, the same line later, with `now` around it. Nothing while both are told
    /// the same: the line is asked about at each of its pauses, and begun anew at each it lost what it was ahead (47 of
    /// 261 answers, 27 Dec).
    fn gives_way_to(&self, line: &Line, now: &Around) -> Option<&'static str> {
        // A question mark that came with the line's end is no word more.
        let words = |line: &Line| line.words.replace(['?', '？', '؟'], " ");
        if !crate::aloud::same_words(&words(&self.line), &words(line)) {
            return Some("said_on");
        }
        if called_otherwise(&self.line, line) {
            return Some("called_otherwise");
        }
        (self.line.told_otherwise(line)).or_else(|| self.around.told_otherwise(now))
    }
}

impl Drop for Beginning {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Mind {
    /// Begins the talk for `line` on `runtime`, while somebody is asked whether it was said to the
    /// lamp. Its settled verdict takes it up ([`Self::first_of`]) or lets it go ([`Self::drop_begun`]).
    pub fn begin(self: &Arc<Self>, mut line: Line, runtime: &tokio::runtime::Handle) {
        use pai_msgs::CalledWhy::{ForMe, Name};
        // Whether the word behind the greeting is its name written down wrong is asked beside this. It may be a real
        // person's, and that goes only to the judge.
        if crate::call::address(&line.words).is_some() {
            match line.why {
                // Its name was heard: begun with it in that word's place, which is what a yes would send. After a no the
                // line opens otherwise, and this one isn't taken up ([`Self::first_of`]).
                Some(Name) => line.words = crate::call::addressed(&line.words, true).into_owned(),
                Some(ForMe) => {
                    self.drop_begun(&line.line, "awaiting_address");
                    return;
                }
                _ => {}
            }
        }
        let now = self.senses.speech_settings();
        // Which skills are paused may have to be asked for, and nobody waits here: it is held against once the answer is
        // taken up.
        let around = self.around(&line, self.senses.world().as_ref(), now, &[]);
        if let Ok(mut begun) = self.begun.lock() {
            let mut recall = LineRecall::default();
            if let Some(at) = begun.iter().position(|begun| begun.line.line == line.line) {
                // More was said since it was begun at a pause: that one answers half a line.
                let Some(why) = begun[at].gives_way_to(&line, &around) else {
                    return;
                };
                let ahead = begun[at].at.elapsed().as_millis();
                thrown_away(&line.line, &format!("{why}, {ahead} ms after it was begun"));
                recall = begun[at].recall.clone();
                begun.remove(at);
            }
            let (mind, of) = (Arc::clone(self), line.clone());
            let share = recall.clone();
            let task = runtime.spawn(async move { mind.begun(of, &share).await });
            begun.push_back(Beginning {
                recall,
                line,
                at: Instant::now(),
                around,
                task,
            });
            // Each line's verdict takes its own out: this only bounds what a lost one leaves.
            while begun.len() > LINES_KEPT {
                begun.pop_front();
            }
        }
    }

    /// What is around `line` now, as `world` tells it.
    fn around(
        &self,
        line: &Line,
        world: Option<&Value>,
        speech: String,
        skills: &[crate::acts::SkillState],
    ) -> Around {
        let shown = world.and_then(work::of).unwrap_or_default();
        let unanswered = self.tasks.iter().flat_map(|tasks| tasks.unanswered());
        let mut jobs: Vec<String> = (self.preparing().into_iter().chain(unanswered))
            .map(|ask| ask.id)
            .filter(|id| !shown.iter().any(|job| job.ask.as_ref() == Some(id)))
            .collect();
        jobs.sort();
        jobs.dedup();
        Around {
            jobs,
            paused: crate::acts::paused(skills, clock::now_us()),
            forgot_us: self.senses.forgot_us(),
            calls: self.held.calls(),
            whose: whose(line, world),
            room: Room::of(world, self.senses.set_now(), speech),
        }
    }

    async fn begun(&self, line: Line, recall: &LineRecall) -> Begun {
        let (at, forgot_us) = (Instant::now(), self.senses.forgot_us());
        let calls = self.held.calls();
        // The answer before may stand still under these very words. Its end tells how much of it was heard, and comes
        // only once they are known to be for the lamp.
        let stands = self.stands(&line.line);
        let line = (self.with_the_waiting(line, stands.as_ref())).for_talk(self);
        let mut read = self.read_for(&line, recall).await;
        read.own
            .extend(stands.as_ref().and_then(|stands| stands.said.clone()));
        let own = read.own.clone();
        // The forget and the calls as they were before anything was read.
        let around = Around {
            forgot_us,
            calls,
            ..self.around(
                &line,
                read.world.as_ref(),
                read.speech.clone(),
                &read.skill_states,
            )
        };
        let left = self.look_at_left(&line, read.world.as_ref(), stands.as_ref());
        // Begun before anybody knows who says the answer: taken to be the mind's own to say.
        let care = self.care_for(&line);
        let first = self.first(&line, read, &left, &care);
        let by = By::default();
        let pieces = (self.model).ask_telling(first.ask.clone(), by.taken());
        let judging = match left.questions.first() {
            Some(asked) => {
                let person = first.person.as_deref();
                match asked.whose.words(&line, person, first.world.as_ref()) {
                    Some(words) => self.judging(asked, words).await,
                    None => None,
                }
            }
            None => None,
        };
        let kept = self.rests_next(&line, first.world.as_ref(), stands.as_ref());
        let rest = self.ask_rest(&line, kept);
        Begun {
            line,
            at,
            left,
            care,
            own,
            around,
            first,
            pieces,
            by,
            judging,
            rest,
        }
    }

    /// Whether `line` is the same request in the better reading as in `before`, the words its answer was
    /// begun for ([`SAME_ASK`]). Without a clear yes it isn't.
    async fn same_ask(&self, line: &Line, before: &str) -> bool {
        let quoted = |words: &str| words.trim().replace('"', "'");
        let asked = format!(
            "First: \"{}\"\nThen: \"{}\"",
            quoted(before),
            quoted(&line.words)
        );
        let ask = Ask::line(SAME_ASK, &asked, Vec::new()).of("whether it is the same ask", A_WORD);
        match crate::for_me::one_word(&*self.model, ask).await {
            Ok(word) => word.eq_ignore_ascii_case("yes"),
            Err(why) => {
                eprintln!(
                    "pai-mind: line {}: whether it asks the same isn't known: {}",
                    line.line, why.0
                );
                false
            }
        }
    }

    fn take_begun(&self, line: &str) -> Option<Beginning> {
        let mut begun = self.begun.lock().ok()?;
        let at = begun.iter().position(|begun| begun.line.line == line)?;
        begun.remove(at)
    }

    /// Whether a talk begun for `line` still waits for its verdict.
    pub(crate) fn has_a_talk_begun(&self, line: &str) -> bool {
        self.begun
            .lock()
            .is_ok_and(|list| list.iter().any(|begun| begun.line.line == line))
    }

    /// Drops the talk begun for `line`, if there is one: it won't be said, for `why`.
    pub fn drop_begun(&self, line: &str, why: &str) {
        if self.take_begun(line).is_some() {
            thrown_away(line, why);
        }
    }

    /// The first ask of the model for `line`, and its pieces when it was begun beside the question
    /// and nothing it was told has changed since; so too what the line is to a question that waits.
    pub(crate) async fn first_of(&self, line: &Line, answer: &mut Answer) -> Asking {
        let anew = |first, left, care| Asking {
            first,
            left,
            care,
            pieces: None,
            by: By::default(),
            judging: None,
            rest: None,
        };
        let mut recall = LineRecall::default();
        let begun = match self.take_begun(&line.line) {
            Some(mut begun) => {
                recall = begun.recall.clone();
                let done = (&mut begun.task).await;
                done.ok()
            }
            None => None,
        };
        let Some(mut begun) = begun else {
            let read = self.read_for(line, &recall).await;
            let left = self.take_left(line, read.world.as_ref(), answer);
            let care = self.care_for(line);
            return anew(self.first(line, read, &left, &care), left, care);
        };
        // Read again before what is left is taken: a forget read with them empties it.
        // The eyes may have known who it is only since: a pause can last.
        let answering = of(line);
        let (mut own, world, (skills, _)) = tokio::join!(
            self.last_lines(&answering),
            self.world(),
            self.skills_listed()
        );
        let left = self.take_left(line, world.as_ref(), answer);
        let care = self.care_for(line);
        // How the answer before ended is compared by itself ([`Line::cut`]): what was heard of it is no news besides.
        if let Some(cut) = &line.cut {
            for lines in [&mut begun.own, &mut own] {
                lines.retain(|one| !(one.lamps() && one.of.contains(&cut.line)));
            }
        }
        // Its words were heard once more since, and better.
        let as_heard_now = Line {
            words: line.words.clone(),
            ..begun.line.clone()
        };
        let changed = if called_otherwise(&begun.line, line) {
            Some("called_otherwise")
        } else if let Some(what) = as_heard_now.told_otherwise(line) {
            Some(what)
        } else if begun.left != left || !nothing_new(&begun.own, &own) {
            recall = LineRecall::default();
            Some("something_said")
        } else if begun.care != care {
            Some("the_care_line")
        } else {
            let now = self.around(
                line,
                world.as_ref(),
                self.senses.speech_settings(),
                &skills.states,
            );
            (begun.around).told_otherwise(&now)
        };
        if let Some(why) = changed {
            thrown_away(&line.line, why);
            let read = self.read_for(line, &recall).await;
            return Asking {
                rest: begun.rest,
                ..anew(self.first(line, read, &left, &care), left, care)
            };
        }
        let mut anew_now = None;
        if !crate::aloud::same_words(&begun.line.words, &line.words) {
            // Asked anew at once, and beside it whether that is needed: nobody waits for the question.
            let same = self.same_ask(line, &begun.line.words);
            let anew = async {
                let read = self.read_for(line, &recall).await;
                let first = self.first(line, read, &left, &care);
                let by = By::default();
                let mut pieces = (self.model).ask_telling(first.ask.clone(), by.taken());
                let came = pieces.recv().await;
                (first, came, pieces, by)
            };
            tokio::pin!(same, anew);
            let (same, anew_came) = tokio::select! {
                biased;
                same = &mut same => (same, None),
                // The new answer wins with words or a call alone: one that failed is no better.
                came = &mut anew => match &came.1 {
                    Some(Piece::Text(_) | Piece::Calls(_)) => (false, Some(came)),
                    _ => (same.await, Some(came)),
                },
            };
            if !same {
                let (first, came, rest, by) = match anew_came {
                    Some(came) => came,
                    None => anew.await,
                };
                thrown_away(&line.line, "other_words");
                anew_now = Some((first, after(came, rest), by));
            }
        }
        if let Some((first, pieces, by)) = anew_now {
            return Asking {
                pieces: Some(pieces),
                by,
                rest: begun.rest,
                ..anew(first, left, care)
            };
        }
        eprintln!(
            "pai-mind: line {}: its talk was begun beside the question, {} ms ago",
            line.line,
            begun.at.elapsed().as_millis()
        );
        Asking {
            first: begun.first,
            left,
            care,
            pieces: Some(begun.pieces),
            by: begun.by,
            judging: begun.judging,
            rest: begun.rest,
        }
    }

    /// The first ask for `line` once more, now that it has `answered` their agent.
    pub(crate) async fn first_answered(
        &self,
        line: &Line,
        asking: &mut Asking,
        answered: work::Answered,
    ) {
        let read = self.read_for(line, &LineRecall::default()).await;
        asking.left.answered = Some(answered);
        asking.first = self.first(line, read, &asking.left, &asking.care);
    }

    /// The first ask for `line` once more, where `rest` is said by itself: in place of its words the talk has `told`.
    pub(crate) async fn first_without(
        &self,
        line: &Line,
        asking: &mut Asking,
        rest: crate::rest::Rest,
        told: String,
    ) {
        let read = self.read_for(line, &LineRecall::default()).await;
        asking.left.follows = Some(rest);
        asking.left.held = Some(Cut::Paused(told));
        asking.first = self.first(line, read, &asking.left, &asking.care);
    }

    /// All the talker reads before it asks its model about `line`.
    async fn read_for(&self, line: &Line, recall: &LineRecall) -> Read {
        let (answering, words) = (of(line), line.all_words());
        // Who speaks is asked of the world first: theirs is found beside the room's.
        let forgot_us = self.senses.forgot_us();
        let world = timed(self.world()).await;
        let person = person_of(line, world.0.as_ref());
        let (time, names, (remembered, recalled), offered, own, learned) = tokio::join!(
            timed(self.time()),
            timed(self.names_of(world.0.as_ref(), person.as_deref())),
            self.remembered_and(
                person.clone(),
                timed(recall.read(
                    self,
                    crate::remembered::Asked {
                        line: line.line.clone(),
                        words,
                        person: person.clone(),
                        of_a_line: true,
                        days: None
                    },
                    forgot_us
                ))
            ),
            timed(async {
                tokio::join!(
                    self.settings(),
                    self.skills(),
                    self.apps_running(),
                    self.app_phrases(),
                    self.skills_listed(),
                    self.search_tool(true),
                    self.places()
                )
            }),
            timed(self.last_lines(&answering)),
            timed(self.learned(person.clone()))
        );
        let took = [
            world.1, time.1, recalled.1, offered.1, own.1, learned.1, names.1,
        ];
        // Only the lamp's own settings reach the model, and only they may be asked (R11, R12).
        let (offered, catalog, running, (phrases, helps), (listed, pause_clock), search, places) =
            offered.0;
        let settings = rules::settings(&offered);
        let owner = remembered.person.as_ref().is_some_and(|who| who.owner);
        Read {
            speech: self.senses.speech_settings(),
            aware: self.aware(world.0.as_ref()),
            world: world.0,
            person,
            forgot_us,
            time: time.0,
            recalled: recalled.0,
            remembered,
            names: names.0,
            skills: acts::skills_for(&catalog, &settings, owner),
            settings,
            running,
            phrases,
            helps,
            paged: listed.paged,
            places,
            turnable: listed.turnable,
            skill_states: listed.states,
            pause_clock,
            search,
            own: own.0,
            learned: learned.0,
            took,
        }
    }

    /// What their actors let go before it began is told as not done.
    fn never_begun(&self) {
        self.held.let_go(|ask| {
            let end = self.actors.outcome(ask, Instant::now())?;
            (end.outcome == pai_msgs::Went::Dropped)
                .then(|| end.why.unwrap_or_else(|| "dropped".to_owned()))
        });
    }

    /// What the line before leaves for `line`, taken: the next line is told nothing of it. The rest of what was cut
    /// stays until it was heard.
    fn take_left(&self, line: &Line, world: Option<&Value>, answer: &mut Answer) -> Left {
        self.never_begun();
        self.settle_told(world);
        let cut = self.take_cut(line);
        let judged = self.senses.judged();
        let speaks = held::Speaks::of(line, world, self.senses.private_room());
        let open = (line.cut.as_ref())
            .map(|cut| (self.held).unheard(cut, judged.as_ref(), &speaks, &line.earlier))
            .unwrap_or_default();
        let stopped_us = self.senses.stopped_us();
        // Taken with it.
        let cut_off = self.held.decision();
        let cut_told = (self.held).for_the_next(judged.as_ref(), stopped_us, &speaks);
        let last: Vec<String> = (cut_off.into_iter())
            .chain(self.held.rests().into_iter().map(|rest| rest.decision))
            .collect();
        let (held, open) = either(cut_told.filter(|cut| for_this(cut, line)), open);
        // Told of the words a person cut, to go on with them.
        if (held.is_some() || !open.is_empty())
            && let Some(secret) = self.untold(last.iter())
        {
            self.private_answer(secret, answer);
        }
        let act = held::act_ended(world, judged.as_ref(), &self.senses.acts());
        let act = self.held.act_for_the_next(judged.as_ref(), act);
        let act = act.filter(|cut| open.is_empty() && for_this(cut, line));
        let held = held.or(act);
        let which = self.asked_which(line);
        let questions = self.open_questions(line, None);
        answer.was_asked = questions.first().cloned();
        // Words that may mean harm: what the lamp asked before them is over.
        if line.care
            && let Ok(mut open) = self.asked_first.lock()
        {
            open.clear();
        }
        // Words that didn't come may be the answer to that: they can be said again.
        if !line.is_note()
            && line.worded()
            && let Ok(mut asked) = self.which.lock()
        {
            *asked = None;
        }
        Left {
            which,
            questions,
            cut,
            held,
            answered: None,
            follows: None,
            open,
        }
    }

    /// The decision whose words the person cut, were the answer before to end where it `stands`.
    fn cut_by_now(&self, stands: Option<&Stands>) -> Option<String> {
        let recent = self.spoken.recent();
        let here = stands.and_then(|stands| stands.decision.clone());
        (self.actors.cut(&recent)).or(here.filter(|here| recent.contains(here)))
    }

    /// The rests `line` would be offered then.
    fn rests_next(
        &self,
        line: &Line,
        world: Option<&Value>,
        stands: Option<&Stands>,
    ) -> Vec<crate::rest::Rest> {
        self.held.rests_next(
            self.cut_by_now(stands).as_deref(),
            line.cut.as_ref(),
            self.senses.judged().as_ref(),
            self.senses.stopped_us(),
            &held::Speaks::of(line, world, self.senses.private_room()),
        )
    }

    /// The same, only looked at, as it would be with the answer before cut where it `stands`.
    fn look_at_left(&self, line: &Line, world: Option<&Value>, stands: Option<&Stands>) -> Left {
        self.never_begun();
        let cut = self.cut_by_now(stands);
        let judged = self.senses.judged();
        let speaks = held::Speaks::of(line, world, self.senses.private_room());
        let open = (line.cut.as_ref())
            .map(|cut| (self.held).unheard(cut, judged.as_ref(), &speaks, &line.earlier))
            .unwrap_or_default();
        let held = self.held.to_tell_next(
            cut.as_deref(),
            line.cut.as_ref(),
            judged.as_ref(),
            self.senses.stopped_us(),
            &speaks,
        );
        let (held, open) = either(held.filter(|cut| for_this(cut, line)), open);
        let act = held::act_ended(world, judged.as_ref(), &self.senses.acts());
        let act = self.held.act_to_tell(judged.as_ref(), act);
        let act = act.filter(|cut| open.is_empty() && for_this(cut, line));
        Left {
            which: self.asked_which(line),
            questions: self.open_questions(line, stands.and_then(|stands| stands.said.as_ref())),
            cut: cut.is_some(),
            held: held.or(act),
            answered: None,
            follows: None,
            open,
        }
    }

    /// The work going, when somebody was asked which to stop before `line`, and who says `line`.
    /// A program's note is nobody's answer, and nothing from before a forget is told.
    fn asked_which(&self, line: &Line) -> Option<(tasks::AskedWhich, Option<String>)> {
        if line.is_note() {
            return None;
        }
        let asked = self.which.lock().ok()?.clone()?;
        (asked.at_us > self.senses.forgot_us())
            .then(|| (asked, person_of(line, self.senses.world().as_ref())))
    }

    /// What somebody was asked before `line` and hasn't answered, as [`Self::asked_which`]: the one it can
    /// answer first, which is the last of those that are theirs to answer. None of a question nobody heard
    /// or that is over, and none to words that may mean harm, which wait for nothing. `said`: what was heard of an
    /// answer whose end the voice hasn't told yet.
    fn open_questions(&self, line: &Line, said: Option<&Own>) -> Vec<Asked> {
        // Words that didn't come may be the answer: they can be said again.
        if line.is_note() || !line.worded() || line.care {
            return Vec::new();
        }
        let (mut own, now_us) = (self.senses.own_lines(), clock::now_us());
        own.extend(said.cloned());
        let forgot_us = self.senses.forgot_us();
        let mut open = self
            .asked_first
            .lock()
            .map(|mut open| {
                // Keep the receipt with this occurrence, including when the reply
                // is about something else and the question stays open.
                open.retain_mut(|asked| {
                    if let Some(cut) = line.cut.as_ref().filter(|cut| cut.line == asked.line) {
                        if cut.unheard || cut.heard == 0 {
                            return false;
                        }
                        let (heard, rest) = crate::held::split(&asked.question, cut.heard);
                        asked.partial |= !rest.is_empty();
                        asked.question = heard.to_owned();
                    }
                    true
                });
                open.clone()
            })
            .unwrap_or_default();
        open.retain(|asked| {
            asked.at_us > forgot_us
                && !self.held.nobody_heard(&asked.line)
                && asked.stands(&own, now_us)
        });
        let world = self.senses.world();
        let person = person_of(line, world.as_ref());
        if self.tasks.is_some() {
            open.extend(self.agents_ask(line, person.as_deref(), world.as_ref()));
        }
        let links = self.readbacks.lock().expect("readbacks");
        open.sort_by_key(|asked| {
            let theirs = asked.whose.words(line, person.as_deref(), world.as_ref());
            let last_us = asked.last_us(&own, now_us, &links);
            (theirs.is_none(), std::cmp::Reverse(last_us))
        });
        open
    }

    /// What the agents of `person`, who says `line`, asked them before it and wait for.
    fn agents_ask(&self, line: &Line, person: Option<&str>, world: Option<&Value>) -> Vec<Asked> {
        let private = self.senses.private_room();
        let line_us = line.was.as_ref().and_then(|was| was.ended_us);
        let work = world.and_then(|world| Some((world, work::of(world)?)));
        let asks = work.into_iter().flat_map(|(world, work)| {
            work.into_iter().filter_map(move |work| {
                let word = work.asks?;
                if !self.asked_them(&work, line_us) {
                    return None;
                }
                let face = crate::number_of(line.face.as_deref(), Some(world));
                let whose = crate::owed::answerer(&work, person, face, world, private)?;
                // The last word of work that ended has a number of its own.
                let since_us = work.waits_with().unwrap_or(work.line_us);
                Some(Asked::of_work(work.id, word, whose).from_us(since_us))
            })
        });
        asks.collect()
    }

    /// Asks the model what `words` are to what somebody was `asked`, if anybody can say.
    pub(crate) async fn judging(&self, asked: &Asked, words: String) -> Option<Judging> {
        let mut asked = asked.clone();
        let mind = self.me.upgrade()?;
        let judge = tokio::task::spawn_blocking(move || {
            let (own, now_us) = (mind.senses.own_lines(), clock::now_us());
            let mut last = None;
            let mut read_back = None;
            if let For::Work { id, word } = asked.of {
                let (question, say, ended) = crate::owed::question(mind.actors.as_ref(), id, word)?;
                last = ended.then(|| crate::asked_first::to_ask(&question));
                asked.whether = format!("\"{}\"", question.replace('"', "'"));
                if !ended || !say.is_empty() {
                    read_back = Some(mind.readbacks.lock().ok()?.heard(&asked, &own, now_us, say));
                }
                asked.will = Some(question);
            }
            let judge = crate::asked_first::to_judge(&asked, &own, &words, now_us)?;
            let (missing, told) =
                read_back.unwrap_or_else(|| (Vec::new(), asked.told(&own, now_us)));
            let partial = asked.partial || asked.interrupted(&own);
            Some((
                judge,
                missing,
                asked.will.map(|will| (will, told)),
                last,
                partial,
            ))
        });
        let (judge, missing, will, last, partial) = judge.await.ok().flatten()?;
        let pieces = self.model.ask(judge);
        let asks = last.map(|last| self.model.ask(last));
        Some(Judging {
            partial,
            pieces,
            missing,
            will,
            asks,
        })
    }

    /// How to answer words that may mean harm, and whether the line with a place to turn follows by
    /// itself ([`care`]). With no voice it follows an answer said aloud: one read off the
    /// typed door, whose line nothing called, has it from the model.
    fn care_for(&self, line: &Line) -> String {
        let aloud = line.why.is_some() || line.was.is_some();
        let in_its_turn = aloud || self.senses.care().is_some();
        care::note(line.care, Some(&self.place_told()), in_its_turn)
    }

    /// The first ask of the model for `line`, made of what was `read`, what was `left` and its
    /// `care` ([`Self::care_for`]).
    fn first(&self, line: &Line, read: Read, left: &Left, care: &str) -> First {
        // With those still to come told below, none has to be looked up first. How long is left
        // is counted on a clock that is set, or not at all.
        let clock_set = (read.time.as_deref()).is_some_and(|time| time != crate::time::TOLD_UNSET);
        let timers = (read.world.as_ref().and_then(timers::of))
            .zip(clock::wall_ms())
            .filter(|_| clock_set);
        let reminders = timers.is_none()
            && (read.settings.iter()).any(|setting| setting["name"] == "list_reminders");
        let time = read
            .time
            .map(|time| crate::time::for_a_line(time, reminders));
        let missing = [
            read.world.is_none(),
            time.is_none(),
            read.recalled.lines.is_empty(),
        ];
        let world = read.world.as_ref();
        let acts = self.senses.acts();
        let mut system = prompt_remembering(
            &acts,
            self.senses.character().as_deref(),
            &read.remembered,
            world,
            time.as_deref(),
            &read.recalled.lines,
        );
        let person = read.person.clone();
        let to = match self.senses.private_room() {
            true => timers::To::Room,
            false => timers::To::One(person.as_deref()),
        };
        if let Some((ahead, now_ms)) = &timers {
            system.push_str("\n\n");
            system.push_str(&timers::told_here(ahead, to, *now_ms, world));
        }
        if let Some(due) = self.owed_note(&line.line, to) {
            system.push_str("\n\n");
            system.push_str(&due);
        }
        if let Some(looked) = self.looked_note(&line.line, to) {
            system.push_str("\n\n");
            system.push_str(&looked);
        }
        let mut work_read = None;
        let mut shown = world.and_then(work::of);
        // What an agent wrote stands in the list of its work too.
        let read_out = (left.follows.as_ref()).and_then(|rest| self.work_of_rest(rest));
        for job in shown.iter_mut().flatten() {
            job.note.take_if(|_| Some(job.id) == read_out);
        }
        let now_us = clock::now_us();
        let preparing = self.queued_beside(shown.as_deref().unwrap_or_default());
        let pending = self
            .tasks
            .as_ref()
            .map(|tasks| tasks.unanswered())
            .unwrap_or_default();
        let pending: Vec<_> = pending
            .iter()
            .filter(|ask| {
                ask.at_us > read.forgot_us
                    && !shown
                        .iter()
                        .flatten()
                        .any(|row| row.ask.as_ref() == Some(&ask.id))
            })
            .collect();
        if let (Some(world), Some(mut work)) = (world, shown) {
            // Match the store before hiding private questions. Offer a read
            // only for words the current speaker can see.
            let report = (!line.is_note()).then(|| self.report_for(&work)).flatten();
            // A look tells of a number: only of this very store's.
            let looks = report
                .as_ref()
                .zip(clock::wall_ms())
                .and_then(|(report, wall_ms)| {
                    let status = self.senses.work_looks()?;
                    (status.store_id == report.store_id).then_some(work::Looks { status, wall_ms })
                });
            let face = crate::number_of(line.face.as_deref(), Some(world));
            let mut unverified = false;
            for job in &mut work {
                if job.waits_with().is_some()
                    && crate::owed::answerer(
                        job,
                        person.as_deref(),
                        face,
                        world,
                        self.senses.private_room(),
                    )
                    .is_none()
                {
                    job.goal = None;
                    job.note = None;
                    unverified = true;
                }
            }
            let listener = crate::owed::sole_speaker(person.as_deref(), world);
            work_read = report.and_then(|report| work::offer(report, &work, to, listener));
            if !work.is_empty() || pending.is_empty() {
                system.push_str("\n\n");
                system.push_str(&work::told_with_read(
                    &work,
                    to,
                    now_us,
                    left.answered.as_ref(),
                    work_read.is_some(),
                    listener,
                    looks.as_ref(),
                ));
            }
            if unverified {
                system.push_str("\nFor a pending question you cannot identify this speaker as the person who gave the work. No answer went to that job.");
            }
        }
        for request in preparing.into_iter().filter(|request| {
            request.at_us > read.forgot_us && !pending.iter().any(|one| one.id == request.id)
        }) {
            system.push_str("\n\n");
            system.push_str(&tasks::queued(&request, to, now_us));
        }
        for ask in pending {
            system.push_str("\n\n");
            system.push_str(&tasks::not_known_yet(ask, to, now_us));
        }
        // A program's note can't change one.
        if !line.is_note() {
            system.push_str(&set_note(&self.senses.set_now()));
            if !read.skill_states.is_empty() {
                let here = read.pause_clock.as_ref().filter(|_| clock_set);
                system.push_str(&acts::skill_note(&read.skill_states, now_us, here));
            }
            if !read.speech.is_empty() {
                system.push('\n');
                system.push_str(&read.speech);
            }
        }
        let open = world.and_then(sign_in::of);
        if let Some(told) = open.and_then(|open| sign_in::told(&open, clock::now_us())) {
            system.push_str("\n\n");
            system.push_str(&told);
        }
        system.push_str(&read.learned);
        // A program's note answers nobody.
        if !line.is_note() {
            system.push_str(&crate::photo::note(world));
        }
        let answering: Vec<&str> = (line.earlier.iter())
            .map(|earlier| earlier.line.as_str())
            .chain(left.open.iter().map(|open| open.line.as_str()))
            .chain([line.line.as_str()])
            .collect();
        let now = crate::Sayer::seen(line.face.as_deref(), world);
        // What still waits for its answer is in the talk below, and what nobody heard was never said.
        let mut own = read.own;
        own.retain(|one| !left.open.iter().any(|open| one.of.contains(&open.line)));
        if let Some(rest) = &left.follows {
            rest.leave_out(&mut own);
        }
        // Such words themselves come with how to answer them.
        let hard = match line.care {
            true => String::new(),
            false => self.hard_note(&now, world),
        };
        // What their words may be to a question that something waits for is told below.
        let spoke = !line.is_note() && !line.care && hard.is_empty() && left.questions.is_empty();
        let (lately, deeds) =
            self.lately_and_deeds(&own, &now, (world, &read.names), &answering, spoke);
        system.push_str(&lately);
        let as_talk = match spoke {
            true => self.as_talk(&own, &now, world),
            false => Vec::new(),
        };
        let last = spoke.then(|| self.last_words(&own, &now, world));
        (self.held).may_say_again(&line.line, last.flatten(), now_us);
        system.push_str(&aware_note(read.aware.as_deref().unwrap_or(SEES_NOTHING)));
        let who = who_note(&line.line, line.face.as_deref(), line.why, world);
        system.push_str(&crate::who_named(who, read.remembered.person.as_ref()));
        system.push_str(&hard);
        let told = (left.held.as_ref()).is_some_and(|cut| cut.tells_the_sound(line.was.as_ref()));
        system.push_str(&over_note(line, told));
        system.push_str(early_note(line));
        if let Some(call) = line.call_within() {
            system.push_str(&format!(
                "\n\nIn the last line “{call}” came after other words. \
                 Those words may be the request itself or may have been for someone else. \
                 Use the whole line to tell what they are asking you."
            ));
        }
        system.push_str(care);
        // The person cut in on the last words: this line is answered knowing it, once. Paused by
        // a "wait", it is told what they heard and what they did not.
        if let Some(cut) = &left.held {
            system.push_str("\n\n");
            system.push_str(&cut.told(line.was.as_ref()));
        } else if left.cut && left.open.is_empty() {
            system.push_str("\n\n");
            system.push_str(repair::CUT_NOTE);
        }
        let mut tools = acts::tools(&acts, &read.settings, &read.skills);
        // A program's note is only worded: nobody asked for anything to be forgotten or
        // changed, or to stop.
        if line.is_note() {
            tools.retain(|tool| {
                let name = tool["function"]["name"].as_str().unwrap_or_default();
                name != acts::STOP && !acts::is_a_persons(name)
            });
        }
        // What the lamp can't know itself (the weather, the news) is looked up through pai-cloud's
        // search, and told in a turn of its own (`looked`): never an agent's task.
        tools.push(read.search);
        tools.push(status::tool());
        tools.push(crate::remembered::tool());
        tools.push(crate::time::tool());
        tools.push(crate::time::calendar_tool());
        if work_read.is_some() {
            tools.push(work::tool());
        }
        // A program's note has no question that eyes could answer: the thinking saw for itself.
        if !line.is_note() {
            crate::yours::offer(&mut tools);
            tools.push(crate::say_again::tool());
            tools.push(crate::forget_me::tool());
            if (read.remembered.person.as_ref()).is_some_and(|person| person.may_have_set_up) {
                tools.push(crate::set_up::tool());
                system.push_str(crate::set_up::TOLD);
            }
            tools.extend(crate::see::tool());
            tools.extend(acts::turn_skills(&read.turnable));
            tools.extend(crate::app_phrases::functions(&read.phrases, &read.helps));
            // A call with nothing in it that can be read is offered nothing, below.
            if !(line.all_words().trim().is_empty() && left.open.is_empty()) {
                system.push_str(crate::see::TOLD);
            }
        }
        // The running apps' own tools: a name the lamp's own functions have stays theirs.
        let apps = if line.care {
            Vec::new()
        } else {
            let taken: Vec<Value> = tools.iter().cloned().chain(tasks::every_tool()).collect();
            let named = self
                .app_named
                .lock()
                .map(|named| named.clone())
                .unwrap_or_default();
            app_tools::offered(&read.running, &named, &line.all_words(), &taken)
        };
        tools.extend(app_tools::functions(&apps));
        // The agents' stand with their work.
        let now_us = clock::now_us();
        for (at, asked) in left.questions.iter().enumerate() {
            if asked.call().is_some() {
                system.push_str("\n\n");
                system.push_str(&match at {
                    0 => crate::asked_first::note(asked, now_us),
                    _ => crate::asked_first::waits(asked, now_us),
                });
            }
        }
        if self.tasks.is_some() {
            if let Some((asked, person)) = &left.which {
                system.push_str("\n\n");
                system.push_str(&tasks::which_note(
                    asked,
                    person.as_deref(),
                    clock::now_us(),
                ));
            }
            // Only a person's line hands work over, starts a skill or a sign-in, or stops one: their ask
            // is the yes.
            if !line.is_note() {
                tools.extend(tasks::tools(&read.places));
                tools.push(sign_in::tool());
                // In a care turn only the lamp's own "mail" page may be offered (the PM's word,
                // 26 Dec): the one way a message to somebody they name still goes, read out and
                // sent on their yes, never free work for the agent. A made skill of the same name
                // is never it.
                let offer_pages: Vec<tasks::Paged> = if line.care {
                    (read.paged.iter())
                        .filter(|page| page.built_in && page.skill == tasks::MAIL_SKILL)
                        .cloned()
                        .collect()
                } else {
                    read.paged.clone()
                };
                tasks::offer_skills(&mut tools, &offer_pages);
            }
        }
        let several = Several::of(line, &left.open, world, read.forgot_us);
        several.declared(&mut tools);
        // Somebody in need asks for themselves, and a program's note asks nothing.
        if !line.care && !line.is_note() && self.theirs_to_tell(&own, &now, world) {
            system.push_str(care::ASK_THEM);
        }
        // In a care turn the lamp answers the person itself: what stays is [acts::kept_in_care]'s
        // own word, read once here and once more at the door; start_skill for the lamp's own mail
        // alone (already narrowed to it above) is its one exception, by the same two checks. A
        // gesture still rides the words as a mark ([marks]). After [Several::declared] too, so a
        // turn's several-at-once tools narrow the same way as any other.
        if line.care {
            tools.retain(|tool| {
                let name = tool["function"]["name"].as_str().unwrap_or_default();
                name == tasks::START_SKILL || acts::kept_in_care(name, &read.settings)
            });
        }
        let words = if line.worded() {
            line.words.clone()
        } else {
            // Nothing that can be read asks for anything.
            if line.all_words().trim().is_empty() && left.open.is_empty() {
                tools.clear();
            }
            let heard = self.senses.heard_sound(&line.line);
            held::called_no_words(line.why, &held::sound(heard.as_ref(), line.was.as_ref()))
        };
        let moved_for = |line: &str| self.held.moved_for(line);
        let words = all_said(line, &left.open, words, world, clock::now_us(), moved_for);
        // The last of it, next to the line itself, and read anew before a look back ([`crate::lately::renew`]).
        system.push_str(&deeds);
        let mut ask = Ask::line(&system, &words, tools).of("the talk", A_TALK);
        // Between the system message and the line itself.
        ask.messages.splice(1..1, as_talk);
        First {
            ask,
            settings: read.settings,
            skills: read.skills,
            apps,
            paged: read.paged,
            missing,
            before: if spoke {
                self.task_exchanges(&own, &now, world)
            } else {
                Vec::new()
            },
            world: read.world,
            work_read,
            places: read.places,
            wishes: read.remembered.takes_back(person.as_deref()),
            person,
            several,
            forgot_us: read.forgot_us,
            kept: read.recalled.kept,
            unwritten: hard,
            took: read.took,
        }
    }
}

/// The lines an answer to `line` is to.
fn of(line: &Line) -> Vec<String> {
    let mut lines = line.also();
    lines.push(line.line.clone());
    lines
}

/// Whether nothing was said between the last lines read `before` and those of `now`. The oldest may
/// have fallen out, by its age or as this very line came in, which is no news: so of each kind, which
/// are kept apart, those of now are the end of those before.
fn nothing_new(before: &[Own], now: &[Own]) -> bool {
    let of = |lines: &[Own], theirs, as_is| -> Vec<(bool, String)> {
        let kind = lines
            .iter()
            .filter(|own| (own.theirs, own.as_is) == (theirs, as_is));
        kind.map(|own| (own.cut, own.text.clone())).collect()
    };
    [(true, false), (false, false), (false, true)]
        .iter()
        .all(|&(theirs, as_is)| of(before, theirs, as_is).ends_with(&of(now, theirs, as_is)))
}

/// A call of the model that nobody hears, counted by its line in the journal.
fn thrown_away(line: &str, why: &str) {
    eprintln!("pai-mind: line {line}: the talk begun beside the question is thrown away: {why}");
}

#[cfg(test)]
mod begun_again {
    use super::*;

    /// Delay the real second bus reply until the first draft has gone on
    /// with the words. Even after that wait, no new request is needed.
    #[tokio::test]
    async fn a_later_draft_gets_the_meaning_after_the_first_took_the_words() {
        use pai_bus::service::{Server, Writer};
        use serde_json::json;
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let mut memory = Server::bind_private(
            &bus,
            "memory/recall",
            "pai_msgs/Recall",
            "memory",
            &[Writer::same_user()],
        )
        .unwrap();
        let senses = Arc::new(crate::bus_door::BusSenses::new(bus));
        let (release, wait) = std::sync::mpsc::channel();
        let serving = std::thread::spawn(move || {
            for (words, text) in [(true, "a key"), (false, "a key under the blue pot")] {
                let call = memory.recv(Duration::from_secs(5)).unwrap().unwrap();
                assert_eq!(call.body["words_first"], words);
                if !words {
                    wait.recv_timeout(Duration::from_secs(5)).unwrap();
                }
                let entry = json!({"kind":"kept", "id":4, "text":text});
                memory
                    .reply(call, Ok(json!({"ok":true,"entries":[entry]})))
                    .unwrap();
            }
        });
        let search = LineRecall::default();
        let request = crate::remembered::Asked {
            line: "a".into(),
            words: "where are the keys?".into(),
            of_a_line: true,
            ..Default::default()
        };
        let draft = || search.for_question(senses.clone(), request.clone(), 0, 0);
        let started = Instant::now();
        let first = draft().await;
        let waited = started.elapsed();
        release.send(()).unwrap();
        let second = draft().await;
        eprintln!(
            "words in {waited:?}, both drafts in {:?}",
            started.elapsed()
        );
        serving.join().unwrap();
        assert_eq!(first.kept, [(4, "a key".to_owned())]);
        assert_eq!(second.kept, [(4, "a key under the blue pot".to_owned())]);
        assert_eq!(draft().await.kept, second.kept);
    }

    #[tokio::test]
    async fn a_failed_recall_is_retried_but_a_complete_empty_answer_is_shared() {
        use std::sync::atomic::{AtomicU64, Ordering};
        #[derive(Default)]
        struct Unavailable(AtomicU64);
        impl crate::Senses for Unavailable {
            fn world(&self) -> Option<Value> {
                None
            }
            fn recall(&self, _: &str, _: &str) -> Vec<String> {
                unreachable!()
            }
            fn find_line(
                &self,
                _: &crate::remembered::Asked,
                so_far: &dyn Fn(Found),
                _: &dyn Fn() -> bool,
            ) -> Option<Found> {
                match self.0.fetch_add(1, Ordering::SeqCst) {
                    0 => None,
                    1 => {
                        so_far(Found {
                            lines: vec!["words only".into()],
                            ..Default::default()
                        });
                        None
                    }
                    _ => Some(Found::default()),
                }
            }
        }
        let senses = Arc::new(Unavailable::default());
        let search = LineRecall::default();
        let draft = || search.for_question(senses.clone(), Default::default(), 0, 0);
        assert!(draft().await.lines.is_empty());
        assert_eq!(draft().await.lines, ["words only"]);
        assert!(draft().await.lines.is_empty());
        assert!(draft().await.lines.is_empty());
        assert_eq!(senses.0.load(Ordering::SeqCst), 3);
    }

    /// Dropping the waiting draft while its blocking read is under way cannot
    /// launch a second read. A new speaker never waits behind that draft.
    #[tokio::test]
    async fn a_replacement_joins_an_unfinished_recall_without_blocking_another_speaker() {
        use std::sync::{
            Mutex,
            atomic::{AtomicU64, Ordering},
        };
        struct Blocking {
            starts: AtomicU64,
            started: tokio::sync::Notify,
            finish: Mutex<std::sync::mpsc::Receiver<()>>,
        }
        impl crate::Senses for Blocking {
            fn world(&self) -> Option<Value> {
                None
            }
            fn recall(&self, _: &str, _: &str) -> Vec<String> {
                unreachable!()
            }
            fn find(&self, asked: &crate::remembered::Asked, _: &dyn Fn(Found)) -> Found {
                self.starts.fetch_add(1, Ordering::SeqCst);
                if asked.person.is_none() {
                    self.started.notify_one();
                    self.finish
                        .lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(3))
                        .unwrap();
                }
                Found {
                    lines: vec![asked.person.clone().unwrap_or_else(|| "room".into())],
                    ..Default::default()
                }
            }
        }
        let (finish, end) = std::sync::mpsc::channel();
        let senses = Arc::new(Blocking {
            starts: AtomicU64::default(),
            started: tokio::sync::Notify::new(),
            finish: Mutex::new(end),
        });
        let asked = crate::remembered::Asked {
            line: "a".into(),
            words: "keys".into(),
            of_a_line: true,
            ..Default::default()
        };
        let search = LineRecall::default();
        let first = search.clone();
        let who = senses.clone();
        let request = asked.clone();
        let draft = tokio::spawn(async move { first.for_question(who, request, 0, 0).await });
        senses.started.notified().await;
        draft.abort();
        let _ = draft.await;
        let next = search.for_question(senses.clone(), asked.clone(), 0, 0);
        let identified = async {
            let known = crate::remembered::Asked {
                person: Some("known".into()),
                ..asked
            };
            let result = search.for_question(senses.clone(), known, 0, 0).await;
            finish.send(()).unwrap();
            result
        };
        let (room, person) = tokio::join!(biased; next, identified);
        assert_eq!(person.lines, ["known"]);
        assert_eq!(room.lines, ["room"]);
        assert_eq!(senses.starts.load(Ordering::SeqCst), 2);
    }

    /// Whether a person went on after the pause is told by the words alone. The same again leaves the begun talk as it is,
    /// unless something else it is told has changed.
    #[tokio::test]
    async fn a_begun_talk_gives_way_to_more_words_or_to_a_changed_room_alone() {
        let line = |words: &str| Line {
            words: words.to_owned(),
            ..crate::tests::line("l-1", "")
        };
        let around = |forgot_us, calls| Around {
            forgot_us,
            calls,
            whose: (None, ""),
            room: Room::of(None, Vec::new(), String::new()),
            jobs: Vec::new(),
            paused: Vec::new(),
        };
        for (now, then, why) in [
            ("where are my keys?", around(0, 0), None),
            ("Where are my keys?", around(0, 0), None),
            // Asked as a question it is told otherwise: begun with the words it will be answered by.
            ("Where are my keys", around(0, 0), Some("other_words")),
            (
                "where are my keys? I need them",
                around(0, 0),
                Some("said_on"),
            ),
            ("where are my keys?", around(1, 0), Some("a_forget")),
            ("where are my keys?", around(0, 1), Some("something_done")),
        ] {
            let begun = Beginning {
                recall: LineRecall::default(),
                line: line("where are my keys?"),
                at: Instant::now(),
                around: around(0, 0),
                task: tokio::spawn(std::future::pending()),
            };
            assert_eq!(begun.gives_way_to(&line(now), &then), why, "{now}");
        }
    }
}
