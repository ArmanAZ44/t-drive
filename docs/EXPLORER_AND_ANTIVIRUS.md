# Preventing Explorer Thumbnails, Search Indexing & Antivirus Mass Downloads

Because T-Drive exposes cloud files stored in Telegram Saved Messages as a normal Windows drive letter (e.g. `T:`), aggressive background scanning can accidentally trigger gigabytes of downloads and Telegram `FLOOD_WAIT` limits.

## Built-In Protections (Enabled by Default)

1. **`FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED`:** Every uncached remote file advertises the NTFS `OFFLINE` and `NOT_CONTENT_INDEXED` attributes so Windows Explorer, Windows Search, and well-behaved backup/AV tools recognize the file is remote and avoid reading it unless you explicitly open it.
2. **Metadata probe short-circuit:** Probes for `desktop.ini`, `Thumbs.db`, `autorun.inf`, `folder.jpg`, `folder.gif`, `albumartsmall.jpg`, `iconcache.db`, macOS `._*`, and `*.tmp` return `NOT_FOUND` immediately without touching Telegram.
3. **Alternate Data Stream rejection:** NTFS streams such as `:Zone.Identifier` return `NOT_FOUND` with zero network traffic.
4. **Volume-level cache control:** Bounded per-account LRU disk cache (`cache_max_bytes`) ensures disk usage never grows unbounded.

## Recommended Windows Settings

- **Disable thumbnails on the T-Drive letter (optional):** In File Explorer → **Folder Options → View**, enable *Always show icons, never thumbnails* if browsing large folders of uncached photos/videos.
- **Exclude T-Drive from Windows Search Indexing:** Open *Indexing Options* and confirm `T:` (or your chosen drive letter) is **not** checked.
- **Microsoft Defender:** If real-time protection triggers downloads when opening folders, add the drive letter (e.g., `T:\`) only if you understand the security trade-off — **prefer scanning downloaded files individually** after they land on disk.
