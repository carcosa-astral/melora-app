//! The library as list rows: a heading for each artist (or the filter in use) and album (or DJ), a
//! "Disc N" heading where an album has several discs, and its tracks. Kept apart from the UI so it
//! can be tested without a window.

use crate::db::Kind;
use crate::library::{Library, Track, VARIOUS_ARTISTS, mix_date};

/// Row heights in pixels; the Slint list draws each kind at exactly this height.
pub const ALBUM_HEIGHT: f32 = 68.0;
pub const DISC_HEIGHT: f32 = 30.0;
pub const TRACK_HEIGHT: f32 = 32.0;
/// Mixes: a heading per DJ with their round picture, then their mixes.
pub const DJ_HEIGHT: f32 = 70.0;
pub const DJ_PICTURE_SIZE: f32 = 44.0;
/// Music: a heading per album artist with their round picture, as DJs have (or one for the filter
/// in use, without a picture).
pub const ARTIST_HEIGHT: f32 = DJ_HEIGHT;
/// Radio: a row per station, with its logo.
pub const STATION_HEIGHT: f32 = 56.0;
pub const LOGO_SIZE: f32 = 36.0;
/// The album cover, drawn left of the album's title and tracks (as in 2.x), and the space an
/// album takes at least so a short one leaves room for its cover: margin, cover, margin.
pub const COVER_SIZE: f32 = 168.0;
pub const MIN_ALBUM_BLOCK: f32 = 20.0 + COVER_SIZE + 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Album,
    Disc,
    Track,
    /// Mixes: a DJ's heading, and one of their mixes.
    Dj,
    Mix,
    /// Radio: a station (`track` is its index in the list of stations).
    Station,
    /// Music: an album artist's heading (`album` is their first album), and the filter's heading.
    Artist,
    Filter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListRow {
    pub kind: RowKind,
    pub title: String,
    /// Album: "Artist · Year". Track: its artist when it differs from the album's.
    pub subtitle: String,
    /// Track number ("01"), or empty.
    pub number: String,
    pub length: String,
    /// For track rows: the index into `Library::tracks`.
    pub track: Option<usize>,
    /// For album rows, the index into `Library::albums`; for DJ rows, their first mix's album
    /// (whose picture is the DJ's, as in 2.x).
    pub album: Option<usize>,
    /// Top of the row within the list, in pixels.
    pub y: f32,
    pub height: f32,
}

