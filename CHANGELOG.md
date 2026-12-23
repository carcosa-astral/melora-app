# Changelog

All notable changes to Melora are documented here.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Melora uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [4.0.0] - 2026-12-22

### Added
- Artist headings in Music: each album artist gets a heading with their photo, how many albums, the total length and the years they span ("5 albums · 6h 3m · 1990–2003"). The photo comes from the artist's own folder (`artist.jpg` or `folder.jpg`), else from Deezer by exact name, looked up once and never again. Right-click the heading to choose or paste your own picture instead (saved as `artist.jpg` in their folder, or in `data\covers` when they have none). Type to jump lands on the artist.
- Each album shows its year and total length ("1997 · 2h 31m").
- With a filter on, the list has one heading named after the filter ("14 albums · 30h · 1997–2009"), and each album names its artist.
- Tag editing. Right-click a track (or press F2) to change its title, artist, track and disc number. Right-click an album's heading to change its album, album artist, sort name and year in all its files, after "Change N files?". Only the fields you change are written, MP3s keep their ID3 version, every change goes in the log, and a file that can't be written is named and left as it was. A track that's playing or paused, and its album, can't be edited until something else plays, so playback is never disturbed.
- Change cover… and Paste cover, on an album heading's right-click menu. The picture is saved as the album folder's cover file (replacing the one there, which goes to the Recycle Bin), never inside the music files. Paste takes a picture file copied in Explorer or a picture copied from a browser or editor.

### Changed
- Albums tagged as compilations now go under Various Artists at the end, like albums in a `[Various Artists]` folder. The first start after updating re-reads every file's tags once to find them.

## [3.5.2] - 2026-12-21

### Fixed
- Closing Melora sometimes left it stuck in the tray, using a core of the CPU, until it was ended in Task Manager. It now frees the sound before it exits.

## [3.5.1] - 2026-12-21

### Fixed
- Escape in the filter editor closed Settings behind it and left the editor open; it now closes just the editor.
- Renaming the filter in use switched the Music tab back to All music; the renamed filter now stays on.

## [3.5.0] - 2026-12-20

### Added
- Music filters. The funnel on the Music tab shows only part of your music, like one album series, and only that music plays, in order or shuffled. The filter you pick stays on after Melora restarts.
- Settings → Edit filters makes your own: a name, the tag to look in (album, album artist, artist or title), the text it contains, and the order (the number in the album title, the year, or the album title). Global Underground (by number) and Back to Mine (by year) come as examples.

## [3.0.8] - 2026-12-19

### Added
- Settings has a "Scan now" button that looks through the music and mixes folders for changes right away.

## [3.0.7] - 2026-12-15

### Fixed
- Music is ordered by the album artist's sort name when the file has one ("Crosses" for †††), and accented names sort as their plain letter (Âme with the A's, not at the end).
- Compilations (Various Artists, by tag or by folder) come after everyone else.
- The first start after updating reads every file's tags again once, to pick up the sort names.

## [3.0.6] - 2026-12-12

### Fixed
- Radio shows the cover of the song playing again, on the station's row and in the Windows media overlay, as 2.x did.
- Stations named like "Radio Paradise - Main Mix" now find their logo.
- Opening Melora on the Radio tab left the header saying Music.

## [3.0.5] - 2026-12-06

### Fixed
- The controls along the top (previous, play, next, shuffle, repeat, volume, settings) now sit on one line with the seek bar and the time, instead of a few pixels apart.


## [3.0.4] - 2026-12-06

### Changed
- If Melora crashes inside a library or Windows itself, the log now says what and where (`Crash: exception ...`), where before it closed without a trace.
- While hidden in the tray, Melora gives back memory it isn't using.
- The build on GitHub now starts the finished app and checks it stays running.


## [3.0.3] - 2026-12-05

### Fixed
- Bringing Melora back from the tray could show a blank or half-drawn window, with only the seek bar and other changing parts painted. It now repaints the whole window.


## [3.0.2] - 2026-11-22

### Fixed
- Media keys and the Windows media overlay did nothing: Melora asked for its window before it existed and quietly gave up. The dark title bar and the remembered window position had the same problem.
- A media-key set-up problem is now written to the log.


## [3.0.1] - 2026-11-22

### Fixed
- Pressing any Ctrl shortcut Melora doesn't use (Ctrl+K, say) closed it without a word. Only Ctrl+Q quits now.
- In Mixes and Music, the artist column lines up instead of drifting with the length of each title.


## [3.0.0] - 2026-11-15

Melora, rebuilt in Rust. It does everything 2.x does, with a much smaller download and far less memory, and keeps using your 2.x `data` folder as it is.

