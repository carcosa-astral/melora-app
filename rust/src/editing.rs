//! Music (4.0): editing a track's or an album's tags, and an album's cover. Tags are written to
//! the files on a thread of their own, then the library is scanned again to show them.

use std::path::Path;

use slint::{ComponentHandle, Model, VecModel};

use crate::db::Kind;
use crate::rows::RowKind;
use crate::tags::{self, Changes};
use crate::{AppWindow, TagField, covers, log, window};

const TRACK_FIELDS: [&str; 4] = ["Title", "Artist", "Track number", "Disc number"];
const ALBUM_FIELDS: [&str; 4] = ["Album", "Album artist", "Sort album artist as", "Year"];

/// The tag editor's work while it's open.
pub struct TagEdit {
    paths: Vec<String>,
    album: bool,
    /// The fields as the file had them when the editor opened.
    was: Vec<String>,
    /// Saved, and waiting for "Change N files?".
    waiting: Option<Changes>,
}

impl crate::player::Player {
    /// The album row `r` in Music is the heading of: its sample track, title and every track.
    fn album_at(&self, r: usize) -> Option<(String, String, Vec<String>)> {
        let view = &self.views[0];
        let a = view
            .rows
            .get(r)
            .filter(|row| row.kind == RowKind::Album)?
            .album?;
        let album = &view.lib.albums[a];
        // The whole album, even when a filter shows only some of its tracks.
        let base = crate::paths::base_dir().to_string_lossy().into_owned();
        let full = self
            .db
            .as_ref()
            .and_then(|db| crate::load(db, Kind::Music, &base).ok());
        let lib = full.as_ref().unwrap_or(&view.lib);
        let index = lib
            .tracks
            .iter()
            .find(|t| t.path == album.sample_path)
            .map(|t| t.album)?;
        let paths = lib
            .tracks
            .iter()
            .filter(|t| t.album == index)
            .map(|t| t.path.clone())
            .collect();
        Some((album.sample_path.clone(), album.title.clone(), paths))
    }

    /// F2 on a track, or the menu on a track or an album heading: opens the tag editor.
    pub fn edit_tags(&mut self, ui: &AppWindow, row: i32) {
        let Ok(r) = usize::try_from(row) else { return };
        if self.tab != 0 {
            return;
        }
        let view = &self.views[0];
        let Some(list_row) = view.rows.get(r) else {
            return;
        };
        let (album, heading, paths, sample) = match list_row.kind {
            RowKind::Track => {
                let Some(t) = list_row.track.and_then(|i| view.lib.tracks.get(i)) else {
                    return;
                };
                (false, t.title.clone(), vec![t.path.clone()], t.path.clone())
            }
            RowKind::Album => {
                let Some((sample, title, paths)) = self.album_at(r) else {
                    return;
                };
                (true, title, paths, sample)
            }
            _ => return,
        };
        if self.is_open(&paths) {
            ui.set_summary(
                format!("{} is playing. Play something else to edit it", what(album)).into(),
            );
            return;
        }
        let was = match tags::fields(Path::new(&sample), album) {
            Ok(f) => f,
            Err(e) => {
                ui.set_summary(format!("Couldn't read the tags ({e})").into());
                return;
            }
        };
        let labels = if album { ALBUM_FIELDS } else { TRACK_FIELDS };
        let fields: Vec<TagField> = labels
            .iter()
            .zip(&was)
            .map(|(label, value)| TagField {
                label: (*label).into(),
                value: value.as_str().into(),
            })
            .collect();
        ui.set_tags_heading(heading.into());
        ui.set_tags_fields(std::rc::Rc::new(VecModel::from(fields)).into());
        ui.set_tags_note(
            if album {
                format!(
                    "Saved into all {} of the album's files. A blank field is left as it is.",
                    paths.len()
                )
            } else {
                "Saved into the file. A blank field is left as it is.".to_string()
            }
            .into(),
        );
        ui.set_tags_error(false);
        ui.set_tags_open(true);
        self.tag_edit = Some(TagEdit {
            paths,
            album,
            was,
            waiting: None,
        });
    }

    /// The editor's Save: writes a track's changes, or asks first for an album's.
    pub fn save_tags(&mut self, ui: &AppWindow) {
        let Some(edit) = &mut self.tag_edit else {
            return;
        };
        if ui.get_tags_note() == "Saving…" {
            return;
        }
        let now: Vec<String> = ui
            .get_tags_fields()
            .iter()
            .map(|f| f.value.to_string())
            .collect();
        let changes = match tags::changes(edit.album, &edit.was, &now) {
            Ok(c) => c,
            Err(e) => {
                ui.set_tags_note(e.into());
                ui.set_tags_error(true);
                return;
            }
        };
        if changes.is_empty() {
            ui.set_tags_open(false);
            return;
        }
        if edit.paths.len() > 1 {
            edit.waiting = Some(changes);
            ui.set_confirm_message(format!("Change {} files?", edit.paths.len()).into());
            ui.set_confirm_action("Change".into());
            ui.set_confirm_open(true);
            return;
        }
        self.write_tags(ui, changes);
    }

