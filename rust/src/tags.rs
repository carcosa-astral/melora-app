//! Writing tags into music files (4.0): only the fields that changed, in each format's own tag,
//! so everything else in the file stays as it was. MP3s keep their ID3v2 version (2.3 stays 2.3).

use std::borrow::Cow;
use std::path::Path;

use lofty::TextEncoding;
use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::AudioFile;
use lofty::flac::FlacFile;
use lofty::id3::v2::{
    Frame, FrameId, Id3v2Tag, Id3v2Version, TextInformationFrame, TimestampFrame,
};
use lofty::mpeg::MpegFile;
use lofty::ogg::OpusFile;
use lofty::ogg::tag::VorbisComments;
use lofty::tag::Accessor;
use lofty::tag::items::Timestamp;

/// The fields to change; None leaves a field as it is (nothing is ever removed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub sort: Option<String>,
    pub year: Option<u32>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        *self == Changes::default()
    }

    /// "title, artist": what changed, for the log.
    pub fn names(&self) -> String {
        [
            (self.title.is_some(), "title"),
            (self.artist.is_some(), "artist"),
            (self.track.is_some(), "track number"),
            (self.disc.is_some(), "disc number"),
            (self.album.is_some(), "album"),
            (self.album_artist.is_some(), "album artist"),
            (self.sort.is_some(), "sort name"),
            (self.year.is_some(), "year"),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, name)| *name)
        .collect::<Vec<_>>()
        .join(", ")
    }
}

/// The editor's fields as the file has them: a track's title, artist, track and disc number, or
/// (`album`) its album, album artist, album artist sort name and year. Blank when not tagged.
pub fn fields(path: &Path, album: bool) -> Result<Vec<String>, String> {
    use lofty::file::TaggedFileExt;
    use lofty::tag::ItemKey;
    let file = lofty::read_from_path(path).map_err(|e| e.to_string())?;
    let tag = file.primary_tag().or_else(|| file.first_tag());
    let text = |key: ItemKey| {
        tag.and_then(|t| t.get_string(key))
            .unwrap_or_default()
            .to_string()
    };
    let number = |n: Option<u32>| n.map_or(String::new(), |n| n.to_string());
    Ok(if album {
        let year = [ItemKey::Year, ItemKey::RecordingDate]
            .into_iter()
            .map(text)
            .find_map(|s| {
                s.get(..4)
                    .filter(|y| y.parse::<u32>().is_ok())
                    .map(str::to_string)
            })
            .unwrap_or_default();
        vec![
            text(ItemKey::AlbumTitle),
            text(ItemKey::AlbumArtist),
            text(ItemKey::AlbumArtistSortOrder),
            year,
        ]
    } else {
        vec![
            text(ItemKey::TrackTitle),
            text(ItemKey::TrackArtist),
            number(tag.and_then(|t| t.track())),
            number(tag.and_then(|t| t.disk())),
        ]
    })
}

/// What the editor's fields change, against how they were (`was`); a field left blank or as it
/// was isn't touched. Err names a number that isn't one.
pub fn changes(album: bool, was: &[String], now: &[String]) -> Result<Changes, String> {
    let mut c = Changes::default();
    let edited = |i: usize| {
        let v = now.get(i).map_or("", |s| s.trim());
        (!v.is_empty() && was.get(i).is_none_or(|w| w.trim() != v)).then(|| v.to_string())
    };
    let number = |i: usize, what: &str, max: u32| -> Result<Option<u32>, String> {
        edited(i)
            .map(|v| {
                v.parse::<u32>()
                    .ok()
                    .filter(|n| (1..=max).contains(n))
                    .ok_or(format!("The {what} has to be a number from 1 to {max}."))
            })
            .transpose()
    };
    if album {
        c.album = edited(0);
        c.album_artist = edited(1);
        c.sort = edited(2);
        c.year = number(3, "year", 9999)?;
    } else {
        c.title = edited(0);
        c.artist = edited(1);
        c.track = number(2, "track number", 999)?;
        c.disc = number(3, "disc number", 99)?;
    }
    Ok(c)
}

