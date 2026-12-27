//! Whether an agent that ended its turn on a computer ended it with a question (contract 0.485).
//!
//! `pai-tasks` sees the turn end, and nothing in that says whether "May I delete the two?" or "Both are
//! deleted." was the last of it. So the talk reads that last word once, before anybody is told of it, and
//! gives `pai-tasks` what it read. The work then stands on `tasks/progress` for everybody as it is: waiting
//! for the person, or done. Until then its news waits. With no answer from the model, or none from
//! `pai-tasks`, it is told as it stands.

use std::collections::BTreeMap;
use std::sync::Arc;

use pai_msgs::{TaskWork, TasksProgress, WorkStatus};
use serde_json::json;
use tokio::runtime::Handle;

use crate::acts::WORK_ASKS;
use crate::{Mind, clock};

/// The last words being read, by store, work and word.
#[derive(Default)]
pub(crate) struct LastWords(BTreeMap<(String, u64, u64), Reading>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// Under way, or given to `pai-tasks`, whose next word of the work has it.
    Known,
    /// Nobody could say.
    Nobody,
}

/// The last word of `work` that nobody has read yet: its number.
fn unread(work: &TaskWork) -> Option<u64> {
    work.asks.filter(|_| work.status == WorkStatus::Done)
}

impl Mind {
    /// Reads, each once, the last words in `now` of which nobody knows whether they ask something.
    pub(crate) fn read_last_words(self: &Arc<Self>, now: &TasksProgress, on: &Handle) {
        let Ok(mut all) = self.last_words.lock() else {
            return;
        };
        let there = |work: &TaskWork| Some((now.store_id.clone(), work.id, unread(work)?));
        let there: Vec<_> = now.tasks.iter().filter_map(there).collect();
        all.0.retain(|key, _| there.contains(key));
        for key in there {
            if all.0.contains_key(&key) {
                continue;
            }
            all.0.insert(key.clone(), Reading::Known);
            let mind = self.clone();
            on.spawn(async move {
                if mind.read_last_word(&key).await.is_none()
                    && let Ok(mut all) = mind.last_words.lock()
                    && let Some(one) = all.0.get_mut(&key)
                {
                    *one = Reading::Nobody;
                }
            });
        }
    }

    /// Reads one, and has `pai-tasks` keep whether it asks them something. None when either gives no answer.
    async fn read_last_word(&self, (store, id, word): &(String, u64, u64)) -> Option<()> {
        let (id, word) = (*id, *word);
        let actors = self.actors.clone();
        let said = move || crate::owed::question(actors.as_ref(), id, word);
        let (said, _, ended) = tokio::task::spawn_blocking(said).await.ok()??;
        if !ended {
            return None;
        }
        let asked = self.model.ask(crate::asked_first::to_ask(&said));
        let asks = crate::asked_first::asks_them(asked).await?;
        let actors = self.actors.clone();
        let body = json!({"store_id": store, "id": id, "word": word, "asks": asks});
        let given = move || {
            let call = crate::owed::work_call("asks", id, word, clock::now_us());
            actors.ask(WORK_ASKS, &call, &body)
        };
        match tokio::task::spawn_blocking(given).await.ok()? {
            Ok(_) => {
                eprintln!("pai-mind: work {id}: its last word asks them something: {asks}");
                Some(())
            }
            Err(why) => {
                eprintln!("pai-mind: work {id}: pai-tasks didn't take whether it asks: {why}");
                None
            }
        }
    }

    /// Whether the last word of `work` is being read, so that how it stands is still to come.
    pub(crate) fn being_read(&self, store_id: &str, work: &TaskWork) -> bool {
        unread(work).is_some_and(|word| {
            let key = (store_id.to_owned(), work.id, word);
            (self.last_words.lock()).is_ok_and(|all| all.0.get(&key) == Some(&Reading::Known))
        })
    }

    /// Whether word `word` of work `id` is known to be a question that waits for them.
    pub(crate) fn known_to_ask(&self, id: u64, word: u64) -> bool {
        self.works.lock().is_ok_and(|works| {
            let mut tasks = works.iter().flat_map(|now| &now.tasks);
            tasks.any(|work| work.id == id && work.waits_with() == Some(word))
        })
    }
}
