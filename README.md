# Clipbord

A private, local Windows clipboard manager. Tauri 2 + Rust + React + TypeScript.

Developed by **Saptarshi Ghosh**. Released under the MIT licence.

Clipbord watches the Windows clipboard, stores everything you copy in a local
SQLite database, classifies each clip automatically and gives it back to you
through a searchable window, a tray menu and a global quick-paste shortcut.
Nothing leaves the machine: no account, no cloud, no telemetry.

## What works

**Capture.** A Win32 clipboard-format listener receives `WM_CLIPBOARDUPDATE` on a
dedicated thread and records text, images (`CF_DIB`/PNG) and file lists
(`CF_HDROP`). Clips carry the name of the app they came from. Identical content
is collapsed by SHA-256 hash into a copy counter rather than duplicated.

Copying a picture file in Explorer — which arrives as a `CF_HDROP` path list
rather than as bitmap data — is detected by file extension and promoted to a
real image clip, so `.jpg`, `.png`, `.webp` and friends preview in the app
instead of appearing as opaque "Files" entries.

**Storage.** SQLite in WAL mode at `%LOCALAPPDATA%\app.clipbord.desktop\clipbord.db`.
Images are written as PNG files under `blobs/` and referenced by path, so the
database stays small and the pictures stay inspectable. Non-PNG sources (JPEG,
WebP, HEIC) are re-encoded to PNG on capture, because WebView2 cannot decode
every format consistently.

**Classification.** Every text clip is filed automatically into Links, Code,
Images, Files, Contacts, Colours, Data, Notes, Web, Chats or Tables using
heuristics for URLs, JSON/XML, source code, tables, colour codes, contact
details and file paths. You can also create your own folders.

**Search.** The search box filters across clip text and OCR output.

**Statistics.** An overview of unique clips, copy counts, pinned clips and stored
content size, with a type-distribution chart and a repeat-copy summary. Figures
are read from the local database and refresh when clips change. Content size
describes clipboard payloads; it does not include SQLite or webview overhead.

**Code and colour previews.** Code is highlighted locally with automatic language
detection, a manual language selector and optional line wrapping. The highlighter
loads only when a code or data clip is opened. Large clips retain their full text
with highlighting disabled to keep the interface responsive. Literal HEX, RGB
and HSL colours display a swatch beside their original value, including a
checkerboard for transparency. Copying still uses the original saved content.

**OCR.** Images are run through the built-in Windows OCR engine
(`Windows.Media.Ocr`) in the background, which makes text inside screenshots
searchable. If no recognizer language pack is installed Clipbord degrades
gracefully and says so in Settings.

**Text transforms.** Around 40 transformations — case conversion, JSON
format/minify, line sorting and deduping, Base64, URL encoding, SHA-256, HTML
and Markdown stripping and more. Click applies to the preview, shift-click
writes the result straight to the clipboard.

**Snippets.** A snippet with trigger `sig` expands `;sig` into its body at
capture time.

**Vault.** Locking a clip encrypts its contents with AES-256-GCM under an
Argon2id-derived key. The salt is persisted next to the database so locked clips
survive a restart; the key itself is held in memory only and can be dropped on
demand. There is no recovery if the passphrase is lost.

**Backup.** Export and import a zip archive containing all clips, folders,
snippets, settings and the original image files.

**Tray and startup.** Tray menu with open, quick paste, pause/resume and quit.
Optional run-at-login and start-minimised. Closing the window hides to tray so
recording continues.

## Development

Prerequisites: Windows 10/11 x64, Node.js 22+, Rust stable for
`x86_64-pc-windows-msvc`, and the Microsoft Edge WebView2 Runtime.

```powershell
npm install
npm run dev                 # browser view of the frontend shell (no capture)
npm test                    # classifier and snippet unit tests
npm run build               # TypeScript validation and Vite production build
npm run tauri dev           # native development build
npm run tauri build -- --bundles nsis
```

The installer is written to `src-tauri/target/release/bundle/nsis/`.

## Layout

| Path | Purpose |
| --- | --- |
| `src-tauri/src/main.rs` | Tauri setup, commands, tray, shortcut, ingest pipeline |
| `src-tauri/src/clipboard.rs` | Win32 clipboard listener and read/write |
| `src-tauri/src/store.rs` | SQLite schema, queries, pruning, folder counts |
| `src-tauri/src/classify.rs` | Content classification and hashing |
| `src-tauri/src/vault.rs` | AES-256-GCM + Argon2id vault |
| `src-tauri/src/transforms.rs` | Text transformations |
| `src-tauri/src/backup.rs` | Zip export and import |
| `src-tauri/src/ocr.rs` | Windows.Media.Ocr integration |
| `src/App.tsx` | Main window, clip list/preview, settings and snippets |
| `src/components/StatsPane.tsx` | Statistics overview and type-distribution chart |
| `src/components/CodePreview.tsx` | On-demand syntax highlighting and code controls |
| `src/lib/api.ts` | Typed bridge to the Rust commands |

## Known limitations

- The installer is unsigned, so SmartScreen warns on first run until a
  code-signing certificate is used.
- OCR needs a Windows language pack with OCR support; the English pack is
  normally present, others may not be.
- The global shortcut is bound at startup; changing it requires a restart.
- Clipboard capture is user-session only and does not record elevated windows
  copying into a different integrity level.

See [ASSETS.md](ASSETS.md) for the artwork record and
[VERIFICATION.md](VERIFICATION.md) for build and test results.
