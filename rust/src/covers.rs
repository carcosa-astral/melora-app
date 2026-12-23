//! Album covers, found as 2.x finds them: a picture in the album's folder (or the folder above a
//! CD1\, Disc 2\ folder), else the one embedded in its files. They're shrunk to the size they're
//! shown at, on a worker thread, so a big scan of a 3000 px cover never sits in memory.

use std::path::Path;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use lofty::picture::PictureType;
use lofty::prelude::*;
use slint::{Rgba8Pixel, SharedPixelBuffer};

use crate::db::Db;
use crate::library::disc_folder_number;
use crate::online::{self, Query};

const NAMES: [&str; 4] = ["cover", "folder", "front", "album"];
/// An artist's own folder (Music\808 State\artist.jpg), for their heading in Music.
const ARTIST_NAMES: [&str; 2] = ["artist", "folder"];
/// The file name `artist_key` puts in an artist's folder: the loader looks beside it.
const ARTIST_PICTURE: &str = "melora-artist-picture";
const EXTENSIONS: [&str; 3] = ["jpg", "jpeg", "png"];

/// The cover picture's bytes for an album, from one of its tracks; None when it has none.
pub fn find(sample_track: &Path) -> Option<Vec<u8>> {
    if let Some(name) = artist_without_folder(sample_track) {
        return std::fs::read(own_artist_file(name)).ok();
    }
    folder_cover(sample_track).or_else(|| embedded_cover(sample_track))
}

/// The artist's name in an `artist:<name>` key (`artist_key` for one without a folder).
fn artist_without_folder(key: &Path) -> Option<&str> {
    key.to_str()?.strip_prefix("artist:")
}

/// A picture set for an artist without a folder of their own, beside the ones saved from Deezer
/// (which it wins over, as it's found first).
fn own_artist_file(artist: &str) -> std::path::PathBuf {
    online::saved_file(&Query::MusicArtist(artist.to_string())).with_extension("own")
}

fn folder_cover(track: &Path) -> Option<Vec<u8>> {
    std::fs::read(folder_cover_file(track)?).ok()
}

/// The album's folder: the track's own, or the one above a CD1\, Disc 2\ folder.
pub fn album_dir(track: &Path) -> Option<&Path> {
    let dir = track.parent()?;
    let is_disc = dir
        .file_name()
        .is_some_and(|n| disc_folder_number(&n.to_string_lossy()) > 0);
    if is_disc { dir.parent() } else { Some(dir) }
}

/// The picture file the cover comes from: in the track's folder, else the album's folder.
pub fn folder_cover_file(track: &Path) -> Option<std::path::PathBuf> {
    let dir = track.parent()?;
    let artist = track.file_name().is_some_and(|n| n == ARTIST_PICTURE);
    let names: &[&str] = if artist { &ARTIST_NAMES } else { &NAMES };
    let dirs = [Some(dir), album_dir(track).filter(|a| *a != dir && !artist)];
    for dir in dirs.into_iter().flatten() {
        // Names are matched ignoring case, so read the folder once rather than guessing spellings.
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let files: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        for name in names {
            for ext in EXTENSIONS {
                let wanted = format!("{name}.{ext}");
                let hit = files.iter().find(|p| {
                    p.file_name()
                        .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(&wanted))
                });
                if let Some(p) = hit {
                    return Some(p.clone());
                }
            }
        }
    }
    None
}

