//! Music filters: show (and play) only the tracks whose tag contains some text, in an order of
//! their own, e.g. "Global Underground" by the number in the album title.

use crate::library::Library;
use crate::online::normalize_for_prefix;

/// The tags a filter can look in, as saved, and as named in the editor.
pub const TAGS: [&str; 4] = ["album", "albumArtist", "artist", "title"];
/// How a filter puts its albums in order, as saved.
pub const SORTS: [&str; 3] = ["number", "year", "album"];

#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    pub name: String,
    /// Index into `TAGS`.
    pub tag: usize,
    pub contains: String,
    /// Index into `SORTS`.
    pub sort: usize,
}

/// What a fresh install starts with, as examples.
pub fn examples() -> Vec<Filter> {
    vec![
        Filter {
            name: "Global Underground".into(),
            tag: 0,
            contains: "Global Underground".into(),
            sort: 0,
        },
        Filter {
            name: "Back to Mine".into(),
            tag: 0,
            contains: "Back to Mine".into(),
            sort: 1,
        },
    ]
}

/// Reads the saved filters: one a line, "name<TAB>tag<TAB>contains<TAB>sort".
pub fn parse(text: &str) -> Vec<Filter> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let (name, tag, contains, sort) =
                (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
            Some(Filter {
                name: name.into(),
                tag: TAGS.iter().position(|t| *t == tag)?,
                contains: contains.into(),
                sort: SORTS.iter().position(|s| *s == sort)?,
            })
        })
        .collect()
}

pub fn to_text(filters: &[Filter]) -> String {
    filters
        .iter()
        .map(|f| {
            // Tabs and line breaks would break the saved line; they can't be typed anyway.
            let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
            format!(
                "{}\t{}\t{}\t{}",
                clean(&f.name),
                TAGS[f.tag],
                clean(&f.contains),
                SORTS[f.sort]
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The first whole number in a text ("Global Underground 012: Lima" → 12).
fn first_number(s: &str) -> Option<u32> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let digits: String = s[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// Keeps the tracks the filter matches (case and accents ignored), in the filter's order: by
/// the number in the album title, the year (no number or year: last), or the album title.
pub fn apply(mut lib: Library, f: &Filter) -> Library {
    let want = normalize_for_prefix(f.contains.trim());
    let albums = &lib.albums;
    lib.tracks.retain(|t| {
        let a = &albums[t.album];
        let value = match f.tag {
            0 => &a.title,
            1 => &a.artist,
            2 => &t.artist,
            _ => &t.title,
        };
        normalize_for_prefix(value).contains(&want)
    });
    lib.tracks.sort_by_cached_key(|t| {
        let a = &albums[t.album];
        let key = match f.sort {
            0 => first_number(&a.title).unwrap_or(u32::MAX),
            1 if a.year > 0 => a.year as u32,
            1 => u32::MAX,
            _ => 0,
        };
        // The album's own tracks keep the order the library gave them (disc, track).
        (key, a.title.to_lowercase(), a.artist.to_lowercase())
    });
    lib
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Album, Track};

    fn album(title: &str, year: i32) -> Album {
        Album {
            title: title.into(),
            artist: "Various Artists".into(),
            sort_artist: "various artists".into(),
            last: true,
            year,
            sample_path: String::new(),
            tagged: true,
        }
    }

    fn track(album: usize, no: i32) -> Track {
        Track {
            path: format!("{album}-{no}"),
            title: format!("Track {no}"),
            artist: "Someone".into(),
            album,
            collection: String::new(),
            track_no: no,
            disc_no: 0,
            disc: String::new(),
            duration_ms: 0,
            album_tag: None,
            album_artist_tag: None,
        }
    }

    fn titles(lib: &Library) -> Vec<(String, i32)> {
        lib.tracks
            .iter()
            .map(|t| (lib.albums[t.album].title.clone(), t.track_no))
            .collect()
    }

    #[test]
    fn a_series_keeps_only_its_albums_in_number_or_year_order() {
        let lib = || Library {
            albums: vec![
                album("Global Underground 012: Lima", 1999),
                album("Some Other Album", 2001),
                album("Global Underground 004: Oslo", 1997),
                album("Back to Mine: Sasha", 2003),
                album("Back To Mine: Groove Armada", 2000),
                album("Global Underground 010: Tokyo", 1998),
            ],
            tracks: vec![
                track(0, 1),
                track(0, 2),
                track(1, 1),
                track(2, 1),
                track(2, 2),
                track(3, 1),
                track(4, 1),
                track(5, 1),
            ],
        };
        let [gu, btm] = &examples()[..] else { panic!() };
        assert_eq!(
            titles(&apply(lib(), gu)),
            [
                ("Global Underground 004: Oslo".into(), 1),
                ("Global Underground 004: Oslo".into(), 2),
                ("Global Underground 010: Tokyo".into(), 1),
                ("Global Underground 012: Lima".into(), 1),
                ("Global Underground 012: Lima".into(), 2),
            ]
        );
        // Case doesn't matter, and the year decides.
        assert_eq!(
            titles(&apply(lib(), btm)),
            [
                ("Back To Mine: Groove Armada".into(), 1),
                ("Back to Mine: Sasha".into(), 1),
            ]
        );
    }

    #[test]
    fn filters_save_and_read_back() {
        let filters = examples();
        assert_eq!(parse(&to_text(&filters)), filters);
        assert_eq!(parse(""), []);
        assert_eq!(first_number("GU 012: Lima"), Some(12));
        assert_eq!(first_number("Lima"), None);
    }
}
