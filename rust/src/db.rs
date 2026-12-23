//! The library database, `data\melora.db`, in exactly 2.x's layout so either version can open it.

use rusqlite::{Connection, params};

use crate::paths::{from_stored, to_stored};
use crate::scrobble::{Love, Scrobble};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Music,
    Mixes,
    /// Internet radio: stations rather than files.
    Radio,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Kind::Music => "music",
            Kind::Mixes => "mixes",
            Kind::Radio => "radio",
        }
    }
}

/// A scanned file as stored. The path is in stored form (see `paths`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackRow {
    pub stored_path: String,
    /// Last write time in .NET ticks (100 ns since year 1, UTC), as 2.x stores it.
    pub mtime: i64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album_artist: Option<String>,
    /// The album artist's sort name, when tagged ("Crosses" for "†††").
    pub album_artist_sort: Option<String>,
    /// Tagged as part of a compilation (iTunes' and Picard's compilation flag).
    pub compilation: bool,
    pub album: Option<String>,
    pub year: i32,
    pub track_no: i32,
    pub disc_no: i32,
    pub duration_ms: i64,
}

pub struct Db {
    conn: Connection,
    /// Melora's folder, which stored paths are relative to.
    base: String,
}

// The tables 2.x creates, all of them, so a database made here is one 2.x can use too.
const SCHEMA: &str = "
    PRAGMA journal_mode = WAL;
    CREATE TABLE IF NOT EXISTS folders (
        id      INTEGER PRIMARY KEY,
        library TEXT NOT NULL,
        path    TEXT NOT NULL,
        UNIQUE (library, path)
    );
    CREATE TABLE IF NOT EXISTS tracks (
        id           INTEGER PRIMARY KEY,
        library      TEXT NOT NULL,
        path         TEXT NOT NULL UNIQUE,
        mtime        INTEGER NOT NULL,
        title        TEXT,
        artist       TEXT,
        album_artist TEXT,
        album        TEXT,
        year         INTEGER NOT NULL DEFAULT 0,
        track_no     INTEGER NOT NULL DEFAULT 0,
        disc_no      INTEGER NOT NULL DEFAULT 0,
        duration_ms  INTEGER NOT NULL DEFAULT 0,
        album_artist_sort TEXT,
        compilation  INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE IF NOT EXISTS stations (
        id   INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        url  TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS scrobbles (
        id           INTEGER PRIMARY KEY,
        service      TEXT NOT NULL,
        artist       TEXT NOT NULL,
        title        TEXT NOT NULL,
        album        TEXT,
        album_artist TEXT,
        track_no     INTEGER NOT NULL DEFAULT 0,
        duration_ms  INTEGER NOT NULL DEFAULT 0,
        started_at   INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS loves (
        artist TEXT NOT NULL COLLATE NOCASE,
        title  TEXT NOT NULL COLLATE NOCASE,
        album  TEXT,
        mbid   TEXT,
        loved  INTEGER NOT NULL,
        PRIMARY KEY (artist, title)
    );
    CREATE TABLE IF NOT EXISTS love_queue (
        service TEXT NOT NULL,
        artist  TEXT NOT NULL COLLATE NOCASE,
        title   TEXT NOT NULL COLLATE NOCASE,
        PRIMARY KEY (service, artist, title)
    );
    CREATE TABLE IF NOT EXISTS covers (
        key        TEXT PRIMARY KEY,
        url        TEXT,
        checked_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );";

impl Db {
    /// Opens (or creates) the database at `file`; stored paths are relative to `base`.
    pub fn open(file: &std::path::Path, base: &str) -> rusqlite::Result<Db> {
        let conn = Connection::open(file)?;
        conn.execute_batch(SCHEMA)?;
        // A library scanned before sort names (3.0.7) or the compilation flag (4.0) were kept: add
        // the column (2.x ignores it) and forget the file times, so the next scan reads every file
        // again and fills it in.
        for column in [
            "album_artist_sort TEXT",
            "compilation INTEGER NOT NULL DEFAULT 0",
        ] {
            if conn
                .execute(&format!("ALTER TABLE tracks ADD COLUMN {column}"), [])
                .is_ok()
            {
                conn.execute("UPDATE tracks SET mtime = 0", [])?;
            }
        }
        Ok(Db {
            conn,
            base: base.to_string(),
        })
    }

    pub fn folders(&self, kind: Kind) -> rusqlite::Result<Vec<String>> {
        let mut q = self
            .conn
            .prepare("SELECT path FROM folders WHERE library = ?1 ORDER BY path")?;
        let rows = q.query_map([kind.key()], |r| r.get::<_, String>(0))?;
        rows.map(|r| r.map(|p| from_stored(&p, &self.base)))
            .collect()
    }

    pub fn add_folder(&self, kind: Kind, full: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO folders (library, path) VALUES (?1, ?2)",
            params![kind.key(), to_stored(full, &self.base)],
        )?;
        Ok(())
    }

    /// Stops a folder being part of a library. Its tracks go at the next scan.
    pub fn remove_folder(&self, kind: Kind, full: &str) -> rusqlite::Result<()> {
        // Compare full paths: a folder may be stored relative or absolute, in any case.
        let target = full.trim_end_matches(['\\', '/']).to_lowercase();
        let mut q = self
            .conn
            .prepare("SELECT id, path FROM folders WHERE library = ?1")?;
        let rows: Vec<(i64, String)> = q
            .query_map([kind.key()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (id, stored) in rows {
            if from_stored(&stored, &self.base)
                .trim_end_matches(['\\', '/'])
                .to_lowercase()
                == target
            {
                self.conn
                    .execute("DELETE FROM folders WHERE id = ?1", [id])?;
            }
        }
        Ok(())
    }

    pub fn tracks(&self, kind: Kind) -> rusqlite::Result<Vec<TrackRow>> {
        let mut q = self.conn.prepare(
            "SELECT path, mtime, title, artist, album_artist, album, year, track_no, disc_no, duration_ms, album_artist_sort, compilation
             FROM tracks WHERE library = ?1",
        )?;
        let rows = q.query_map([kind.key()], |r| {
            Ok(TrackRow {
                stored_path: r.get(0)?,
                mtime: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album_artist: r.get(4)?,
                album: r.get(5)?,
                year: r.get(6)?,
                track_no: r.get(7)?,
                disc_no: r.get(8)?,
                duration_ms: r.get(9)?,
                album_artist_sort: r.get(10)?,
                compilation: r.get::<_, i64>(11)? != 0,
            })
        })?;
        rows.collect()
    }

    /// Saved stations as (id, name, address), in the order they were added.
    pub fn stations(&self) -> rusqlite::Result<Vec<(i64, String, String)>> {
        let mut q = self
            .conn
            .prepare("SELECT id, name, url FROM stations ORDER BY id")?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect()
    }

    pub fn add_station(&self, name: &str, url: &str) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO stations (name, url) VALUES (?1, ?2)",
            params![name, url],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_station(&self, id: i64, name: &str, url: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE stations SET name = ?1, url = ?2 WHERE id = ?3",
            params![name, url, id],
        )?;
        Ok(())
    }

    pub fn delete_station(&self, id: i64) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM stations WHERE id = ?1", [id])?;
        Ok(())
    }

    /// A cached online lookup as 2.x keeps it: the address found (None: nothing was found) and
    /// when it was checked (Unix seconds). None if it was never looked up.
    pub fn cover(&self, key: &str) -> Option<(Option<String>, i64)> {
        self.conn
            .query_row(
                "SELECT url, checked_at FROM covers WHERE key = ?1",
                [key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok()
    }

    pub fn set_cover(&self, key: &str, url: Option<&str>, checked_at: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO covers (key, url, checked_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (key) DO UPDATE SET url = excluded.url, checked_at = excluded.checked_at",
            params![key, url, checked_at],
        )?;
        Ok(())
    }

    // ---- Scrobble queue (one row per play per service, until it's been sent), as 2.x ----

    pub fn add_scrobble(&self, service: &str, play: &Scrobble) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO scrobbles (service, artist, title, album, album_artist, track_no, duration_ms, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                service,
                play.artist,
                play.title,
                play.album,
                play.album_artist,
                play.track_no,
                play.duration.as_millis() as i64,
                play.started_at
            ],
        )?;
        Ok(())
    }

    /// The oldest queued plays for a service.
    pub fn scrobbles(&self, service: &str, limit: usize) -> rusqlite::Result<Vec<(i64, Scrobble)>> {
        let mut q = self.conn.prepare(
            "SELECT id, artist, title, album, album_artist, track_no, duration_ms, started_at
             FROM scrobbles WHERE service = ?1 ORDER BY started_at, id LIMIT ?2",
        )?;
        let rows = q.query_map(params![service, limit as i64], |r| {
            Ok((
                r.get(0)?,
                Scrobble {
                    artist: r.get(1)?,
                    title: r.get(2)?,
                    album: r.get(3)?,
                    album_artist: r.get(4)?,
                    track_no: r.get(5)?,
                    duration: std::time::Duration::from_millis(r.get::<_, i64>(6)?.max(0) as u64),
                    started_at: r.get(7)?,
                },
            ))
        })?;
        rows.collect()
    }

    pub fn delete_scrobbles(&mut self, ids: &[i64]) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        for id in ids {
            tx.execute("DELETE FROM scrobbles WHERE id = ?1", [id])?;
        }
        tx.commit()
    }

    pub fn count_scrobbles(&self) -> usize {
        self.conn
            .query_row("SELECT COUNT(*) FROM scrobbles", [], |r| r.get::<_, i64>(0))
            .map_or(0, |n| n as usize)
    }

    // ---- Loves (one row per track; the queue holds services not told yet), as 2.x ----

    /// Whether a track is loved; None if it's never been loved or un-loved.
    pub fn loved(&self, artist: &str, title: &str) -> Option<bool> {
        self.conn
            .query_row(
                "SELECT loved FROM loves WHERE artist = ?1 AND title = ?2",
                [artist, title],
                |r| r.get::<_, i64>(0),
            )
            .ok()
            .map(|l| l != 0)
    }

    /// Loves or un-loves a track here, and queues telling each of `services`.
    pub fn set_loved(&mut self, love: &Love, services: &[&str]) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO loves (artist, title, album, mbid, loved) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (artist, title) DO UPDATE SET album = excluded.album, mbid = excluded.mbid, loved = excluded.loved",
            params![love.artist, love.title, love.album, love.mbid, love.loved as i64],
        )?;
        for service in services {
            tx.execute(
                "INSERT OR IGNORE INTO love_queue (service, artist, title) VALUES (?1, ?2, ?3)",
                params![service, love.artist, love.title],
            )?;
        }
        tx.commit()
    }

    /// Records what a service says about a track (loved on the Last.fm website, say), unless a
    /// change made in Melora is still waiting to be sent.
    pub fn sync_loved(&self, artist: &str, title: &str, loved: bool) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO loves (artist, title, loved)
             SELECT ?1, ?2, ?3
             WHERE NOT EXISTS (SELECT 1 FROM love_queue WHERE artist = ?1 AND title = ?2)
             ON CONFLICT (artist, title) DO UPDATE SET loved = excluded.loved",
            params![artist, title, loved as i64],
        )?;
        Ok(())
    }

    /// Loves and un-loves a service still has to be told about.
    pub fn pending_loves(&self, service: &str) -> rusqlite::Result<Vec<Love>> {
        let mut q = self.conn.prepare(
            "SELECT l.artist, l.title, l.album, l.mbid, l.loved
             FROM love_queue q JOIN loves l ON l.artist = q.artist AND l.title = q.title
             WHERE q.service = ?1",
        )?;
        let rows = q.query_map([service], |r| {
            Ok(Love {
                artist: r.get(0)?,
                title: r.get(1)?,
                album: r.get(2)?,
                mbid: r.get(3)?,
                loved: r.get::<_, i64>(4)? != 0,
            })
        })?;
        rows.collect()
    }

    pub fn clear_pending_love(
        &self,
        service: &str,
        artist: &str,
        title: &str,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "DELETE FROM love_queue WHERE service = ?1 AND artist = ?2 AND title = ?3",
            [service, artist, title],
        )?;
        Ok(())
    }

    pub fn delete_setting(&self, key: &str) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM settings WHERE key = ?1", [key])?;
        Ok(())
    }

    /// A setting as 2.x stores it (key and text value), or None when it was never set.
    pub fn setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Saves what a scan found, all or nothing.
    pub fn save_scan(
        &mut self,
        kind: Kind,
        upserts: &[TrackRow],
        removed: &[String],
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        {
            // Windows paths ignore case but the UNIQUE index doesn't: drop the old spelling of a
            // file renamed only in case (song.flac → Song.flac) so it isn't stored twice.
            let mut drop_case =
                tx.prepare("DELETE FROM tracks WHERE path = ?1 COLLATE NOCASE AND path <> ?1")?;
            let mut upsert = tx.prepare(
                "INSERT INTO tracks (library, path, mtime, title, artist, album_artist, album, year, track_no, disc_no, duration_ms, album_artist_sort, compilation)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT (path) DO UPDATE SET
                     library = excluded.library, mtime = excluded.mtime, title = excluded.title,
                     artist = excluded.artist, album_artist = excluded.album_artist, album = excluded.album,
                     year = excluded.year, track_no = excluded.track_no, disc_no = excluded.disc_no,
                     duration_ms = excluded.duration_ms, album_artist_sort = excluded.album_artist_sort,
                     compilation = excluded.compilation",
            )?;
            for t in upserts {
                drop_case.execute([&t.stored_path])?;
                upsert.execute(params![
                    kind.key(),
                    t.stored_path,
                    t.mtime,
                    t.title,
                    t.artist,
                    t.album_artist,
                    t.album,
                    t.year,
                    t.track_no,
                    t.disc_no,
                    t.duration_ms,
                    t.album_artist_sort,
                    t.compilation as i64
                ])?;
            }
            // Scoped to this library: a file that moved to the other library must survive this delete.
            let mut delete = tx.prepare("DELETE FROM tracks WHERE path = ?1 AND library = ?2")?;
            for p in removed {
                delete.execute(params![p, kind.key()])?;
            }
        }
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Db {
        let conn = Connection::open_in_memory().expect("memory db");
        conn.execute_batch(SCHEMA).expect("schema");
        Db {
            conn,
            base: r"C:\_Apps\Melora\".into(),
        }
    }

    fn row(path: &str, title: &str) -> TrackRow {
        TrackRow {
            stored_path: path.into(),
            mtime: 1,
            title: Some(title.into()),
            ..TrackRow::default()
        }
    }

    #[test]
    fn folders_come_back_as_full_paths() {
        let d = db();
        d.add_folder(Kind::Music, r"C:\Users\me\Music")
            .expect("add");
        d.add_folder(Kind::Music, r"C:\Users\me\Music")
            .expect("twice is fine");
        assert_eq!(
            d.folders(Kind::Music).expect("folders"),
            [r"C:\Users\me\Music"]
        );
        assert!(d.folders(Kind::Mixes).expect("folders").is_empty());
    }

    #[test]
    fn stations_add_edit_and_delete() {
        let d = db();
        let a = d.add_station("Groove Salad", "http://a/gs").expect("add");
        let b = d.add_station("BBC", "http://b/x").expect("add");
        d.update_station(a, "Groove Salad Classic", "http://a/gsc")
            .expect("update");
        d.delete_station(b).expect("delete");
        assert_eq!(
            d.stations().expect("stations"),
            [(
                a,
                "Groove Salad Classic".to_string(),
                "http://a/gsc".to_string()
            )]
        );
    }

    #[test]
    fn an_older_database_gets_the_sort_column_and_is_rescanned() {
        let file = std::env::temp_dir().join(format!("melora-rs-old-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let old = Connection::open(&file).expect("open");
        old.execute_batch(
            "CREATE TABLE tracks (id INTEGER PRIMARY KEY, library TEXT NOT NULL, path TEXT NOT NULL UNIQUE,
             mtime INTEGER NOT NULL, title TEXT, artist TEXT, album_artist TEXT, album TEXT,
             year INTEGER NOT NULL DEFAULT 0, track_no INTEGER NOT NULL DEFAULT 0,
             disc_no INTEGER NOT NULL DEFAULT 0, duration_ms INTEGER NOT NULL DEFAULT 0);
             INSERT INTO tracks (library, path, mtime) VALUES ('music', 'a.mp3', 99);",
        )
        .expect("old");
        drop(old);
        let d = Db::open(&file, r"C:\Melora").expect("open");
        assert_eq!(d.tracks(Kind::Music).expect("tracks")[0].mtime, 0);
        assert!(!d.tracks(Kind::Music).expect("tracks")[0].compilation);
        drop(d);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn the_scrobble_queue_keeps_order_per_service() {
        let mut d = db();
        let play = |t: &str, at: i64| Scrobble {
            artist: "A".into(),
            title: t.into(),
            album: None,
            album_artist: None,
            track_no: 0,
            duration: std::time::Duration::from_secs(200),
            started_at: at,
        };
        d.add_scrobble("lastfm", &play("late", 20)).expect("add");
        d.add_scrobble("lastfm", &play("early", 10)).expect("add");
        d.add_scrobble("listenbrainz", &play("other", 5))
            .expect("add");
        let queued = d.scrobbles("lastfm", 50).expect("read");
        assert_eq!(
            queued
                .iter()
                .map(|(_, p)| p.title.as_str())
                .collect::<Vec<_>>(),
            ["early", "late"]
        );
        assert_eq!(queued[0].1.duration.as_secs(), 200);
        d.delete_scrobbles(&[queued[0].0]).expect("delete");
        assert_eq!(d.count_scrobbles(), 2);
    }

    #[test]
    fn loves_queue_per_service_and_a_pending_change_wins_over_a_sync() {
        let mut d = db();
        let love = Love {
            artist: "Ana".into(),
            title: "Song".into(),
            album: None,
            mbid: None,
            loved: true,
        };
        d.set_loved(&love, &["lastfm", "listenbrainz"])
            .expect("love");
        assert_eq!(d.loved("ana", "SONG"), Some(true)); // matched ignoring case, as in 2.x
        d.sync_loved("Ana", "Song", false).expect("sync"); // still waiting to be sent: ignored
        assert_eq!(d.loved("Ana", "Song"), Some(true));
        assert_eq!(d.pending_loves("lastfm").expect("pending").len(), 1);
        d.clear_pending_love("lastfm", "Ana", "Song")
            .expect("clear");
        d.clear_pending_love("listenbrainz", "Ana", "Song")
            .expect("clear");
        d.sync_loved("Ana", "Song", false).expect("sync"); // nothing pending: taken
        assert_eq!(d.loved("Ana", "Song"), Some(false));
    }

    #[test]
    fn settings_save_and_overwrite() {
        let d = db();
        assert_eq!(d.setting("volume"), None);
        d.set_setting("volume", "0.5").expect("set");
        d.set_setting("volume", "0.8").expect("set");
        assert_eq!(d.setting("volume").as_deref(), Some("0.8"));
    }

    #[test]
    fn removing_a_folder_matches_its_full_path() {
        let d = db();
        d.add_folder(Kind::Music, r"C:\_Apps\Melora\Music")
            .expect("add"); // stored relative
        d.add_folder(Kind::Music, r"D:\Other").expect("add");
        d.remove_folder(Kind::Music, r"c:\_apps\melora\music\")
            .expect("remove");
        assert_eq!(d.folders(Kind::Music).expect("folders"), [r"D:\Other"]);
    }

    #[test]
    fn a_case_only_rename_is_stored_once() {
        let mut d = db();
        d.save_scan(Kind::Music, &[row(r"D:\m\song.flac", "old")], &[])
            .expect("save");
        d.save_scan(Kind::Music, &[row(r"D:\m\Song.flac", "new")], &[])
            .expect("save");
        let tracks = d.tracks(Kind::Music).expect("tracks");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].stored_path, r"D:\m\Song.flac");
        assert_eq!(tracks[0].title.as_deref(), Some("new"));
    }

    #[test]
    fn removing_only_touches_its_own_library() {
        let mut d = db();
        d.save_scan(Kind::Mixes, &[row(r"D:\m\set.mp3", "set")], &[])
            .expect("save");
        d.save_scan(Kind::Music, &[], &[r"D:\m\set.mp3".into()])
            .expect("save");
        assert_eq!(d.tracks(Kind::Mixes).expect("tracks").len(), 1);
    }
}