### Changed
- Rebuilt from C# and WPF in Rust, with Slint for the window and BASS still for sound, and the
  same gapless engine. The download is about 9 MB instead of 86 MB, a small library takes about
  30 MB of memory instead of 140 MB, and no runtime needs to be installed.
- A new look: Nord, deepened for contrast, in solid colours.
- Your libraries, stations, settings, scrobbling and Discord set-up, covers and log carry over
  from 2.x unchanged. To update, replace `Melora.exe` and the DLLs and keep `data`; the files
  2.x needed that 3.0 doesn't (`D3DCompiler_47_cor3.dll`, `PenImc_cor3.dll`,
  `PresentationNative_cor3.dll`, `vcruntime140_cor3.dll`, `wpfgfx_cor3.dll`, `e_sqlite3.dll`)
  can be deleted.
- The window opens at its default size the first time, then remembers its place again.

### Removed
- The Mica backdrop and the accent colour taken from album covers ("Tint Melora").
- Resizing the list's columns.

## [2.0.0] - 2026-11-04

Smoother playback, radio logos, and a keyboard and screen-reader pass.

### Added
- Pausing and stopping fade out over 150 ms instead of cutting off, and resuming fades back in, so
  neither clicks.
- Gapless playback now carries on into a track in another sample rate or channel layout (say a 48 kHz
  bonus track on a 44.1 kHz album, or a mono recording): it's converted to match as it plays, through
  the BASSmix add-on, which now ships with Melora. Seeking within such a track plays it in its own format.
- Station logos, from Radio Browser (the community station directory): found by the station's address,
  or else its name, and shown on its row while no song cover is. The media overlay and accent colour use
  the logo too. They follow the "Find missing covers, DJ pictures and station logos online" setting.
- Export and import stations: the ⋯ button next to Add station saves them to an `.m3u` file (which other
  players can open too) and reads one back, skipping stations you already have. A new PC can start from
  "Import stations…" on the empty Radio page.
- Each DJ's heading in Mixes shows how many mixes there are, their total length and the years they span:
  "12 mixes · 9h 30m · 2014–2025".
- "Open log" in Settings, to see what went wrong without showing.
- Keyboard and screen readers: the transport buttons, tabs, seek bar and volume can now be reached with
  Tab, and show an accent ring when they have keyboard focus (never with the mouse). Enter presses a
  focused button; Space is still play/pause everywhere. The seek bar moves 5 s with the arrow keys and
  30 s with Page Up/Down. Every button and slider has a name for screen readers, and list rows read
  out as "title, artist, length" rather than a type name.

### Changed
- Totals under an hour read "45m" rather than "0h 45m".

## [1.3.2] - 2026-11-04

### Fixed
- Moving the Melora folder to a different depth on the same drive (say from `C:\_Apps\Melora` to
  `C:\Apps\Portable\Melora`) no longer loses music stored elsewhere on that drive. Paths outside
  Melora's folder are now kept from the drive's root, without the drive letter; files inside it are
  still kept relative, so they move with it. Libraries on Melora's own drive are re-read once.

### Changed
- The volume is saved when Melora closes, rather than on every step of dragging the slider.
- The gapless hand-over and seeking now have automated tests, run on BASS's silent output device.

## [1.3.1] - 2026-11-04

### Fixed
- A file renamed only in upper/lower case (as Picard and Mp3tag do) and re-tagged was stored twice,
  and the next scan then failed, so Melora said it couldn't start and closed. Such files are now
  stored once, and a library already holding one twice is repaired by the next scan.
- A scan that fails (a drive or network share dropping out mid-scan) no longer closes Melora, or ends
  it without a word when the scan came from a folder change; it's written to the log and the
  library stays as it was.

## [1.3.0] - 2026-10-24

Pictures and getting around.

### Added
- Albums without a cover in their folder or files get one found online (Cover Art Archive for files
  tagged with Picard, then iTunes, then Deezer), and DJ folders without a picture get the DJ's photo
  from Deezer. They're kept in `data\covers`, so each is looked up once; music files and folders are
  never changed. "Find covers and DJ pictures that are missing" in Settings turns it off, which also
  hides the ones already found.
- Type to jump: typing the first letters of an artist (Music), DJ (Mixes) or station jumps to it,
  with its heading at the top. The same letter again steps to the next name starting with it. It
  isn't a search; nothing is hidden.
- Jump to now playing: click what's playing in the status bar, or press Ctrl+J, to switch to its tab
  and scroll to it.

## [1.2.0] - 2026-10-22

Includes what was planned as 1.1, which wasn't released on its own.

### Added
- HLS radio streams (`.m3u8` addresses), such as the BBC's, through the BASSHLS add-on, which now ships
  with Melora. DASH (`.mpd`) isn't supported; stations that offer it usually offer HLS too. HLS streams
  generally don't send song titles, so they show the station name.
