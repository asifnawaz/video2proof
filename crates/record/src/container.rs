//! What a video file is, by its content. Decided before ffmpeg sees the file.
//!
//! ffmpeg picks a reader by looking into a file, and some readers (DASH, HLS, ffconcat, SDP, image lists) open whatever
//! other files their text names. So a file is taken only when its first bytes say MP4/MOV or Matroska/WebM, ffmpeg is
//! told to use that one reader, and a MOV or MP4 whose tracks keep their pictures in another file is refused.
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

type R<T> = Result<T, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    /// ISO base media and QuickTime: mp4, mov
    Mov,
    /// EBML: mkv, webm
    Matroska,
}
impl Container {
    /// The name of the one reader of ffmpeg that may open the file.
    pub fn demuxer(self) -> &'static str {
        match self {
            Container::Mov => "mov",
            Container::Matroska => "matroska",
        }
    }
    /// The names of that reader as ffmpeg lists them.
    pub fn whitelist(self) -> &'static str {
        match self {
            Container::Mov => "mov,mp4,m4a,3gp,3g2,mj2",
            Container::Matroska => "matroska,webm",
        }
    }
}

const TAKES: &str = "Taken are MP4, MOV, WebM and Matroska files that hold their own pictures. \
    A playlist, a manifest, a list of files or a picture is not taken, whatever its name ends with";
const REMUX: &str = "Write it into one file first: ffmpeg -i IN -c copy OUT.mp4";
/// A header larger than this is not that of a film that anybody checks.
const MOST_HEADER: u64 = 1 << 29;
const MOST_BOXES: usize = 1_000_000;

/// Reads the kind of container, and refuses a file that is none of ours or that refers to other files.
pub fn container(path: &Path) -> R<Container> {
    let mut f = File::open(path).map_err(|e| format!("cannot open the file: {e}"))?;
    let len = f.metadata().map_err(|e| format!("cannot read the size of the file: {e}"))?.len();
    let mut head = Vec::new();
    f.by_ref().take(4096).read_to_end(&mut head).map_err(|e| format!("cannot read the file: {e}"))?;
    if head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return match doc_type(&head).as_deref() {
            Some("webm" | "matroska") => Ok(Container::Matroska),
            _ => Err(format!("this is an EBML file, but neither WebM nor Matroska. {TAKES}")),
        };
    }
    let first: [u8; 4] = head.get(4..8).and_then(|b| b.try_into().ok()).unwrap_or_default();
    if !matches!(&first, b"ftyp" | b"moov" | b"mdat" | b"wide" | b"free" | b"skip" | b"pnot") {
        return Err(format!("this is not a video file by its content. {TAKES}"));
    }
    own_pictures(&mut f, len)?;
    Ok(Container::Mov)
}

/// The DocType of an EBML header.
fn doc_type(b: &[u8]) -> Option<String> {
    let (size, mut at) = vint(b, 4)?;
    let end = at.checked_add(usize::try_from(size).ok()?)?.min(b.len());
    while at < end {
        // an element id keeps its length marker; ids of a header have 1 to 4 bytes
        let n = b.get(at)?.leading_zeros() as usize + 1;
        let id = b.get(at..at.checked_add(n)?)?;
        let (size, from) = vint(b, at + n)?;
        let to = from.checked_add(usize::try_from(size).ok()?)?;
        if id == [0x42, 0x82] {
            let s = String::from_utf8_lossy(b.get(from..to)?);
            return Some(s.trim_end_matches('\0').to_string());
        }
        at = to;
    }
    None
}
/// An EBML number: its value, and where the next thing starts.
fn vint(b: &[u8], at: usize) -> Option<(u64, usize)> {
    let first = *b.get(at)?;
    let n = first.leading_zeros() as usize + 1;
    if n > 8 {
        return None;
    }
    let low = (first as u64) & ((1u64 << (8 - n)) - 1);
    let v = b.get(at + 1..at + n)?.iter().fold(low, |v, x| v << 8 | *x as u64);
    Some((v, at + n))
}

/// Walks the top boxes of a file and looks into every moov.
fn own_pictures(f: &mut File, len: u64) -> R<()> {
    let bad = |e: std::io::Error| format!("cannot read the file: {e}");
    let (mut at, mut found, mut count) = (0u64, false, 0);
    while at + 8 <= len {
        count += 1;
        if count > MOST_BOXES {
            return Err("the file has more than a million parts. It is damaged".into());
        }
        f.seek(SeekFrom::Start(at)).map_err(bad)?;
        let mut h = [0u8; 16];
        f.read_exact(&mut h[..8]).map_err(bad)?;
        let mut size = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as u64;
        let mut start = 8;
        if size == 1 {
            if at + 16 > len {
                break;
            }
            f.read_exact(&mut h[8..]).map_err(bad)?;
            size = u64::from_be_bytes(h[8..16].try_into().expect("eight bytes"));
            start = 16;
        }
        let end = if size == 0 { Some(len) } else { at.checked_add(size) };
        let (Some(end), true) = (end, size == 0 || size >= start) else {
            break; // no box: what follows is not read by a player either
        };
        if h[4..8] == *b"moov" || h[4..8] == *b"meta" {
            if end > len {
                return Err("the file is cut off inside its header".into());
            }
            if end - at > MOST_HEADER {
                return Err("the header of the file is over 512 MB. It is damaged".into());
            }
            let mut b = vec![0; (end - at - start) as usize];
            f.read_exact(&mut b).map_err(bad)?;
            found |= h[4..8] == *b"moov";
            let skip = if h[4..8] == *b"meta" { 4 } else { 0 };
            boxes(b.get(skip..).unwrap_or(&[]), 0)?;
        }
        at = end;
    }
    if found {
        Ok(())
    } else {
        Err("the file has no header (moov), so it is cut off or damaged".into())
    }
}

/// Looks for references to other files in the boxes of a header.
fn boxes(b: &[u8], depth: usize) -> R<()> {
    let mut at = 0usize;
    while let Some(h) = b.get(at..at + 8) {
        let mut size = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as u64;
        let mut start = 8;
        if size == 1 {
            let Some(l) = b.get(at + 8..at + 16) else { break };
            size = u64::from_be_bytes(l.try_into().expect("eight bytes"));
            start = 16;
        } else if size == 0 {
            size = (b.len() - at) as u64;
        }
        let end = usize::try_from(size).ok().and_then(|s| at.checked_add(s)).map_or(b.len(), |e| e.min(b.len()));
        let Some(body) = b.get(at + start..end) else { break };
        match &h[4..8] {
            b"trak" | b"mdia" | b"minf" | b"dinf" if depth < 8 => boxes(body, depth + 1)?,
            b"meta" if depth < 8 => boxes(body.get(4..).unwrap_or(&[]), depth + 1)?,
            b"dref" => own_data(body)?,
            b"rmra" | b"rmda" => return Err(format!("this movie only points to other movies. {REMUX}")),
            b"cmov" => {
                return Err(format!(
                    "the header of this movie is compressed, so whether it refers to other files is not known. {REMUX}"
                ))
            }
            _ => {}
        }
        at = end;
    }
    Ok(())
}

/// A data reference list: the lowest flag of an entry says that the data is in this same file.
fn own_data(b: &[u8]) -> R<()> {
    let mut at = 8;
    while let Some(h) = b.get(at..at + 12) {
        let size = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize;
        if h[11] & 1 == 0 {
            return Err(format!("the pictures of this movie are in another file. {REMUX}"));
        }
        if size < 12 {
            break;
        }
        at += size;
    }
    Ok(())
}
