//! Long work for the lamp's agent (`pai-tasks`).
//!
//! - [`START_TASK`] and [`START_SKILL`] start it, by one message to `pai-tasks` itself
//!   (`tasks/request`, contract 0.217): the person's asking is the yes. The ask's id is the work's
//!   number, so asked again it is the same work. The model is told that it has begun, or why it hasn't.
//! - [`STOP_TASK`] stops work under way, by the action layer (`act/ask`, `crates/act/src/tasks.rs`), on the person's word alone. With several
//!   going, the model is given them and asks which.
use crate::asked_first::Reply;
use crate::bus_door::SOURCE;
use crate::outcomes::{Began, Report};
use pai_bus::Bus;
use pai_bus::service::Writer;
use pai_msgs::{ActAskReply, ActFrom, ActRequest, Claim, TasksRequest};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Long work handed to the lamp's agent. Its answer is there at once, so what the person hears of it
/// comes from that: told to say what the agent does with the call, the talk had it begun in 12 of 20
/// starts that were only asked for (Bench M2 (b)'s count, 26 Dec), and once with no call at all.
pub const START_TASK: &str = "start_agent_task";
/// What the talk is told of work it has just handed over.
pub const WORK_BEGUN: &str = "Your agent is doing it now. You are told when it is over, with what \
                              came of it.";
/// What it is told of work `pai-tasks` hasn't answered for yet.
pub const WORK_ASKED: &str = "Your agent has been asked, and hasn't said yet that it began. Once it \
                              has, it is among the work you are told of; if it can't, you are told \
                              that too.";
/// Nothing new was started while an earlier request is unconfirmed.
pub const UNCONFIRMED: &str = "start_unconfirmed";
/// Why nothing was started: such work is going already. The model is given it.
pub const UNDER_WAY: &str = "already_under_way";
/// What the talk is told then.
pub const WORK_UNDER_WAY: &str = "What they ask for is this, which your agent was asked for before, so it wasn't \
                                  asked a second time. Tell them how it stands, as you read here.";
/// Why nothing was started: nobody could say whether it is what is going already.
pub const NOT_COMPARED: &str = "not_compared";
/// What the talk is told then.
pub const WORK_NOT_COMPARED: &str = "Nothing was started: you couldn't tell just now whether this is the work that \
                                     is going already. Tell them that it hasn't begun, and ask them to say it once more.";
/// Whether work somebody asks for is what is going already ([`crate::Mind::is_going`]). The talk was to say it by calling
/// again with `beside`: its first call began nothing, and where the second never came, "already under way" read like a
/// yes (the test lamp, 27 Dec: a table told twice as being made, that nobody had begun).
pub(crate) const SAME_JOB: &str = include_str!("same_job.md");
/// Starts a skill the agent does by its page (contracts 0.200 and 0.217).
pub const START_SKILL: &str = "start_skill";
/// The lamp's own mail skill (Builder 2b, contract 0.328): in a care turn the one way left for a
/// message to somebody the person names, read out and sent only on their yes. Never a made one of
/// the same name (0.339).
pub const MAIL_SKILL: &str = "mail";
/// What the talk is told of a skill it has just started. With "ok" alone it played its own version
/// beside the agent (the PM's test on the lamp, 25 Dec 17:21 to 17:48).
pub const SKILL_BEGUN: &str = "Your agent is doing it now, as you. You are told when it is over, \
                               with what you have to say then.";
/// Who has the body and the light meanwhile, as `pai-act` keeps it: a field of its own, which halves
/// the acts the talk marks beside its agent (core-loop-m2's count, 25 Dec).
pub const SKILL_HAS: &str = "busy with it until it is over: a move of yours now is lost, and a \
                             light of yours hides its own";
/// Work under way stopped, when the person asks.
pub const STOP_TASK: &str = "stop_agent_task";

/// What the talk is told of work whose question they have just answered with `reply`
/// ([`crate::asked_first`]), once the agent has it. None for one that answers nothing.
pub(crate) fn answered(reply: Reply) -> Option<&'static str> {
    Some(match reply {
        Reply::Yes => {
            "they have just answered its question with a yes. Your agent has it and is doing it now: it \
             isn't done yet, and you are told when it is"
        }
        Reply::No => {
            "they have just answered its question with a no. Your agent has it and doesn't do it, and \
             you are told when it is over"
        }
        Reply::Change => {
            "they have just answered its question: they want it, but something about it different. Your \
             agent has it and sees to that first: it isn't done yet, and you are told how it goes on"
        }
        Reply::Answer => {
            "they have just answered its question. Your agent has it and goes on with it, and you are \
             told when it is over"
        }
        Reply::Later => {
            "they answered its question and they put it off. Your agent has their words and no go-ahead"
        }
        Reply::Conditional => {
            "they answered its question and they gave a condition. Your agent has their words and no go-ahead"
        }
        Reply::TooSoon | Reply::HeldBack | Reply::Other => return None,
    })
}
/// What the talk is told of a yes given before they had heard all of the agent's `question`, and which
/// addresses of it they have to hear to the letter and haven't, `missing`.
pub(crate) fn not_all_heard(question: &str, missing: &[String]) -> String {
    let goes_to = match missing {
        [] => String::new(),
        _ => format!(
            ", and that it goes to {}, exactly as that is written here",
            json!(missing)
        ),
    };
    format!(
        "they said yes to its question, but they haven't heard yet all that is in it, so your agent \
         waits and nothing is done. This is all of it: {}. Tell them what of that you had left \
         out{goes_to}, and ask them again",
        json!(question)
    )
}
/// What the talk is told of a yes with somebody's no behind it.
pub(crate) const HELD_BACK: &str = "they said yes to its question, but right behind it somebody said \
no, so your agent waits and nothing is done. Tell them that somebody said no, and ask them again";
/// What the talk is told when that didn't get to the agent.
pub(crate) const NOT_BROUGHT: &str = "they have just answered its question, and your agent couldn't be \
given that. Tell them";

/// So they are when the question had its answer before: "Yes." and then "Send it.", or "No, wait."
pub(crate) const ANSWERED_BEFORE: &str = "they had already answered its question: your agent has that \
first answer, and not what they say now";

/// Whether a function hands work on, or signs a computer in for it. In an answer that has seen a
/// picture or thought back, none does: the model is told [`ASK_FIRST`], and their yes is a line of its
/// own. The functions stay on offer: without them the model said that it has no agent, or did the work
/// itself, and with them it asked each time (16 asks each way, 26 Dec).
pub fn hands_over(name: &str) -> bool {
    changes_skill(name) || [START_TASK, START_SKILL, crate::sign_in::SIGN_IN].contains(&name)
}
/// Why it didn't, as the model is told it.
pub const ASK_FIRST: &str = "ask_them_first";
/// The action layer, the one server whose answers about work are taken
/// (`deploy/product/pai-act.service`).
const ACT: &[Writer] = &[Writer::new("pai-act.service", "pai")];

/// The work going, as a person who said "stop that" was asked which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedWhich {
    /// `[{task, asked_by, work}]`, as the action layer gave it.
    pub going: Value,
    /// Memory's id of who was asked, when they were known.
    pub person: Option<String>,
    pub at_us: u64,
    /// The lamp said something after it had the list: it asked. Until then nobody was.
    pub said: bool,
}

/// What the talk is told beside the answer to a stop ([`STOP_TASK`]): what its code means, where it is read. Whatever isn't
/// known to have stopped is told as that, a code nobody has given a sentence yet too.
fn what_a_stop_means(code: &str) -> &'static str {
    match code {
        "stopped" => "Tell them that it has stopped.",
        "not_started" => "Tell them that it hadn't begun, and won't now.",
        "stop_requested" | "unconfirmed" | "no_answer" => {
            "Tell them that you asked it to stop, and don't know yet whether it has."
        }
        "unresolved" => {
            "Tell them that you couldn't stop it, and don't know whether it still runs."
        }
        "remote" => {
            "Tell them that it runs where you can't stop it, on their computer or in the cloud, and goes on."
        }
        "cannot_stop" => "Tell them that you can't stop it, and that it goes on.",
        "not_running" | "ended" => "Tell them that it was over already.",
        "nothing_running" => "Tell them that no work is going.",
        "which" => {
            "Ask which of these they mean, and call this again with its number or queued ID."
        }
        "no_such_work" | "not_found" => {
            "There is no such work: nothing has stopped. Ask which they mean."
        }
        _ => "Tell them that you couldn't ask it to stop, and that it may still be going.",
    }
}

/// How a stop ended, for the journal: its code and the work it named, wherever it was answered. A job still being
/// prepared is withdrawn here, with no number, so neither `pai-act` nor `pai-tasks` ever hears of it: on Nova (29 Dec
/// 22:08:54, #13103) a look back's stop left no line anywhere. `queued` is taken from the call only once the stop went
/// through, when it can only be an ID of ours: any other is the model's own writing, and could be any words. `task` is
/// the number the call named.
pub(super) fn stop_journal(call: &crate::model::Call, told: &Value) -> String {
    let code = (told["stop"].as_str()).or(told["why"].as_str());
    let mut line = format!("a stop of work: {}", code.unwrap_or("no code"));
    if let Some(task) = call.args["task"].as_u64() {
        line.push_str(&format!(", task {task}"));
    }
    let taken = told["ok"] == true;
    let queued = (told["queued"].as_str()).or(call.args["queued"].as_str().filter(|_| taken));
    if let Some(queued) = queued {
        line.push_str(&format!(", queued {queued}"));
    }
    if let Some(going) = told["going"].as_array() {
        line.push_str(&format!(", {} going", going.len()));
    }
    line
}