- Albums with more than one disc show a "Disc 1", "Disc 2" heading before each disc's tracks, using the
  disc tag or, without one, folders named like `CD1` or `Disc 2`. Such folders count as one album, and
  the album's cover is also looked for in the folder above them.
- Compilations without an album-artist tag stay together as one album (the album name in its folder)
  and are listed under "Various Artists", instead of splitting into one album per artist.
- Settings has an About section with Melora's version. Once a day it checks GitHub for a newer release and
  links to it; nothing is downloaded or installed, and the check can be turned off.
- Every push to GitHub is built and tested (GitHub Actions).
- `tools/release.ps1` publishes a release in one go: checks, tests, builds, zips without the `data` folder,
  tags, and creates the GitHub release with the changelog entry as its notes. `-DryRun` tries it safely.

## [1.0.0] - 2026-10-22

First stable release.

### Added
- Covers for songs on the radio: the station's row and the Windows media overlay show the cover of the
  song playing, and the accent colour follows it (with "Tint Melora…" on). Stations don't send pictures,
  so covers are looked up on iTunes and Deezer by artist and song name; it can be turned off in Settings.
- A log, `data\melora.log`, of things that go wrong without showing: files that were skipped because
  they're missing or can't be played, scrobbles and loves a service refused or couldn't receive yet,
  a refused Discord application ID, stations that won't connect or drop, and unexpected errors. At
  1 MB it's renamed after the date and time (`melora-2026-10-22_195601.log`) and a new one started;
  the newest five of those are kept.
- Cover matching prefers an exact title, brackets included, so a remix gets the remix's cover when the
  store has it, and the original's otherwise.

### Fixed
- A library folder that's missing at a rescan (an unplugged drive, a share that's down) no longer
  empties that library; its tracks are kept until the folder is back, and the log says so.

### Changed
- Uses less memory: album and DJ pictures are decoded at the size they're shown (DJ pictures were
  decoded eight times too large), no longer keep the original image file in memory, and are let go
  once scrolled out of view. Scrolling through 1,300 mixes went from about 191 MB to 163 MB.
- The library shows sooner at startup: the audio plugins load just after the window is drawn instead
  of before, which matters most on a cold start (about 0.7 s).
- Mixes are sorted by date within each DJ, oldest first: the date in the title, like "(2020-10-14)",
  or the year tag. Mixes without either come last, A–Z.
- On Discord, a mix shows the DJ's photo, found on Deezer by the DJ's folder name (Discord can't show
  the picture in the folder, as it only takes pictures from the web).
- On Discord, a mix no longer repeats the DJ's name on a third line when the folder and artist match.
- The icon for the Discord application is now 1024 px, as Discord asks (`tools/Melora-1024.png`).

## [0.6.0] - 2026-10-22

Milestone 6: Discord, gapless and love.

### Added
- Gapless playback in Music: the next track starts on the very next sample, so live albums and
  continuous mixes split into tracks play straight through. Tracks in a different sample rate or
  channel layout from the one before still start right after it, with the usual short gap. Mixes
  and radio are unchanged.
- Love button (heart, or Ctrl+L) for the playing track, sent to Last.fm and ListenBrainz. Loves made
  offline are kept and sent later, and a track loved on the Last.fm website shows as loved in Melora.
  ListenBrainz needs to recognise the track: files tagged with Picard always work, others are matched
  by artist and title.
- Discord status: "Listening to Melora" on your profile with the title, artist, album, a progress bar
  and the album cover. It needs a free application from Discord's developer portal (Settings explains
  how), and mixes and radio can each be left out. Nothing shows while paused. Covers are looked up
  online (Cover Art Archive for files tagged with Picard, then iTunes, then Deezer) because Discord can
  only show pictures from the web; nothing is looked up while this is off.
- `tools/make-icon.ps1` also writes a 1024 px PNG of the icon, for the Discord application.

### Fixed
- Playback now follows Windows when the default output device changes (headphones plugged in or
  unplugged, or another device picked) instead of staying on the old one.

### Changed
- The portable build compresses its single-file exe: the folder is about 85 MB instead of 193 MB,
  with no noticeable change in startup time.

## [0.5.0] - 2026-10-21

Milestone 5: polish.

### Added
- The accent colour (playing row, seek and volume bars, tab underline, toggles) fades to a colour picked
  from the playing album's art, tuned to stay readable on the dark theme. Grey art, radio and nothing
  playing use the usual periwinkle. Can be turned off in Settings.
- Music and Mixes have a header row with draggable dividers to resize the Artist and Length columns.
- Melora remembers the window's size, position and maximized state, and the column widths. A saved
  position that's no longer on any screen (e.g. an unplugged monitor) is ignored.

## [0.4.0] - 2026-10-21

Milestone 4: scrobbling.

