// Release builds have no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bass;
mod covers;
mod db;
mod discord;
mod editing;
mod engine;
mod filters;
mod folder;
mod library;
mod log;
mod logos;
mod media;
mod online;
mod paths;
mod player;
mod queue;
mod radio;
mod rows;
mod scrobble;
mod scrobbler;
mod tags;
mod tray;
mod update;
mod watch;
mod window;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use db::{Db, Kind};
use engine::Engine;
use library::Library;
use player::{Player, Station, View};
use queue::{Queue, Repeat};
use slint::{ComponentHandle, Model, Timer, TimerMode, VecModel};

slint::include_modules!();

/// The libraries in tab order.
const KINDS: [Kind; 2] = [Kind::Music, Kind::Mixes];

/// Runs library scans on a worker thread, one at a time; a scan asked for while one runs
/// happens straight after it. The result waits in `ready` for the UI thread.
#[derive(Default)]
struct Scanner {
    busy: AtomicBool,
    again: AtomicBool,
    ready: Mutex<Option<Result<[Library; 2], String>>>,
}

/// Loads one library from the database. Mixes are grouped by the mixes folder they're under.
fn load(db: &Db, kind: Kind, base: &str) -> rusqlite::Result<Library> {
    let roots = if kind == Kind::Mixes {
        db.folders(kind)?
    } else {
        Vec::new()
    };
    Ok(library::load(&db.tracks(kind)?, kind, &roots, base))
}

/// Scans both libraries, each leaving out what's under the other's deeper folders.
fn scan_once(db_file: &Path, base: &str) -> Result<[Library; 2], String> {
    let run = || -> rusqlite::Result<[Library; 2]> {
        let mut db = Db::open(db_file, base)?;
        for kind in KINDS {
            let other = if kind == Kind::Music {
                Kind::Mixes
            } else {
                Kind::Music
            };
            let other_folders = db.folders(other)?;
            library::scan(&mut db, kind, &other_folders, base)?;
        }
        Ok([load(&db, Kind::Music, base)?, load(&db, Kind::Mixes, base)?])
    };
    run().map_err(|e| e.to_string())
}

fn start_scan(scanner: &Arc<Scanner>, ui: &AppWindow, db_file: PathBuf, base: String) {
    if scanner.busy.swap(true, Ordering::SeqCst) {
        scanner.again.store(true, Ordering::SeqCst);
        return;
    }
    ui.set_summary("Scanning…".into());
    let (scanner, weak) = (scanner.clone(), ui.as_weak());
    std::thread::spawn(move || {
        loop {
            let result = scan_once(&db_file, &base);
            *scanner.ready.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
            let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_library_ready());
            scanner.busy.store(false, Ordering::SeqCst);
            // Go again only if asked meanwhile, and nobody else has started one since.
            if !scanner.again.swap(false, Ordering::SeqCst)
                || scanner.busy.swap(true, Ordering::SeqCst)
            {
                break;
            }
        }
    });
}

/// Watches every library folder, asking the window for a rescan when changes settle.
fn watch_folders(db: &Db, ui: &AppWindow) -> Option<watch::Watch> {
    let mut folders = db.folders(Kind::Music).ok()?;
    folders.extend(db.folders(Kind::Mixes).ok()?);
    let weak = ui.as_weak();
    Some(watch::watch(&folders, move || {
        let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_rescan());
    }))
}

/// The worker that finds station logos online, reporting back to the window.
fn logo_loader(ui: &AppWindow, db_file: &Path, base: &str) -> logos::Loader {
    let weak = ui.as_weak();
    logos::Loader::new(db_file.to_path_buf(), base.to_string(), move || {
        let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_logos_ready());
    })
}

/// Fills in the Settings panel's folder lists.
fn show_folders(ui: &AppWindow, db: &Db) {
    for (kind, set) in [
        (
            Kind::Music,
            AppWindow::set_music_folders as fn(&AppWindow, _),
        ),
        (Kind::Mixes, AppWindow::set_mixes_folders),
    ] {
        let folders: Vec<slint::SharedString> = db
            .folders(kind)
            .unwrap_or_default()
            .into_iter()
            .map(Into::into)
            .collect();
        set(ui, slint::ModelRc::new(slint::VecModel::from(folders)));
    }
}

