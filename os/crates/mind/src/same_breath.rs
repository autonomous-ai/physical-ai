//! What else they asked in the same breath as not to be heard: "Stop listening, and set a timer for ten minutes."
//!
//! The good night is an answer of its own ([`crate::unheard`]), and the ears shut at its last word: held open until the talk was
//! through with the rest, for 8 s and more where its service hangs, they made that line untrue (the Lead, 29 Dec). So the
//! rest is answered apart from it. Neither the sleep ends that nor a newer line, a name that wakes the lamp among them, and
//! nobody waits for it. What it has to tell is said once the lamp sleeps, as a reminder is (contract 0.367).
//!
//! They hear what was done, or that it wasn't: no timer is lost in silence (sim-2's cases, the same day).

use crate::model::Call;
use crate::{Answer, MOST_ROUNDS, Mind, app_tools, marks, tasks, undone, unheard};
use crate::{Line, acts, model::Ask, written_note};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::mpsc;

/// The turn of such an answer: no newer line ends it.
pub(crate) const APART: u64 = u64::MAX;

/// What the next answer is told where the talk failed at it.
const BROKE_OFF: &str = "your answer to that broke off. What you did of it stands among what you did; the rest isn't done. You told \
    them that you may not have done all, and that you tell them once they call you.";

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
        let line = line.clone();
        tokio::spawn(async move { mind.apart(line, ask, offers, apart, words).await });
    }

    async fn apart(
        self: Arc<Self>,
        line: Line,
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
        let over = self.rounds_apart(&line, ask, &offers, &mut answer).await;
        if !over {
            // "Call me, and I'll tell you": what was done the next answer is told as ever, and this beside it.
            let id = answer.ask_id(0);
            let what =
                "what else they asked in the breath in which they sent you to sleep".to_owned();
            self.held.acted(&line.line, (&id, id.clone()), what);
            self.held
                .not_done(&line.line, &id, "broke_off", Some(BROKE_OFF));
            self.send(&mut answer, self.broke_off(&line.line)).await;
        }
        answer.out = mpsc::channel(1).0;
        let words = heard.await.unwrap_or_default();
        eprintln!(
            "pai-mind: line {}: what else they asked: {} calls, {}{}",
            line.line,
            answer.called,
            if words.trim().is_empty() {
                "nothing to tell"
            } else {
                "told"
            },
            if over { "" } else { ", and the model failed" }
        );
        let mut decision = answer.begun();
        decision.said = !words.trim().is_empty()
            && self
                .say_asleep((&decision.id, &line.line), words.trim().to_owned())
                .await;
        if decision.said || !decision.acts.is_empty() {
            self.told(
                &answer.telling,
                &decision,
                crate::ended::WHOLE,
                &answer.text,
            );
            self.publish(decision).await;
        }
    }

    /// The rounds of it: whether the model came to an end.
    async fn rounds_apart(
        &self,
        line: &Line,
        mut ask: Ask,
        (settings, skills, apps, paged): &Offers,
        answer: &mut Answer,
    ) -> bool {
        for _ in 0..MOST_ROUNDS {
            answer.told = answer.text.len();
            answer.marks.offered(&ask.tools);
            let Ok(asked) = self.round(APART, ask.clone(), None, answer, None).await else {
                return false;
            };
            let beside = std::mem::take(&mut answer.beside);
            let asked: Vec<Call> = (asked.into_iter())
                .filter(|call| call.name != NOTHING_ELSE)
                .collect();
            if asked.is_empty() {
                self.send_bits(answer, beside).await;
                let written = std::mem::take(&mut answer.written);
                if written.is_empty() {
                    return true;
                }
                ask.messages.push(written_note(&written, &ask.tools));
                continue;
            }
            let calls: Vec<Call> = (asked.iter())
                .map(|call| acts::as_run(call.clone(), skills))
                .collect();
            let mut results = self
                .act(
                    APART,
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
                    return true;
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
        }
        false
    }
}
