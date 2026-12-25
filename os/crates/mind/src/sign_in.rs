//! Signing a person's computer in (contract 0.235), so that the lamp can hand work to it: the talk's
//! tool, how far it is in words, and what `pai-tasks` answers, for the model to say.
//!
//! - [`SIGN_IN`] with nothing gives the code to say, or, once they approved it on their computer, the
//!   account to ask them about. With `answer` it brings what they said to that question.
//! - The code and the account are asked for only as they are about to be said, and no record keeps the
//!   words of an answer that was given them ([`Secret`]).
use pai_msgs::{SignInStands, TaskSignIn};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

/// The person's computer signed in, by a code they type on it and their yes to the account.
pub const SIGN_IN: &str = "sign_in_computer";
/// Where the code is typed.
const WHERE: &str = "in Harness on their computer: in the Harness app under Machines, Approve a \
                     device, or at harness dot autonomous dot ai";

/// How far a sign-in is, as `world` has it; none when there is none.
pub fn of(world: &Value) -> Option<TaskSignIn> {
    Deserialize::deserialize(&world["self"]["sign_in"]).ok()
}

pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": SIGN_IN,
        "description": "Connect the person's own computer to you, by signing you in to their \
            Harness, so that you can hand work to it. Call it when they ask to connect or pair a \
            computer or to sign in, and when they want the code again. It gives you a code to say and \
            where they type it. Once they have approved it there, call it again: it gives you the \
            account, and you ask whether to sign in as that. Then call it with their `answer`. When \
            nobody asked and a computer isn't there, offer it in words.",
        "parameters": {"type": "object", "properties": {
            "answer": {"type": "string", "enum": ["yes", "no"],
                "description": "What they said when you asked whether to sign in as that account. \
                                Leave it out otherwise."}}},
    }})
}

/// How far it is, in words, at `now_us` by the bus's clock.
pub fn told(sign_in: &TaskSignIn, now_us: u64) -> Option<String> {
    let since = now_us.saturating_sub(sign_in.since_us.unwrap_or(now_us));
    let ago = crate::ago(Duration::from_micros(since));
    let open = |how: String| match sign_in.in_app {
        true => {
            "Their computer is being connected to you in your app, and is answered there.".into()
        }
        false => format!("You are connecting their computer to you: {how}"),
    };
    Some(match sign_in.stands {
        SignInStands::None => return None,
        SignInStands::Starting => open("the code isn't there yet.".into()),
        SignInStands::Code => open(format!(
            "since {ago} there is a code, for them to type on it. Call {SIGN_IN} for its digits."
        )),
        SignInStands::Asking => open(format!(
            "{ago} they approved it there. It waits for their yes to the account: call {SIGN_IN} for \
             which one it is and ask them, and once they have answered that, call it with their \
             `answer`."
        )),
        SignInStands::Answered => open("they answered, and it isn't known yet how it went.".into()),
        SignInStands::Done => format!("Their computer was connected to you {ago}."),
        SignInStands::Failed => format!(
            "Connecting their computer to you ended {ago} without it: {}.",
            why(sign_in.why.as_deref().unwrap_or_default())
        ),
    })
}

/// What the lamp's own question asks ([`pai_msgs::MindTalk::SIGN_IN`]).
pub(crate) fn question(account: &str) -> String {
    format!(
        "ask them whether their computer may sign in as {account}: they approved it there, and it \
         waits for their yes"
    )
}

/// What the thinking is told once when `sign_in` changed: how it ended, or that it waits for the
/// person's yes, and how to ask them. A code is given to whoever asks for it, and one made in the
/// app is answered there.
pub fn news(sign_in: &TaskSignIn) -> Option<String> {
    if sign_in.in_app {
        return None;
    }
    match sign_in.stands {
        SignInStands::Asking => Some(format!(
            "they approved connecting their computer to you, and it waits for their yes to the \
             account. The action \"talk: {}\" asks them, with the account filled in as you say it",
            pai_msgs::MindTalk::SIGN_IN
        )),
        SignInStands::Done => Some("their computer is connected to you now".to_owned()),
        SignInStands::Failed => Some(format!(
            "connecting their computer to you ended without it: {}",
            why(sign_in.why.as_deref().unwrap_or_default())
        )),
        _ => None,
    }
}

/// Why a sign-in ended or wasn't taken, in words.
fn why(code: &str) -> &'static str {
    match code.to_ascii_lowercase().as_str() {
        "denied" => "it was not approved",
        "expired" | "timeout" => "the code ran out of time, and they can ask again",
        "cancelled" => "it was cancelled",
        "harness_too_old" => "Harness on you needs updating first",
        "no_harness" => "Harness is not installed on you",
        "too_late" => "the question went unanswered, and they can ask again",
        "started_in_app" => "one is open in your app, and is answered there",
        "not_asking" | "not_offered" => "nothing waits for their answer",
        "not_called" | "same_line" | "no_yes" | "lapsed" => {
            "their answer has to come after you asked them: ask, and wait for it"
        }
        _ => "it did not work just now",
    }
}

/// The code's digits as they are said: one by one, in two groups.
fn digits(code: &str) -> String {
    let digits: Vec<String> = code.chars().map(String::from).collect();
    let (first, then) = digits.split_at(digits.len().div_ceil(2));
    format!("{}, {}", first.join(" "), then.join(" "))
}

