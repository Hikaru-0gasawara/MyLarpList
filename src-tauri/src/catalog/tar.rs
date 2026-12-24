//! Reading a tar as it arrives, one file after the other. The names in it never become paths: nothing is written to the disk by them.

use std::io::{self, Read};

const BLOCK: usize = 512;

/// Reads as the file it stands at, up to the end of that file.
pub struct Tar<R> {
    inner: R,
    left: u64,
    /// The zeros after the file, up to a whole block.
    pad: u64,
}

fn bad() -> io::Error {
    io::Error::from(io::ErrorKind::InvalidData)
}

/// A number written in octal, with spaces or zeros around it. A size over 8 GB does not fit so: it is in binary, after a first byte of 128.
fn number(field: &[u8]) -> io::Result<u64> {
    if let [128, rest @ ..] = field {
        let n = rest.iter().try_fold(0u64, |n, b| n.checked_mul(256).map(|n| n + u64::from(*b)));
        return n.filter(|n| *n < 1 << 50).ok_or_else(bad);
    }
    let text = std::str::from_utf8(field).map_err(|_| bad())?;
    u64::from_str_radix(text.trim_matches(['\0', ' ']), 8).map_err(|_| bad())
}

impl<R: Read> Tar<R> {
    pub fn new(inner: R) -> Tar<R> {
        Tar { inner, left: 0, pad: 0 }
    }

    /// Goes to the next file, past what was not read of this one, and answers its name. `None`: the tar ended well.
    pub fn next_file(&mut self) -> io::Result<Option<String>> {
        loop {
            let rest = self.left + self.pad;
            if io::copy(&mut self.inner.by_ref().take(rest), &mut io::sink())? < rest {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            (self.left, self.pad) = (0, 0);
            let mut head = [0u8; BLOCK];
            self.inner.read_exact(&mut head)?;
            if head.iter().all(|b| *b == 0) {
                return Ok(None);
            }
            // The sum of the header, with its own field taken as spaces.
            let sum: u64 = head.iter().enumerate().map(|(i, b)| if (148..156).contains(&i) { 32 } else { u64::from(*b) }).sum();
            if number(&head[148..156])? != sum {
                return Err(bad());
            }
            self.left = number(&head[124..136])?;
            self.pad = self.left.next_multiple_of(BLOCK as u64) - self.left;
            // Folders, links, and the longer names and notes that some writers put before a file.
            // shortcut: a name over 100 letters is read cut, read the notes before it if a dump ever has one.
            if matches!(head[156], b'0' | 0) {
                let name = head[..100].split(|b| *b == 0).next().unwrap_or_default();
                return Ok(Some(String::from_utf8_lossy(name).trim_start_matches("./").to_string()));
            }
        }
    }

    /// Reads what is after the last file asked for: what packed the tar has its check sum at the end, and says there that all of it was right.
    pub fn finish(mut self) -> io::Result<()> {
        while self.next_file()?.is_some() {}
        io::copy(&mut self.inner, &mut io::sink()).map(drop)
    }
}

impl<R: Read> Read for Tar<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let most = buf.len().min(usize::try_from(self.left).unwrap_or(usize::MAX));
        let n = self.inner.read(&mut buf[..most])?;
        if n == 0 && most > 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= n as u64;
        Ok(n)
    }
}

/// For the tests of the importers: a tar of these files.
#[cfg(test)]
pub fn tar_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = vec![];
    for (name, bytes) in files {
        out.extend(head_of(name, bytes.len(), b'0'));
        out.extend(*bytes);
        out.resize(out.len().next_multiple_of(BLOCK), 0);
    }
    out.resize(out.len() + 2 * BLOCK, 0);
    out
}

#[cfg(test)]
fn head_of(name: &str, size: usize, kind: u8) -> [u8; BLOCK] {
    let mut head = [0u8; BLOCK];
    head[..name.len()].copy_from_slice(name.as_bytes());
    head[124..135].copy_from_slice(format!("{size:011o}").as_bytes());
    head[148..156].fill(b' ');
    head[156] = kind;
    let sum: u64 = head.iter().map(|b| u64::from(*b)).sum();
    head[148..154].copy_from_slice(format!("{sum:06o}").as_bytes());
    head[154] = 0;
    head
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(tar: &mut Tar<&[u8]>) -> String {
        let mut out = String::new();
        tar.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn each_file_is_read_to_its_own_end() {
        let bytes = tar_of(&[("./TIMESTAMP", b"today"), ("db/empty", b""), ("db/skipped", &[b'x'; 1300]), ("db/last", &[b'y'; 512])]);
        let mut tar = Tar::new(bytes.as_slice());
        assert_eq!(tar.next_file().unwrap().as_deref(), Some("TIMESTAMP"));
        assert_eq!(text(&mut tar), "today");
        assert_eq!(tar.next_file().unwrap().as_deref(), Some("db/empty"));
        assert_eq!(text(&mut tar), "");
        assert_eq!(tar.next_file().unwrap().as_deref(), Some("db/skipped"));
        assert_eq!(tar.next_file().unwrap().as_deref(), Some("db/last"), "what was not read is passed over");
        assert_eq!(text(&mut tar).len(), 512);
        assert_eq!(tar.next_file().unwrap(), None);
    }

    #[test]
    fn a_folder_or_a_note_is_not_a_file() {
        let mut bytes = head_of("db/", 0, b'5').to_vec();
        bytes.extend(head_of("PaxHeader", 5, b'x'));
        bytes.extend(b"notes");
        bytes.resize(3 * BLOCK, 0);
        bytes.extend(tar_of(&[("db/vn", b"v1")]));
        let mut tar = Tar::new(bytes.as_slice());
        assert_eq!(tar.next_file().unwrap().as_deref(), Some("db/vn"));
        assert_eq!(text(&mut tar), "v1");
    }

    #[test]
    fn a_size_over_8_gb_is_read_and_a_silly_one_is_not() {
        let mut field = [0u8; 12];
        (field[0], field[7]) = (128, 3);
        assert_eq!(number(&field).unwrap(), 3 << 32);
        assert_eq!(number(b"00000001750\0").unwrap(), 1000);
        field[1..].fill(255);
        assert!(number(&field).is_err());
        assert!(number(b"not a number").is_err());
    }

    #[test]
    fn a_cut_or_broken_tar_is_an_error() {
        let whole = tar_of(&[("db/vn", &[b'x'; 900])]);
        let cut = |at: usize| {
            let mut tar = Tar::new(&whole[..at]);
            tar.next_file().and_then(|_| tar.read_to_end(&mut vec![])).and_then(|_| tar.next_file())
        };
        assert!(cut(whole.len()).is_ok());
        // In the header, in the file, in the zeros after it, and before the zeros that end the tar.
        for at in [100, 1000, 1500, 1536] {
            assert!(cut(at).is_err(), "cut at {at}");
        }
        let mut broken = whole.clone();
        broken[0] = b'X';
        assert!(Tar::new(broken.as_slice()).next_file().is_err(), "the sum of the header does not match");
    }
}
