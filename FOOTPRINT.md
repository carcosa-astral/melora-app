# Footprint

How big Melora is and how much memory it uses, measured for each release with
[`tools/footprint.ps1`](tools/footprint.ps1). It unzips the release, gives it a copy of the test
library and reads its memory once the library has loaded.

- **RAM** is Task Manager's Memory column (private working set), the median of the last 10 seconds
  of a 45-second run. It moves by about 1 MB between runs.
- **Working set** also counts Windows libraries shared with other programs, so it's bigger. The
  3.0 Discord post's 30 MB and 48 MB figures were working set.
- **Library:** 1,824 tracks (284 songs, 1,540 mixes), Music tab open, nothing playing.

| Version | Melora.exe | Zip | RAM | Working set | Notes |
|---|---|---|---|---|---|
| 2.0.0 (.NET) | 75.2 MB | 75 MB | ~140 MB | | Exe plus 12 DLLs, 86 MB unzipped; RAM from the 3.0 comparison, small library |
| 3.0.1 | 15.6 MB | 8.5 MB | 13 MB | 38 MB | |
| 3.0.4 to 3.0.8 | 15.6 MB | 8.5 MB | | | Sizes only; not measured at release |
| 3.5.0 | 15.9 MB | 8.6 MB | 15 MB | 43 MB | Music filters |
| 3.5.1 | 15.9 MB | 8.6 MB | 15 MB | 56 MB | Filter editor fixes; working set is noisy, RAM is the steady figure |
| 3.5.2 | 15.9 MB | 8.6 MB | 15 MB | 55 MB | Closing no longer sticks in the tray |
| 4.0.0 | 16.4 MB | 8.8 MB | 18 MB | 59 MB | Artist headings, tag editing, covers; 150 s run, as the first start re-reads every tag |
