//! The file of a photo: a PNG with nothing in it but the picture, enlarged by a whole number, under a name
//! that says when it was taken and nothing else. Never over another file.

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

/// Where a photo can go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// `--photo-dir`, for tests.
    Given,
    /// The system's folder for pictures, in a folder of ours.
    Pictures,
    /// The game's own data folder.
    Data,
}

/// Our folder in the system's.
pub const FOLDER: &str = "Lanterns Below";

impl Place {
    /// For the log, which has no path (it holds the name of the player's account).
    pub fn id(self) -> &'static str {
        match self {
            Place::Given => "given",
            Place::Pictures => "pictures",
            Place::Data => "data",
        }
    }

    /// In a few words, for the voice.
    pub fn label(self) -> &'static str {
        match self {
            Place::Given => "the folder asked for",
            Place::Pictures => "Pictures, Lanterns Below",
            Place::Data => "the game's data folder",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub place: Place,
    pub path: PathBuf,
    /// The first folder didn't work.
    pub fell_back: bool,
}

impl Saved {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned())
    }

    /// The folder as one finds it: the last names of its path. (`home`: the player's own folder, whose name
    /// is that of their account.)
    fn folder(&self, home: Option<&Path>) -> String {
        let name = |d: Option<&Path>, or: &str| {
            let n = d.filter(|d| Some(*d) != home).and_then(Path::file_name);
            n.map_or(or.to_owned(), |n| n.to_string_lossy().into_owned())
        };
        let dir = self.path.parent();
        match self.place {
            Place::Given => name(dir, "home folder"),
            Place::Pictures => {
                let above = name(dir.and_then(Path::parent), "home folder");
                format!("{above} / {FOLDER}")
            }
            Place::Data => format!("game data folder / {}", name(dir, "photos")),
        }
    }

    /// What to say about it: on the page, with the file's name, and aloud.
    pub fn notes(&self, home: Option<&Path>) -> (String, String) {
        let first = if self.fell_back {
            "The pictures folder didn't take it. "
        } else {
            ""
        };
        (
            format!("{first}Saved: {} / {}", self.folder(home), self.name()),
            format!("{first}Saved in {}", self.place.label()),
        )
    }
}

/// The `n`-th name for a photo of this moment (`2026-12-26T10:20:30`).
pub fn name(stamp: &str, n: u32) -> String {
    let s: String = stamp
        .chars()
        .map(|c| match c {
            'T' | ' ' => '_',
            c if c.is_ascii_digit() => c,
            _ => '-',
        })
        .collect();
    let more = if n > 1 {
        format!("_{n}")
    } else {
        String::new()
    };
    format!("lanterns_below_{s}{more}.png")
}

/// Writes `rgb` (`w` x `h`, three bytes a pixel) with every pixel `times` x `times` large.
pub fn write_png(to: impl Write, rgb: &[u8], w: u32, h: u32, times: u32) -> Result<(), String> {
    if times == 0 || rgb.len() != (w * h * 3) as usize {
        return Err("no picture".into());
    }
    let say = |e: png::EncodingError| e.to_string();
    let mut e = png::Encoder::new(to, w * times, h * times);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let mut head = e.write_header().map_err(say)?;
    let mut out = head.stream_writer().map_err(say)?;
    let mut line = Vec::with_capacity((w * times * 3) as usize);
    for row in rgb.chunks_exact((w * 3) as usize) {
        line.clear();
        for px in row.as_chunks::<3>().0 {
            for _ in 0..times {
                line.extend_from_slice(px);
            }
        }
        for _ in 0..times {
            out.write_all(&line).map_err(|e| e.to_string())?;
        }
    }
    out.finish().map_err(say)
}

