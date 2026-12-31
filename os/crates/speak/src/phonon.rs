//! Phonon, the voice that is made on the lamp itself (`docs/phonon.md`): a sentence to `pai-phonon`'s
//! socket, its sound back in frames. Closing the connection ends it there too.
use crate::service::Fault;
use pai_msgs::phonon::{Head, head, request};
use std::{path::Path, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    time::timeout,
};

/// For it to send anything more: it makes sound faster than it plays.
const STALL: Duration = Duration::from_secs(4);

#[derive(Debug)]
pub struct Frames(UnixStream);

impl Frames {
    /// Ask for the sound of `text` in `voice`.
    pub async fn ask(socket: &Path, text: &str, voice: &str) -> Result<Self, Fault> {
        let mut stream = UnixStream::connect(socket).await.map_err(|_| Fault::Lost)?;
        let asked = stream.write_all(request(text, voice).as_bytes()).await;
        asked.map(|()| Self(stream)).map_err(|_| Fault::Lost)
    }

    /// The next frame's sound; none at its end.
    pub async fn next(&mut self) -> Result<Option<Vec<i16>>, Fault> {
        let mut length = [0; 4];
        self.read(&mut length).await?;
        let samples = match head(length) {
            Head::End => return Ok(None),
            Head::Failed => return Err(Fault::NoSound),
            Head::Samples(samples) => samples,
        };
        let mut bytes = vec![0; samples * 2];
        self.read(&mut bytes).await?;
        let samples = bytes.chunks_exact(2);
        Ok(Some(
            samples
                .map(|two| i16::from_le_bytes([two[0], two[1]]))
                .collect(),
        ))
    }

    async fn read(&mut self, bytes: &mut [u8]) -> Result<(), Fault> {
        match timeout(STALL, self.0.read_exact(bytes)).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(_)) => Err(Fault::Lost),
            Err(_) => Err(Fault::Slow),
        }
    }
}