/// Makes `picture` (JPEG or PNG bytes) an album's cover: it replaces the folder picture the cover
/// comes from now (which goes to the Recycle Bin), or becomes cover.jpg (or .png) in the album's
/// folder. The files themselves aren't touched. Returns the file written.
/// Given an `artist_key`, it's the artist's picture: artist.jpg in their folder, or Melora's own
/// copy in `data\covers` for one without a folder.
pub fn set_cover(sample_track: &Path, picture: &[u8]) -> Result<std::path::PathBuf, String> {
    let ext = match image::guess_format(picture) {
        Ok(image::ImageFormat::Jpeg) => "jpg",
        Ok(image::ImageFormat::Png) => "png",
        _ => return Err("that isn't a JPEG or PNG picture".into()),
    };
    if image::load_from_memory(picture).is_err() {
        return Err("the picture can't be read".into());
    }
    if let Some(name) = artist_without_folder(sample_track) {
        let file = own_artist_file(name);
        let temp = file.with_extension("melora-new");
        file.parent()
            .map(std::fs::create_dir_all)
            .transpose()
            .and_then(|_| std::fs::write(&temp, picture))
            .and_then(|()| std::fs::rename(&temp, &file))
            .map_err(|e| e.to_string())?;
        return Ok(file);
    }
    let artist = sample_track
        .file_name()
        .is_some_and(|n| n == ARTIST_PICTURE);
    let fresh = if artist { "artist" } else { "cover" };
    let old = folder_cover_file(sample_track);
    let (dir, stem) = match &old {
        Some(p) => (
            p.parent().ok_or("no folder")?.to_path_buf(),
            p.file_stem()
                .map_or(fresh.into(), |s| s.to_string_lossy().into_owned()),
        ),
        None if artist => (
            sample_track.parent().ok_or("no folder")?.to_path_buf(),
            fresh.to_string(),
        ),
        None => (
            album_dir(sample_track).ok_or("no folder")?.to_path_buf(),
            fresh.to_string(),
        ),
    };
    let new = dir.join(format!("{stem}.{ext}"));
    // Written next to it first, so a failure leaves the old cover where it was.
    let temp = dir.join(format!("{stem}.melora-new"));
    std::fs::write(&temp, picture).map_err(|e| e.to_string())?;
    if let Some(old) = &old
        && !crate::window::recycle(old)
    {
        let _ = std::fs::remove_file(&temp);
        return Err(format!(
            "couldn't move {} to the Recycle Bin",
            old.display()
        ));
    }
    if new.exists() && !crate::window::recycle(&new) {
        let _ = std::fs::remove_file(&temp);
        return Err(format!(
            "couldn't move {} to the Recycle Bin",
            new.display()
        ));
    }
    std::fs::rename(&temp, &new).map_err(|e| e.to_string())?;
    Ok(new)
}