/// 3:07, or 1:02:45 past an hour.
pub fn clock(seconds: f64) -> String {
    let t = seconds.max(0.0) as u64;
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// "1,234", with thousands separated.
pub fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "3d 4h", "2h 5m" or "45m".
pub fn total(ms: i64) -> String {
    let mins = ms / 60_000;
    let (d, h, m) = (mins / 1440, mins / 60 % 24, mins % 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if mins >= 60 {
        format!("{}h {m}m", mins / 60)
    } else {
        format!("{m}m")
    }
}

/// "1,234 tracks  ·  3d 4h" (or mixes); empty for an empty library.
pub fn summary(lib: &Library, kind: Kind) -> String {
    let n = lib.tracks.len();
    if n == 0 {
        return String::new();
    }
    let noun = match (kind, n) {
        (Kind::Music, 1) => "track",
        (Kind::Music, _) => "tracks",
        (Kind::Mixes, 1) => "mix",
        (Kind::Mixes, _) => "mixes",
        (Kind::Radio, _) => return String::new(), // see `station_summary`
    };
    let ms = lib.tracks.iter().map(|t| t.duration_ms).sum();
    format!("{} {noun}  ·  {}", count(n), total(ms))
}

/// A DJ's heading line: "12 mixes  ·  9h 30m  ·  2014–2025" (the years from the mixes' dates,
/// when they have any).
pub fn dj_summary(lib: &Library, mixes: &[&Track]) -> String {
    let mut parts = vec![
        if mixes.len() == 1 {
            "1 mix".to_string()
        } else {
            format!("{} mixes", count(mixes.len()))
        },
        total(mixes.iter().map(|t| t.duration_ms).sum()),
    ];
    let years: Vec<i32> = mixes
        .iter()
        .filter_map(|t| mix_date(&t.title, lib.albums[t.album].year).map(|d| d.0))
        .collect();
    if let (Some(lo), Some(hi)) = (years.iter().min(), years.iter().max()) {
        parts.push(if lo == hi {
            lo.to_string()
        } else {
            format!("{lo}–{hi}")
        });
    }
    parts.join("  ·  ")
}

/// An artist's (or the filter's) heading line: "5 albums  ·  6h 3m  ·  1990–2003" (the years
/// when the albums have them).
pub fn artist_summary(lib: &Library, tracks: &[Track]) -> String {
    let mut albums: Vec<usize> = tracks.iter().map(|t| t.album).collect();
    albums.dedup();
    let mut parts = vec![
        if albums.len() == 1 {
            "1 album".to_string()
        } else {
            format!("{} albums", count(albums.len()))
        },
        total(tracks.iter().map(|t| t.duration_ms).sum()),
    ];
    let years: Vec<i32> = albums
        .iter()
        .map(|&a| lib.albums[a].year)
        .filter(|&y| y > 0)
        .collect();
    if let (Some(lo), Some(hi)) = (years.iter().min(), years.iter().max()) {
        parts.push(if lo == hi {
            lo.to_string()
        } else {
            format!("{lo}–{hi}")
        });
    }
    parts.join("  ·  ")
}

/// The heading an album's artist goes under in All music: compilations all go under Various
/// Artists, at the end.
pub fn artist_heading(lib: &Library, album: usize) -> &str {
    let a = &lib.albums[album];
    if a.last { VARIOUS_ARTISTS } else { &a.artist }
}

/// Music: a heading per album artist (or, with a filter on, one for the filter, named
/// `filter`), each album under it with its cover, and the album's tracks.
pub fn build(lib: &Library, kind: Kind, filter: Option<&str>) -> Vec<ListRow> {
    match kind {
        Kind::Mixes => return build_mixes(lib),
        Kind::Radio => return Vec::new(), // see `build_stations`
        Kind::Music => {}
    }
    let mut rows = Vec::new();
    let mut y = 0.0;
    let mut album_top = f32::MIN;
    let mut push = |rows: &mut Vec<ListRow>, mut row: ListRow| {
        row.height = match row.kind {
            RowKind::Album => ALBUM_HEIGHT,
            RowKind::Disc => DISC_HEIGHT,
            RowKind::Track | RowKind::Mix => TRACK_HEIGHT,
            RowKind::Dj => DJ_HEIGHT,
            RowKind::Station => STATION_HEIGHT,
            RowKind::Artist | RowKind::Filter => ARTIST_HEIGHT,
        };
        if matches!(row.kind, RowKind::Album | RowKind::Artist | RowKind::Filter) {
            // A short album above still needs room for its cover.
            y = f32::max(y, album_top + MIN_ALBUM_BLOCK);
        }
        if row.kind == RowKind::Album {
            album_top = y;
        }
        row.y = y;
        y += row.height;
        rows.push(row);
    };
    let mut album_ms = vec![0i64; lib.albums.len()];
    for t in &lib.tracks {
        album_ms[t.album] += t.duration_ms;
    }
    if let Some(name) = filter.filter(|_| !lib.tracks.is_empty()) {
        push(
            &mut rows,
            ListRow {
                kind: RowKind::Filter,
                title: name.to_string(),
                subtitle: artist_summary(lib, &lib.tracks),
                ..blank()
            },
        );
    }
    let (mut album, mut disc, mut heading) = (None, String::new(), None::<String>);
    for (i, t) in lib.tracks.iter().enumerate() {
        let a = &lib.albums[t.album];
        if filter.is_none() {
            let name = artist_heading(lib, t.album);
            if heading
                .as_deref()
                .is_none_or(|h| !h.eq_ignore_ascii_case(name))
            {
                heading = Some(name.to_string());
                let end = lib.tracks[i..]
                    .iter()
                    .position(|u| !artist_heading(lib, u.album).eq_ignore_ascii_case(name))
                    .map_or(lib.tracks.len(), |n| i + n);
                push(
                    &mut rows,
                    ListRow {
                        kind: RowKind::Artist,
                        title: name.to_string(),
                        subtitle: artist_summary(lib, &lib.tracks[i..end]),
                        album: Some(t.album),
                        ..blank()
                    },
                );
            }
        }
        if album != Some(t.album) {
            album = Some(t.album);
            disc.clear();
            // Under the album's own artist: just the year and length; else the artist too.
            let mut parts = Vec::new();
            if heading
                .as_deref()
                .is_none_or(|h| !h.eq_ignore_ascii_case(&a.artist))
            {
                parts.push(a.artist.clone());
            }
            if a.year > 0 {
                parts.push(a.year.to_string());
            }
            let ms = album_ms[t.album];
            if ms > 0 {
                parts.push(total(ms));
            }
            let subtitle = parts.join("  ·  ");
            push(
                &mut rows,
                ListRow {
                    kind: RowKind::Album,
                    title: a.title.clone(),
                    subtitle,
                    album: Some(t.album),
                    ..blank()
                },
            );
        }
        if !t.disc.is_empty() && t.disc != disc {
            disc = t.disc.clone();
            push(
                &mut rows,
                ListRow {
                    kind: RowKind::Disc,
                    title: disc.clone(),
                    ..blank()
                },
            );
        }
        push(
            &mut rows,
            ListRow {
                kind: RowKind::Track,
                title: t.title.clone(),
                subtitle: if t.artist.eq_ignore_ascii_case(&a.artist) {
                    String::new()
                } else {
                    t.artist.clone()
                },
                number: if t.track_no > 0 {
                    format!("{:02}", t.track_no)
                } else {
                    String::new()
                },
                length: if t.duration_ms > 0 {
                    clock(t.duration_ms as f64 / 1000.0)
                } else {
                    String::new()
                },
                track: Some(i),
                ..blank()
            },
        );
    }
    rows
}

/// Mixes: each DJ (in list order, as `library::load` sorts them) with their mixes under them.
fn build_mixes(lib: &Library) -> Vec<ListRow> {
    let mut rows = Vec::new();
    let mut y = 0.0;
    let mut i = 0;
    while i < lib.tracks.len() {
        let dj = &lib.tracks[i].collection;
        let end = (i..lib.tracks.len())
            .find(|&j| lib.tracks[j].collection != *dj)
            .unwrap_or(lib.tracks.len());
        let mixes: Vec<&Track> = lib.tracks[i..end].iter().collect();
        rows.push(ListRow {
            kind: RowKind::Dj,
            title: dj.clone(),
            subtitle: dj_summary(lib, &mixes),
            album: Some(lib.tracks[i].album),
            y,
            height: DJ_HEIGHT,
            ..blank()
        });
        y += DJ_HEIGHT;
        for (k, t) in mixes.iter().enumerate() {
            rows.push(ListRow {
                kind: RowKind::Mix,
                title: t.title.clone(),
                subtitle: t.artist.clone(),
                length: if t.duration_ms > 0 {
                    clock(t.duration_ms as f64 / 1000.0)
                } else {
                    String::new()
                },
                track: Some(i + k),
                y,
                height: TRACK_HEIGHT,
                ..blank()
            });
            y += TRACK_HEIGHT;
        }
        i = end;
    }
    rows
}

/// "5 stations".
pub fn station_summary(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => "1 station".into(),
        n => format!("{n} stations"),
    }
}

/// Radio: a row per station, named, with what it's playing (or a status) under it, else its host.
pub fn build_stations<'a>(
    stations: impl IntoIterator<Item = (&'a str, &'a str, Option<&'a str>)>,
) -> Vec<ListRow> {
    stations
        .into_iter()
        .enumerate()
        .map(|(i, (name, url, now))| ListRow {
            kind: RowKind::Station,
            title: name.to_string(),
            subtitle: now.map_or_else(|| crate::radio::host(url), str::to_string),
            track: Some(i),
            y: i as f32 * STATION_HEIGHT,
            height: STATION_HEIGHT,
            ..blank()
        })
        .collect()
}

fn blank() -> ListRow {
    ListRow {
        kind: RowKind::Track,
        title: String::new(),
        subtitle: String::new(),
        number: String::new(),
        length: String::new(),
        track: None,
        album: None,
        y: 0.0,
        height: 0.0,
    }
}

/// The rows that show in a view `height` tall scrolled `top` down the list, plus a few either
/// side so fast scrolling doesn't show gaps.
pub fn in_view(rows: &[ListRow], top: f32, height: f32) -> std::ops::Range<usize> {
    const SPARE: usize = 4;
    let mut start = rows
        .partition_point(|r| r.y + r.height <= top)
        .saturating_sub(SPARE);
    // The album heading draws the cover, which reaches below it: keep the heading while its
    // cover can still be seen.
    if let Some(a) = rows[..start].iter().rposition(|r| r.kind == RowKind::Album)
        && rows[a].y + MIN_ALBUM_BLOCK > top
        && rows[a + 1..start].iter().all(|r| r.kind != RowKind::Album)
    {
        start = a;
    }
    let end = (rows.partition_point(|r| r.y < top + height) + SPARE).min(rows.len());
    start..end.max(start)
}

/// The height of the whole list, including room for the last album's cover.
pub fn total_height(rows: &[ListRow]) -> f32 {
    let end = rows.last().map_or(0.0, |r| r.y + r.height);
    let last_album = rows
        .iter()
        .rev()
        .find(|r| r.kind == RowKind::Album)
        .map_or(0.0, |r| r.y + MIN_ALBUM_BLOCK);
    end.max(last_album)
}

/// How far to scroll so row `r` is fully in view, moving as little as possible. Scrolling up to
/// an album's first track brings its headings into view as well.
pub fn scroll_to(rows: &[ListRow], r: usize, top: f32, height: f32) -> f32 {
    let Some(row) = rows.get(r) else { return top };
    if row.y < top {
        let mut first = r;
        while first > 0 && rows[first - 1].track.is_none() {
            first -= 1;
        }
        rows[first].y
    } else if row.y + row.height > top + height {
        row.y + row.height - height
    } else {
        top
    }
}

/// Type to jump, as 2.x's ListJump: the first entry (in list order) whose name starts with what
/// was typed, ignoring case, accents and a leading "The". Typing one letter again and again
/// ("bbb") steps through the names starting with it, as Explorer does. `entries` are (row, name);
/// a name repeated (an artist's albums) counts once. Not a search: nothing is hidden.
pub fn jump(entries: &[(usize, &str)], typed: &str) -> Option<usize> {
    let plain = |s: &str| crate::online::normalize_for_prefix(s);
    if typed.trim().is_empty() {
        return None;
    }
    let first = typed.chars().next()?.to_lowercase().next()?;
    let repeated = typed.chars().count() > 1
        && typed
            .chars()
            .all(|c| c.to_lowercase().next() == Some(first));
    let prefix = plain(if repeated {
        &typed[..typed.chars().next()?.len_utf8()]
    } else {
        typed
    });
    let mut seen = std::collections::HashSet::new();
    let starts: Vec<usize> = entries
        .iter()
        .filter(|(_, name)| seen.insert(name.to_lowercase()))
        .filter(|(_, name)| {
            let n = plain(name);
            n.starts_with(&prefix)
                || n.strip_prefix("the ")
                    .is_some_and(|rest| rest.starts_with(&prefix))
        })
        .map(|(r, _)| *r)
        .collect();
    if starts.is_empty() {
        return None;
    }
    Some(if repeated {
        starts[(typed.chars().count() - 1) % starts.len()]
    } else {
        starts[0]
    })
}

/// The heading a row sits under (an album or DJ heading, not a disc heading), or the row itself.
pub fn heading_of(rows: &[ListRow], r: usize) -> usize {
    (0..=r)
        .rev()
        .find(|&i| matches!(rows[i].kind, RowKind::Album | RowKind::Dj))
        .unwrap_or(r)
}

/// Where to scroll to show row `r`, as 2.x does: its heading at the top when the heading and
/// the row fit in the view (with the artist's heading too, for an artist's first album), else the
/// row a third of the way down.
pub fn scroll_showing(rows: &[ListRow], r: usize, height: f32) -> f32 {
    let Some(row) = rows.get(r) else { return 0.0 };
    let mut h = heading_of(rows, r);
    if h > 0 && matches!(rows[h - 1].kind, RowKind::Artist | RowKind::Filter) {
        h -= 1;
    }
    let top = rows[h].y;
    if row.y + row.height - top <= height {
        top
    } else {
        (row.y - height / 3.0).max(0.0)
    }
}

/// The track row `steps` track rows away from `from` (negative: up), stopping at the first and
/// last tracks. Headings are skipped. None when the list has no tracks.
pub fn step(rows: &[ListRow], from: Option<usize>, steps: i32) -> Option<usize> {
    let tracks: Vec<usize> = (0..rows.len())
        .filter(|&i| rows[i].track.is_some())
        .collect();
    let last = tracks.len().checked_sub(1)?;
    // Where we are, counted in tracks. From a heading, the track below it is one step down and
    // the track above it one step up.
    let here = match from.map(|f| (f, tracks.iter().position(|&i| i >= f))) {
        None => -1,
        Some((_, None)) => tracks.len() as i32,
        Some((f, Some(p))) if tracks[p] == f || steps < 0 => p as i32,
        Some((_, Some(p))) => p as i32 - 1,
    };
    let to = (here + steps).clamp(0, last as i32) as usize;
    Some(tracks[to])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Kind, TrackRow};
    use crate::library::load;

    fn lib() -> Library {
        let row =
            |path: &str, title: &str, album: &str, disc: i32, track: i32, artist: &str| TrackRow {
                stored_path: path.into(),
                title: Some(title.into()),
                artist: Some(artist.into()),
                album: Some(album.into()),
                album_artist: Some("Ana".into()),
                year: 2001,
                disc_no: disc,
                track_no: track,
                duration_ms: 187_000,
                ..TrackRow::default()
            };
        load(
            &[
                row(r"D:\M\A\1.flac", "One", "Alpha", 1, 1, "Ana"),
                row(r"D:\M\A\2.flac", "Two", "Alpha", 2, 1, "Ana feat. Ben"),
                row(r"D:\M\B\1.flac", "Solo", "Beta", 0, 3, "Ana"),
            ],
            Kind::Music,
            &[],
            r"C:\Melora",
        )
    }

    #[test]
    fn headings_come_before_each_artist_album_and_disc() {
        let rows = build(&lib(), Kind::Music, None);
        let shape: Vec<(RowKind, &str)> = rows.iter().map(|r| (r.kind, r.title.as_str())).collect();
        assert_eq!(
            shape,
            [
                (RowKind::Artist, "Ana"),
                (RowKind::Album, "Alpha"),
                (RowKind::Disc, "Disc 1"),
                (RowKind::Track, "One"),
                (RowKind::Disc, "Disc 2"),
                (RowKind::Track, "Two"),
                (RowKind::Album, "Beta"),
                (RowKind::Track, "Solo"),
            ]
        );
        assert_eq!(rows[0].subtitle, "2 albums  ·  9m  ·  2001");
        assert_eq!(rows[1].subtitle, "2001  ·  6m"); // under its own artist: no name again
        assert_eq!(rows[3].subtitle, ""); // same artist as the album
        assert_eq!(rows[5].subtitle, "Ana feat. Ben");
        assert_eq!(
            (rows[7].number.as_str(), rows[7].length.as_str()),
            ("03", "3:07")
        );
        assert_eq!(rows[3].y, ARTIST_HEIGHT + ALBUM_HEIGHT + DISC_HEIGHT);
    }

    #[test]
    fn a_filter_gets_one_heading_and_albums_keep_their_artist() {
        let rows = build(&lib(), Kind::Music, Some("Series"));
        assert_eq!(
            (rows[0].kind, rows[0].title.as_str(), rows[0].album),
            (RowKind::Filter, "Series", None)
        );
        assert_eq!(rows[0].subtitle, "2 albums  ·  9m  ·  2001");
        assert_eq!(rows[1].subtitle, "Ana  ·  2001  ·  6m");
        assert_eq!(rows.iter().filter(|r| r.kind == RowKind::Artist).count(), 0);
        assert!(build(&Library::default(), Kind::Music, Some("Series")).is_empty());
    }

    #[test]
    fn compilations_go_under_various_artists_at_the_end() {
        let row = |path: &str, album: &str, artist: &str, compilation: bool| TrackRow {
            stored_path: path.into(),
            title: Some("t".into()),
            artist: Some(artist.into()),
            album: Some(album.into()),
            album_artist: Some(artist.into()),
            compilation,
            ..TrackRow::default()
        };
        let l = load(
            &[
                row(
                    r"D:\M\GU\1.flac",
                    "Global Underground 004: Oslo",
                    "Paul Oakenfold",
                    true,
                ),
                row(r"D:\M\Z\1.flac", "Zed's Album", "Zed", false),
                row(r"D:\M\A\1.flac", "Ana's Album", "Ana", false),
            ],
            Kind::Music,
            &[],
            r"C:\Melora",
        );
        let rows = build(&l, Kind::Music, None);
        let headings: Vec<(&str, &str)> = rows
            .iter()
            .filter(|r| r.kind == RowKind::Artist)
            .map(|r| (r.title.as_str(), r.subtitle.as_str()))
            .collect();
        assert_eq!(
            headings,
            [
                ("Ana", "1 album  ·  0m"),
                ("Zed", "1 album  ·  0m"),
                ("Various Artists", "1 album  ·  0m")
            ]
        );
        let last = rows
            .iter()
            .rposition(|r| r.kind == RowKind::Album)
            .expect("album");
        assert_eq!(rows[last].subtitle, "Paul Oakenfold"); // not the heading's artist: named
    }

    #[test]
    fn stepping_skips_headings_and_stops_at_the_ends() {
        let rows = build(&lib(), Kind::Music, None); // tracks at rows 3, 5 and 7
        assert_eq!(step(&rows, None, 1), Some(3));
        assert_eq!(step(&rows, Some(3), 1), Some(5));
        assert_eq!(step(&rows, Some(5), 1), Some(7));
        assert_eq!(step(&rows, Some(7), 1), Some(7));
        assert_eq!(step(&rows, Some(7), -1), Some(5));
        assert_eq!(step(&rows, Some(3), -5), Some(3));
        assert_eq!(step(&rows, Some(3), 10), Some(7));
        assert_eq!(step(&rows, Some(6), 1), Some(7)); // from a heading
        assert_eq!(step(&[], None, 1), None);
    }

    #[test]
    fn only_rows_in_view_and_a_few_spare() {
        let mut l = lib();
        let t = l.tracks[2].clone();
        l.tracks = vec![t; 100]; // one artist and album heading, then 100 tracks
        let rows = build(&l, Kind::Music, None);
        assert_eq!(in_view(&rows, 0.0, 200.0), 0..8); // two headings and 2 tracks start above 200 px, then 4 spare
        let r = in_view(&rows, 150.0, 100.0);
        assert_eq!(r.start, 0); // the headings stay while the cover shows
        let r = in_view(&rows, 1000.0, 100.0);
        assert!(rows[r.start + 4].y <= 1000.0 && rows[r.end - 5].y < 1100.0);
        assert_eq!(in_view(&rows, 99_999.0, 100.0), 98..102);
        assert_eq!(in_view(&[], 0.0, 100.0), 0..0);
    }

    #[test]
    fn scrolling_to_a_row_moves_as_little_as_possible() {
        // Ana 0-70, Alpha 70-138, Disc 1 138-168, One 168-200, Disc 2 200-230, Two 230-262,
        // Beta 266-334, Solo 334-366
        let rows = build(&lib(), Kind::Music, None);
        assert_eq!(rows[6].y, ARTIST_HEIGHT + MIN_ALBUM_BLOCK); // Alpha is short, so Beta waits for its cover
        assert_eq!(total_height(&rows), rows[6].y + MIN_ALBUM_BLOCK);
        assert_eq!(scroll_to(&rows, 3, 0.0, 200.0), 0.0); // already in view
        assert_eq!(scroll_to(&rows, 7, 0.0, 200.0), 166.0); // bottom edge lines up
        assert_eq!(scroll_to(&rows, 3, 180.0, 200.0), 0.0); // up to an album's first track: its headings too
        assert_eq!(scroll_to(&rows, 5, 240.0, 200.0), 200.0); // and to a disc's first track: its disc heading
    }

    #[test]
    fn summary_counts_and_totals() {
        let mut l = lib();
        assert_eq!(summary(&l, Kind::Music), "3 tracks  ·  9m");
        l.tracks.truncate(1);
        assert_eq!(summary(&l, Kind::Music), "1 track  ·  3m");
        assert_eq!(summary(&l, Kind::Mixes), "1 mix  ·  3m");
        let t = l.tracks[0].clone();
        l.tracks = vec![t; 1234];
        assert_eq!(summary(&l, Kind::Music), "1,234 tracks  ·  2d 16h");
        assert_eq!(summary(&Library::default(), Kind::Music), "");
    }

    #[test]
    fn mixes_get_a_heading_per_dj_with_a_summary() {
        let mix = |path: &str, title: &str, ms: i64| TrackRow {
            stored_path: path.into(),
            title: Some(title.into()),
            artist: Some("Someone".into()),
            duration_ms: ms,
            ..TrackRow::default()
        };
        let l = load(
            &[
                mix(r"D:\Mixes\Zed\a.mp3", "Late (2021-01-01)", 3_600_000),
                mix(r"D:\Mixes\Zed\b.mp3", "Early (2014-05-05)", 1_800_000),
                mix(r"D:\Mixes\Amy\c.mp3", "Undated", 2_700_000),
            ],
            Kind::Mixes,
            &[r"D:\Mixes".into()],
            r"C:\Melora",
        );
        let rows = build(&l, Kind::Mixes, None);
        let shape: Vec<(RowKind, &str, &str)> = rows
            .iter()
            .map(|r| (r.kind, r.title.as_str(), r.subtitle.as_str()))
            .collect();
        assert_eq!(
            shape,
            [
                (RowKind::Dj, "Amy", "1 mix  ·  45m"),
                (RowKind::Mix, "Undated", "Someone"),
                (RowKind::Dj, "Zed", "2 mixes  ·  1h 30m  ·  2014–2021"),
                (RowKind::Mix, "Early (2014-05-05)", "Someone"),
                (RowKind::Mix, "Late (2021-01-01)", "Someone"),
            ]
        );
        assert_eq!(rows[2].y, DJ_HEIGHT + TRACK_HEIGHT);
        assert_eq!(step(&rows, Some(1), 1), Some(3)); // over the next DJ's heading
        assert_eq!(summary(&l, Kind::Mixes), "3 mixes  ·  2h 15m");
    }

    #[test]
    fn station_rows_show_what_is_playing_or_the_host() {
        let rows = build_stations([
            ("Groove Salad", "http://ice1.somafm.com/gs", None),
            ("BBC", "https://x.y/z", Some("Song")),
        ]);
        assert_eq!(
            (rows[0].subtitle.as_str(), rows[1].subtitle.as_str()),
            ("ice1.somafm.com", "Song")
        );
        assert_eq!((rows[1].track, rows[1].y), (Some(1), STATION_HEIGHT));
        assert_eq!(step(&rows, Some(0), 1), Some(1));
        assert_eq!(station_summary(2), "2 stations");
    }

    #[test]
    fn type_to_jump_like_2x() {
        let e = [
            (0, "ABBA"),
            (5, "Björk"),
            (9, "The Beatles"),
            (12, "Björk"),
            (15, "Bonobo"),
            (20, "Café del Mar"),
        ];
        assert_eq!(jump(&e, "bj"), Some(5));
        assert_eq!(jump(&e, "BEA"), Some(9)); // "The" is skipped
        assert_eq!(jump(&e, "cafe"), Some(20)); // accents ignored
        assert_eq!(jump(&e, "b"), Some(5));
        assert_eq!(jump(&e, "bb"), Some(9)); // the next name starting with b
        assert_eq!(jump(&e, "bbb"), Some(15)); // Björk's second entry counts once
        assert_eq!(jump(&e, "bbbb"), Some(5)); // and round again
        assert_eq!(jump(&e, "zz"), None);
        assert_eq!(jump(&e, " "), None);
    }

    #[test]
    fn showing_a_row_puts_its_heading_on_top_when_it_fits() {
        let rows = build(&lib(), Kind::Music, None); // Ana 0, Alpha 70, Two 230, Beta 266, Solo 334
        assert_eq!(heading_of(&rows, 5), 1);
        assert_eq!(scroll_showing(&rows, 5, 400.0), 0.0); // the first album: Ana's heading on top too
        assert_eq!(scroll_showing(&rows, 7, 400.0), 266.0); // Beta's
        assert_eq!(scroll_showing(&rows, 5, 100.0), 230.0 - 100.0 / 3.0); // doesn't fit: a third down
    }

    #[test]
    fn clock_formats() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(187.9), "3:07");
        assert_eq!(clock(3765.0), "1:02:45");
    }
}
