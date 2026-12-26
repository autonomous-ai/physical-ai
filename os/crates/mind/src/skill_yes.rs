//! An installed skill that needs its owner's yes (`control/skill_yes`). `pai-control` has held such yeses all
//! along, each for exactly the files a skill has; the old voice alone asked for them, and with it gone such a
//! skill was refused each time without a word.
//!
//! - **Asked for when it matters:** somebody asks for the skill. Before it starts, `pai-control` is asked what
//!   stands in the way, and what a yes would give it. Those words are what they are told: never the skill's own.
//! - **Whose yes:** the owner's alone. While nobody is known to be, that is asked first ([`crate::set_up`]).
//! - **Whether it was one:** [`crate::asked_first`], and only for all that was named. Then it is kept for the
//!   files it had as they were asked, and the skill they asked for starts.
use crate::asked_first::{self, For, Whose};
use crate::model::Call;
use crate::{Answer, Mind, Yes, acts, blocking, rules, set_up, tasks};
use pai_msgs::{SkillNeeds, SkillStands, SkillYesAsk};
use serde_json::{Value, json};

/// The skill `call` would start, by its name.
fn skill_of(call: &Call) -> Option<&str> {
    let starts = [acts::RUN_SKILL, tasks::START_SKILL].contains(&call.name.as_str());
    starts.then(|| call.args["skill"].as_str()).flatten()
}

/// What they are asked, as it goes on from "You asked somebody" ([`asked_first::Asked::whether`]).
fn whether(skill: &str, needs: &SkillNeeds) -> String {
    format!("whether the skill \"{skill}\" may run: it {}", does(needs))
}

fn does(needs: &SkillNeeds) -> String {
    match needs.may.as_slice() {
        [] => "runs a script of its own, and needs nothing else of you".to_owned(),
        may => may.join("; it "),
    }
}

/// What the talk is told to ask them.
fn ask_first(skill: &str, needs: &SkillNeeds) -> Value {
    let mut ask = asked_first::ask_first(&whether(skill, needs));
    ask["it_would"] = needs.may.clone().into();
    match needs.stands {
        SkillStands::Changed => {
            ask["changed"] =
                "They said yes to it before, and it has changed since: tell them so.".into();
        }
        SkillStands::Refused => {
            ask["they_said_no_before"] = "To the same skill, as it is now.".into();
        }
        SkillStands::Free | SkillStands::Waiting => {}
    }
    ask
}

fn owner_only() -> Value {
    json!({"ok": false, "why": "owner_only",
        "next": "Nothing is started. Only whoever set you up may let this skill run. Tell them so."})
}

impl Mind {
    /// Whether the skill `call` starts may run, for whoever said `answer`'s line: none, or what the talk is told
    /// in place of it. `asked`: the call as the model made it.
    pub(crate) async fn skill_may(
        &self,
        (call, asked): (&Call, &Call),
        ask: &str,
        turn: u64,
        answer: &mut Answer,
    ) -> Option<Value> {
        let skill = skill_of(call)?.to_owned();
        let tell = |say: SkillYesAsk, id: String| {
            let (actors, say) = (self.actors.clone(), json!(say));
            blocking(move || actors.ask(acts::SKILL_YES, &id, &say))
        };
        let needs = SkillYesAsk::Needs {
            skill: skill.clone(),
        };
        // With no word of it the skill is asked as it is: `pai-control` gives a run no more than it may have.
        let needs = tell(needs, format!("{ask}-needs")).await.ok()?;
        let needs: SkillNeeds = serde_json::from_value(needs).ok()?;
        if needs.stands == SkillStands::Free {
            return None;
        }
        let Some(who) = self.who_said(answer).await else {
            return Some(acts::not_taken("cant_tell_who_this_is"));
        };
        let actors = self.actors.clone();
        let (check, id) = (json!({"is_owner": who}), format!("{ask}-owner"));
        let owner = blocking(move || actors.ask(acts::CHECK_OWNER, &id, &check)).await;
        if !owner.is_ok_and(|answer| answer["owner"] == true) {
            let page = self.remembered(Some(who)).await.person;
            let nobodys = page.is_some_and(|page| page.may_have_set_up);
            return Some(if nobodys {
                set_up::nobody_yet()
            } else {
                owner_only()
            });
        }
        let whether = whether(&skill, &needs);
        let question = (asked.name.as_str(), whether.as_str(), Whose::Person(who));
        let yes = match self.their_yes(asked, question, turn, answer) {
            Yes::Said => true,
            Yes::SaidNo => false,
            Yes::Already => return Some(asked_first::done_already()),
            Yes::Cut => return Some(acts::not_taken(rules::why::CUT)),
            not_yet @ (Yes::AskFirst | Yes::TooSoon) => {
                self.skill_files(&skill, needs.sha256.clone());
                return Some(self.ask_of_skill(&skill, &needs, &not_yet, answer));
            }
        };
        // The files as they were asked: with others by now it is another skill, and they are asked again.
        let sha256 = self.skill_files(&skill, None).unwrap_or_default();
        let said = SkillYesAsk::Said {
            skill: skill.clone(),
            sha256,
            yes,
        };
        match tell(said, format!("{ask}-said")).await {
            Ok(_) if yes => None,
            Ok(_) => Some(
                json!({"ok": true, "now": "It stays off. You won't ask them again by yourself."}),
            ),
            Err(why) if why == "changed" => Some(json!({"ok": false, "why": "changed_meanwhile",
                    "next": "Nothing is started: its files changed since you asked them. Say so, and that they \
                             can ask for it again."})),
            Err(why) => Some(acts::not_taken(&why)),
        }
    }

    /// The question about `skill` begun: theirs to answer with a yes or a no.
    fn ask_of_skill(
        &self,
        skill: &str,
        needs: &SkillNeeds,
        yes: &Yes,
        answer: &mut Answer,
    ) -> Value {
        if let Some(asked) = &mut answer.asks_first
            && let For::Call { call, on_no } = &mut asked.of
        {
            *on_no = Some(call.clone());
        }
        let will = format!(
            "From now on the skill \"{skill}\" may run whenever it is asked for, and by itself: it {}.",
            does(needs)
        );
        answer.asks_of(yes, will, ask_first(skill, needs))
    }

    /// Keeps which files `skill` had as they were asked of it, or gives them back.
    fn skill_files(&self, skill: &str, asked: Option<String>) -> Option<String> {
        let mut files = self.skill_files.lock().ok()?;
        match asked {
            Some(sha256) => files.insert(skill.to_owned(), sha256),
            None => files.remove(skill),
        }
    }
}
