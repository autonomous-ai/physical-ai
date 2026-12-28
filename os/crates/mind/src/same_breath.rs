//! What else they asked in the same breath as not to be heard: "Stop listening, and set a timer for ten minutes."
//!
//! The good night is an answer of its own ([`crate::unheard`]), and the ears shut at its last word: held open until the talk was
//! through with the rest, for 8 s and more where its service hangs, they made that line untrue (the Lead, 29 Dec). So the
//! rest is answered apart from it, and what it has to tell is said once the lamp sleeps, as a reminder is (contract 0.367).
//!
//! They hear what was done, or that it wasn't: no timer is lost in silence. The sleep doesn't end it. A newer line to the lamp
//! does, as it ends any answer, unless the act is out already: "Lamp, no, no timer!" (sim-2's cases, the same day). That the
//! lamp is at it is told from its beginning on, so whichever answer comes then knows what isn't done.

use crate::model::Call;
use crate::{Answer, MOST_ROUNDS, Mind, app_tools, marks, tasks, undone, unheard};
use crate::{Line, acts, ended, model::Ask, quiet, written_note};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tokio::sync::mpsc;

/// What each answer is told of it that comes before it is through.
const AT_IT: &str = "they called you while you were still at it. Of that only what stands among what you did is done, and nothing of it had \
    reached them, no answer either. What of it is still open they hear from you, done now or not done.";
/// Where the talk failed at it.
const BROKE_OFF: &str = "it broke off. Of that only what stands among what you did is done. You told them that you may not have done all, \
    and that you tell them once they call you.";
/// Where a mute kept it silent, or somebody stopped it.
const UNHEARD: &str = "nobody heard what you had to tell them of it: tell them when they ask.";
/// What each of these is told of.
const WHAT_ELSE: &str = "what else they asked in the breath in which they sent you to sleep";

/// The function by which the talk says that they asked for nothing else. Offered here alone.
const NOTHING_ELSE: &str = "nothing_else";

/// The functions whose own words tell the talk to ask what is missing.
const ASKS_THEM: [&str; 2] = ["set_timer", "set_reminder"];

/// What a round of it was offered: the settings, the skills' functions, the apps' and the pages.
pub(crate) type Offers = (
    Vec<Value>,
    Vec<acts::SkillFunction>,
    Vec<app_tools::Offered>,
    Vec<tasks::Paged>,
);

impl Mind {
    /// Answers what else `line` asked, apart from `answer`, which says good night. `ask` tells the talk of that already.
    pub(crate) fn answers_apart(
        &self,
        line: &Line,
        mut ask: Ask,
        offers: Offers,
        answer: &mut Answer,
    ) {
        let Some(mind) = self.me.upgrade() else {
            return;
        };
        // A function may tell the talk to ask them something, "For how long?": here it stands beside that that nobody hears it.
        for tool in &mut ask.tools {
            let function = &mut tool["function"];
            if ASKS_THEM.contains(&function["name"].as_str().unwrap_or_default())
                && let Some(does) = function["description"].as_str()
            {
                function["description"] = format!("{does} But now: {}", unheard::ASLEEP).into();
            }
        }
        ask.tools.push(json!({"type": "function", "function": {
            "name": NOTHING_ELSE,
            "description": "They asked for nothing else in that breath. Call it alone and write no words: nothing more is said then.",
            "parameters": {"type": "object", "properties": {}}
        }}));
        let (out, words) = mpsc::channel(16);
        let mut apart = self.fresh_answer((crate::new_id("d"), out, None), line, answer.face_n);
        apart.person.clone_from(&answer.person);
        apart.several = std::mem::take(&mut answer.several);
        apart.kept = std::mem::take(&mut answer.kept);
        apart.wishes = std::mem::take(&mut answer.wishes);
        apart.before = std::mem::take(&mut answer.before);
        apart.context_forgot_us = answer.context_forgot_us;
        apart.work_read.clone_from(&answer.work_read);
        apart.places = std::mem::take(&mut answer.places);
        apart.held = answer.held;
        apart.apart = true;
        let (line, turn) = (line.clone(), self.newest.load(Ordering::SeqCst));
        tokio::spawn(async move { mind.apart((turn, line), ask, offers, apart, words).await });
    }