/// Saves where the window is, for next time (2.x's "view.window" is in other units, so 3.0 has
/// its own key).
fn save_window(ui: &AppWindow, p: &Player) {
    if let (Some(db), Some(at)) = (&p.db, window::placement(ui.window())) {
        let _ = db.set_setting("window.placement", &at);
    }
}

/// Brings the window back from the tray, repainted in full.
fn bring_back(ui: &AppWindow) {
    window::show(ui.window());
    ui.set_repaint(ui.get_repaint().wrapping_add(1));
}

fn main() -> Result<(), slint::PlatformError> {
    // Anything unexpected goes in the log before Melora closes, as 2.x does.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::write(&format!("Unexpected error: {info}"));
        default_hook(info);
    }));

    window::log_crashes();

    // One Melora per folder: launching it again brings the running one to the front.
    let folder = paths::base_dir().to_string_lossy().to_lowercase();
    if !window::first_instance(&format!(
        "Melora3-{}",
        &online::sha1_hex(folder.as_bytes())[..16]
    )) {
        return Ok(());
    }

    let base = paths::base_dir().to_string_lossy().into_owned();
    let db_file = paths::data_dir().join("melora.db");
    let ui = AppWindow::new()?;
    let model = Rc::new(VecModel::default());
    ui.set_rows(model.clone().into());

    // Opened first: settings and the library are both in it.
    let db = Db::open(&db_file, &base);
    let setting = |key: &str| db.as_ref().ok().and_then(|d| d.setting(key));
    let shuffle = setting("shuffle").as_deref() == Some("1");
    let repeat = setting("repeat")
        .and_then(|r| Repeat::parse(&r))
        .unwrap_or(Repeat::All);
    let volume = setting("volume")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    // Minimizing hides Melora to the tray, as in 2.x (unless that's been turned off there).
    let to_tray = setting("minimizeToTray").as_deref() != Some("0");
    let online = setting("onlineArt").as_deref() != Some("0");

    let mut engine = Engine::new();
    engine.set_volume(volume);
    ui.set_volume(volume * 100.0);
    let player = Rc::new(RefCell::new(Player {
        engine,
        views: [Kind::Music, Kind::Mixes, Kind::Radio].map(View::new),
        // The tab open last time, saved as 2.x saves it.
        tab: match setting("tab").as_deref() {
            Some("Mixes") => 1,
            Some("Radio") => 2,
            _ => 0,
        },
        playing: None,
        queue: Queue::new(shuffle, repeat),
        db: None,
        model,
        covers: HashMap::new(),
        pending: HashSet::new(),
        loader: covers::Loader::new(db_file.clone(), base.clone(), {
            let weak = ui.as_weak();
            move || {
                let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_covers_ready());
            }
        }),
        stations: Vec::new(),
        station_now: None,
        connect_attempt: 0,
        connected: Arc::default(),
        check_attempt: 0,
        checked: Arc::default(),
        editing: None,
        deleting: None,
        tag_edit: None,
        logos: HashMap::new(),
        logos_pending: HashSet::new(),
        // Online lookups follow 2.x's "Find missing covers, DJ pictures and station logos online".
        logo_loader: online.then(|| logo_loader(&ui, &db_file, &base)),
        minimize_to_tray: to_tray,
        media: None,
        media_state: None,
        // The scrobbler has its own connection to the database, on its own thread.
        scrobbler: db.is_ok().then(|| {
            let weak = ui.as_weak();
            scrobbler::Scrobbler::new(db_file.clone(), base.clone(), move || {
                let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_scrobbler_report());
            })
        }),
        listen: None,
        last_tick: Instant::now(),
        discord: db.is_ok().then(|| {
            let weak = ui.as_weak();
            discord::Discord::new(db_file.clone(), base.clone(), move || {
                let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_discord_status_changed());
            })
        }),
        tuned_in_at: 0,
        typed: String::new(),
        typed_at: Instant::now(),
        // A fresh install starts with two example filters.
        filters: setting("musicFilters").map_or_else(filters::examples, |t| filters::parse(&t)),
        filter: setting("musicFilter"),
        // Tray clicks and menu choices arrive off to the side; hand them to the window's thread.
        tray: tray::Tray::new({
            let weak = ui.as_weak();
            move |action| {
                let _ = weak.upgrade_in_event_loop(move |ui| ui.invoke_tray_action(action as i32));
            }
        }),
    }));

    if let Err(e) = bass::init(-1, &paths::base_dir()) {
        ui.set_now_playing(format!("Sound couldn't start: {e}").into());
    }

    player.borrow().show_settings(&ui);
    player.borrow().show_filters(&ui);

    // What's already in the database shows at once; the scan then catches up with the disk.
    match db {
        Ok(db) => {
            for (i, kind) in KINDS.into_iter().enumerate() {
                if let Ok(lib) = load(&db, kind, &base) {
                    player.borrow_mut().set_library(&ui, i, lib);
                }
            }
            let stations = db.stations().unwrap_or_default();
            let stations = stations
                .into_iter()
                .map(|(id, name, url)| Station { id, name, url })
                .collect();
            player.borrow_mut().set_stations(&ui, stations);
            player.borrow_mut().db = Some(db);
        }
        Err(e) => ui.set_summary(format!("Couldn't open the library ({e})").into()),
    }
    let scanner = Arc::new(Scanner::default());
    let watching = Rc::new(RefCell::new(None));
    if let Some(db) = &player.borrow().db {
        start_scan(&scanner, &ui, db_file.clone(), base.clone());
        *watching.borrow_mut() = watch_folders(db, &ui);
    }

    let (weak, s, file, b) = (ui.as_weak(), scanner.clone(), db_file.clone(), base.clone());
    ui.on_rescan(move || {
        if let Some(ui) = weak.upgrade() {
            start_scan(&s, &ui, file.clone(), b.clone());
        }
    });

    // Settings' "Scan now": the same scan the folder watcher asks for, with a note in the panel
    // (which covers the list's own "Scanning…") until it's done.
    let weak = ui.as_weak();
    ui.on_scan_now(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_settings_note("Scanning…".into());
            ui.invoke_rescan();
        }
    });

    // Wires a UI callback to the player, with the window passed in.
    macro_rules! on {
        ($set:ident, |$p:ident, $ui:ident $(, $arg:ident)*| $body:expr) => {{
            let (weak, player) = (ui.as_weak(), player.clone());
            ui.$set(move |$($arg),*| {
                if let Some($ui) = weak.upgrade() {
                    let $p = &mut *player.borrow_mut();
                    $body;
                }
            });
        }};
    }

    on!(on_toggle_play, |p, ui| p.toggle_play(&ui));
    on!(on_next, |p, ui| p.next(&ui));
    on!(on_previous, |p, ui| p.previous(&ui));
    on!(on_seek, |p, ui, seconds| {
        p.engine.seek(seconds.into());
        p.show_state(&ui);
        p.media_moved()
    });
    on!(on_activate, |p, ui, row| p.activate(&ui, row));
    on!(on_move_selection, |p, ui, steps| p
        .move_selection(&ui, steps));
    on!(on_covers_ready, |p, ui| p.covers_ready(&ui));
    // Radio.
    on!(on_add_station, |p, ui| p.open_editor(&ui, None));
    on!(on_edit_station, |p, ui, row| p.open_editor(&ui, Some(row)));
    on!(on_delete_station, |p, ui, row| p.ask_delete(&ui, row));
    on!(on_confirm_delete, |p, ui| p.confirm_delete(&ui));
    on!(on_editor_check, |p, ui| p.editor_check(&ui));
    on!(on_editor_save, |p, ui| p.editor_save(&ui));
    on!(on_station_connected, |p, ui| p.station_connected(&ui));
    on!(on_probe_done, |p, ui| p.probe_done(&ui));
    on!(on_logos_ready, |p, ui| p.logos_ready(&ui));
    on!(on_tray_action, |p, ui, code| {
        use tray::Action;
        let actions = [
            Action::Toggle,
            Action::PlayPause,
            Action::Next,
            Action::Previous,
            Action::Show,
            Action::Quit,
        ];
        match actions.into_iter().find(|a| *a as i32 == code) {
            Some(Action::Toggle) if window::is_in_front(ui.window()) => window::hide(ui.window()),
            Some(Action::Toggle | Action::Show) => bring_back(&ui),
            Some(Action::PlayPause) => p.toggle_play(&ui),
            Some(Action::Next) => p.next(&ui),
            Some(Action::Previous) => p.previous(&ui),
            Some(Action::Quit) => {
                save_window(&ui, p);
                let _ = slint::quit_event_loop();
            }
            None => {}
        }
    });
    let (weak, p) = (ui.as_weak(), player.clone());
    ui.on_open_settings(move || {
        let (Some(ui), Ok(p)) = (weak.upgrade(), p.try_borrow()) else {
            return;
        };
        if let Some(db) = &p.db {
            show_folders(&ui, db);
        }
        ui.set_minimize_to_tray(p.minimize_to_tray);
        ui.set_online_art(p.logo_loader.is_some());
        ui.set_version(concat!("Melora ", env!("CARGO_PKG_VERSION")).into());
        ui.set_settings_note("".into());
        if let Some(db) = &p.db {
            ui.set_lastfm_key(db.setting("lastfm.apiKey").unwrap_or_default().into());
            ui.set_lastfm_secret(db.setting("lastfm.secret").unwrap_or_default().into());
        }
        p.show_scrobbling(&ui);
        p.show_discord(&ui);
        ui.invoke_settings_shown();
        ui.set_settings_open(true);
    });
    // Scrobbling and loves.
    on!(on_toggle_love, |p, ui| p.toggle_love(&ui));
    on!(on_jump_to_playing, |p, ui| p.jump_to_playing(&ui));
    // Music filters: the funnel's menu, and the editor in Settings.
    on!(on_choose_filter, |p, ui, i| p.choose_filter(&ui, i));
    on!(on_open_filters, |p, ui| {
        let rows: Vec<FilterRow> = p
            .filters
            .iter()
            .map(|f| FilterRow {
                name: f.name.as_str().into(),
                was: f.name.as_str().into(),
                tag: f.tag as i32,
                contains: f.contains.as_str().into(),
                sort: f.sort as i32,
            })
            .collect();
        ui.set_filter_rows(Rc::new(VecModel::from(rows)).into());
        ui.set_filters_open(true);
    });
    let weak = ui.as_weak();
    ui.on_add_filter(move || {
        if let Some(ui) = weak.upgrade() {
            let mut rows: Vec<FilterRow> = ui.get_filter_rows().iter().collect();
            rows.push(FilterRow::default());
            ui.set_filter_rows(Rc::new(VecModel::from(rows)).into());
        }
    });
    let weak = ui.as_weak();
    ui.on_remove_filter(move |i| {
        if let Some(ui) = weak.upgrade() {
            let mut rows: Vec<FilterRow> = ui.get_filter_rows().iter().collect();
            if let Ok(i) = usize::try_from(i)
                && i < rows.len()
            {
                rows.remove(i);
            }
            ui.set_filter_rows(Rc::new(VecModel::from(rows)).into());
        }
    });
    on!(on_save_filters, |p, ui| {
        // A filter needs something to look for; one with no name is named after it.
        let rows: Vec<FilterRow> = ui.get_filter_rows().iter().collect();
        let kept = rows.iter().filter(|r| !r.contains.trim().is_empty());
        let name = |r: &FilterRow| {
            let n = r.name.trim();
            if n.is_empty() { r.contains.trim() } else { n }.to_string()
        };
        // The filter in use stays in use when it's renamed.
        if let Some(row) = kept
            .clone()
            .find(|r| p.filter.as_deref() == Some(r.was.as_str()))
        {
            p.filter = Some(name(row));
        }
        let list = kept
            .map(|r| filters::Filter {
                name: name(r),
                tag: (r.tag.max(0) as usize).min(filters::TAGS.len() - 1),
                contains: r.contains.trim().into(),
                sort: (r.sort.max(0) as usize).min(filters::SORTS.len() - 1),
            })
            .collect();
        p.set_filters(&ui, list);
        ui.set_filters_open(false);
    });
    let (weak, p) = (ui.as_weak(), player.clone());
    ui.on_typed(move |text| match (weak.upgrade(), p.try_borrow_mut()) {
        (Some(ui), Ok(mut p)) => p.typed(&ui, &text),
        _ => false,
    });
    on!(on_scrobbler_report, |p, ui| {
        p.scrobbler_report(&ui);
        p.track_started_heart(&ui)
    });
    on!(on_scrobble_mixes_changed, |p, _ui, on| p
        .set_scrobble_mixes(on));
    on!(on_lastfm_connect, |p, ui| p.lastfm_connect(&ui));
    on!(on_listenbrainz_connect, |p, ui| p.listenbrainz_connect(&ui));
    on!(on_lastfm_disconnect, |p, ui| p
        .disconnect(&ui, scrobbler::LASTFM));
    on!(on_listenbrainz_disconnect, |p, ui| p
        .disconnect(&ui, scrobbler::LISTENBRAINZ));
    // Discord.
    on!(on_discord_enabled_changed, |p, _ui, on| p
        .set_discord("discord.enabled", if on { "1" } else { "0" }));
    on!(on_discord_app_id_changed, |p, _ui, id| p
        .set_discord("discord.appId", &id));
    on!(on_discord_mixes_changed, |p, _ui, on| p
        .set_discord("discord.mixes", if on { "1" } else { "0" }));
    on!(on_discord_radio_changed, |p, _ui, on| p
        .set_discord("discord.radio", if on { "1" } else { "0" }));
    on!(on_discord_status_changed, |p, ui| p.show_discord(&ui));
    on!(on_minimize_to_tray_changed, |p, _ui, on| p
        .set_minimize_to_tray(on));
    let (file, b) = (db_file.clone(), base.clone());
    on!(on_online_art_changed, |p, ui, on| p.set_online_art(
        &ui,
        on,
        || logo_loader(&ui, &file, &b)
    ));

    // The overlay's buttons and the media keys.
    // Codes as main sends them below: Play, Pause, Toggle, Next, Previous, Stop, SeekTo.
    on!(on_media_command, |p, ui, code, seconds| {
        let playing = p.engine.is_playing();
        match code {
            0 if !playing => p.toggle_play(&ui),    // Play
            1 | 5 if playing => p.toggle_play(&ui), // Pause, Stop
            2 => p.toggle_play(&ui),                // Toggle
            3 => p.next(&ui),
            4 => p.previous(&ui),
            6 => {
                p.engine.seek(f64::from(seconds));
                p.show_state(&ui);
                p.media_moved();
            }
            _ => {}
        }
    });

    // Updates: checked once a day at startup, and from Settings.
    let updates = Rc::new(update::Checker::new(db_file.clone(), base.clone()));
    let show_updates = {
        let (p, u) = (player.clone(), updates.clone());
        move |ui: &AppWindow| {
            let p = p.borrow();
            let Some(db) = &p.db else { return };
            ui.set_update_enabled(update::enabled(db));
            ui.set_update_status(u.status(db).into());
            let available = update::available(db)
                .map(|(v, _)| format!("Melora {v}"))
                .unwrap_or_default();
            ui.set_update_available(available.into());
        }
    };
    let check = {
        let (u, weak) = (updates.clone(), ui.as_weak());
        move || {
            let weak = weak.clone();
            u.check(move || {
                let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_update_checked());
            });
        }
    };
    if player
        .borrow()
        .db
        .as_ref()
        .is_some_and(|db| update::due(db, online::now()))
    {
        check();
    }
    {
        let (weak, show) = (ui.as_weak(), show_updates.clone());
        ui.on_update_checked(move || {
            if let Some(ui) = weak.upgrade() {
                show(&ui);
            }
        });
    }
    {
        let (weak, p, show, check) = (
            ui.as_weak(),
            player.clone(),
            show_updates.clone(),
            check.clone(),
        );
        ui.on_update_enabled_changed(move |on| {
            let Some(ui) = weak.upgrade() else { return };
            if let Some(db) = &p.borrow().db {
                let _ = db.set_setting("update.enabled", if on { "1" } else { "0" });
            }
            if on {
                check();
            }
            show(&ui);
        });
    }
    {
        let (weak, show, check) = (ui.as_weak(), show_updates.clone(), check.clone());
        ui.on_check_updates(move || {
            check();
            if let Some(ui) = weak.upgrade() {
                show(&ui);
            }
        });
    }
    {
        let p = player.clone();
        ui.on_open_update(move || {
            let url = p
                .borrow()
                .db
                .as_ref()
                .and_then(update::available)
                .map(|(_, u)| u);
            window::open_url(&url.unwrap_or_else(|| update::RELEASES_PAGE.to_string()));
        });
    }
    {
        let show = show_updates.clone();
        let weak = ui.as_weak();
        ui.on_settings_shown(move || {
            if let Some(ui) = weak.upgrade() {
                show(&ui);
            }
        });
    }

    ui.on_open_log(|| window::open_url(&log::ensure().to_string_lossy()));

    let (weak, p) = (ui.as_weak(), player.clone());
    ui.on_quit(move || {
        if let (Some(ui), Ok(p)) = (weak.upgrade(), p.try_borrow()) {
            save_window(&ui, &p);
        }
        let _ = slint::quit_event_loop();
    });
    let (weak, p) = (ui.as_weak(), player.clone());
    ui.window().on_close_requested(move || {
        if let (Some(ui), Ok(p)) = (weak.upgrade(), p.try_borrow()) {
            save_window(&ui, &p);
        }
        slint::CloseRequestResponse::HideWindow
    });
    on!(on_import_stations, |p, ui| {
        let picked = rfd::FileDialog::new()
            .set_title("Restore stations")
            .add_filter("Station lists", &["m3u", "m3u8", "txt"])
            .pick_file();
        if let Some(text) = picked.and_then(|f| std::fs::read_to_string(f).ok()) {
            let added = p.import_stations(&ui, &text);
            let what = if added == 1 {
                "1 station"
            } else {
                &format!("{added} stations")
            };
            ui.set_summary(format!("Restored {what}").into());
            ui.set_settings_note(format!("Restored {what}.").into());
        }
    });
    on!(on_export_stations, |p, ui| {
        let picked = rfd::FileDialog::new()
            .set_title("Back up stations")
            .add_filter("Station list", &["m3u"])
            .set_file_name("Melora stations.m3u")
            .save_file();
        if let Some(file) = picked {
            let note = match std::fs::write(&file, p.export_stations()) {
                Ok(()) => format!(
                    "Backed up {} to {}.",
                    rows::station_summary(p.stations.len()),
                    file.display()
                ),
                Err(e) => format!("Couldn't save the stations ({e})."),
            };
            ui.set_settings_note(note.into());
        }
    });

    // Music: tags and covers (4.0).
    on!(on_edit_tags, |p, ui, row| p.edit_tags(&ui, row));
    on!(on_save_tags, |p, ui| p.save_tags(&ui));
    on!(on_change_cover, |p, ui, row| p.change_cover(&ui, row));
    on!(on_paste_cover, |p, ui, row| p.paste_cover(&ui, row));
    on!(on_toggle_shuffle, |p, ui| p.toggle_shuffle(&ui));
    on!(on_cycle_repeat, |p, ui| p.cycle_repeat(&ui));
    on!(on_volume_changed, |p, _ui, v| p
        .engine
        .set_volume(v / 100.0));
    on!(
        on_show_tab,
        |p, ui, tab| if let Ok(t) = usize::try_from(tab) {
            p.show_tab(&ui, t)
        }
    );

    // Scrolling and resizing: show the rows now in view. Skipped while the player is busy, as it
    // refreshes the view itself after anything it scrolls.
    let (weak, p) = (ui.as_weak(), player.clone());
    ui.on_list_view_changed(move || {
        if let (Some(ui), Ok(mut p)) = (weak.upgrade(), p.try_borrow_mut()) {
            p.refresh_view(&ui);
        }
    });

    let s = scanner.clone();
    on!(on_library_ready, |p, ui| {
        match s.ready.lock().unwrap_or_else(|e| e.into_inner()).take() {
            Some(Ok(libs)) => {
                for (i, lib) in libs.into_iter().enumerate() {
                    p.set_library(&ui, i, lib);
                }
                if ui.get_settings_note() == "Scanning…" {
                    ui.set_settings_note("Scan finished.".into());
                }
            }
            Some(Err(e)) => {
                log::write(&format!("Library scan failed, library left as it was: {e}"));
                ui.set_summary(format!("Couldn't scan the library ({e})").into())
            }
            None => {}
        }
    });

    let (weak, p, s, file, b, w) = (
        ui.as_weak(),
        player.clone(),
        scanner.clone(),
        db_file.clone(),
        base.clone(),
        watching.clone(),
    );
    let folders_changed = {
        let (s, file, b, w) = (s.clone(), file.clone(), b.clone(), w.clone());
        move |ui: &AppWindow, db: &Db| {
            show_folders(ui, db);
            start_scan(&s, ui, file.clone(), b.clone());
            *w.borrow_mut() = watch_folders(db, ui);
        }
    };
    let on_remove = {
        let (weak, p, changed) = (weak.clone(), p.clone(), folders_changed.clone());
        move |kind: i32, path: slint::SharedString| {
            let Some(ui) = weak.upgrade() else { return };
            let p = p.borrow();
            let Some(db) = p.db.as_ref() else { return };
            let Some(&kind) = KINDS.get(kind as usize) else {
                return;
            };
            match db.remove_folder(kind, &path) {
                Ok(()) => changed(&ui, db),
                Err(e) => ui.set_settings_note(format!("Couldn't remove the folder ({e}).").into()),
            }
        }
    };
    ui.on_remove_folder(on_remove);
    ui.on_add_folder(move |kind| {
        let Some(ui) = weak.upgrade() else { return };
        let p = p.borrow();
        let Some(db) = p.db.as_ref() else { return };
        let Some(&kind) = KINDS.get(kind as usize) else {
            return;
        };
        let title = if kind == Kind::Music {
            "Add a music folder"
        } else {
            "Add a mixes folder"
        };
        let Some(dir) = rfd::FileDialog::new().set_title(title).pick_folder() else {
            return;
        };
        match db.add_folder(kind, &dir.to_string_lossy()) {
            Ok(()) => folders_changed(&ui, db),
            Err(e) => ui.set_settings_note(format!("Couldn't add the folder ({e}).").into()),
        }
    });

    // Short enough that a pause lands right after its 150 ms fade.
    let ticker = Timer::default();
    let (weak, p) = (ui.as_weak(), player.clone());
    ticker.start(TimerMode::Repeated, Duration::from_millis(40), move || {
        if let Some(ui) = weak.upgrade() {
            if window::show_requested() {
                bring_back(&ui);
            }
            p.borrow_mut().tick(&ui);
            if p.borrow().minimize_to_tray
                && p.borrow().tray.is_some()
                && window::is_minimized(ui.window())
                && window::is_visible(ui.window())
            {
                window::hide(ui.window());
                p.borrow().first_time_in_tray();
            }
        }
    });

    ui.show()?;
    // The native window only exists some moments after the event loop starts, so wait for it.
    let (weak, player_for_media) = (ui.as_weak(), player.clone());
    let window_timer = Rc::new(Timer::default());
    let stop = window_timer.clone();
    window_timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            if let Some(ui) = weak.upgrade() {
                if window::hwnd(ui.window()).is_none() {
                    return;
                }
                stop.stop();
                window::apply(ui.window());
                let saved = player_for_media
                    .borrow()
                    .db
                    .as_ref()
                    .and_then(|db| db.setting("window.placement"));
                if let Some(saved) = saved {
                    window::set_placement(ui.window(), &saved);
                }
                // The overlay needs the native window, which exists now.
                let media = {
                    let weak = ui.as_weak();
                    media::Media::new(ui.window(), paths::data_dir(), move |c| {
                        use media::Command;
                        let (code, seconds) = match c {
                            Command::Play => (0, 0.0),
                            Command::Pause => (1, 0.0),
                            Command::Toggle => (2, 0.0),
                            Command::Next => (3, 0.0),
                            Command::Previous => (4, 0.0),
                            Command::Stop => (5, 0.0),
                            Command::SeekTo(s) => (6, s as f32),
                        };
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            ui.invoke_media_command(code, seconds)
                        });
                    })
                };
                if let Ok(mut p) = player_for_media.try_borrow_mut() {
                    p.media = media;
                    p.update_media();
                }
            }
        },
    );
    let result = slint::run_event_loop();
    player.borrow().save_volume(&ui);
    // The player itself is only dropped as Windows ends the process, after BASS's threads are
    // gone, and freeing a loaded track then spins forever: free the sound and the tray icon now.
    let mut p = player.borrow_mut();
    p.engine.stop();
    p.tray = None;
    drop(p);
    result
}
