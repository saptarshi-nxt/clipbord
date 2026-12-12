<div align="center">

<img src="assets/icon.png" alt="Clipbord app icon" width="112" height="112">

# Clipbord

### Everything you copy. A little more organised.

A private Windows clipboard manager with searchable history, smart folders,<br>
code previews, image OCR and a quick-paste window — history stored on your device.

[![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square)](https://github.com/saptarshi-nxt/clipbord/releases/latest)
[![Release](https://img.shields.io/github/v/release/saptarshi-nxt/clipbord?style=flat-square&color=7762e8)](https://github.com/saptarshi-nxt/clipbord/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-64748b?style=flat-square)](LICENSE)
[![Tauri 2](https://img.shields.io/badge/Built%20with-Tauri%202-24C8DB?style=flat-square)](https://tauri.app/)
[![Source version](https://img.shields.io/badge/Source-1.1.1-7762e8?style=flat-square)](docs/USER_GUIDE.md)

**[Download for Windows →](https://github.com/saptarshi-nxt/clipbord/releases/download/v1.0.1/Clipbord-1.0.1-Setup.exe)**

[User guide](docs/USER_GUIDE.md) · [Screenshots](#a-look-inside) · [Features](#a-home-for-every-copy) · [Build from source](#build-from-source) · [Report an issue](https://github.com/saptarshi-nxt/clipbord/issues)

</div>

---

## Copy once. Find it when you need it.

That link from earlier. A code fragment. A colour you want to reuse. Text hidden
inside a screenshot. Clipbord keeps your clipboard history organised and close
at hand, so you can spend less time copying the same things again.

Press **Ctrl + Shift + V** to open Quick Paste, search your history and press
**Enter** to copy a clip and close the picker. Press **Ctrl + V** in your app to paste.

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

The current source is **1.1.1**, including provider presets, model discovery,
custom model IDs and consistent list/grid spacing. The published installer below
is **1.0.1** and predates AI support. Build the current source to use the newer
features, or check [Releases](https://github.com/saptarshi-nxt/clipbord/releases)
for a newer packaged version. The [user guide](docs/USER_GUIDE.md) documents 1.1.1.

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
| **Optional AI classification** | Presets for OpenAI, Anthropic, OpenRouter, Sarvam, Bedrock and Azure Foundry, plus custom/local endpoints. Fetch models, browse current zero-price OpenRouter entries or save custom model IDs. Text and screenshot sharing are separate opt-ins. |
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

## Local storage, optional AI sharing

Clipbord has **no account, cloud sync or telemetry**. Clipboard history is stored
locally in SQLite; image files live beside the database. Fonts and syntax
highlighting are bundled with the app.

### Optional AI classification

Open **Settings → AI classification**, disabled by default. Choose a provider
preset or custom/local endpoint, then enter its key. **Fetch models** discovers
the live catalog; **Add custom model** saves a model ID in the current
configuration. Model availability and API billing belong to the provider.

OpenAI-compatible endpoints use the
[OpenAI Chat Completions format](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)
while Anthropic uses its native Messages API. Models must return the requested
classification JSON. Image classification also requires image input support.
See the [provider setup guide](docs/USER_GUIDE.md#4-ai-classification) for endpoint,
authentication, Bedrock/Foundry limitations and OpenRouter's free-model filter.

Use **Test connection** to check the draft configuration with a synthetic sample,
then **Save AI settings** to apply it. Enabling AI sends newly captured text to
that provider. **Include screenshots and images** separately enables sending
resized images. Existing history is not uploaded automatically; **Classify with AI**
in a clip's preview submits that clip on demand.

Requests run in the background. Invalid responses, network errors and rate limits
keep local classification; request status is shown in Settings. Text is limited
to its first 16 KB, and images are resized to at most 1280 pixels on their longest
edge. Locked clips, file lists and likely text secrets are excluded. Secret
detection is heuristic and cannot guarantee that an image or text is free of
sensitive information. Your provider's data policies and charges apply.

The API key is protected with Windows DPAPI for your current user account in
`ai-settings.json`, separately from history. Neither the AI settings nor the key
are included in ZIP history backups. Turning AI off stops new requests and
discards pending results, but cannot recall content already sent.

Use an HTTPS endpoint, or HTTP for a local loopback server. Standard base URLs
such as `https://api.openai.com/v1` receive `/chat/completions` automatically.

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
cargo test --manifest-path src-tauri/Cargo.toml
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
| `src/components/AiSettings.tsx` | Provider configuration, connection test and request status |
| `src/lib/api.ts` | Typed frontend bridge to Rust commands |
| `src/styles/` | App styling, themes and component styles |
| `src-tauri/src/main.rs` | App setup, commands, tray and shortcuts |
| `src-tauri/src/clipboard.rs` | Windows clipboard listener and read/write |
| `src-tauri/src/store.rs` | SQLite schema, queries and history management |
| `src-tauri/src/classify.rs` | Content classification and hashing |
| `src-tauri/src/ai.rs` | Optional Chat Completions worker and Windows-protected credentials |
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
