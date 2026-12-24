//! `pai-lamps` itself: the socket, the bus, and between them [`pai_lamps::link`] and
//! [`pai_lamps::invitations`] (docs/lamps.md). It reports facts and decides nothing.
mod program;

use std::{io, path::PathBuf};

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let root = match (args.next(), args.next(), args.next()) {
        (Some(flag), Some(path), None)
            if flag == "--bus-root" && std::path::Path::new(&path).is_absolute() =>
        {
            PathBuf::from(path)
        }
        _ => return Err(io::Error::other("usage: pai-lamps --bus-root ABSOLUTE_DIR")),
    };
    program::run(root)
}