fn new_file(dir: &Path, stamp: &str) -> std::io::Result<(File, PathBuf)> {
    std::fs::create_dir_all(dir)?;
    for n in 1..1000 {
        let path = dir.join(name(stamp, n));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => return Ok((f, path)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// Saves it in the first of `dirs` that takes it. The error is the last one's.
pub fn save(
    dirs: &[(Place, PathBuf)],
    stamp: &str,
    rgb: &[u8],
    (w, h): (u32, u32),
    times: u32,
) -> Result<Saved, String> {
    let mut why = String::from("no folder for it");
    for (i, (place, dir)) in dirs.iter().enumerate() {
        let (file, path) = match new_file(dir, stamp) {
            Ok(x) => x,
            Err(e) => {
                why = e.kind().to_string();
                continue;
            }
        };
        let mut to = BufWriter::new(file);
        let done = write_png(&mut to, rgb, w, h, times)
            .and_then(|()| to.flush().map_err(|e| e.kind().to_string()));
        match done {
            Ok(()) => {
                return Ok(Saved {
                    place: *place,
                    path,
                    fell_back: i > 0,
                });
            }
            Err(e) => {
                // (Half a picture is none.)
                drop(to);
                std::fs::remove_file(&path).ok();
                why = e;
            }
        }
    }
    Err(why)
}

/// A photo being written, on a thread of its own.
pub struct Writer(Receiver<Result<Saved, String>>);

impl Writer {
    pub fn start(
        job: impl FnOnce() -> Result<Saved, String> + Send + 'static,
    ) -> Result<Self, String> {
        let (to, done) = channel();
        let thread = std::thread::Builder::new().name("photo".into());
        let run = move || {
            to.send(job()).ok();
        };
        // (Nobody joins it: a folder that never answers would hold the game up for ever.)
        thread.spawn(run).map_err(|e| e.kind().to_string())?;
        Ok(Self(done))
    }

    /// How it went, once it has.
    pub fn poll(&self) -> Option<Result<Saved, String>> {
        self.wait(Duration::ZERO)
    }

    /// The same, waiting for it so long at most.
    pub fn wait(&self, most: Duration) -> Option<Result<Saved, String>> {
        match self.0.recv_timeout(most) {
            Ok(r) => Some(r),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Err("the writer stopped".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_never_answers_holds_nobody_up() {
        let (go, wait) = channel::<()>();
        let w = Writer::start(move || {
            wait.recv().ok();
            Err("late".into())
        })
        .unwrap();
        let t = std::time::Instant::now();
        assert_eq!(w.poll(), None);
        assert_eq!(w.wait(Duration::from_millis(50)), None);
        assert!(t.elapsed() < Duration::from_secs(5));
        go.send(()).unwrap();
        assert_eq!(w.wait(Duration::from_secs(20)), Some(Err("late".into())));
        // One that breaks down is said as well.
        let w = Writer::start(|| panic!("(meant)")).unwrap();
        assert!(matches!(w.wait(Duration::from_secs(20)), Some(Err(_))));
    }

    fn picture() -> Vec<u8> {
        (0..4 * 3u32)
            .flat_map(|i| [(i * 20) as u8, 255 - (i * 9) as u8, (i * i) as u8])
            .collect()
    }

    #[test]
    fn every_pixel_becomes_a_block_and_nothing_else_is_in_the_file() {
        let rgb = picture();
        for times in [1u32, 3, 6] {
            let mut out = Vec::new();
            write_png(&mut out, &rgb, 4, 3, times).unwrap();
            let mut r = png::Decoder::new(std::io::Cursor::new(&out))
                .read_info()
                .unwrap();
            let mut buf = vec![0; r.output_buffer_size()];
            let info = r.next_frame(&mut buf).unwrap();
            assert_eq!((info.width, info.height), (4 * times, 3 * times));
            for y in 0..info.height {
                for x in 0..info.width {
                    let at = ((y * info.width + x) * 3) as usize;
                    let from = ((y / times * 4 + x / times) * 3) as usize;
                    assert_eq!(buf[at..at + 3], rgb[from..from + 3], "{x} {y}");
                }
            }
            // Chunks: header, data, end.
            let mut i = 8;
            while i < out.len() {
                let len = u32::from_be_bytes(out[i..i + 4].try_into().unwrap()) as usize;
                let kind = &out[i + 4..i + 8];
                assert!([b"IHDR", b"IDAT", b"IEND"].iter().any(|k| *k == kind));
                i += len + 12;
            }
        }
        assert!(write_png(Vec::new(), &rgb[1..], 4, 3, 1).is_err());
    }

    #[test]
    fn it_says_where_to_look_and_nothing_of_the_account() {
        let at = |place, path: &str, fell_back| Saved {
            place,
            path: path.into(),
            fell_back,
        };
        let home = Some(Path::new("/home/ash"));
        let f = at(
            Place::Pictures,
            "/home/ash/Bilder/Lanterns Below/a.png",
            false,
        );
        assert_eq!(
            f.notes(home),
            (
                "Saved: Bilder / Lanterns Below / a.png".into(),
                "Saved in Pictures, Lanterns Below".into()
            )
        );
        // (Without a folder for pictures the system names the home itself.)
        let f = at(Place::Pictures, "/home/ash/Lanterns Below/a.png", false);
        assert_eq!(
            f.notes(home).0,
            "Saved: home folder / Lanterns Below / a.png"
        );
        let f = at(
            Place::Data,
            "/home/ash/.local/share/game/photos/a.png",
            true,
        );
        assert_eq!(
            f.notes(home).0,
            "The pictures folder didn't take it. Saved: game data folder / photos / a.png"
        );
    }

    #[test]
    fn never_over_another_and_into_the_next_folder() {
        let dir = std::env::temp_dir().join(format!("photo_test_{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let stamp = "2026-12-26T10:20:30";
        let rgb = picture();
        let one = [(Place::Pictures, dir.join("a"))];
        let first = save(&one, stamp, &rgb, (4, 3), 1).unwrap();
        let again = save(&one, stamp, &rgb, (4, 3), 1).unwrap();
        assert_eq!(first.name(), "lanterns_below_2026-12-26_10-20-30.png");
        assert_eq!(again.name(), "lanterns_below_2026-12-26_10-20-30_2.png");
        assert!(!first.fell_back);
        // A file stands where the folder should be.
        let bad = dir.join("file");
        std::fs::write(&bad, "x").unwrap();
        let two = [
            (Place::Pictures, bad.join(FOLDER)),
            (Place::Data, dir.join("b")),
        ];
        let s = save(&two, stamp, &rgb, (4, 3), 1).unwrap();
        assert_eq!((s.place, s.fell_back), (Place::Data, true));
        let why = save(&two[..1], stamp, &rgb, (4, 3), 1).unwrap_err();
        assert!(!why.is_empty() && !why.contains("photo_test"), "{why}");
        assert!(save(&[], stamp, &rgb, (4, 3), 1).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