/// What stands beside a stop's answer `told`: what it means, and that work nobody can place is not told as theirs.
pub(super) fn after_stop(told: &Value) -> String {
    let code = (told["stop"].as_str()).or(told["why"].as_str());
    let mut next = what_a_stop_means(code.unwrap_or_default()).to_owned();
    let of_somebody = |work: &Value| work["asked_by"] == "somebody";
    let going = told["going"].as_array();
    if of_somebody(told) || going.is_some_and(|going| going.iter().any(of_somebody)) {
        next.push_str(
            " You can't tell that work asked_by somebody is theirs: it is something for somebody.",
        );
    }
    next
}

pub(super) fn hide_work(work: &mut Value) {
    if let Some(work) = work.as_object_mut() {
        work.remove("work");
        work.insert("asked_by".to_owned(), json!("somebody"));
    }
}

/// One work of several going, as somebody is asked which to stop: `named` as a stop names it, its words for its asker alone.
/// The queued job stands beside `pai-tasks`' own, which `pai-act` lists the same way.
fn one_going(named: (&str, Value), theirs: bool, work: &str) -> Value {
    let mut one = json!({named.0: named.1, "asked_by": if theirs { "them" } else { "somebody" }});
    if theirs {
        one["work"] = work.into();
    }
    one
}

/// The note beside the next line once somebody was asked which work to stop, and how long ago: the
/// work going, by the number a stop names it by. A work's words are its asker's own, for `person`
/// only when it was them who was asked, and never an instruction.
pub fn which_note(asked: &AskedWhich, person: Option<&str>, now_us: u64) -> String {
    let same = person.is_some() && person == asked.person.as_deref();
    let mut going = asked.going.clone();
    for work in going.as_array_mut().into_iter().flatten() {
        if !same {
            hide_work(work);
        }
    }
    let who = if same { "they" } else { "somebody" };
    let ago = crate::ago(Duration::from_micros(now_us.saturating_sub(asked.at_us)));
    format!(
        "(For you to know, not to answer: {ago} {who} asked you to stop work, and you asked which. This was going, each with its `task` number or its `queued` ID: {going}. If they say which now, call {STOP_TASK} with that.)"
    )
}

fn function(name: &str, description: &str, parameters: Value) -> Value {
    json!({"type": "function", "function": {
        "name": name, "description": description, "parameters": parameters,
    }})
}

pub const MAKE_SKILL: &str = "make_skill";
pub const REMOVE_SKILL: &str = "remove_skill";

pub fn changes_skill(name: &str) -> bool {
    matches!(name, MAKE_SKILL | REMOVE_SKILL)
}

/// A computer they named that is none of the places: nothing is sent.
pub(crate) const ANOTHER: &str = "another";
/// One of several computers of theirs, and nobody can tell which: nothing is sent.
pub(crate) const ONE_OF_THEM: &str = "one of them";
/// They said nothing of where: it goes where work of theirs goes.
pub(crate) const NOT_SAID: &str = "not said";
/// Why nothing was sent for [`ONE_OF_THEM`].
pub(crate) const WHICH_COMPUTER: &str = "which_computer";

/// The choices beside `places`. One that is some computer's own name is that computer alone, and isn't offered.
fn choices(places: &[String]) -> Vec<&'static str> {
    let several = computers(places).len() > 1;
    let taken = |word: &str| places.iter().any(|place| place.to_lowercase() == word);
    [ANOTHER, ONE_OF_THEM, NOT_SAID]
        .into_iter()
        .filter(|word| !taken(word) && (several || *word != ONE_OF_THEM))
        .collect()
}

/// Which of the [`choices`] it was given beside `places` the model's `on` is; none for a place.
pub(crate) fn choice_of(on: &str, places: &[String]) -> Option<&'static str> {
    choices(places).into_iter().find(|word| *word == on)
}

/// The computers among `places`, without the agents on each.
pub(crate) fn computers(places: &[String]) -> Vec<&String> {
    let agent = |place: &String| {
        places
            .iter()
            .any(|on| place.ends_with(&format!(" on {on}")))
    };
    places.iter().filter(|place| !agent(place)).collect()
}

/// Where work is to be done, as the model says it: one of `places` ([`pai_msgs::places`]), the person's
/// computers that work can go to. What is on a computer of theirs can be found and shown only there; told
/// nothing of that, it left the place out at "on my Mac" too, and the work went to the lamp (Bench M2's
/// count, 26 Dec: 18 of 42 went right, with this 39). With none known, as `status` tells of them.
///
/// Beside the list stand the three things it can't say by itself, each a choice of its own and none left out: they mean
/// [`ANOTHER`], [`ONE_OF_THEM`], or said nothing of it ([`NOT_SAID`]). Without them the model took the nearest name
/// (Bench M2 (b)'s count, 27 Dec: 12 of 23 lines right with the list alone, 20 with these).
fn on(places: &[String]) -> Value {
    if places.is_empty() {
        return json!({"type": "string", "description": "\"robot\" if you are to do it, or a computer as in status"});
    }
    let computers: Vec<String> = (computers(places).iter())
        .map(|place| format!("\"{place}\""))
        .collect();
    let (whose, there) = match computers.len() {
        1 => ("their computer", "it"),
        _ => ("their computers", "one of them"),
    };
    // One computer can offer several agents. Only the computers have separate screens.
    let choice = if computers.len() > 1 {
        " each has its own files and screen: ask which one if unclear, and name the one you use;"
    } else {
        ""
    };
    let choices = choices(places);
    let given = |word: &str, told: &'static str| match choices.contains(&word) {
        true => told,
        false => "",
    };
    // Said aloud, a computer is called by what sets it apart ("MK1 MacBook Pro" for
    // "2Apple-MK1-A3s-MacBook-Pro.local"). Told the whole names alone, the talk asked which it was, though one was
    // listed, and nothing began (Nova, 29 Dec, E27's SMOKE, 4 of 4). Only what sets it apart counts: with one listed,
    // "MacBook" or "Pro" is a part no other has too, and an unpaired "Mira's MacBook Air" would have been it.
    let called = " a whole name is that one; one called by what only it has (its owner, or a model or number in its name) is that one;";
    let another = given(
        ANOTHER,
        " another: one they name with a part no name here has (another owner or model);",
    );
    let unsure = given(
        ONE_OF_THEM,
        " one of them: theirs, and they didn't say which;",
    );
    let unsaid = given(NOT_SAID, "; not said: nothing of where");
    let description = format!(
        "{}, {whose}, for what is on {there} or has to show on {there};{called}{choice}{another}{unsure} robot: by yourself{unsaid}",
        computers.join(", ")
    );
    let mut all = vec![pai_msgs::ROBOT];
    all.extend(places.iter().map(String::as_str));
    all.extend(choices);
    json!({"type": "string", "enum": all, "description": description})
}

#[cfg(test)]
#[test]
fn the_computers_there_are_are_the_places_work_can_go_to() {
    let start = |places: &[&str]| {
        let places: Vec<String> = places.iter().map(|&place| place.to_owned()).collect();
        let tools = tools(&places);
        let start = tools
            .into_iter()
            .find(|tool| tool["function"]["name"] == START_TASK);
        start.unwrap()["function"].take()
    };
    // With none known nothing is said of what is on one, and there is nothing to choose from.
    assert_eq!(start(&[])["parameters"]["required"], json!(["task"]));
    let none = start(&[]);
    assert!(none["parameters"]["properties"]["on"]["enum"].is_null());
    assert!(
        !none["description"]
            .as_str()
            .unwrap()
            .contains("their computer")
    );
    for (places, begins) in [
        (
            &["office"][..],
            "\"office\", their computer, for what is on it or",
        ),
        (
            &[
                "office",
                "computer 2",
                "claude on office",
                "codex on office",
            ][..],
            "\"office\", \"computer 2\", their computers, for what is on one of them or",
        ),
    ] {
        let start = start(places);
        let on = &start["parameters"]["properties"]["on"];
        let several = places.len() > 1;
        let beside: &[&str] = match several {
            true => &[ANOTHER, ONE_OF_THEM, NOT_SAID],
            false => &[ANOTHER, NOT_SAID],
        };
        assert_eq!(on["enum"], json!([&["robot"][..], places, beside].concat()));
        // Each word the model may choose is told, and no other.
        let told = on["description"].as_str().unwrap();
        assert!(
            beside
                .iter()
                .all(|word| told.contains(&format!("{word}: ")))
        );
        assert_eq!(told.contains(ONE_OF_THEM), several);
        assert!(
            on["description"].as_str().unwrap().starts_with(begins),
            "{on}"
        );
        assert_eq!(start["parameters"]["required"], json!(["task", "on"]));
        assert!(
            start["description"]
                .as_str()
                .unwrap()
                .contains("on their computer")
        );
        // Each is taken as it stands.
        for place in places {
            assert_eq!(pai_msgs::place_named(place).as_deref(), Some(*place));
        }
    }
}