### Added
- Scrobbling to Last.fm and ListenBrainz, each connected from Settings. Last.fm uses your own API key and
  a one-time approval in the browser; ListenBrainz uses your user token.
- "Now playing" is sent when a track starts. A play is scrobbled once you've actually listened to half
  of it or 4 minutes, whichever comes first (paused time and seeking don't count). Tracks of 30 seconds
  or less and radio are never scrobbled; mixes can be switched off.
- Plays are queued in Melora's data folder and sent in batches, oldest first. Plays made offline are sent
  when the connection comes back (checked every 5 minutes and at startup), and each service has its own
  queue so one being down doesn't hold up the other. Settings shows how many are waiting.
- If a service stops accepting the saved login, Settings says so and keeps the plays until you reconnect.

### Changed
- Settings scrolls when it's taller than the screen.
- Mixes are grouped under a heading per DJ, taken from the folder each mix sits in, sorted A–Z.
  Mixes directly in the mixes folder are grouped under that folder's name. Each DJ heading shows the
  DJ's picture once (their folder image or embedded art); mix rows no longer repeat it.
- Closing the window quits Melora again; only minimizing sends it to the system tray.
- Confirmations and messages use Melora's own dark dialog instead of the Windows message box.
  Deleting a station shows a red Delete button, with Cancel as the default.

### Fixed
- Removing a folder in Settings could silently do nothing when the folder was stored as a full path
  on the same drive as Melora. Folders are now matched however they're stored.
- The volume and seek bars stopped short of the end at 100%; they now fill all the way.
- AAC radio stations took up to 50 seconds to start, because AAC went through Windows Media Foundation.
  Melora now ships the BASS_AAC add-on and AAC stations start in about a second.
- Radio "now playing" titles could be out of step with the music. Through Media Foundation, AAC streams
  read about a minute ahead, so titles changed early; the AAC add-on removes that lag. Melora also
  re-checks the title every few seconds, for decoders that don't announce title changes.

## [0.3.0] - 2026-10-21

Milestone 3: desktop integration.

### Added
- Tray icon. Left-click shows or hides Melora; right-click opens a menu with what's playing,
  play/pause, next, previous, Show Melora and Quit. The tooltip shows the current track or station.
- Closing or minimizing the window sends Melora to the tray. Both can be turned off in Settings.
  The first time it happens, a notification explains how to get Melora back.
- Windows media overlay: the volume flyout and lock screen show the title, artist, album, cover art
  and progress, with working play/pause, next, previous and seek. Radio shows the station and live title.
- Keyboard media keys (play/pause, next, previous, stop), through the same overlay.
- Launching Melora while it's already running brings the running copy back. Each portable folder is its own instance.
- Ctrl+Q quits.
- App icon for the exe, windows and tray.

### Changed
- Melora now targets Windows 10 version 1809 or later, for the media overlay.

## [0.2.0] - 2026-10-21

Milestone 2: Mixes and Radio.

### Added
- Mixes library: its own folders, a flat list with thumbnails, double-click to play, shuffle and repeat.
- Radio library: paste a stream address (direct, `.pls` or `.m3u`), check it, and name it before saving.
  The check suggests the station's own name, selected so you can type a better one.
- Live "now playing" titles from ICY and Ogg stream metadata, shown in the station list, status bar and window title.
- Edit (F2) and delete (Del) stations from the keyboard or the right-click menu.
- Stream format in the status bar for radio (codec, sample rate, bitrate).
- Empty states for each tab, with a button to add a folder or station.
- Settings window now lists Music and Mixes folders; a folder can't be in both.
- Melora remembers the last open tab.

### Changed
- Space stops a radio station instead of pausing it, and Next/Previous switch stations while listening to radio.
- A mixes folder inside a music folder now only appears in Mixes.

## [0.1.0] - 2026-10-21

Milestone 1: the core player.

### Added
- Playback of FLAC, Opus and MP3 through BASS.
- Transport bar: previous, play/pause, next, seek bar, elapsed/total time and volume.
- Shuffle that plays every track once before repeating and keeps the same artist or album from playing back-to-back.
- Repeat modes: off, all and one.
- Music library from watched folders, rescanned automatically when files change.
- Track list grouped by album, with cover art from `cover`/`folder`/`front` images or embedded tags.
- Settings window for adding and removing music folders.
- Status bar showing the current track, its format (codec, sample rate, bitrate, channels) and library totals.
- Keyboard shortcuts: Space, Enter, Ctrl+Left and Ctrl+Right.
- Dark theme with Mica backdrop on Windows 11, set in IBM Plex Sans and IBM Plex Mono (bundled with the app).
- Portable data: the library database and settings live in a `data` folder beside the exe.
- Portable publish profile that builds a self-contained folder.
- Unit tests for play order, shuffle and repeat.
