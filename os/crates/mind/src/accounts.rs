//! `service_read`: a function the model may call on a person's line, to read in the accounts they linked
//! to the lamp (mail, calendar, files, work; contract 0.273). `pai-services` keeps the links and what
//! each account has to read. It says so on `services/offered`, and the function is offered as it stands
//! there, for as long as something can be read. A read is asked of it on `services/read`, a private
//! service. No answer waits for it: it is told in a turn of its own, as a web search is
//! ([`crate::looked`]).
//!
//! `service_write` makes a change ready the same way, a mail or an event, on `services/prepare`
//! (contract 0.280). It changes nothing: what came is read back to them, in that turn of its own. Once
//! they heard all of it, a line of theirs is told what waits and offered [`SERVICE_SEND`], for as long as
//! `pai-services` holds it. That is an act, asked of `pai-act`, and `pai-services` checks the yes itself.
//!
//! A read and what is made ready change nothing, so neither is an act of the decision. Neither what was
//! asked nor what came is logged.
use pai_msgs::{
    OfferedFunction, Prepared, SERVICE_SEND, ServicesOffered, ServicesPrepareReply,
    ServicesReadReply,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// The function's name, as `pai-services` has it.
pub const NAME: &str = "service_read";
/// Past what `pai-services` gives a link to be renewed (15 s) and a slow account to answer (30 s). Past
/// it nothing is lost but the read.
pub const WITHIN: Duration = Duration::from_secs(50);

/// How the model is to tell what an account holds.
pub(crate) const TELLING: &str = "Say what they asked about in a sentence or two, as you would to a \
friend who can't see the screen: who and what about, and how many when there are more.";
/// When the model may read again before it tells; the function's name follows.
pub(crate) const AGAIN: &str = "When what they asked isn't in it yet, as with a mail you have found and \
not read, you read on and tell them what comes in another turn: call";

/// The function that makes a change in one ready: a mail, an event (contract 0.280).
pub const WRITE: &str = "service_write";
/// How the model is to read back what waits for their yes.
pub(crate) const READ_BACK: &str = "Say all of it to them, leaving nothing out, and ask whether you \
shall do it. Where it goes to an address, that address is what they say yes to: say each one as it stands here. \"Your\" in \
it is theirs, and they asked for it themselves.";
/// When nothing could be made ready; the function's name follows.
pub(crate) const MAKE_AGAIN: &str = "When something is missing that they have told you, or that you can \
tell yourself, you make it ready again: call";

/// The functions that read the accounts and that make a change in one ready, as the model is given
/// them: each only while something linked takes it.
pub fn tools(offered: ServicesOffered) -> Vec<Value> {
    let as_tool = |(name, offered): (&str, Option<OfferedFunction>)| {
        let OfferedFunction {
            description,
            parameters,
        } = offered?;
        Some(json!({"type": "function", "function": {
            "name": name, "description": description, "parameters": parameters}}))
    };
    [(NAME, offered.read), (WRITE, offered.write)]
        .into_iter()
        .filter_map(as_tool)
        .collect()
}

/// What came of a read, as [`crate::looked`] keeps it: the account's data, or `pai-services`' own words
/// for why there is none.
pub fn told(reply: Value) -> Value {
    match serde_json::from_value::<ServicesReadReply>(reply) {
        Ok(ServicesReadReply {
            result: Some(result),
            ..
        }) => json!({"ok": true, "account": result}),
        Ok(ServicesReadReply { why, .. }) => refused(why),
        _ => refused(None),
    }
}

/// What came of making a change ready, the same way: what waits for their yes, or why nothing does.
pub fn prepared(reply: Value) -> Value {
    match serde_json::from_value::<ServicesPrepareReply>(reply) {
        Ok(ServicesPrepareReply {
            ready: Some(ready), ..
        }) => json!({"ok": true, "ready": ready}),
        Ok(ServicesPrepareReply { why, .. }) => refused(why),
        _ => refused(None),
    }
}

fn refused(why: Option<String>) -> Value {
    match why {
        Some(why) => json!({"ok": false, "why": "refused", "said": why}),
        None => json!({"ok": false, "why": crate::search::why::FAILED}),
    }
}

/// A change that was made ready: it was read back to them, all of it, and waits for their yes; or it
/// was let go of, and that is told as long as the lamp's own words are.
pub(crate) struct Waits {
    ready: Prepared,
    /// When `pai-services` lets go of it.
    until: Instant,
    /// When it was let go of, if it was.
    let_go: Option<Instant>,
}

impl Waits {
    /// What `found` made ready at `at`, if it made something ready.
    pub(crate) fn of(found: &Value, at: Instant) -> Option<Self> {
        let ready: Prepared = serde_json::from_value(found["ready"].clone()).ok()?;
        let until = at + Duration::from_millis(ready.waits_ms);
        let let_go = None;
        Some(Self {
            ready,
            until,
            let_go,
        })
    }

    /// The addresses it goes to that `said` doesn't hold: they were not told them.
    pub(crate) fn not_in(&self, said: &str) -> Vec<String> {
        let said = said.to_lowercase();
        // Word by word: a longer address that holds one is another.
        let apart = |c: char| c.is_whitespace() || !c.is_ascii() || "<>()[],;:\\\"".contains(c);
        let words: Vec<&str> = (said.split(apart))
            .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
            .collect();
        let goes_to = self.ready.goes_to.iter();
        goes_to
            .filter(|address| !words.contains(&address.to_lowercase().as_str()))
            .cloned()
            .collect()
    }

    pub(crate) fn over(&self) -> bool {
        Instant::now() >= self.until
    }

    /// The same, let go of: it waits for no yes.
    pub(crate) fn let_go(mut self) -> Self {
        self.let_go = Some(Instant::now());
        self
    }

    /// Whether their yes would do it.
    pub(crate) fn waiting(&self) -> bool {
        self.let_go.is_none() && !self.over()
    }

    /// Whether nothing is to be told of it any more.
    pub(crate) fn past(&self) -> bool {
        let since = self.let_go.unwrap_or(self.until);
        since.elapsed() >= crate::OWN_KEEPS
    }

    /// The function for their answer.
    pub(crate) fn tool() -> Value {
        json!({"type": "function", "function": {
            "name": SERVICE_SEND,
            "description": "Do what you read back to them, or let go of it: it waits for their answer.",
            "parameters": {"type": "object", "properties": {"yes": {"type": "boolean",
                "description": "true when they agree to it as it is, false when they don't want it."}},
                "required": ["yes"]}}})
    }

    /// What the model is told of it beside their line.
    pub(crate) fn note(&self) -> String {
        if !self.waiting() {
            return format!(
                "This was made ready for them, and you let go of it before they had said yes to \
                 it, so nothing was done and nothing waits for a yes: {}. When they still want it, make \
                 the whole of it ready anew with {WRITE}.",
                json!(self.ready.read_back)
            );
        }
        format!(
            "You read this back to them and asked whether to do it. It waits for their answer and isn't \
             done: {}. Their answer goes by {SERVICE_SEND}. When they want it otherwise, make the whole \
             of it ready anew with {WRITE}.",
            json!(self.ready.read_back)
        )
    }

    /// The arguments of the act, from the model's own.
    pub(crate) fn answer(&self, args: &Value) -> Value {
        json!({"id": self.ready.id, "yes": args["yes"]})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_gives_data_or_the_programs_own_words_and_nothing_readable_is_no_function() {
        assert!(tools(ServicesOffered::default()).is_empty());
        assert_eq!(
            told(json!({"result": {"items": []}})),
            json!({"ok": true, "account": {"items": []}})
        );
        assert_eq!(
            told(json!({"why": "It isn't linked."}))["said"],
            "It isn't linked."
        );
        assert_eq!(told(json!({}))["why"], "failed");
    }

    #[test]
    fn what_was_read_back_waits_for_a_yes_by_its_id_and_no_longer_than_it_is_kept() {
        let ready = json!({"id": "w-1", "read_back": "A mail to Bo.", "waits_ms": 60_000});
        let found = prepared(json!({"ready": ready}));
        let waits = Waits::of(&found, Instant::now()).unwrap();
        assert!(!waits.over() && waits.note().contains("A mail to Bo."));
        assert_eq!(
            waits.answer(&json!({"yes": true, "id": "w-9"})),
            json!({"id": "w-1", "yes": true})
        );
        let long_ago = Instant::now() - Duration::from_secs(61);
        assert!(Waits::of(&found, long_ago).unwrap().over());
        let refused = prepared(json!({"why": "Who is it to?"}));
        assert_eq!(refused["said"], "Who is it to?");
        assert!(Waits::of(&refused, Instant::now()).is_none());
    }

    /// An address is said when it stands among the words, letter for letter; not a name, nor a longer one.
    #[test]
    fn an_address_that_was_not_said_is_known() {
        let ready = json!({"id": "w-1", "read_back": "-", "waits_ms": 60_000,
            "goes_to": ["bo@example.test", "Lan.Tran@example.test"]});
        let waits = Waits::of(&json!({"ready": ready}), Instant::now()).unwrap();
        for (said, left) in [
            ("To **bo@example.test** and lan.tran@example.test.", vec![]),
            (
                "To Bo and Lan, shall I?",
                vec!["bo@example.test", "Lan.Tran@example.test"],
            ),
            (
                "To jumbo@example.test, lan.tran@example.test?",
                vec!["bo@example.test"],
            ),
        ] {
            assert_eq!(waits.not_in(said), left, "{said}");
        }
    }

    /// Not a check: writes to `$ACCOUNT_WAITS` what stands beside a person's line while a change waits for
    /// their yes, for each read-back of `os/tools/account-count/cases.json`.
    #[test]
    #[ignore = "writes what os/tools/account-count puts beside its lines"]
    fn what_stands_beside_a_change_that_waits() {
        let cases = include_str!("../../../tools/account-count/cases.json");
        let cases: Vec<Value> = serde_json::from_str(cases).unwrap();
        let rows = cases.iter().filter_map(|case| {
            let found = json!({"ready": {"id": "w-1", "read_back": case.get("waits")?,
                "waits_ms": 120_000}});
            let waits = Waits::of(&found, Instant::now())?;
            Some((
                case["id"].as_str()?.to_owned(),
                json!({"note": waits.note(), "tool": Waits::tool()}),
            ))
        });
        let rows: serde_json::Map<String, Value> = rows.collect();
        let to = std::env::var("ACCOUNT_WAITS").expect("the file to write");
        std::fs::write(to, json!(rows).to_string()).unwrap();
    }
}