/// A computer may be called anything. Named like one of the choices, it is that computer, and the choice isn't there.
#[cfg(test)]
#[test]
fn a_computer_named_like_a_choice_is_that_computer() {
    let named = |name: &str| vec!["Studio".to_owned(), name.to_owned()];
    for name in ["not said", "Not Said", "another", "One of them"] {
        let (word, places) = (name.to_lowercase(), named(name));
        let on = on(&places);
        let all = on["enum"].as_array().unwrap();
        let like = all
            .iter()
            .filter(|one| one.as_str().unwrap().to_lowercase() == word);
        assert_eq!(like.count(), 1, "{on}");
        assert_eq!(
            (choice_of(name, &places), choice_of(&word, &places)),
            (None, None)
        );
        let told = on["description"].as_str().unwrap();
        assert!(!told.contains(&format!("\"{word}\" when")), "{told}");
        assert_eq!(choices(&places).len(), 2);
    }
    let start = tools(&named("not said"));
    let start = (start.iter()).find(|tool| tool["function"]["name"] == START_TASK);
    assert_eq!(
        start.unwrap()["function"]["parameters"]["required"],
        json!(["task"])
    );
}

#[cfg(test)]
#[test]
fn a_choice_of_agents_is_not_a_choice_of_computers() {
    let description = |names: &[&str]| {
        let places: Vec<_> = names.iter().map(|name| name.to_string()).collect();
        let parameter = on(&places);
        parameter["description"].as_str().unwrap().to_owned()
    };
    let one = description(&["Studio"]);
    assert_eq!(
        one,
        description(&["Studio", "claude on Studio", "codex on Studio"])
    );
    assert!(!one.contains("its own files"));
    // A whole name, or what only it has, is that computer; a part no name has (an unpaired "Mira's MacBook Air"
    // beside the one MK1) is another. Leo's two MacBook Pros, and "Studio" beside "Studio 2", as computers.rs names them.
    for names in [
        &["2Apple-MK1-A3s-MacBook-Pro.local"][..],
        &[
            "2apple-mvv-k2-maxs-macbook-pro-l",
            "2Apple-MK1-A3s-MacBook-Pro.local",
        ],
        &["Studio", "Studio 2"],
        &["Studio", "Mira's MacBook Air"],
    ] {
        let told = description(names);
        assert!(names.iter().all(|name| told.contains(name)), "{told}");
        assert!(
            told.contains("a whole name is that one; one called by what only it has (its owner, or a model or number in its name) is that one;"),
            "{told}"
        );
        assert!(
            told.contains(
                "another: one they name with a part no name here has (another owner or model);"
            ),
            "{told}"
        );
        assert_eq!(told.contains("ask which one if unclear"), names.len() > 1);
    }
    for names in [
        ["Studio", "Mira's MacBook Air"],
        ["Mira's MacBook Air", "Studio"],
    ] {
        let told = description(&names);
        assert!(told.contains("its own files") && told.contains("name the one you use"));
        assert!(names.iter().all(|name| told.contains(name)));
    }
}

#[cfg(test)]
#[test]
fn work_given_to_do_is_the_agents_not_a_look_up() {
    // The test lamp's row of 29 Dec (#13102): all three jobs it was given went to web_search, none to the
    // agent, as nothing said where a look-up ends and work begins. The agent's function says it now.
    for places in [&[][..], &["Studio".to_owned()][..]] {
        let tools = tools(places);
        let start = tools
            .iter()
            .find(|tool| tool["function"]["name"] == START_TASK);
        let told = start.unwrap()["function"]["description"].as_str().unwrap();
        assert!(
            told.contains("A subject they want researched or looked into for them, or something found out and written up, is work for this and not for web_search, even when the web or you could answer part of it now; web_search is for a question answered now in a sentence or two, and a fact of how things stand now (weather, news, a score, opening hours, a price) stays web_search however it is asked."),
            "{told}"
        );
    }
}

/// The task functions the model is offered, with the voice's names and wire. `places` are those of the
/// person's computers that work can go to ([`on`]).
pub fn tools(places: &[String]) -> Vec<Value> {
    let (there, kept_up) = match places {
        [] => (
            "",
            "something written down again and again over a span they set",
        ),
        _ => (
            "finding a file or opening a page on their computer, ",
            "something written down or done on their computer again and again over a span they set",
        ),
    };
    // Only here, where the agent can take the work: web_search is offered without it too (begun.rs).
    let search = crate::search::NAME;
    vec![
        function(
            MAKE_SKILL,
            "Have your agent write a new skill, when they ask for one or accept your offer.",
            json!({"type":"object","properties":{"wish":{"type":"string","description": "all they asked"}},"required":["wish"],"additionalProperties":false}),
        ),
        function(
            REMOVE_SKILL,
            "Delete a skill made for them, only when asked to; off is turn_skills.",
            json!({"type":"object","properties":{"skill":{"type":"string","description": "its exact ID"}},"required":["skill"],"additionalProperties":false}),
        ),
        function(
            START_TASK,
            &format!(
                "Start long work the person asks for ({there}writing or changing code, research, making a file or an app, or {kept_up}): the lamp's agent does it, and they are told when it is done. A subject they want researched or looked into for them, or something found out and written up, is work for this and not for {search}, even when the web or you could answer part of it now; {search} is for a question answered now in a sentence or two, and a fact of how things stand now (weather, news, a score, opening hours, a price) stays {search} however it is asked. You yourself have none of their files or programs. Unsure: ask first. Say what its answer says. Asked to look into standing desks and write up which one suits them, you call this with all they asked, and once it has begun: \"Okay, my agent's on it. I'll tell you when it's done.\""
            ),
            json!({"type": "object", "properties": {
            "task": {"type": "string", "description": "the work, whole, in their words"},
            "on": on(places),
            "tell": {"type": "boolean", "description": "true when they said they want to hear of the result; they do either way"}},
            // It is left out only where nothing else says that nothing was said of it.
            "required": match choice_of(NOT_SAID, places).filter(|_| !places.is_empty()) {
                Some(_) => &["task", "on"][..],
                None => &["task"],
            }}),
        ),
        function(
            STOP_TASK,
            "Stop an agent's work, when asked, also when unsure any is going. Tell them what it answers, no more.",
            json!({"type": "object", "properties": {"task": {"type": "integer",
                "description": "its number, once you know which"},
                "queued":{"type":"string","description": "the ID of work that waits"}}}),
        ),
    ]
}

/// A skill the lamp's agent does by its page (contract 0.200), as `skills/brief` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paged {
    pub skill: String,
    pub does: String,
    /// It needs the camera and has no yes for it (contract 0.206).
    pub camera_waits: bool,
    /// Part of the robot itself, which nobody turns off (`turned` absent): never one made, bought
    /// or pushed, whatever name it shares (0.339, a care turn's own door).
    pub built_in: bool,
}

/// The skills of a `skills/brief` answer with `all` that are started as work.
pub fn paged(reply: &Value) -> Vec<Paged> {
    let listed: Vec<pai_msgs::SkillListed> =
        serde_json::from_value(reply["skills"].clone()).unwrap_or_default();
    // Older briefs omit "turned". With the shared switch (0.296) an
    // off page remains available to turn back on, never to start.
    listed
        .into_iter()
        .zip(reply["skills"].as_array().into_iter().flatten())
        .filter_map(|(listed, row)| {
            (listed.page && (row["turned"].is_null() || row["turned"] == "on")).then_some(listed)
        })
        .map(|listed| Paged {
            built_in: listed.turned.is_none(),
            skill: listed.skill,
            does: listed.does,
            camera_waits: listed.camera_waits,
        })
        .collect()
}

/// Only a talk with a startable skill can choose between doing the work
/// later and reminding the person. Keep the schedule's own wording.
pub(crate) fn offer_skills(tools: &mut Vec<Value>, pages: &[Paged]) {
    let Some(start) = skill_tool(pages) else {
        return;
    };
    if pages.iter().any(|page| !page.camera_waits) {
        for tool in tools.iter_mut() {
            let function = &mut tool["function"];
            if matches!(
                function["name"].as_str(),
                Some("set_reminder" | "repeat_reminder")
            ) && let Some(Value::String(description)) = function.get_mut("description")
            {
                description.push_str(" What a skill does is start_skill.");
            }
        }
    }
    tools.push(start);
}

/// Of a skill nobody has said yes to the camera for, as the model is told it.
pub(crate) const CAMERA_WAITS: &str = "it can't start yet: it looks with your camera, and your owner hasn't said yes to \
     that for this skill. They can in your app, under Skills.";

/// What is told besides of a move that `pai-act` doesn't know, when its name is a function's or a skill's in `tools`:
/// after `act("act-it-out")` and a bare "unknown_act" it started 1 time of 15, told this 15 of 15 (our Qwen, 28 Dec).
pub(crate) fn is_no_move(name: &str, tools: &[Value]) -> Option<String> {
    let same = |known: &str| known.replace('_', "-") == name.trim().replace('_', "-");
    tools.iter().find_map(|tool| {
        let function = &tool["function"];
        let own = function["name"].as_str()?;
        if same(own) {
            return Some(format!("That is no move but the function {own}."));
        }
        let skills = function["parameters"]["properties"]["skill"]["enum"]
            .as_array()
            .filter(|_| own == START_SKILL)?;
        let skill = (skills.iter().filter_map(Value::as_str)).find(|skill| same(skill))?;
        Some(format!(
            "That is no move but the skill {skill}: {START_SKILL} starts it."
        ))
    })
}

