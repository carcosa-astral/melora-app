//! Station logos and the covers of songs on the radio, found online (see online.rs) and fetched on a worker thread, drawn round.

use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use slint::{Rgba8Pixel, SharedPixelBuffer};

use crate::covers::thumbnail;
use crate::db::Db;
use crate::online::{self, Query};

type Done = Vec<(String, Option<SharedPixelBuffer<Rgba8Pixel>>)>;

/// Finds and fetches pictures on its own thread, one at a time.
pub struct Loader {
    requests: Sender<(String, Query, u32)>,
    /// Finished pictures (None: there's none), by the key they were asked for with.
    pub done: Arc<Mutex<Done>>,
}

impl Loader {
    /// `db_file` is opened on the worker (a second connection, as the scanner does). `notify` is
    /// called after each logo.
    pub fn new(db_file: PathBuf, base: String, notify: impl Fn() + Send + 'static) -> Loader {
        let (requests, rx) = channel::<(String, Query, u32)>();
        let done: Arc<Mutex<Done>> = Arc::default();
        let out = done.clone();
        std::thread::spawn(move || {
            let Ok(db) = Db::open(&db_file, &base) else {
                return;
            };
            let agent = online::agent();
            for (key, query, px) in rx {
                let logo = online::find(&db, &agent, &query, online::now())
                    .and_then(|l| online::download(&agent, &l))
                    .and_then(|bytes| thumbnail(&bytes, px, px as f32 / 2.0));
                out.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((key, logo));
                notify();
            }
        });
        Loader { requests, done }
    }

    /// Asks for a picture, `px` wide and round.
    pub fn request(&self, key: &str, query: Query, px: u32) {
        let _ = self.requests.send((key.to_string(), query, px));
    }
}

/// 2.x's cache key for a station's logo.
pub fn key(url: &str) -> String {
    online::key(&Query::Station {
        url: url.to_string(),
        name: String::new(),
    })
}
