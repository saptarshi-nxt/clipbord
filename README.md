<div align="center">

<img src="assets/icon.png" alt="Clipbord app icon" width="112" height="112">

# Clipbord

### Everything you copy. A little more organised.

A private Windows clipboard manager with searchable history, smart folders,<br>
code previews, image OCR and a quick-paste window — all stored on your device.

[![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square)](https://github.com/saptarshi-nxt/clipbord/releases/latest)
[![Release](https://img.shields.io/github/v/release/saptarshi-nxt/clipbord?style=flat-square&color=7762e8)](https://github.com/saptarshi-nxt/clipbord/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-64748b?style=flat-square)](LICENSE)
[![Tauri 2](https://img.shields.io/badge/Built%20with-Tauri%202-24C8DB?style=flat-square)](https://tauri.app/)

**[Download for Windows →](https://github.com/saptarshi-nxt/clipbord/releases/download/v1.0.1/Clipbord-1.0.1-Setup.exe)**

[Screenshots](#a-look-inside) · [Features](#a-home-for-every-copy) · [Get started](#get-started) · [Build from source](#build-from-source) · [Report an issue](https://github.com/saptarshi-nxt/clipbord/issues)

</div>

---

## Copy once. Find it when you need it.

That link from earlier. A code fragment. A colour you want to reuse. Text hidden
inside a screenshot. Clipbord keeps your clipboard history organised and close
at hand, so you can spend less time copying the same things again.

Press **Ctrl + Shift + V** to open Quick Paste, search your history, select a clip
and press **Enter** to paste it into your app.

## A look inside

### Your history, with a closer look

Browse recent clips alongside an image preview and the text recognised by Windows
OCR. Automatic folders, search and pinned clips keep saved content within reach.

![Clipbord in dark mode showing recent clipboard history, an image preview and OCR text](docs/screenshots/history-ocr.png)

### A clear place to start

Empty folders explain what to copy next, while the preview panel keeps keyboard
shortcuts nearby. This view shows the Code folder before any code clips are saved.

![Clipbord's empty Code folder with clipboard illustration, preview panel and keyboard shortcuts](docs/screenshots/empty-folder.png)

## Get started

1. Download **[Clipbord-1.0.1-Setup.exe](https://github.com/saptarshi-nxt/clipbord/releases/download/v1.0.1/Clipbord-1.0.1-Setup.exe)** from the official release.
2. Run the installer and open Clipbord. Installation is for the current Windows user.
3. Copy some text, an image or a file. Your history starts appearing automatically.
4. Use **Ctrl + Shift + V** whenever you need something from your history.

**Requirements:** Windows 10 or 11, 64-bit, with Microsoft Edge WebView2 Runtime.
The installer can download WebView2 when it is missing. Rust, Node.js and Visual
Studio are only needed to build the app from source.

> **Release signing:** Version 1.0.1 is unsigned. Windows SmartScreen may show an
> unrecognised-app warning. Download from this repository's Releases page. A
> `SHA256SUMS.txt` file is included with the release to verify the download.

Closing the window keeps Clipbord running in the system tray. Use the tray menu
to pause capture or quit. Run at login and start minimised are optional settings.

## A home for every copy

| Feature | What you can do |
| :--- | :--- |
| **Searchable history** | Capture text, images and file lists. Search saved text and recognised text from images. Repeated copies share one entry with a copy counter. |
| **Automatic organisation** | Find links, code, colours, contacts, structured data and other content in automatic folders. Create your own folders and pin favourites. |
| **Readable code** | View syntax highlighting with automatic language detection, a language selector and optional line wrapping. Copy the original source unchanged. |
| **Colour swatches** | Preview HEX, RGB and HSL values as actual colours, with a checkerboard for transparency. |
| **Searchable screenshots** | Windows OCR extracts text from images in the background, using installed recognition languages. |
| **Quick Paste** | Open a compact history window from any app with the global keyboard shortcut. |
| **Text tools** | Change case, format JSON, sort or deduplicate lines, encode Base64, compute SHA-256 and apply other transformations. |
| **Reusable snippets** | Save a snippet with a trigger such as `sig`; copying `;sig` expands it into the saved body. |
| **Encrypted vault** | Lock selected clips using AES-256-GCM encryption and an Argon2id-derived key. |
| **Statistics** | See unique clips, total copies, pinned clips, stored content size and the distribution of clip types. |
| **Backup and restore** | Export and import clips, folders, snippets, settings and image files in a ZIP archive. |
| **Desktop integration** | Dark and light themes, tray controls and optional startup at login. |

## Your clipboard stays on your device

Clipbord has **no account, cloud sync or telemetry**. Clipboard history is stored
locally in SQLite; image files live beside the database. Fonts and syntax
highlighting are bundled with the app.

```text
%LOCALAPPDATA%\app.clipbord.desktop\
├── clipbord.db     Saved clips, folders, snippets and settings
├── blobs\         Captured image files
└── vault.salt     Salt used to derive the vault key
```

Regular history is stored locally without vault encryption. Lock a clip to
encrypt its contents; the vault key is held in memory while unlocked and can be
dropped by locking the vault. **A lost vault passphrase cannot be recovered.**
Keep exported backups private, as they can contain clipboard content.

See [SECURITY.md](SECURITY.md) for implementation details and security limitations.

## Keyboard shortcuts

| Shortcut | Action |
| :--- | :--- |
| **Ctrl + Shift + V** | Open Quick Paste; configurable in Settings |
| **Ctrl + K** | Focus search |
| **↑ / ↓** | Move through clips when the history has focus |
| **Enter** | Copy the selected clip, or paste it from Quick Paste |
| **Delete** | Delete the selected clip when the history has focus |
| **Esc** | Clear search in the main window, or hide Quick Paste |

Changing the global shortcut requires restarting Clipbord. A shortcut already
claimed by another app may need to be changed.

## Build from source

### Prerequisites

- **Windows 10/11 x64** and **Microsoft Edge WebView2 Runtime**.
- **Node.js 22+** with npm.
- **Rust stable**, targeting `x86_64-pc-windows-msvc`.
- **Visual Studio 2022 Build Tools** with the **Desktop development with C++**
  workload, including MSVC and a Windows SDK.

### Run locally

```powershell
git clone https://github.com/saptarshi-nxt/clipbord.git
cd clipbord
npm ci
npm run tauri dev
```

For frontend-only work, `npm run dev` opens the browser shell. Native clipboard
capture and other Windows integrations require the Tauri app.

### Check and package

```powershell
npm test
npm run build
npm run tauri build -- --bundles nsis
```

The Windows installer is generated in:

```text
src-tauri/target/release/bundle/nsis/
```

The public source builds without a signing certificate. Production signing
requires your own certificate and local configuration. See
[VERIFICATION.md](VERIFICATION.md) for recorded build and UI checks.

## Inside the project

**Tauri 2 + Rust** handles Windows integration and storage. **React + TypeScript
+ Vite** powers the interface. SQLite stores history; the code highlighter loads
on demand when a code or data clip is opened.

| Location | Responsibility |
| :--- | :--- |
| `src/App.tsx` | App shell, history, previews, settings and snippets |
| `src/components/StatsPane.tsx` | Statistics dashboard and type distribution |
| `src/components/CodePreview.tsx` | Syntax highlighting and code controls |
| `src/lib/api.ts` | Typed frontend bridge to Rust commands |
| `src/styles/` | App styling, themes and component styles |
| `src-tauri/src/main.rs` | App setup, commands, tray and shortcuts |
| `src-tauri/src/clipboard.rs` | Windows clipboard listener and read/write |
| `src-tauri/src/store.rs` | SQLite schema, queries and history management |
| `src-tauri/src/classify.rs` | Content classification and hashing |
| `src-tauri/src/ocr.rs` | Windows OCR integration |
| `src-tauri/src/vault.rs` | Vault encryption and key derivation |
| `src-tauri/src/transforms.rs` | Text transformations |
| `src-tauri/src/backup.rs` | Backup export and import |
| `assets/` | App artwork; provenance is in [ASSETS.md](ASSETS.md) |

## Current limitations

- Windows x64 is the supported release target.
- OCR requires a Windows language pack with OCR support. Recognition depends on
  the languages available on the device.
- Very large code clips keep their full text but disable syntax highlighting to
  preserve responsiveness.
- Stored-content statistics measure clipboard payloads, not total application
  disk usage or SQLite overhead.
- Clipboard capture runs in the current user session; elevated applications and
  Windows integrity boundaries can limit capture or paste behaviour.
- The app does not offer cloud sync or passphrase recovery.

## Contributing

Found a bug or have an improvement in mind? **[Open an issue](https://github.com/saptarshi-nxt/clipbord/issues)**
with your Windows version, Clipbord version, steps to reproduce and expected
behaviour. Remove private clipboard content from logs and screenshots.

For code changes, keep the scope focused and include the checks you ran.
`npm test` and `npm run build` cover the existing frontend checks; Windows
integration changes should also be checked in the native app.

---

<div align="center">

Built by **Saptarshi Ghosh** · Released under the **[MIT License](LICENSE)**

[Download Clipbord](https://github.com/saptarshi-nxt/clipbord/releases/latest) · [Source code](https://github.com/saptarshi-nxt/clipbord) · [Issues](https://github.com/saptarshi-nxt/clipbord/issues)

</div>