/// What the model is told of `pai-tasks`' answer.
pub fn answered(said: &Result<Value, String>) -> Value {
    let said = match said {
        Ok(said) => said,
        Err(code) => return json!({"ok": false, "why": why(code)}),
    };
    let text = |key: &str| said[key].as_str().unwrap_or_default();
    match text("sign_in") {
        "code" => json!({"ok": true, "code_to_say": digits(text("code")),
            "seconds_left": said["expires_in"], "they_type_it": WHERE,
            "next": "Say the code slowly, digit by digit in its two groups, and where they type it. \
                     Say that you will ask them about the account once they have approved it."}),
        "asking" => json!({"ok": true, "account": text("email"),
            "next": "Ask them whether to sign in as this account."}),
        "starting" => json!({"ok": true, "next": "The code takes a moment more. Say so."}),
        "answered" => json!({"ok": true, "next": "Their answer is on its way. Say so."}),
        "done" if said["result"] == "success" => json!({"ok": true, "connected": true}),
        "done" => json!({"ok": false, "why": why(text("code"))}),
        _ => json!({"ok": false, "why": why("")}),
    }
}

/// The code or the account in what `pai-tasks` answered.
pub fn secret(said: &Result<Value, String>) -> Option<Secret> {
    let said = said.as_ref().ok()?;
    match said["sign_in"].as_str()? {
        "code" => said["code"]
            .as_str()
            .map(|code| Secret::Code(code.to_owned())),
        "asking" => said["email"]
            .as_str()
            .map(|email| Secret::Account(plain(email))),
        _ => None,
    }
}

/// What the talk was given to say and no record may have, kept in its memory alone: an answer may
/// say it again from the lamp's own last lines, asked for nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Secret {
    Code(String),
    Account(String),
}

impl Secret {
    /// Whether `text` says it, however it is written out.
    pub fn is_in(&self, text: &str) -> bool {
        match self {
            Self::Code(code) => !code.is_empty() && spelled(text).contains(code.as_str()),
            Self::Account(account) => !account.is_empty() && plain(text).contains(account),
        }
    }
}

/// The digits of `text` in their order, as figures or as words.
fn spelled(text: &str) -> String {
    let words = text.split(|c: char| !c.is_alphanumeric());
    words
        .map(|word| match word.to_lowercase().as_str() {
            "zero" | "oh" => "0",
            "one" => "1",
            "two" => "2",
            "three" => "3",
            "four" => "4",
            "five" => "5",
            "six" => "6",
            "seven" => "7",
            "eight" => "8",
            "nine" => "9",
            _ if word.chars().all(|c| c.is_ascii_digit()) => word,
            _ => "",
        })
        .collect()
}

/// An address as it is written or as it is said ("at", "dot"), brought to one.
fn plain(text: &str) -> String {
    let text = text
        .to_lowercase()
        .replace(" at ", "@")
        .replace(" dot ", ".");
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    fn at(stands: SignInStands) -> TaskSignIn {
        TaskSignIn {
            stands,
            id: Some(7),
            since_us: Some(S),
            in_app: false,
            why: (stands == SignInStands::Failed).then(|| "expired".to_owned()),
        }
    }

    /// Each step is told with what to do about it, and one made in the app is left to the app.
    #[test]
    fn how_far_it_is_is_told_in_words() {
        let words = |sign_in: &TaskSignIn| told(sign_in, 61 * S);
        assert_eq!(words(&TaskSignIn::default()), None);
        let asking = words(&at(SignInStands::Asking)).unwrap();
        assert!(asking.contains("1 min ago they approved it"), "{asking}");
        assert!(asking.contains(SIGN_IN), "{asking}");
        assert!(
            news(&at(SignInStands::Asking))
                .unwrap()
                .contains("talk: sign_in")
        );
        assert_eq!(news(&at(SignInStands::Code)), None);
        let failed = words(&at(SignInStands::Failed)).unwrap();
        assert!(failed.contains("ran out of time"), "{failed}");
        let in_app = TaskSignIn {
            in_app: true,
            ..at(SignInStands::Asking)
        };
        let told = words(&in_app).unwrap();
        assert!(
            told.contains("in your app") && !told.contains(SIGN_IN),
            "{told}"
        );
    }

    /// The digits go one by one, in two groups; a refusal is told in words; and only an answer with
    /// the code or the account in it is one no record keeps.
    #[test]
    fn what_pai_tasks_answers_is_given_to_say() {
        let code = Ok(json!({"sign_in": "code", "code": "12345678", "expires_in": 540}));
        assert_eq!(answered(&code)["code_to_say"], "1 2 3 4, 5 6 7 8");
        assert_eq!(answered(&code)["seconds_left"], 540);
        let asking = Ok(json!({"sign_in": "asking", "email": "someone@example.com"}));
        assert_eq!(answered(&asking)["account"], "someone@example.com");
        let early = Err("not_called".to_owned());
        assert!(
            answered(&early)["why"]
                .as_str()
                .unwrap()
                .contains("after you asked")
        );
        let done = Ok(json!({"sign_in": "done", "result": "error", "code": "DENIED"}));
        assert_eq!(answered(&done)["why"], "it was not approved");
        let (code, account) = (secret(&code).unwrap(), secret(&asking).unwrap());
        for said in [
            "Type 1 2 3 4, 5 6 7 8.",
            "One two three four, five six seven eight",
            "1234-5678",
        ] {
            assert!(code.is_in(said) && !account.is_in(said), "{said}");
        }
        for said in ["Is it someone@example.com?", "Someone at example dot com?"] {
            assert!(account.is_in(said) && !code.is_in(said), "{said}");
        }
        assert!(!code.is_in("It is 12:34 now, and 56 minutes are left."));
        assert!(secret(&early).is_none() && secret(&done).is_none());
    }
}