    /// "Change N files?" answered Change. True when it was the tag editor asking.
    pub fn confirm_tags(&mut self, ui: &AppWindow) -> bool {
        // Only while the editor is open: one cancelled and closed must never write later.
        let Some(changes) = self
            .tag_edit
            .as_mut()
            .filter(|_| ui.get_tags_open())
            .and_then(|e| e.waiting.take())
        else {
            return false;
        };
        ui.set_confirm_open(false);
        self.write_tags(ui, changes);
        true
    }

    /// Writes on a thread of its own (an album of big files takes a moment), then scans. The
    /// editor stays open to name any file that couldn't be written.
    fn write_tags(&mut self, ui: &AppWindow, changes: Changes) {
        let Some(edit) = &self.tag_edit else { return };
        let paths = edit.paths.clone();
        // Rewriting a file the player has open can glitch what's heard, so it's never done.
        if self.is_open(&paths) {
            ui.set_tags_note(
                format!(
                    "{} is playing now. Play something else, then Save again.",
                    what(edit.album)
                )
                .into(),
            );
            ui.set_tags_error(true);
            return;
        }
        // Lets go of the track lined up next, which may be one of these; the rescan after the
        // write lines it up again.
        // shortcut: if the playing track ends during the write, the next one opens mid-write
        // (a second at most); fine unless that glitch is ever heard.
        self.engine.set_next(None);
        ui.set_tags_note("Saving…".into());
        ui.set_tags_error(false);
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let mut failed = Vec::new();
            for path in &paths {
                match tags::write(Path::new(path), &changes) {
                    Ok(()) => log::write(&format!("Changed the {} of {path}", changes.names())),
                    Err(e) => {
                        log::write(&format!(
                            "Couldn't change the tags of {path}, left as it was: {e}"
                        ));
                        failed.push(format!("{} ({e})", file_name(path)));
                    }
                }
            }
            let total = paths.len();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                if failed.is_empty() {
                    ui.set_tags_open(false);
                } else {
                    let of = if total > 1 {
                        format!(" of {total}")
                    } else {
                        String::new()
                    };
                    ui.set_tags_note(
                        format!(
                            "Couldn't change {}{of}, left as it was: {}",
                            if failed.len() == 1 {
                                "1 file".to_string()
                            } else {
                                format!("{} files", failed.len())
                            },
                            failed.join(", ")
                        )
                        .into(),
                    );
                    ui.set_tags_error(true);
                }
                ui.invoke_rescan();
            });
        });
    }

    /// What row `r`'s picture is: an album's cover (keyed by its sample track) or an artist's
    /// picture (keyed by `covers::artist_key`), with its name and which of the two it is.
    fn picture_at(&self, row: i32) -> Option<(String, String, &'static str)> {
        let r = usize::try_from(row).ok()?;
        let view = &self.views[0];
        let list_row = view.rows.get(r)?;
        if list_row.kind == RowKind::Artist {
            let album = view.lib.albums.get(list_row.album?)?;
            let key = covers::artist_key(Path::new(&album.sample_path), &list_row.title);
            return Some((key, list_row.title.clone(), "picture"));
        }
        let (sample, title, _) = self.album_at(r)?;
        Some((sample, title, "cover"))
    }

    /// "Change cover…" on an album, "Change picture…" on an artist: a picture file picked.
    pub fn change_cover(&mut self, ui: &AppWindow, row: i32) {
        let Some((key, title, what)) = self.picture_at(row) else {
            return;
        };
        let Some(file) = rfd::FileDialog::new()
            .set_title(format!(
                "{} for {title}",
                if what == "cover" { "Cover" } else { "Picture" }
            ))
            .add_filter("Pictures", &["jpg", "jpeg", "png"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read(&file) {
            Ok(bytes) => self.set_cover(ui, &key, &title, what, &bytes),
            Err(e) => ui.set_summary(format!("Couldn't read {} ({e})", file.display()).into()),
        }
    }

    /// "Paste cover" or "Paste picture": a picture copied in Explorer, a browser or an editor.
    pub fn paste_cover(&mut self, ui: &AppWindow, row: i32) {
        let Some((key, title, what)) = self.picture_at(row) else {
            return;
        };
        match window::clipboard_picture() {
            Some(bytes) => self.set_cover(ui, &key, &title, what, &bytes),
            None => ui.set_summary("There's no picture on the clipboard to paste".into()),
        }
    }

    /// True when one of `paths` is playing or paused.
    fn is_open(&self, paths: &[String]) -> bool {
        paths.iter().any(|p| self.engine.has_open(Path::new(p)))
    }

    fn set_cover(&mut self, ui: &AppWindow, key: &str, title: &str, what: &str, picture: &[u8]) {
        match covers::set_cover(Path::new(key), picture) {
            Ok(file) => {
                log::write(&format!("New {what} for {title}: {}", file.display()));
                ui.set_summary(format!("New {what} for {title}").into());
                // Shown again from the new file.
                self.covers.remove(key);
                self.pending.remove(key);
                self.refresh_view(ui);
            }
            Err(e) => {
                log::write(&format!("Couldn't change the {what} of {title}: {e}"));
                ui.set_summary(format!("Couldn't change the {what} ({e})").into());
            }
        }
    }
}

fn what(album: bool) -> &'static str {
    if album { "This album" } else { "This track" }
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or(path.to_string(), |n| n.to_string_lossy().into_owned())
}
