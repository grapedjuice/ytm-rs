//! What the app and its Sing worker say to each other over the worker's stdin and stdout.
//! Little-endian. The worker first answers with `READY` (or `ERROR`). Each request is one
//! stereo segment, planar (all of the left channel, then the right), at the song's rate.
//! The answer is the segment's vocal, the same length and layout.

use std::io::{self, Read, Write};

const READY: &[u8; 4] = b"SRDY";
const ERROR: &[u8; 4] = b"SERR";
const REQUEST: &[u8; 4] = b"SREQ";
const VOCAL: &[u8; 4] = b"SVOC";

/// Longest segment either side accepts: two minutes at 96 kHz, far above any model's.
const MAX_FRAMES: usize = 96_000 * 120;
const MAX_ERROR: usize = 64 * 1024;

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

fn read_u32(r: &mut impl Read) -> io::Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_tag(r: &mut impl Read) -> io::Result<[u8; 4]> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(b)
}

fn write_samples(w: &mut impl Write, s: &[f32]) -> io::Result<()> {
    let mut buf = Vec::with_capacity(s.len() * 4);
    for v in s {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    w.write_all(&buf)
}

fn read_samples(r: &mut impl Read, n: usize) -> io::Result<Vec<f32>> {
    let mut buf = vec![0u8; n * 4];
    r.read_exact(&mut buf)?;
    Ok(buf.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect())
}

fn write_error(w: &mut impl Write, msg: &str) -> io::Result<()> {
    let msg = &msg.as_bytes()[..msg.len().min(MAX_ERROR)];
    w.write_all(ERROR)?;
    w.write_all(&(msg.len() as u32).to_le_bytes())?;
    w.write_all(msg)?;
    w.flush()
}

fn read_error(r: &mut impl Read) -> io::Result<io::Error> {
    let n = read_u32(r)? as usize;
    if n > MAX_ERROR {
        return Err(bad("sing: error message too long"));
    }
    let mut b = vec![0; n];
    r.read_exact(&mut b)?;
    Ok(io::Error::other(String::from_utf8_lossy(&b).into_owned()))
}

/// The worker is ready: its model loaded on `ep` (see `client::Ep::code`).
pub fn write_ready(w: &mut impl Write, ep: u32) -> io::Result<()> {
    w.write_all(READY)?;
    w.write_all(&ep.to_le_bytes())?;
    w.flush()
}

pub fn write_failed(w: &mut impl Write, msg: &str) -> io::Result<()> {
    write_error(w, msg)
}

/// The worker's first word: the execution provider it runs on, or what went wrong.
pub fn read_ready(r: &mut impl Read) -> io::Result<u32> {
    match &read_tag(r)? {
        READY => read_u32(r),
        ERROR => Err(read_error(r)?),
        _ => Err(bad("sing: not a worker")),
    }
}

pub fn write_request(w: &mut impl Write, rate: u32, l: &[f32], r: &[f32]) -> io::Result<()> {
    if l.len() != r.len() || l.len() > MAX_FRAMES {
        return Err(bad("sing: bad segment"));
    }
    w.write_all(REQUEST)?;
    w.write_all(&rate.to_le_bytes())?;
    w.write_all(&(l.len() as u32).to_le_bytes())?;
    write_samples(w, l)?;
    write_samples(w, r)?;
    w.flush()
}

/// A segment to separate: its sample rate, and its left and right channels.
pub type Request = (u32, Vec<f32>, Vec<f32>);

/// The next segment to separate, or `None` once the app closed the pipe.
pub fn read_request(r: &mut impl Read) -> io::Result<Option<Request>> {
    let tag = match read_tag(r) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    };
    if &tag != REQUEST {
        return Err(bad("sing: bad request"));
    }
    let rate = read_u32(r)?;
    let n = read_u32(r)? as usize;
    if n > MAX_FRAMES || rate == 0 {
        return Err(bad("sing: bad request"));
    }
    let left = read_samples(r, n)?;
    let right = read_samples(r, n)?;
    Ok(Some((rate, left, right)))
}

pub fn write_vocal(w: &mut impl Write, l: &[f32], r: &[f32]) -> io::Result<()> {
    w.write_all(VOCAL)?;
    w.write_all(&(l.len() as u32).to_le_bytes())?;
    write_samples(w, l)?;
    write_samples(w, r)?;
    w.flush()
}

/// The vocal for a request of `frames`, or the worker's error.
pub fn read_vocal(r: &mut impl Read, frames: usize) -> io::Result<(Vec<f32>, Vec<f32>)> {
    match &read_tag(r)? {
        VOCAL => {
            let n = read_u32(r)? as usize;
            if n != frames {
                return Err(bad("sing: vocal of the wrong length"));
            }
            Ok((read_samples(r, n)?, read_samples(r, n)?))
        }
        ERROR => Err(read_error(r)?),
        _ => Err(bad("sing: bad answer")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn a_request_and_its_vocal_round_trip() {
        let (l, r) = (vec![0.25, -1.0, 0.5], vec![1e-7, 0.0, -0.125]);
        let mut buf = Vec::new();
        write_request(&mut buf, 48_000, &l, &r).unwrap();
        write_request(&mut buf, 44_100, &[], &[]).unwrap();
        let mut c = Cursor::new(buf);
        assert_eq!(read_request(&mut c).unwrap(), Some((48_000, l.clone(), r.clone())));
        assert_eq!(read_request(&mut c).unwrap(), Some((44_100, vec![], vec![])));
        // The app closing the pipe ends the worker cleanly.
        assert_eq!(read_request(&mut c).unwrap(), None);

        let mut buf = Vec::new();
        write_vocal(&mut buf, &r, &l).unwrap();
        assert_eq!(read_vocal(&mut Cursor::new(&buf), 3).unwrap(), (r, l));
        // An answer that doesn't fit the request is refused, not misread.
        assert!(read_vocal(&mut Cursor::new(&buf), 4).is_err());
    }

    #[test]
    fn errors_and_cut_off_pipes_are_errors() {
        let mut buf = Vec::new();
        write_ready(&mut buf, 1).unwrap();
        assert_eq!(read_ready(&mut Cursor::new(&buf)).unwrap(), 1);

        let mut buf = Vec::new();
        write_failed(&mut buf, "DirectML: device removed").unwrap();
        let e = read_ready(&mut Cursor::new(&buf)).unwrap_err();
        assert!(e.to_string().contains("device removed"));
        assert!(read_vocal(&mut Cursor::new(&buf), 1).unwrap_err().to_string().contains("device removed"));

        // A worker that crashed mid-answer: an error, never a short vocal.
        let mut buf = Vec::new();
        write_vocal(&mut buf, &[1.0; 8], &[1.0; 8]).unwrap();
        buf.truncate(buf.len() - 3);
        assert!(read_vocal(&mut Cursor::new(&buf), 8).is_err());
        // Nothing at all (the worker died before answering).
        assert!(read_ready(&mut Cursor::new(Vec::new())).is_err());
        // Garbage.
        assert!(read_ready(&mut Cursor::new(b"HELLO WORLD".to_vec())).is_err());
        assert!(read_request(&mut Cursor::new(b"SREQ\x00\x00\x00\x00\x01\x00\x00\x00".to_vec())).is_err());
    }
}