/// [`START_SKILL`], over the skills there are; none with none.
pub fn skill_tool(pages: &[Paged]) -> Option<Value> {
    let names: Vec<&str> = pages.iter().map(|page| page.skill.as_str()).collect();
    let lines: Vec<String> = (pages.iter())
        .map(|page| {
            let waits = if page.camera_waits {
                format!(" {}", CAMERA_WAITS.replacen("it can't", "It can't", 1))
            } else {
                String::new()
            };
            format!("- {}: {}{waits}", page.skill, page.does)
        })
        .collect();
    (!pages.is_empty()).then(|| {
        function(
            START_SKILL,
            &format!(
                "Start a skill, when they ask for what it does. Say what its answer says.\n{}",
                lines.join("\n")
            ),
            json!({"type": "object", "properties": {
                "skill": {"type": "string", "enum": names},
                "when": {"type":"object", "description": "only to begin later. A time within what they want found (a train at nine) belongs to task",
                    "properties":{
                        "kind":{"type":"string","enum":["after","at","daily","weekdays","weekly"]},
                        "seconds":{"type":"integer","description":"for after"},
                        "time":{"type":"string","description":"HH:MM"},
                        "day":{"type":"string","description":"for at: as in set_reminder"},
                        "weekday":{"type":"string","description":"for weekly: monday"}
                    }, "required":["kind"], "additionalProperties":false},
                "task": {"type": "string",
                    "description": "what they asked, whole, in their words"}},
                "required": ["skill", "task"]}),
        )
    })
}

#[test]
fn scheduled_skill_explains_start_time_only_when_there_is_work_to_offer() {
    let initial = || {
        pai_schedule::tools::catalog()
            .iter()
            .map(|tool| json!({"type":"function","function":tool}))
            .collect::<Vec<_>>()
    };
    let page = |camera_waits| Paged {
        skill: "trains".into(),
        does: "Find a train.".into(),
        camera_waits,
        built_in: false,
    };
    let mut none = initial();
    offer_skills(&mut none, &[]);
    assert_eq!(none, initial());
    for waits in [true, false] {
        let mut tools = initial();
        let before = tools.clone();
        offer_skills(&mut tools, &[page(waits)]);
        let start = tools.pop().unwrap();
        assert_eq!(start["function"]["name"], START_SKILL);
        let when = &start["function"]["parameters"]["properties"]["when"];
        assert!(
            when["description"]
                .as_str()
                .unwrap()
                .contains("a train at nine")
        );
        let mut changed = Vec::new();
        for (tool, old) in tools.iter().zip(&before) {
            if tool != old {
                let desc = tool["function"]["description"].as_str().unwrap();
                assert!(desc.starts_with(old["function"]["description"].as_str().unwrap()));
                assert!(desc.ends_with("What a skill does is start_skill."));
                changed.push(tool["function"]["name"].as_str().unwrap());
            }
        }
        if waits {
            assert!(changed.is_empty());
        } else {
            changed.sort_unstable();
            assert_eq!(changed, ["repeat_reminder", "set_reminder"]);
        }
    }
}

#[cfg(test)]
#[test]
fn a_skill_whose_camera_waits_for_a_yes_is_told_so() {
    let page = |skill: &str, waits: bool| json!({"skill": skill, "does": "Looks for a thing.", "page": true, "camera_waits": waits});
    let tool = skill_tool(&paged(
        &json!({"skills": [page("find", true), page("seek", false)]}),
    ));
    let told = tool.unwrap().to_string();
    assert!(
        told.contains("- find: Looks for a thing. It can't start yet"),
        "{told}"
    );
    assert!(told.contains("- seek: Looks for a thing.\""), "{told}");
}

/// Every function about work, offered now or not: no app's tool may have one of their names.
pub fn every_tool() -> Vec<Value> {
    let any = Paged {
        skill: String::new(),
        does: String::new(),
        camera_waits: false,
        built_in: false,
    };
    (tools(&[]).into_iter())
        .chain(skill_tool(&[any]))
        .chain([crate::sign_in::tool()])
        .collect()
}

/// A skill for later. Keep the person's line with it and let the schedule owner
/// resolve the time. If it refuses, never fall through to an immediate start.
pub fn schedule_skill(
    actors: &dyn crate::acts::Actors,
    ask: &TaskAsk,
    skill: &str,
    task: &str,
    when: Value,
) -> Result<Value, String> {
    let cause = ask
        .cause
        .as_deref()
        .filter(|id| pai_msgs::is_id(id))
        .ok_or_else(|| "no_line".to_owned())?;
    let call = |step, body: Value| {
        let reply = actors.ask(
            crate::acts::SCHEDULE_CALL,
            &format!("{}-{step}", ask.id),
            &body,
        )?;
        if reply["ok"] == true {
            Ok(reply)
        } else {
            Err(reply["error"].as_str().unwrap_or("refused").to_owned())
        }
    };
    let status = call("status", json!({"op":"status"}))?;
    let reply = call(
        "set",
        json!({"op":"set_skill", "skill":skill, "text":task,
        "cause":cause, "person":ask.person, "when":when,
        "guard":{"request_id":ask.id,"store_id":status["store_id"],"revision":status["revision"]}}),
    )?;
    Ok(
        json!({"ok":true,"state":"scheduled","id":reply["id"],"local":reply["local"],
        "now":"Tell them when your agent will do it. It has not started yet."}),
    )
}

/// Only the work and its destination belong in the comparison, never the worker's reply.
pub(crate) fn job(task: &str, on: Option<&str>) -> Value {
    let mut job = json!({"task": task});
    if let Some(on) = on {
        job["on"] = Value::from(on);
    }
    job
}

/// The work that is going as more is asked for.
pub(crate) struct Going {
    /// What each of it is, in the words it was asked in. For the question whether it is the same, and not for the talk.
    pub work: Vec<Value>,
    /// How each stands, as the talk may say it.
    pub told: Vec<String>,
    /// Why nothing is started where it is the same.
    pub why: &'static str,
}

/// One ask about work: its id, its cause (the line it answers, or the lamp's own act it goes
/// with), and today's claim: at a person's priority, they asked for it.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskAsk {
    pub handover: pai_msgs::TaskHandover,
    pub id: String,
    pub cause: Option<String>,
    /// When that line ended, where it is known.
    pub line_us: Option<u64>,
    /// Memory's id of who asks ([`crate::person_of`]).
    pub person: Option<String>,
    /// Where they said this work goes ([`pai_msgs::place_named`]); None when they named no place.
    pub on: Option<String>,
    /// They asked to be told as it ends.
    pub tell: bool,
    pub claim: Claim,
}

/// A job and the optional context sent with it have separate permissions.
#[derive(Default)]
pub(super) enum WorkPrivacy {
    #[default]
    Usual,
    JobOnly,
}

impl WorkPrivacy {
    pub(super) fn observe(&mut self, calls: &[crate::model::Call]) {
        use crate::acts::{BETWEEN_US, FORGET, FORGET_ME};
        if calls
            .iter()
            .any(|c| c.args[BETWEEN_US] == true || matches!(c.name.as_str(), FORGET | FORGET_ME))
        {
            *self = Self::JobOnly;
        }
    }
}

/// A round names the wishes it was shown, even when a change follows the
/// job. A later round can have new numbers. Keep confirmed changes by the
/// identity memory uses to take back that wish, including its owner.
#[derive(Default)]
pub(super) struct WishChanges {
    pending: Vec<u64>,
    changed: Vec<pai_msgs::memory_asked::TakeBack>,
}

impl WishChanges {
    fn number(call: &crate::model::Call) -> Option<u64> {
        if crate::acts::is_a_wish(&call.name) {
            call.args["number"].as_u64()
        } else if call.name == crate::remembered::CORRECT {
            call.args[crate::acts::CHANGES_WISH].as_u64()
        } else {
            None
        }
    }

    pub(super) fn observe(&mut self, calls: &[crate::model::Call]) {
        self.pending.clear();
        self.pending.extend(calls.iter().filter_map(Self::number));
    }

    pub(super) fn confirmed(
        &mut self,
        call: &crate::model::Call,
        result: &Value,
        wishes: &[crate::remembered::Wish],
    ) {
        // An unchanged wish, or one kept separately, has no previous text.
        if result["ok"] == true
            && result[crate::acts::WAS].is_string()
            && let Some(wish) = Self::number(call).and_then(|n| numbered(wishes, n))
        {
            self.changed.push(wish.back.clone());
        }
    }

    fn affects(&self, number: u64, wish: &crate::remembered::Wish) -> bool {
        self.pending.contains(&number) || self.changed.contains(&wish.back)
    }
}

fn numbered(wishes: &[crate::remembered::Wish], number: u64) -> Option<&crate::remembered::Wish> {
    wishes.get(usize::try_from(number.checked_sub(1)?).ok()?)
}

#[test]
fn handover_a_new_list_can_reuse_the_number_of_a_withdrawn_wish() {
    use crate::remembered::Wish;
    use pai_msgs::memory_asked::TakeBack;

    let wish = |id, text: &str| Wish {
        back: TakeBack::of(None, id),
        text: text.into(),
        secret: false,
        no_start: false,
        once: false,
        until_unix_ms: None,
    };
    let print = wish(7, "Large print.");
    let binding = wish(9, "Hardcovers.");
    let mut changes = WishChanges::default();
    let drop_print = crate::model::Call {
        id: "a".into(),
        name: crate::acts::NOT_ANY_MORE.into(),
        args: json!({"number":1}),
    };
    changes.observe(std::slice::from_ref(&drop_print));
    changes.confirmed(
        &drop_print,
        &json!({"ok":true,"was":"Large print."}),
        &[print.clone(), binding.clone()],
    );
    changes.observe(&[]);
    let refreshed = [binding, wish(10, "Short answers.")];
    assert!(!changes.affects(1, numbered(&refreshed, 1).unwrap()));
    assert!(changes.affects(2, &print));
    let other = Wish {
        back: TakeBack::of(Some("p-0000000000000001"), 7),
        ..print
    };
    assert!(!changes.affects(1, &other));
}