/// A Windows bitmap from the clipboard (BITMAPINFOHEADER, then 24- or 32-bit pixels, bottom row
/// first unless the height is negative) as PNG bytes. None for any other kind.
pub fn dib_to_png(dib: &[u8]) -> Option<Vec<u8>> {
    let u32_at = |i: usize| Some(u32::from_le_bytes(dib.get(i..i + 4)?.try_into().ok()?));
    let header = u32_at(0)? as usize;
    let width = u32_at(4)? as i32;
    let height = u32_at(8)? as i32;
    let bits = u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?);
    let compression = u32_at(16)?;
    // BI_RGB, or BI_BITFIELDS with the usual masks (which follow a 40-byte header).
    let masks = if compression == 3 && header == 40 {
        12
    } else {
        0
    };
    if !(compression == 0 || compression == 3) || !(bits == 24 || bits == 32) || width <= 0 {
        return None;
    }
    let (w, h) = (width as u32, height.unsigned_abs());
    if w > 10_000 || h == 0 || h > 10_000 {
        return None;
    }
    let bytes_per = usize::from(bits / 8);
    let stride = (w as usize * bytes_per).div_ceil(4) * 4;
    let pixels = dib.get(header + masks..)?;
    if pixels.len() < stride * h as usize {
        return None;
    }
    let mut img = image::RgbaImage::new(w, h);
    for y in 0..h {
        let src_row = if height > 0 { h - 1 - y } else { y } as usize;
        let row = &pixels[src_row * stride..];
        for x in 0..w as usize {
            let p = &row[x * bytes_per..];
            // Clipboard bitmaps usually leave the alpha byte at 0: treat them as opaque.
            img.put_pixel(x as u32, y, image::Rgba([p[2], p[1], p[0], 255]));
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Where an album artist's picture comes from: a picture in their own folder (the folder above
/// the album's, when it's named after them), as a key the loader understands.
pub fn artist_key(sample_track: &Path, artist: &str) -> String {
    let named = album_dir(sample_track).and_then(Path::parent).filter(|d| {
        d.file_name().is_some_and(|n| {
            online::normalize(&n.to_string_lossy(), false) == online::normalize(artist, false)
        })
    });
    match named {
        // A file that isn't there, in their folder: the loader looks beside it.
        Some(d) => d.join(ARTIST_PICTURE).to_string_lossy().into_owned(),
        None => format!("artist:{artist}"),
    }
}

fn embedded_cover(track: &Path) -> Option<Vec<u8>> {
    let file = lofty::read_from_path(track).ok()?;
    let tag = file.primary_tag().or_else(|| file.first_tag())?;
    let pictures = tag.pictures();
    let front = pictures
        .iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or(pictures.first())?;
    Some(front.data().to_vec())
}

/// Decodes a picture, crops it to a square `px` wide (filling it, as 2.x does) and rounds its
/// corners by `radius` pixels (half of `px` makes a circle). The rounding is baked into the
/// picture because Slint's software renderer doesn't round a clipped image.
pub fn thumbnail(bytes: &[u8], px: u32, radius: f32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let image = image::load_from_memory(bytes).ok()?;
    let mut square = image
        .resize_to_fill(px, px, image::imageops::FilterType::Triangle)
        .to_rgba8();
    round_corners(&mut square, radius);
    Some(SharedPixelBuffer::clone_from_slice(
        square.as_raw(),
        square.width(),
        square.height(),
    ))
}

/// Makes the corners outside a rounded square see-through, with a one-pixel soft edge.
fn round_corners(img: &mut image::RgbaImage, radius: f32) {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let r = radius.clamp(0.0, w.min(h) / 2.0);
    if r <= 0.0 {
        return;
    }
    for (x, y, p) in img.enumerate_pixels_mut() {
        // Distance from the pixel's centre to the nearest corner circle's centre, in a corner zone.
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let dx = if cx < r {
            r - cx
        } else if cx > w - r {
            cx - (w - r)
        } else {
            0.0
        };
        let dy = if cy < r {
            r - cy
        } else if cy > h - r {
            cy - (h - r)
        } else {
            0.0
        };
        let outside = (dx * dx + dy * dy).sqrt() - r; // > 0 outside the rounded edge
        let coverage = (0.5 - outside).clamp(0.0, 1.0);
        p.0[3] = (f32::from(p.0[3]) * coverage).round() as u8;
    }
}

type Done = Vec<(String, Option<SharedPixelBuffer<Rgba8Pixel>>)>;

/// Finds and shrinks covers on its own thread, one at a time, in the order asked.
type Request = (String, u32, f32, Option<Query>);

/// A picture found online for an album or DJ without one: saved earlier, or looked up, fetched
/// and saved now in `data\covers` (the music's own folders are never written to), as 2.x does.
fn online_picture(db: Option<&Db>, agent: &ureq::Agent, q: &Query) -> Option<Vec<u8>> {
    let file = online::saved_file(q);
    if let Ok(bytes) = std::fs::read(&file) {
        return Some(bytes);
    }
    let url = online::find(db?, agent, q, online::now())?;
    let bytes = online::download(agent, &url).filter(|b| image::load_from_memory(b).is_ok())?;
    let saved = file
        .parent()
        .map(std::fs::create_dir_all)
        .transpose()
        .and_then(|_| std::fs::write(&file, &bytes));
    if let Err(e) = saved {
        crate::log::write(&format!("Couldn't save a cover in {}: {e}", file.display()));
    }
    Some(bytes)
}

pub struct Loader {
    requests: Sender<Request>,
    /// Finished covers (None: the album has none), keyed by its sample track's path.
    pub done: Arc<Mutex<Done>>,
}

impl Loader {
    /// `db_file` and `base` let the worker look pictures up online (its own connection, as the
    /// scanner has). `notify` is called (on the worker) after each cover.
    pub fn new(
        db_file: std::path::PathBuf,
        base: String,
        notify: impl Fn() + Send + 'static,
    ) -> Loader {
        let (requests, rx) = channel::<Request>();
        let done: Arc<Mutex<Done>> = Arc::default();
        let out = done.clone();
        std::thread::spawn(move || {
            let db = Db::open(&db_file, &base).ok();
            let agent = online::agent();
            // shortcut: covers asked for and then scrolled past are still made, in order; skip
            // stale ones if fast scrolling through a big library feels slow.
            for (key, px, radius, query) in rx {
                let bytes = find(Path::new(&key))
                    .or_else(|| query.and_then(|q| online_picture(db.as_ref(), &agent, &q)));
                let cover = bytes.and_then(|b| thumbnail(&b, px, radius));
                out.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((key, cover));
                notify();
            }
        });
        Loader { requests, done }
    }

    /// Asks for a picture `px` wide with corners rounded by `radius` pixels; `online` is what to
    /// look up when the album or DJ has no picture of its own (None: don't).
    pub fn request(&self, key: String, px: u32, radius: f32, online: Option<Query>) {
        // Only fails once the worker is gone, when there's nobody left to show covers to.
        let _ = self.requests.send((key, px, radius, online));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(w, h, image::Rgba([10, 20, 30, 255]))
            .write_to(&mut out, image::ImageFormat::Png)
            .expect("png");
        out.into_inner()
    }

    #[test]
    fn finds_a_folder_cover_ignoring_case_and_above_disc_folders() {
        let dir = std::env::temp_dir().join(format!("melora-rs-covers-{}", std::process::id()));
        let disc = dir.join("CD2");
        std::fs::create_dir_all(&disc).expect("dirs");
        std::fs::write(dir.join("Folder.PNG"), png(2, 2)).expect("cover");
        std::fs::write(disc.join("01.flac"), b"").expect("track");
        std::fs::write(dir.join("02.flac"), b"").expect("track");

        assert!(find(&disc.join("01.flac")).is_some()); // from the folder above CD2
        assert!(find(&dir.join("02.flac")).is_some());
        std::fs::remove_file(dir.join("Folder.PNG")).expect("rm");
        assert!(find(&dir.join("02.flac")).is_none()); // no picture, and the file has no tags
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_artist_folder_named_after_them_has_their_picture() {
        let dir = std::env::temp_dir().join(format!("melora-rs-artist-{}", std::process::id()));
        let album = dir.join("Ana").join("First");
        std::fs::create_dir_all(&album).expect("dirs");
        std::fs::write(dir.join("Ana").join("artist.png"), png(2, 2)).expect("photo");
        let key = artist_key(&album.join("01.flac"), "Ana");
        assert!(find(Path::new(&key)).is_some());
        assert_eq!(artist_key(&album.join("01.flac"), "Ben"), "artist:Ben"); // not their folder
        assert!(find(Path::new("artist:Ben")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_artist_picture_goes_in_their_folder() {
        let dir = std::env::temp_dir().join(format!("melora-rs-setartist-{}", std::process::id()));
        let album = dir.join("Ana").join("First");
        std::fs::create_dir_all(&album).expect("dirs");
        std::fs::write(album.join("cover.png"), png(2, 2)).expect("album cover");
        let key = artist_key(&album.join("01.flac"), "Ana");
        assert!(find(Path::new(&key)).is_none()); // the album's cover isn't theirs
        let written = set_cover(Path::new(&key), &png(4, 4)).expect("set");
        assert_eq!(written, dir.join("Ana").join("artist.png"));
        assert_eq!(
            find(Path::new(&key)).map(|b| b.len()),
            Some(png(4, 4).len())
        );
        assert!(album.join("cover.png").exists()); // left alone
        std::fs::remove_dir_all(&dir).expect("rm");
    }

    #[test]
    fn a_new_cover_is_written_beside_the_tracks_or_over_the_one_found() {
        let dir = std::env::temp_dir().join(format!("melora-rs-setcover-{}", std::process::id()));
        let disc = dir.join("CD1");
        std::fs::create_dir_all(&disc).expect("dirs");
        let track = disc.join("01.flac");
        assert!(set_cover(&track, b"not a picture").is_err());
        let written = set_cover(&track, &png(3, 3)).expect("set");
        assert_eq!(written, dir.join("cover.png")); // the album's folder, above CD1
        assert_eq!(find(&track).map(|b| b.len()), Some(png(3, 3).len()));
        std::fs::remove_dir_all(&dir).expect("rm");
    }

    #[test]
    fn a_clipboard_bitmap_becomes_a_png() {
        // 2 x 1, 24-bit, bottom row first: a blue pixel then a red one, padded to 8 bytes.
        let mut dib = vec![0u8; 40];
        dib[0] = 40;
        dib[4] = 2;
        dib[8] = 1;
        dib[12] = 1;
        dib[14] = 24;
        dib.extend([255, 0, 0, 0, 0, 255, 0, 0]);
        let png = dib_to_png(&dib).expect("png");
        let img = image::load_from_memory(&png).expect("decodes").to_rgba8();
        assert_eq!(img.get_pixel(0, 0).0, [0, 0, 255, 255]);
        assert_eq!(img.get_pixel(1, 0).0, [255, 0, 0, 255]);
        assert!(dib_to_png(&dib[..30]).is_none());
    }

    #[test]
    fn thumbnails_are_square_and_the_asked_size() {
        let t = thumbnail(&png(40, 20), 8, 0.0).expect("thumbnail");
        assert_eq!((t.width(), t.height()), (8, 8));
        assert!(thumbnail(b"not a picture", 8, 0.0).is_none());
    }

    #[test]
    fn corners_are_rounded_into_the_picture() {
        let alpha = |t: &SharedPixelBuffer<Rgba8Pixel>, x: usize, y: usize| {
            t.as_slice()[y * t.width() as usize + x].a
        };
        let circle = thumbnail(&png(40, 40), 40, 20.0).expect("thumbnail");
        assert_eq!(alpha(&circle, 0, 0), 0); // the corner is gone
        assert_eq!(alpha(&circle, 20, 20), 255); // the middle stays
        assert!(alpha(&circle, 20, 0) > 240); // the top edge's middle stays (bar a soft edge)
        let square = thumbnail(&png(40, 40), 40, 0.0).expect("thumbnail");
        assert_eq!(alpha(&square, 0, 0), 255); // no rounding asked
        let rounded = thumbnail(&png(40, 40), 40, 6.0).expect("thumbnail");
        assert_eq!(alpha(&rounded, 0, 0), 0);
        assert_eq!(alpha(&rounded, 6, 0), 255); // just past the corner
    }
}