fn read<F: AudioFile>(path: &Path) -> Result<F, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    F::read_from(&mut file, ParseOptions::new()).map_err(|e| e.to_string())
}

/// Writes `c` into the file's tags. An Err leaves the file as it was.
pub fn write(path: &Path, c: &Changes) -> Result<(), String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let saved = match ext.as_str() {
        "mp3" => {
            let mut f: MpegFile = read(path)?;
            if f.id3v2().is_none() {
                f.set_id3v2(Id3v2Tag::new());
            }
            let tag = f.id3v2_mut().ok_or("no ID3v2 tag")?;
            let v23 = tag.original_version() == Id3v2Version::V3;
            set_id3(tag, c)?;
            f.save_to_path(path, WriteOptions::default().use_id3v23(v23))
        }
        "flac" => {
            let mut f: FlacFile = read(path)?;
            if f.vorbis_comments().is_none() {
                f.set_vorbis_comments(VorbisComments::default());
            }
            set_vorbis(f.vorbis_comments_mut().ok_or("no tags")?, c);
            f.save_to_path(path, WriteOptions::default())
        }
        "opus" => {
            let mut f: OpusFile = read(path)?;
            set_vorbis(f.vorbis_comments_mut(), c);
            f.save_to_path(path, WriteOptions::default())
        }
        _ => return Err("Melora only writes tags to FLAC, Opus and MP3 files".into()),
    };
    saved.map_err(|e| e.to_string())
}

