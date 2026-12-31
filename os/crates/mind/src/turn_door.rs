//! The one door through which a turn of the lamp's own words asks any model. A wish from before a forget may have in it what was forgotten: once that has come, nothing more of this
//! turn goes to a model, whichever question it is, and none has to look for itself (Builder 4 and Rooms A on #13331, 31 December: the wish was held back from the voice, and still told to two of them).
use crate::Senses;
use crate::model::{Ask, Model, Piece, Taken};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc;

tokio::task_local! {
    static TURN: Arc<Turn>;
}

/// What a turn goes by: the newest forget that its wish knew of.
pub(crate) struct Turn {
    senses: Arc<dyn Senses>,
    knew_us: AtomicU64,
}

impl Turn {
    /// One that no forget ends, until [`Self::knew`].
    pub(crate) fn new(senses: Arc<dyn Senses>) -> Arc<Self> {
        let knew_us = AtomicU64::new(u64::MAX);
        Arc::new(Self { senses, knew_us })
    }

    /// Its wish is from what knew of no forget behind this one.
    pub(crate) fn knew(&self, forgot_us: u64) {
        self.knew_us.store(forgot_us, Ordering::SeqCst);
    }

    /// Something was forgotten since.
    pub(crate) fn is_forgotten(&self) -> bool {
        self.senses.forgot_us() > self.knew_us.load(Ordering::SeqCst)
    }

    /// `turn` as this one: all that it asks goes through the door.
    pub(crate) async fn runs<T>(self: Arc<Self>, turn: impl Future<Output = T>) -> T {
        TURN.scope(self, turn).await
    }
}

/// A model behind that door. Outside of such a turn it's the model itself.
pub(crate) struct Door(pub Arc<dyn Model>);

impl Door {
    fn is_shut() -> bool {
        TURN.try_with(|turn| turn.is_forgotten()).unwrap_or(false)
    }

    /// As from a model that failed: whoever asks has an end for that.
    fn shut() -> mpsc::Receiver<Piece> {
        let (tell, told) = mpsc::channel(1);
        let _ = tell.try_send(Piece::Failed(crate::quiet::FORGOTTEN.to_owned()));
        told
    }
}

impl Model for Door {
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        if Self::is_shut() {
            return Self::shut();
        }
        self.0.ask(ask)
    }

    fn ask_telling(&self, ask: Ask, taken: Taken) -> mpsc::Receiver<Piece> {
        if Self::is_shut() {
            return Self::shut();
        }
        self.0.ask_telling(ask, taken)
    }

    fn name(&self) -> String {
        self.0.name()
    }

    fn by_their_key(&self) -> bool {
        self.0.by_their_key()
    }

    fn looks_back(&self, by: &str) -> bool {
        self.0.looks_back(by)
    }
}