    async fn apart(
        self: Arc<Self>,
        (turn, line): (u64, Line),
        ask: Ask,
        offers: Offers,
        mut answer: Answer,
        mut words: mpsc::Receiver<String>,
    ) {
        let heard = tokio::spawn(async move {
            let mut all = String::new();
            while let Some(more) = words.recv().await {
                all.push_str(&more);
            }
            all
        });
        let id = format!("{}-rest", answer.id);
        self.held
            .acted(&line.line, (&id, id.clone()), format!("{WHAT_ELSE}, {:?}", line.words));
        let left_open = |why: &str, told| self.held.not_done(&line.line, &id, why, Some(told));
        left_open("at_it", AT_IT);
        let ended = (self.rounds_apart((turn, &line), ask, &offers, &mut answer)).await;
        if ended == quiet::SUPERSEDED {
            eprintln!(
                "pai-mind: line {}: what else they asked: {ended}",
                line.line
            );
            return self.rest_told(&line, answer).await;
        }
        if ended != ended::WHOLE {
            left_open("broke_off", BROKE_OFF);
            self.send(&mut answer, self.broke_off(&line.line)).await;
        }
        answer.out = mpsc::channel(1).0;
        let words = heard.await.unwrap_or_default();
        let words = words.trim();
        eprintln!(
            "pai-mind: line {}: what else they asked: {ended}, {} calls, {} characters to tell",
            line.line,
            answer.called,
            words.chars().count()
        );
        answer.said = false;
        if words.is_empty() || self.say_asleep(&answer.id, &line, words.to_owned()).await {
            answer.said = !words.is_empty();
            if ended == ended::WHOLE {
                self.held.done(&line.line, &id);
            }
        } else {
            left_open("unheard", UNHEARD);
        }
        self.rest_told(&line, answer).await;
    }

    /// What `answer` did and said, told as any answer's.
    async fn rest_told(&self, line: &Line, answer: Answer) {
        let mut decision = answer.begun();
        decision.said = answer.said;
        if decision.said || !decision.acts.is_empty() {
            self.told(&answer.telling, &decision, ended::WHOLE, &answer.text);
            self.publish(decision).await;
        }
        self.line_is(&line.line, crate::moment::LineEnd::Answered);
    }

    /// The rounds of it, and how they ended.
    async fn rounds_apart(
        &self,
        (turn, line): (u64, &Line),
        mut ask: Ask,
        (settings, skills, apps, paged): &Offers,
        answer: &mut Answer,
    ) -> &'static str {
        for _ in 0..MOST_ROUNDS {
            answer.told = answer.text.len();
            answer.marks.offered(&ask.tools);
            // Nothing of it is heard before it is through: a newer line ends it at once.
            answer.heard = false;
            let asked = match self.round(turn, ask.clone(), None, answer, None).await {
                Ok(asked) => asked,
                Err(code) => return code,
            };
            let beside = std::mem::take(&mut answer.beside);
            let asked: Vec<Call> = (asked.into_iter())
                .filter(|call| call.name != NOTHING_ELSE)
                .collect();
            if asked.is_empty() {
                self.send_bits(answer, beside).await;
                let written = std::mem::take(&mut answer.written);
                if written.is_empty() {
                    return ended::WHOLE;
                }
                ask.messages.push(written_note(&written, &ask.tools));
                continue;
            }
            let calls: Vec<Call> = (asked.iter())
                .map(|call| acts::as_run(call.clone(), skills))
                .collect();
            let mut results = self
                .act(
                    turn,
                    line,
                    (settings, apps, paged),
                    (&calls, &asked),
                    answer,
                )
                .await;
            for (at, (call, result)) in calls.iter().zip(&results).enumerate() {
                let id = answer.ask_id(at);
                answer.telling.result(&id, &call.name, result);
            }
            self.deeds_done(line, (&calls, &asked), &results, answer);
            answer.called += calls.len();
            let did = |(call, result): (&Call, &Value)| undone::is_done(call, result);
            // Words beside a call are true once it is done. Of one that wasn't they'd say too much: the talk is told so.
            let words = beside.iter().filter_map(|bit| match bit {
                marks::Bit::Text(text) => Some(text.as_str()),
                _ => None,
            });
            let said = words.collect::<String>().trim().to_owned();
            let done = calls.iter().zip(&results).all(did);
            if done {
                let from = answer.text.len();
                self.send_bits(answer, beside).await;
                self.whole_so_far(answer, from).await;
                if !said.is_empty() && acts::said_already(&calls, &results) {
                    return ended::WHOLE;
                }
            }
            for result in results.iter_mut().filter(|result| result.is_object()) {
                result["now"] = unheard::ASLEEP.into();
                if !done && !said.is_empty() {
                    result["your_words_beside_it"] = "nobody heard them".into();
                }
            }
            crate::told_back(&mut ask, said, (&calls, &asked), results, (answer, apps));
            answer.after_acts = true;
            if self.newest.load(Ordering::SeqCst) != turn {
                return quiet::SUPERSEDED;
            }
        }
        quiet::MODEL_FAILED
    }
}