/// The listener and slot belong to this choice. Dropping the choice closes
/// the stream and releases the slot together, even if the model never replies.
async fn needed(mind: &crate::Mind, request: &str, job: &str, fact: String) -> Option<bool> {
    let model = mind.thinks_first.get()?;
    let _slot = mind.job_question.lock().await;
    let text = format!(
        include_str!("job-selection.md"),
        request = json!(request),
        job = json!(job),
        fact = fact
    );
    let pieces = model.ask(
        crate::model::Ask {
            messages: vec![json!({"role":"user","content":text.trim_end()})],
            ..crate::model::Ask::default()
        }
        .of("whether a fact goes with a job", crate::model::A_WORD),
    );
    choice(pieces).await
}

async fn choice(mut pieces: tokio::sync::mpsc::Receiver<crate::model::Piece>) -> Option<bool> {
    use crate::model::Piece;
    let mut text = String::new();
    loop {
        match pieces.recv().await? {
            Piece::Text(more) => text.push_str(&more),
            Piece::Done => {
                return match text.trim().to_ascii_lowercase().as_str() {
                    "yes" => Some(true),
                    "no" => Some(false),
                    _ => None,
                };
            }
            _ => return None,
        }
    }
}

/// Whether what came of a call is a job being prepared: the lamp has taken it, and hands it over by itself. Its start, or why
/// there is none, is told as any job's is. Told at once, "it hasn't been sent yet" stood behind "I'll have that written".
pub(crate) fn is_preparing(name: &str, result: &Value) -> bool {
    name == START_TASK && result["state"] == "preparing"
}

/// Jobs that need context are visible to the next turn before the first
/// question goes out. Never expose the source line or unselected facts here.
#[derive(Default)]
pub(super) struct Reservations {
    preparing: Vec<Preparing>,
    refused: Vec<(TasksRequest, String)>,
}

pub(super) enum Reservation {
    Queued(String),
    Existing(String),
    Direct,
    Busy,
}

struct Preparing {
    request: TasksRequest,
    // Taken under the reservation lock by the stop or the handover, never both.
    cancel: Option<tokio::sync::oneshot::Sender<()>>,
}

impl TaskAsk {
    pub(super) fn request(&self, skill: Option<&str>, task: &str) -> TasksRequest {
        TasksRequest {
            handover: self.handover.clone(),
            id: self.id.clone(),
            at_us: crate::clock::now_us().max(1),
            from: ActFrom::Talk,
            skill: skill.map(str::to_owned),
            on: self.on.clone(),
            words: task.to_owned(),
            cause: self.cause.clone(),
            line_us: self.line_us,
            person: self.person.clone(),
            tell: self.tell,
        }
    }
}

struct Context {
    words: String,
    before: Vec<pai_msgs::TaskExchange>,
    wishes: Vec<crate::remembered::Wish>,
    let_off: Option<crate::let_off::Asking>,
    forgot: u64,
}

/// Choices belong to the queued job. Check expiry again when the last
/// question is answered, since earlier wishes may have expired meanwhile.
#[derive(Default)]
struct Selected {
    before: Option<pai_msgs::TaskExchange>,
    wishes: Vec<crate::remembered::Wish>,
}

fn live(wish: &crate::remembered::Wish) -> bool {
    wish.until_unix_ms
        .is_none_or(|end| crate::clock::wall_ms().is_some_and(|now| now < end))
}

impl Selected {
    fn finish(self) -> pai_msgs::TaskHandover {
        let mut wishes = Vec::new();
        for wish in self.wishes {
            if live(&wish) && !wishes.contains(&wish.text) {
                wishes.push(wish.text);
            }
        }
        pai_msgs::TaskHandover {
            before: self.before,
            wishes,
            ..Default::default()
        }
    }
}

impl Context {
    async fn select(&self, mind: &crate::Mind, task: &str) -> Option<Selected> {
        let mut selected = Selected::default();
        let ask = |fact| needed(mind, &self.words, task, fact);
        if mind.senses.forgot_us() != self.forgot {
            return None;
        }
        // The wire has room for one exchange. An aside need not hide the
        // condition just before it, and a closer match ends the search.
        for pair in &self.before {
            if mind.senses.forgot_us() != self.forgot {
                return None;
            }
            if ask(format!(
                "They said: {} The lamp said: {}",
                json!(pair.they),
                json!(pair.you)
            ))
            .await?
            {
                selected.before = Some(pair.clone());
                break;
            }
        }
        let standing = match &self.let_off {
            Some(question) if !self.wishes.is_empty() => Some(question.standing().await?),
            _ => None,
        };
        for wish in &self.wishes {
            if standing
                .as_ref()
                .is_some_and(|list| !list.contains(&wish.back))
            {
                continue;
            }
            if mind.senses.forgot_us() != self.forgot {
                return None;
            }
            if live(wish)
                && ask(format!("A wish of theirs that holds: {}", json!(wish.text))).await?
            {
                selected.wishes.push(wish.clone());
            }
        }
        if mind.senses.forgot_us() != self.forgot {
            return None;
        }
        Some(selected)
    }
}

/// After an uncertain handoff the worker may be running. Only its
/// owner can say whether a stop took effect.
pub(super) fn stoppable(status: pai_msgs::WorkStatus) -> bool {
    matches!(
        status,
        pai_msgs::WorkStatus::Started | pai_msgs::WorkStatus::Unsure
    )
}