fn text_frame(id: &'static str, value: &str) -> Result<Frame<'static>, String> {
    let id = FrameId::new(Cow::Borrowed(id)).map_err(|e| e.to_string())?;
    Ok(Frame::Text(TextInformationFrame::new(
        id,
        TextEncoding::UTF8,
        value.to_string(),
    )))
}

fn set_id3(tag: &mut Id3v2Tag, c: &Changes) -> Result<(), String> {
    if let Some(v) = &c.title {
        tag.set_title(v.clone());
    }
    if let Some(v) = &c.artist {
        tag.set_artist(v.clone());
    }
    if let Some(v) = &c.album {
        tag.set_album(v.clone());
    }
    // The totals ("3/12") are kept.
    if let Some(v) = c.track {
        tag.set_track(v);
    }
    if let Some(v) = c.disc {
        tag.set_disk(v);
    }
    if let Some(v) = &c.album_artist {
        tag.insert(text_frame("TPE2", v)?);
    }
    if let Some(v) = &c.sort {
        tag.insert(text_frame("TSO2", v)?);
    }
    if let Some(year) = c.year {
        // A timestamp frame, so lofty writes it as TYER when the file stays ID3v2.3.
        let id = FrameId::new(Cow::Borrowed("TDRC")).map_err(|e| e.to_string())?;
        let year = u16::try_from(year).map_err(|_| "that year is too big")?;
        tag.insert(Frame::Timestamp(TimestampFrame::new(
            id,
            TextEncoding::UTF8,
            Timestamp {
                year,
                ..Timestamp::default()
            },
        )));
    }
    Ok(())
}

/// A number field, keeping a total after it ("3/12" → "5/12").
fn renumber(old: Option<&str>, n: u32) -> String {
    match old.and_then(|o| o.split_once('/')) {
        Some((_, total)) => format!("{n}/{total}"),
        None => n.to_string(),
    }
}

fn set_vorbis(tag: &mut VorbisComments, c: &Changes) {
    let mut set = |key: &str, value: String| tag.insert(key.to_string(), value);
    for (key, value) in [
        ("TITLE", &c.title),
        ("ARTIST", &c.artist),
        ("ALBUM", &c.album),
        ("ALBUMARTIST", &c.album_artist),
        ("ALBUMARTISTSORT", &c.sort),
    ] {
        if let Some(v) = value {
            set(key, v.clone());
        }
    }
    if let Some(n) = c.track {
        let old = tag.get("TRACKNUMBER").map(str::to_string);
        tag.insert("TRACKNUMBER".into(), renumber(old.as_deref(), n));
    }
    if let Some(n) = c.disc {
        let old = tag.get("DISCNUMBER").map(str::to_string);
        tag.insert("DISCNUMBER".into(), renumber(old.as_deref(), n));
    }
    if let Some(y) = c.year {
        tag.insert("DATE".into(), y.to_string());
        // Some taggers write YEAR as well; Melora reads it first, so keep the two the same.
        if tag.get("YEAR").is_some() {
            tag.insert("YEAR".into(), y.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lofty::prelude::*;

    /// A tiny MP3: an ID3v2.3 tag, then MPEG frames of silence (128 kbps, 44.1 kHz).
    fn mp3(dir: &Path) -> std::path::PathBuf {
        let mut tag = Id3v2Tag::new();
        tag.set_title("Old".into());
        tag.set_artist("Ana".into());
        tag.insert(text_frame("TRCK", "3/12").expect("frame"));
        tag.insert(text_frame("TCON", "Ambient").expect("frame"));
        let mut bytes = Vec::new();
        tag.dump_to(&mut bytes, WriteOptions::default().use_id3v23(true))
            .expect("tag");
        for _ in 0..20 {
            let mut frame = vec![0u8; 417];
            frame[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
            bytes.extend(frame);
        }
        let path = dir.join("t.mp3");
        std::fs::write(&path, bytes).expect("write");
        path
    }

    #[test]
    fn an_mp3_keeps_its_id3_version_and_the_fields_not_changed() {
        let dir = std::env::temp_dir().join(format!("melora-rs-tags-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = mp3(&dir);
        let changes = Changes {
            title: Some("New Title".into()),
            track: Some(5),
            album_artist: Some("Various Artists".into()),
            year: Some(1997),
            ..Changes::default()
        };
        write(&path, &changes).expect("write");

        let f: MpegFile = read(&path).expect("read");
        let tag = f.id3v2().expect("tag");
        assert_eq!(tag.original_version(), Id3v2Version::V3);
        assert_eq!(tag.title().as_deref(), Some("New Title"));
        assert_eq!(tag.artist().as_deref(), Some("Ana")); // not asked to change
        assert_eq!((tag.track(), tag.track_total()), (Some(5), Some(12)));
        let generic = lofty::read_from_path(&path).expect("read");
        let g = generic.primary_tag().expect("tag");
        assert_eq!(g.get_string(ItemKey::AlbumArtist), Some("Various Artists"));
        assert_eq!(g.get_string(ItemKey::Genre), Some("Ambient"));
        assert!(
            g.get_string(ItemKey::Year)
                .or(g.get_string(ItemKey::RecordingDate))
                .is_some_and(|y| y.starts_with("1997"))
        );
        assert_eq!(changes.names(), "title, track number, album artist, year");
        assert!(write(&dir.join("x.wav"), &changes).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_edited_fields_change() {
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let was = s(&["Old", "Ana", "3", ""]);
        let c = changes(false, &was, &s(&["Old ", "Ben", "3", ""])).expect("ok");
        assert_eq!(
            c,
            Changes {
                artist: Some("Ben".into()),
                ..Changes::default()
            }
        );
        assert!(
            changes(false, &was, &s(&["", "Ana", "3", ""]))
                .expect("ok")
                .is_empty()
        ); // blank: kept
        assert!(changes(false, &was, &s(&["Old", "Ana", "x", ""])).is_err());
        let c = changes(true, &s(&["A", "", "", "1990"]), &s(&["A", "", "", "1991"])).expect("ok");
        assert_eq!(c.year, Some(1991));
    }

    #[test]
    fn vorbis_numbers_keep_their_totals() {
        assert_eq!(renumber(Some("3/12"), 5), "5/12");
        assert_eq!(renumber(Some("3"), 5), "5");
        assert_eq!(renumber(None, 5), "5");
        let mut tag = VorbisComments::default();
        tag.insert("TRACKNUMBER".into(), "3/12".into());
        tag.insert("YEAR".into(), "1990".into());
        set_vorbis(
            &mut tag,
            &Changes {
                track: Some(4),
                year: Some(1991),
                ..Changes::default()
            },
        );
        assert_eq!(tag.get("TRACKNUMBER"), Some("4/12"));
        assert_eq!(
            (tag.get("DATE"), tag.get("YEAR")),
            (Some("1991"), Some("1991"))
        );
    }
}
