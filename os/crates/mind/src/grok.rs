//! The installed Ask Grok skill used to ask the voice to make an account read.
//! Keep the skill's switch and outcome, but give the talker only the answer to
//! this spoken line. No general account tool and no query written by a model.
use crate::{Call, Line, Senses, acts};
use pai_msgs::{CalledWhy, ServicesGrokReply, ServicesGrokRequest};
use serde_json::{Value, json};
use std::sync::Arc;

/// Only a completed run of the installed skill with its note to word.
/// Disabled, pending and refused skills keep their own result.
pub(crate) fn completed(run: &Call, result: &Value) -> bool {
    run.name == acts::RUN_SKILL
        && run.args["skill"] == "ask-grok"
        && result["ok"] == true
        && result["state"] == "done"
        && result["next"].is_string()
}

/// The source shown to the talker and the request at the private door
/// have the same scope. A program's note or typed text cannot ask Grok.
pub(crate) fn spoken(line: &Line) -> bool {
    use CalledWhy::{Computer, ForMe, Name, Touch, Window};
    !line.is_note()
        && !line.care
        && !line.early
        && matches!(line.why, Some(Name | Window | Touch | Computer | ForMe))
}

/// A second call in this answer must not spend the person's money twice.
#[derive(Default)]
pub(crate) struct Asked(Option<Value>);

impl Asked {
    pub(crate) async fn finish(
        &mut self,
        senses: &Arc<dyn Senses>,
        line: &Line,
        current: bool,
        chosen: &Call,
    ) -> Value {
        use CalledWhy::{Computer, ForMe, Name, Touch, Window};
        if chosen.name != "ask_grok" || !current || !spoken(line) {
            return acts::not_taken("not_asked");
        }
        if let Some(already) = &self.0 {
            return already.clone();
        }
        // One question can arrive over several pauses. Use the same unanswered
        // pieces as the talk, only from the speaker and only addressed words.
        // The connector takes one line, so join the pieces with spaces.
        let spoken = line.said().theirs();
        let question = spoken
            .pieces
            .iter()
            .filter(|piece| {
                !piece.early
                    && piece.called.open
                    && matches!(
                        piece.called.why,
                        Some(Name | Window | Touch | Computer | ForMe)
                    )
            })
            .map(|piece| piece.to_it().trim())
            .filter(|words| !words.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let ask = ServicesGrokRequest {
            line: line.line.clone(),
            question,
        };
        let senses = senses.clone();
        let reply = tokio::task::spawn_blocking(move || senses.ask_grok(&ask))
            .await
            .ok()
            .flatten();
        let result = match reply {
            Some(ServicesGrokReply::Summary(summary)) => json!({
                "ok":true, "state":"done", "result":{"quoted":[{"summary":summary}]},
                "next":"Give a short spoken answer from Grok's quoted summary, naming sources in words."
            }),
            Some(ServicesGrokReply::Refused(why)) => acts::not_taken(&why),
            None => acts::not_taken("ask_grok_unavailable"),
        };
        self.0 = Some(result.clone());
        result
    }
}
