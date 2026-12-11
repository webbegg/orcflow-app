//! Reading `FLOW.md`, and writing an edit without losing a line a session wrote in between.
//!
//! A session (planning, say) and devflow both write the file. Devflow keeps the bytes it read;
//! before it writes, it reads the file again and writes only if the bytes are the same (the
//! mtime is not trusted: two writes can share a tick). If they differ, it applies its edit once
//! more, to the new bytes; if those change too, it gives up and reports it. The write itself goes
//! through `sleipnir_settings::durable`, so a crash leaves the old file or the new one.

use std::hash::{DefaultHasher, Hasher};
use std::io;
use std::path::Path;

use super::doc::FlowDoc;

/// What was read: the bytes, their [`hash`], and the parsed document.
#[derive(Clone, Debug)]
pub struct Read {
    pub bytes: Vec<u8>,
    pub hash: u64,
    pub doc: FlowDoc,
}

impl Read {
    fn new(bytes: Vec<u8>) -> io::Result<Read> {
        let text = std::str::from_utf8(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let doc = FlowDoc::parse(text);
        Ok(Read { hash: hash(&bytes), doc, bytes })
    }
}

/// Why [`save`] wrote nothing.
#[derive(Debug)]
pub enum SaveError {
    /// Reading or writing failed, or the file is not UTF-8.
    Io(io::Error),
    /// The file changed under devflow twice in a row.
    Changed,
}

impl From<io::Error> for SaveError {
    fn from(e: io::Error) -> Self {
        SaveError::Io(e)
    }
}

/// A hash of `bytes`, the same in every run (D21 compares these, not mtimes).
pub fn hash(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    h.write(bytes);
    h.finish()
}

/// Reads `path` as a flow document.
pub fn read(path: &Path) -> io::Result<Read> {
    Read::new(std::fs::read(path)?)
}

/// Applies `edit` to what `read` holds and writes it to `path`, unless the file changed since:
/// then `edit` is applied once more to the new bytes. Returns what is on disk now.
pub fn save(path: &Path, read: &Read, edit: impl FnMut(&mut FlowDoc)) -> Result<Read, SaveError> {
    save_with(path, read, edit, || {})
}

/// [`save`], running `between` after each edit and before the file is read again: the moment
/// another writer could slip in. Tests use it to be that writer.
pub fn save_with(path: &Path, read: &Read, mut edit: impl FnMut(&mut FlowDoc), mut between: impl FnMut()) -> Result<Read, SaveError> {
    let mut base = read.clone();
    for _ in 0..2 {
        let mut doc = base.doc.clone();
        edit(&mut doc);
        let text = doc.to_text();
        between();
        let now = std::fs::read(path)?;
        if now == base.bytes {
            sleipnir_settings::durable::write(path, text.as_bytes())?;
            return Ok(Read::new(text.into_bytes())?);
        }
        base = Read::new(now)?;
    }
    Err(SaveError::Changed)
}
