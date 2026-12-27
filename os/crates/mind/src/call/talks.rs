//! The talk's model as a judge, and what is known of it: whether it answered when it was last asked. While it does, it
//! alone is asked. Once it gave no answer the judge's own model is asked beside it, and the first of the two with an answer
//! counts: whoever speaks to the lamp waits for one model, and not for a refusal and then another. It is asked on all the
//! same, so its own next answer is what tells that it is back.
use crate::for_me::NoAnswer;
use crate::model::Model;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone)]
pub struct Talks {
    pub(super) model: Arc<dyn Model>,
    /// It gave no answer when it was last asked.
    away: Arc<AtomicBool>,
}

impl Talks {
    pub fn new(model: Arc<dyn Model>) -> Self {
        Self {
            model,
            away: Arc::default(),
        }
    }

    /// What `theirs`, asked of the talk's model, says, or `own`, asked of the judge's, where that one gives no answer.
    pub(super) async fn first<T, F, O>(
        &self,
        theirs: impl FnOnce(Arc<dyn Model>) -> F,
        own: impl FnOnce() -> O,
    ) -> Result<T, NoAnswer>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, NoAnswer>> + Send + 'static,
        O: Future<Output = Result<T, NoAnswer>>,
    {
        let theirs = theirs(Arc::clone(&self.model));
        if !self.away.load(Ordering::Relaxed) {
            let said = theirs.await;
            return if self.gave_none(&said) {
                own().await
            } else {
                said
            };
        }
        // On its own: it is heard to its end also when the other has answered.
        let known = self.clone();
        let mut theirs = tokio::spawn(async move {
            let said = theirs.await;
            known.gave_none(&said);
            said
        });
        let mut own = std::pin::pin!(own());
        tokio::select! {
            said = &mut own => match said {
                Ok(said) => Ok(said),
                Err(why) => match theirs.await {
                    Ok(Ok(said)) => Ok(said),
                    _ => Err(why),
                },
            },
            said = &mut theirs => match said {
                Ok(Ok(said)) => Ok(said),
                _ => own.await,
            },
        }
    }

    /// Whether that was no answer at all, kept for the next question. The journal has it when it changes.
    fn gave_none<T>(&self, said: &Result<T, NoAnswer>) -> bool {
        let why = said.as_ref().err().filter(|why| !why.in_reach());
        let was = self.away.swap(why.is_some(), Ordering::Relaxed);
        match why {
            Some(why) if !was => eprintln!(
                "pai-call: the talk's model gave no answer ({}): the judge's own is asked \
                 beside it until it does",
                why.0
            ),
            None if was => eprintln!("pai-call: the talk's model answers again"),
            _ => {}
        }
        why.is_some()
    }
}

#[cfg(test)]
mod tests;