impl crate::Mind {
    pub(super) fn preparing(&self) -> Vec<TasksRequest> {
        self.jobs
            .lock()
            .map(|jobs| {
                jobs.preparing
                    .iter()
                    .map(|job| job.request.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The jobs still queued here, beside the work `told` of. A start waits for the first word of its job, and that word may
    /// be known already: then it is that work, with its number and how it stands.
    pub(super) fn queued_beside(&self, told: &[pai_msgs::TaskWork]) -> Vec<TasksRequest> {
        let mut here = self.preparing();
        here.retain(|job| !told.iter().any(|one| one.ask.as_ref() == Some(&job.id)));
        here
    }

    /// The work as it is known now. Each reader of what `pai-tasks` tells may be ahead of the others, and what ended for one
    /// of them is over.
    pub(super) fn work_now(&self, tasks: &dyn Tasks) -> Vec<pai_msgs::TaskWork> {
        let world = self.senses.world();
        let mut all = (world.as_ref())
            .and_then(|world| self.current_work(world).or_else(|| crate::work::of(world)))
            .unwrap_or_default();
        let report = tasks.progress();
        for one in report.iter().flat_map(|report| &report.tasks) {
            match (all.iter_mut()).find(|known| known.id == one.id && known.ask == one.ask) {
                Some(known) if one.status != pai_msgs::WorkStatus::Started => *known = one.clone(),
                Some(_) => {}
                None => all.push(one.clone()),
            }
        }
        all
    }

    /// Only a stop of this job can withdraw its reservation. The talk can
    /// name it alongside a numbered job, or stop the sole job as usual.
    pub(super) fn stop_preparing(
        &self,
        line: &crate::Line,
        ask: &TaskAsk,
        call: &crate::model::Call,
        number: Option<u64>,
        tasks: &dyn Tasks,
        works: &[pai_msgs::TaskWork],
    ) -> Option<Value> {
        let queued = call.args.get("queued");
        let missing = || json!({"ok":false,"why":"no_such_work"});
        if number.is_some() {
            return queued.map(|_| missing());
        }
        let mut here = self.queued_beside(works);
        // A job can have left this queue and still be waiting for its
        // number. Its original id continues to name it in either place.
        let mut sent = tasks.unanswered();
        sent.retain(|one| {
            !here.iter().any(|job| job.id == one.id)
                && !works.iter().any(|work| work.ask.as_ref() == Some(&one.id))
        });
        here.extend(sent);
        if let Some(id) = queued {
            here.retain(|one| *id == one.id);
        }
        let Some(request) = here.first().cloned() else {
            return queued.map(|_| missing());
        };
        if queued.is_none() {
            let theirs = |by: &Option<String>| by.is_some() && *by == ask.person;
            let going = (works.iter())
                // An old, unresolved request is addressable by id but is
                // no evidence that another job is running beside this one.
                .filter(|one| one.status == pai_msgs::WorkStatus::Started)
                .map(|one| {
                    let work = one.goal.as_deref().unwrap_or_default();
                    one_going(("task", one.id.into()), theirs(&one.person), work)
                });
            let sent = here.iter().map(|one| {
                one_going(
                    ("queued", one.id.clone().into()),
                    theirs(&one.person),
                    &one.words,
                )
            });
            let going: Vec<Value> = going.chain(sent).collect();
            if going.len() > 1 {
                return Some(json!({"ok":false,"why":"which","going":going}));
            }
        }
        let Ok(mut jobs) = self.jobs.lock() else {
            return Some(json!({"ok":false,"why":"busy"}));
        };
        // As for running work, anyone can stop it. Only the known
        // requester gets its words back.
        if line.is_note() {
            return Some(json!({"ok":false,"why":"missing_request"}));
        }
        let Some(at) = jobs
            .preparing
            .iter()
            .position(|one| one.request.id == request.id)
        else {
            return Some(json!({"ok":false,"why":"already_handing_over","queued":request.id}));
        };
        let Some(cancel) = jobs.preparing[at].cancel.take() else {
            return Some(json!({"ok":false,"why":"already_handing_over","queued":request.id}));
        };
        jobs.preparing.remove(at);
        let _ = cancel.send(());
        let mut result = json!({"ok":true,"stop":"not_started","begun":false,"state":"cancelled","asked_by":"somebody"});
        if request.person.is_some() && request.person == ask.person {
            result["asked_by"] = "them".into();
            result["work"] = json!(request.words);
        }
        Some(result)
    }

    pub(super) fn early_refusals(&self, forgot: u64) -> Vec<(TasksRequest, String)> {
        self.jobs
            .lock()
            .map(|mut jobs| {
                jobs.refused
                    .drain(..)
                    .filter(|(r, _)| r.at_us > forgot)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn context(&self, line: &crate::Line, answer: &crate::Answer) -> Option<Context> {
        self.thinks_first.get()?;
        if line.care
            || answer.forgot
            || answer.telling.withheld().is_some()
            || answer.context_forgot_us != self.senses.forgot_us()
            || !matches!(answer.work_privacy, WorkPrivacy::Usual)
        {
            return None;
        }
        let person = self.still_known(answer);
        let wishes: Vec<_> = answer
            .wishes
            .iter()
            .enumerate()
            .filter(|(at, wish)| {
                !wish.secret
                    && !wish.once
                    && !answer.wish_changes.affects((*at + 1) as u64, wish)
                    && (wish.back.person.is_none() || wish.back.person == person)
                    && wish
                        .until_unix_ms
                        .is_none_or(|end| crate::clock::wall_ms().is_some_and(|now| now < end))
            })
            .map(|(_, wish)| wish.clone())
            .collect();
        if wishes.is_empty() && answer.before.is_empty() {
            return None;
        }
        Some(Context {
            words: line.said().theirs().words(),
            before: answer.before.clone(),
            wishes,
            let_off: answer
                .let_off
                .as_ref()
                .map(|(question, _)| question.clone()),
            forgot: answer.context_forgot_us,
        })
    }

    /// The reservation lasts through start(), so there is no gap between
    /// local preparation and the service's own pending or accepted work.
    pub(super) fn reserve_job(
        &self,
        line: Option<&crate::Line>,
        answer: &crate::Answer,
        ask: &TaskAsk,
        skill: Option<&str>,
        task: &str,
    ) -> Reservation {
        let context = line.and_then(|line| self.context(line, answer));
        let request = ask.request(skill, task);
        let (cancel, withdrawn) = tokio::sync::oneshot::channel();
        let (mind, tasks, context) = {
            let Ok(mut jobs) = self.jobs.lock() else {
                return Reservation::Busy;
            };
            // A look back can repeat the call with a new action number.
            // Check even a bare call and one marked as alongside other work.
            for job in &jobs.preparing {
                let p = &job.request;
                let same_action = p.cause.is_some()
                    && p.cause == request.cause
                    && p.person == request.person
                    && p.skill == request.skill
                    && p.on == request.on
                    && p.words == request.words;
                if p.id == request.id || same_action {
                    return Reservation::Existing(p.id.clone());
                }
            }
            let (Some(mind), Some(tasks), Some(context)) =
                (self.me.upgrade(), self.tasks.clone(), context)
            else {
                return Reservation::Direct;
            };
            jobs.preparing.push(Preparing {
                request: request.clone(),
                cancel: Some(cancel),
            });
            (mind, tasks, context)
        };
        let mut launch = ask.clone();
        tokio::spawn(async move {
            // A follow-up can ask about this job while it is still choosing.
            // Only a retraction or forget ends its outstanding question early.
            let forgot = mind.senses.on_forget().map(|n| n.notified_owned());
            let selected = tokio::select! {
                biased;
                _ = withdrawn => return,
                () = async { if let Some(signal) = forgot { signal.await } else { std::future::pending().await } } => None,
                facts = tokio::time::timeout(crate::let_off::WITHIN, context.select(&mind, &request.words)) => facts.ok().flatten(),
            };
            if let Some(selected) = selected {
                launch.handover = selected.finish();
            }
            let skill = request.skill.clone();
            let words = request.words.clone();
            let sender = mind.clone();
            let result = crate::blocking(move || {
                sender.senses.take_in();
                if sender.senses.forgot_us() != context.forgot {
                    // One thing forgotten: the person was promised an attempt,
                    // so report that it never began, without the old words.
                    // A full forget leaves no receipt at all.
                    if sender.senses.forgot_all_us() <= context.forgot {
                        let mut bare = launch.request(None, "");
                        bare.handover = Default::default();
                        bare.on = None;
                        bare.person = None;
                        bare.cause = None;
                        bare.line_us = None;
                        if let Ok(mut jobs) = sender.jobs.lock() {
                            jobs.refused.push((bare, "forgotten_before_start".into()));
                        }
                    }
                    return Ok(None);
                }
                // Claim the request at publication. A withdrawal while the
                // transport is getting ready still keeps it off the bus.
                let publish = || {
                    let Ok(mut jobs) = sender.jobs.lock() else {
                        return false;
                    };
                    let Some(job) = jobs
                        .preparing
                        .iter_mut()
                        .find(|job| job.request.id == launch.id)
                    else {
                        return false;
                    };
                    job.cancel = None;
                    true
                };
                tasks
                    .start_if(&launch, skill.as_deref(), &words, &publish)
                    .map(Some)
            })
            .await;
            if let Ok(mut jobs) = mind.jobs.lock()
                && let Some(at) = jobs
                    .preparing
                    .iter()
                    .position(|job| job.request.id == request.id)
            {
                jobs.preparing.remove(at);
                match result {
                    Err(why) => jobs.refused.push((request, why)),
                    Ok(Some(Start::Reported(Report {
                        why: Some(why),
                        owed: Some(false),
                        ..
                    }))) => jobs.refused.push((request, why)),
                    _ => {}
                }
            }
        });
        Reservation::Queued(ask.id.clone())
    }
}

/// Why no work was stopped, or isn't known to have been.
#[derive(Debug, Clone, PartialEq)]
pub struct NotStopped {
    pub why: String,
    /// The work going, `[{task, work}]`, when the person has to say which.
    pub going: Option<Value>,
}

/// What asking for work came to, when it wasn't refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// It began, there, as `status` names the place.
    Begun(Option<String>),
    /// Sent, with no confirmation of a start.
    Asked,
    /// The service has recorded the request, but no start is confirmed.
    Taken { asked_us: u64, taken_us: u64 },
    /// The report or end reached the talk before the first reply.
    Reported(Report),
    /// A question on this job has to be answered before the next can begin.
    Blocked(u64),
}

/// Where long work goes: the parts on the bus, or a test's list. Blocking: the mind calls it
/// off its answer's task. Each answer is Ok, or a short refusal code.
pub trait Tasks: Send + Sync + 'static {
    /// The work, in the person's words (private: only on the ask), started under the ask's id: a
    /// `skill`, or with none any other.
    fn start(&self, ask: &TaskAsk, skill: Option<&str>, task: &str) -> Result<Start, String>;
    /// A queued job can be withdrawn right up to the sender's handoff.
    fn start_if(
        &self,
        ask: &TaskAsk,
        skill: Option<&str>,
        task: &str,
        publish: &dyn Fn() -> bool,
    ) -> Result<Start, String> {
        if !publish() {
            return Err("withdrawn".into());
        }
        self.start(ask, skill, task)
    }
    /// A queued request has crossed to the worker. Only its own number will do.
    fn stop_published(&self, _ask: &TaskAsk, _id: &str) -> Result<(u64, Value), NotStopped> {
        Err(NotStopped {
            why: "no_such_work".into(),
            going: None,
        })
    }
    /// The last report from the reader that answers starts.
    fn progress(&self) -> Option<Arc<pai_msgs::TasksProgress>> {
        None
    }

    /// The asks that came to [`Start::Asked`] and of which `pai-tasks` has said nothing yet.
    fn unanswered(&self) -> Vec<TasksRequest> {
        Vec::new()
    }
    /// Those of them it has refused since, each once and with why. One that was lost is asked again
    /// under its number, and one from before `forgot_us` is let go.
    fn refused_since(&self, _forgot_us: u64) -> Vec<(TasksRequest, String)> {
        Vec::new()
    }
    fn change_skill(&self, _ask: &TaskAsk, _what: &str, _work: &str) -> Result<Value, String> {
        Err("unavailable".to_owned())
    }
    /// Work under way stopped: the one numbered `task`, or the only one going. What came of it, or a
    /// short code, with the work going when the person has to say which.
    fn stop(&self, ask: &TaskAsk, task: Option<u64>) -> Result<Value, NotStopped>;
    /// The person's computer signed in ([`ActRequest::SIGN_IN`]): what `pai-tasks` says of it now, the
    /// code or the account with it, or a short code.
    fn sign_in(&self, ask: &TaskAsk, what: Value) -> Result<Value, String>;
    /// What they said, `words`, to a question: `{task, word, yes}` ([`ActRequest::ANSWER`]).
    fn answer(&self, ask: &TaskAsk, to: Value, words: &str) -> Result<(), String>;
}

/// The most bytes of a code the decision and the model are given, as a decision's setting holds.
pub const MOST_CODE: usize = 32;

/// A refusal's code as the decision and the model are told it: kept when it is a short code
/// (`pai_msgs::is_code`, at most [`MOST_CODE`] bytes), else `refused`, so no free text a server
/// wrote reaches the decision.
pub fn short_code(code: &str) -> String {
    if code.len() <= MOST_CODE && pai_msgs::is_code(code) {
        code.to_owned()
    } else {
        "refused".to_owned()
    }
}

/// `asked`, of which `pai-tasks` has said nothing yet, in words: its own only to whoever asked (`to`).
pub fn not_known_yet(asked: &TasksRequest, to: crate::timers::To<'_>, now_us: u64) -> String {
    pending_words(
        asked,
        to,
        now_us,
        "your agent hasn't said yet that it began",
    )
}

pub(super) fn queued(asked: &TasksRequest, to: crate::timers::To<'_>, now_us: u64) -> String {
    pending_words(
        asked,
        to,
        now_us,
        &format!(
            "queued here (queued ID {}), the worker has not confirmed a start",
            asked.id
        ),
    )
}

fn pending_words(
    asked: &TasksRequest,
    to: crate::timers::To<'_>,
    now_us: u64,
    status: &str,
) -> String {
    let theirs = match to {
        crate::timers::To::Room => true,
        crate::timers::To::One(person) => person.is_some() && asked.person.as_deref() == person,
    };
    let what = match theirs {
        true => json!(asked.words).to_string(),
        false => "work somebody asked for, whose words are theirs alone".to_owned(),
    };
    let ago = crate::ago(Duration::from_micros(now_us.saturating_sub(asked.at_us)));
    format!("- {what}, asked for {ago}: {status}")
}

/// The longest one ask about work is waited for: a copy of `pai-act`'s `tasks::TASK_LIMIT`.
const TASK_LIMIT: Duration = Duration::from_millis(3_500);

/// Long work asked of `pai-tasks` itself (`tasks/request`), and its stop of `pai-act` (`act/ask`). The
/// ask's id is the act's, so its end names it.
pub struct ActTasks {
    bus: Bus,
    /// What the asks came to, a start among them.
    outcomes: Arc<crate::outcomes::Kept>,
    /// `tasks/request`, kept from the first start on.
    starts: Mutex<Option<pai_bus::Publisher>>,
    /// Every delivered ask, including those whose first answer is still being awaited.
    asked: Mutex<Vec<Pending>>,
}

struct Pending {
    request: TasksRequest,
    /// The caller owns a refusal until it hands the ask to the later reader.
    in_call: bool,
    /// The sender may still be acquiring its publisher. Until then the job
    /// is visible in the local queue alone, where it can be withdrawn.
    sent: bool,
    /// A stop while the request still has no worker number.
    stop: Option<TaskAsk>,
    /// A refusal is owed to the speaker who asked for the stop.
    stop_refused: bool,
}

impl Pending {
    /// A start can have its answer while its stop is still outstanding.
    fn needs_stop(&self, start: &Option<Began>) -> bool {
        self.stop.is_some()
            && match start {
                Some(Began::Reported(report)) => stoppable(report.status),
                Some(Began::Not(_) | Began::MissingAfterRestart) => false,
                _ => true,
            }
    }
}

impl ActTasks {
    pub fn new(bus: Bus, outcomes: Arc<crate::outcomes::Kept>) -> Self {
        Self {
            bus,
            outcomes,
            starts: Mutex::new(None),
            asked: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub(super) fn hold_publisher(&self, while_held: impl FnOnce()) {
        let _publisher = self.starts.lock().unwrap();
        while_held();
    }

    #[cfg(test)]
    pub(super) fn publishing(&self) -> bool {
        self.asked.lock().unwrap().iter().any(|one| !one.sent)
    }

    fn stop_number(&self, id: &str) -> Option<u64> {
        self.progress()?
            .tasks
            .iter()
            .find(|one| one.ask.as_deref() == Some(id) && stoppable(one.status))
            .map(|one| one.id)
    }

    fn stop_reply(
        &self,
        ask: &TaskAsk,
        task: Option<u64>,
        call: &str,
    ) -> Result<ActAskReply, String> {
        let mut args = by(ask);
        args[ActRequest::STOP] = task.map_or(json!(true), |task| json!(task));
        self.call(
            call,
            ask,
            json!({"action": {"kind": "task", "what": "stop", "args": args}}),
        )
    }

    /// Both readers leave a pending stop in place. Claim it under the same
    /// lock as a start, release the lock across IPC, then settle the claim.
    fn send_stops(&self) {
        let mut ready = Vec::new();
        if let Ok(mut pending) = self.asked.lock() {
            for one in pending.iter_mut() {
                if !one.in_call
                    && !one.stop_refused
                    && let Some(who) = one.stop.as_ref()
                    && let Some(number) = self.stop_number(&one.request.id)
                {
                    one.in_call = true;
                    ready.push((one.request.id.clone(), who.clone(), number));
                }
            }
        }
        for (id, who, number) in ready {
            // The bus caches each RPC reply (including busy). Ask again
            // under a fresh call id, with the same action and speaker.
            let reply = self.stop_reply(&who, Some(number), &crate::new_id("stop"));
            let Ok(mut pending) = self.asked.lock() else {
                return;
            };
            let Some(at) = pending.iter().position(|one| one.request.id == id) else {
                continue;
            };
            let one = &mut pending[at];
            one.in_call = false;
            match reply {
                Ok(answer) if answer.turn == "given" => {
                    pending.remove(at);
                }
                Ok(answer) if answer.turn == "waits" || answer.why.as_deref() == Some("busy") => {}
                Ok(_) => one.stop_refused = true,
                Err(why) if why == "not_allowed" => one.stop_refused = true,
                Err(_) => {} // Without a receipt the same ask is still owed.
            }
        }
    }

    /// Asks for work: whether anybody was there to take it.
    fn send(&self, request: &TasksRequest, publish: &dyn Fn() -> bool) -> std::io::Result<bool> {
        request.check().map_err(std::io::Error::other)?;
        let mut held = self
            .starts
            .lock()
            .map_err(|_| std::io::Error::other("busy"))?;
        let publisher = match held.as_mut() {
            Some(publisher) => publisher,
            // Work may be asked for as soon as pai-tasks is up.
            None => held.insert(
                self.bus
                    .clone()
                    .rescan_every(Duration::ZERO)
                    .publisher_declared(
                        TasksRequest::TOPIC,
                        &TasksRequest::declaration(),
                        SOURCE,
                    )?,
            ),
        };
        // As in pai-thought, only a delivery to the worker counts. A recorder can
        // receive every request even while pai-tasks is down.
        let before = publisher.subscribers();
        if !publish() {
            return Ok(false);
        }
        publisher.publish_json(pai_bus::monotonic_us(), request)?;
        Ok(publisher.subscribers().iter().any(|now| {
            let was = before.iter().find(|was| was.socket == now.socket);
            now.socket.split('.').next() == Some(TasksRequest::READER)
                && now.delivered > was.map_or(0, |was| was.delivered)
        }))
    }

    fn ask(&self, ask: &TaskAsk, request: Value) -> Result<ActAskReply, String> {
        self.call(&ask.id, ask, request)
    }

    fn call(&self, call: &str, ask: &TaskAsk, mut request: Value) -> Result<ActAskReply, String> {
        request["id"] = json!(ask.id);
        request["at_us"] = json!(crate::clock::now_us().max(1));
        request["from"] = json!("talk");
        request["cause"] = json!(ask.cause);
        if ask.claim.priority == pai_msgs::Priority::Person {
            request["asked_by"] = json!(ask.cause);
        }
        let mut client = pai_ipc::private_call::client(
            &self.bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            SOURCE,
            ACT,
        )
        .map_err(|_| "not_there".to_owned())?;
        let within = TASK_LIMIT.saturating_add(crate::acts::ASK_LIMIT);
        let reply = client.call(call, &request, within).map_err(|error| {
            match error.kind() {
                std::io::ErrorKind::NotConnected => "not_there",
                std::io::ErrorKind::PermissionDenied => "not_allowed",
                _ => "no_answer",
            }
            .to_owned()
        })?;
        serde_json::from_value(reply).map_err(|_| "no_answer".to_owned())
    }
}

/// A task's args with who asks, when they are known.
fn by(ask: &TaskAsk) -> Value {
    let person = ask.person.as_ref();
    person.map_or(json!({}), |id| json!({ActRequest::PERSON: id}))
}

impl Tasks for ActTasks {
    fn progress(&self) -> Option<Arc<pai_msgs::TasksProgress>> {
        self.outcomes.progress()
    }

    fn change_skill(&self, ask: &TaskAsk, what: &str, work: &str) -> Result<Value, String> {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::os::unix::net::UnixStream;
        let request = match what {
            MAKE_SKILL => {
                json!({"make":{"request_id":ask.id,"cause":ask.cause,"words":work,"person":ask.person,"line_us":ask.line_us}})
            }
            REMOVE_SKILL => json!({"remove_page":work}),
            _ => return Err("bad_request".into()),
        };
        // A make returns a receipt. Its end is told as work, even after another line.
        let call = || -> std::io::Result<Value> {
            // A simulated talker uses the scene's socket. Keep the simulated
            // unit identities for acts, just as the product uses its units.
            let unit = pai_bus::sim_units::unit_of_part(self.bus.root(), std::process::id());
            let socket = if unit.as_deref() == Some("pai-mind.service") {
                self.bus.root().with_file_name("skill-make.sock")
            } else {
                "/run/pai-tasks/skill-make.sock".into()
            };
            let mut stream = UnixStream::connect(socket)?;
            stream.set_write_timeout(Some(TASK_LIMIT))?;
            stream.set_read_timeout(Some(TASK_LIMIT))?;
            writeln!(stream, "{request}")?;
            let mut reply = String::new();
            BufReader::new(stream.take(8192)).read_line(&mut reply)?;
            Ok(serde_json::from_str(&reply)?)
        };
        let answer = call().map_err(|_| "not_confirmed".to_owned())?;
        if what == REMOVE_SKILL && answer["removed"] == work {
            Ok(json!({"ok":true,"removed":work}))
        } else if what == MAKE_SKILL && answer["state"] == "on" && answer["name"].is_string() {
            Ok(json!({"ok":true,"state":"on","name":answer["name"]}))
        } else {
            if what == MAKE_SKILL && answer["making"] == true {
                return Ok(json!({"ok":true,"state":"making"}));
            }
            let reason = answer["refused"]
                .as_str()
                .or_else(|| answer["why"].as_str())
                .unwrap_or("No confirmed change.");
            let reason = if reason == "no such personal page" {
                "That is not a personal page. Use the app to remove an older skill."
            } else {
                reason
            };
            Ok(
                json!({"ok":false,"why":if what==REMOVE_SKILL {"not_removed"} else {"not_kept"},"error":reason}),
            )
        }
    }

    fn start(&self, ask: &TaskAsk, skill: Option<&str>, task: &str) -> Result<Start, String> {
        self.start_if(ask, skill, task, &|| true)
    }

    fn start_if(
        &self,
        ask: &TaskAsk,
        skill: Option<&str>,
        task: &str,
        publish: &dyn Fn() -> bool,
    ) -> Result<Start, String> {
        let until = Instant::now() + TASK_LIMIT;
        let mut request = ask.request(skill, task);
        // Whether one send of it was taken: then it may have begun, whoever is there for a later one.
        let mut was_sent = false;
        loop {
            request.at_us = crate::clock::now_us().max(1);
            // Register before sending, without blocking a stop that needs
            // to check whether this is the only job.
            self.asked
                .lock()
                .map_err(|_| "busy".to_owned())?
                .push(Pending {
                    request: request.clone(),
                    in_call: true,
                    sent: false,
                    stop: None,
                    stop_refused: false,
                });
            let delivery = self.send(&request, publish);
            {
                let mut pending = self.asked.lock().map_err(|_| "busy".to_owned())?;
                if let Some(one) = pending.iter_mut().find(|one| one.request.id == ask.id) {
                    if matches!(delivery, Ok(true)) {
                        one.sent = true;
                        was_sent = true;
                    } else {
                        pending.retain(|one| one.request.id != ask.id);
                        return Err(match delivery {
                            Err(error) => {
                                eprintln!("pai-mind: {}: {error}", TasksRequest::TOPIC);
                                "bad_request".into()
                            }
                            _ if was_sent => crate::outcomes::NO_ANSWER.into(),
                            _ => "not_there".into(),
                        });
                    }
                }
            }
            let reply = self
                .outcomes
                .reply_to(&ask.id, request.at_us, until, &self.bus);
            let mut pending = self.asked.lock().map_err(|_| "busy".to_owned())?;
            let mut withdrawn = false;
            pending.retain_mut(|one| {
                if one.request.id != ask.id {
                    return true;
                }
                one.in_call = false;
                withdrawn = one.stop.is_some() && matches!(reply, Some(Began::MissingAfterRestart));
                one.needs_stop(&reply)
                    || matches!(
                        reply,
                        None | Some(Began::Blocked(_) | Began::AwaitingFailure)
                    )
            });
            drop(pending);
            if withdrawn {
                return Err("withdrawn".into());
            }
            self.send_stops();
            match reply {
                Some(Began::Begun(on)) => return Ok(Start::Begun(on)),
                Some(Began::Not(why)) => return Err(why),
                Some(Began::Reported(report)) => return Ok(Start::Reported(report)),
                // Keep following the request until the report arrives or its publisher leaves.
                Some(Began::AwaitingFailure) => {
                    return Ok(Start::Reported(Report {
                        status: pai_msgs::WorkStatus::Failed,
                        why: None,
                        owed: None,
                    }));
                }
                // Under the same number: work that did begin is not begun a second time.
                Some(Began::MissingAfterRestart) => {}
                Some(Began::Blocked(id)) => return Ok(Start::Blocked(id)),
                None => {
                    let list = pai_ipc::act_ends::held(&self.bus, "tasks").ok().flatten();
                    let taken = list
                        .as_ref()
                        .and_then(|list| list.asks.iter().find(|one| one.id == ask.id));
                    return Ok(match taken {
                        Some(receipt) => Start::Taken {
                            asked_us: request.at_us,
                            taken_us: receipt.at_us,
                        },
                        None => Start::Asked,
                    });
                }
            }
        }
    }

    fn unanswered(&self) -> Vec<TasksRequest> {
        let Ok(asked) = self.asked.lock() else {
            return Vec::new();
        };
        asked
            .iter()
            .filter(|one| one.sent && !self.outcomes.has(&one.request.id))
            .map(|one| one.request.clone())
            .collect()
    }

    fn refused_since(&self, forgot_us: u64) -> Vec<(TasksRequest, String)> {
        let mut refused = Vec::new();
        let Ok(mut asked) = self.asked.lock() else {
            return refused;
        };
        asked.retain_mut(|pending| {
            if pending.request.at_us <= forgot_us {
                return false;
            }
            if pending.in_call {
                return true;
            }
            if pending.stop_refused
                && let Some(who) = pending.stop.take()
            {
                refused.push((
                    who.request(None, ""),
                    pai_msgs::TaskWork::NOT_STOPPED.to_owned(),
                ));
                return false;
            }
            let reply = self.outcomes.reply_to(
                &pending.request.id,
                pending.request.at_us,
                Instant::now(),
                &self.bus,
            );
            if pending.needs_stop(&reply) {
                return true;
            }
            let request = &mut pending.request;
            match reply {
                Some(Began::Begun(_) | Began::Reported(_)) => return false,
                Some(Began::Not(why)) => {
                    refused.push((request.clone(), why));
                    return false;
                }
                Some(Began::MissingAfterRestart) if pending.stop.is_some() => return false,
                Some(Began::MissingAfterRestart) => {
                    let at_us = crate::clock::now_us().max(1);
                    let again = TasksRequest {
                        at_us,
                        ..request.clone()
                    };
                    // If nobody takes it, try the same request at the next look.
                    if self.send(&again, &|| true).unwrap_or_default() {
                        *request = again;
                    }
                }
                None | Some(Began::Blocked(_) | Began::AwaitingFailure) => {}
            }
            true
        });
        drop(asked);
        self.send_stops();
        refused
    }

    fn sign_in(&self, ask: &TaskAsk, what: Value) -> Result<Value, String> {
        let mut args = by(ask);
        args[ActRequest::SIGN_IN] = what;
        let action = json!({"kind": "task", "what": "sign_in", "args": args});
        let reply = self.ask(ask, json!({"action": action}))?;
        match reply.turn.as_str() {
            "given" => reply.result.ok_or_else(|| "no_answer".to_owned()),
            _ => Err(reply.why.unwrap_or_else(|| "refused".to_owned())),
        }
    }

    fn answer(&self, ask: &TaskAsk, to: Value, words: &str) -> Result<(), String> {
        let mut args = by(ask);
        args[ActRequest::ANSWER] = to;
        args[ActRequest::ANSWER]["words"] = json!(words);
        let action = json!({"kind": "task", "what": "answer", "args": args});
        let reply = self.ask(ask, json!({"action": action}))?;
        match reply.turn.as_str() {
            "given" => Ok(()),
            _ => Err(reply.why.unwrap_or_else(|| "refused".to_owned())),
        }
    }

    fn stop_published(&self, ask: &TaskAsk, id: &str) -> Result<(u64, Value), NotStopped> {
        let not = |why: &str| NotStopped {
            why: why.into(),
            going: None,
        };
        let mut pending = self.asked.lock().map_err(|_| not("busy"))?;
        if let Some(number) = self.stop_number(id) {
            drop(pending);
            return self.stop(ask, Some(number)).map(|result| (number, result));
        }
        let one = pending
            .iter_mut()
            .find(|one| one.request.id == id)
            .ok_or_else(|| not("no_such_work"))?;
        one.stop.get_or_insert_with(|| ask.clone());
        Err(not("stop_requested"))
    }

    fn stop(&self, ask: &TaskAsk, task: Option<u64>) -> Result<Value, NotStopped> {
        let not = |why: String, going| NotStopped { why, going };
        let reply = self
            .stop_reply(ask, task, &ask.id)
            .map_err(|why| not(why, None))?;
        let result = reply.result.unwrap_or_default();
        match reply.turn.as_str() {
            "given" => Ok(result),
            _ => Err(not(
                reply.why.unwrap_or_else(|| "refused".to_owned()),
                result.get("going").cloned(),
            )),
        }
    }
}

#[test]
fn off_pages_are_not_offered_as_work() {
    for turned in ["off", "off_until_tomorrow"] {
        let listed = json!({"skills":[{"skill":"moon","description":"Moon","does":"Look for the moon","page":true,"turned":turned}]});
        assert!(paged(&listed).is_empty());
    }
    assert!(hands_over(MAKE_SKILL) && hands_over(REMOVE_SKILL));
}
