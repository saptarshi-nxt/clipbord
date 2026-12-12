# Clipbord user guide

**Guide version: 1.1.1 · Windows 10/11 x64**

Clipbord saves a searchable history of copied text, images and file lists on your
Windows device. Local classification organises that history automatically. You
can optionally connect an AI provider for text and screenshot classification.

[Get started](#1-install-and-start) · [Daily use](#2-find-and-reuse-clips) ·
[Previews and OCR](#3-previews-and-ocr) · [AI setup](#4-ai-classification) ·
[Vault](#6-encrypted-vault) · [Backups](#7-backup-restore-and-migration) ·
[Troubleshooting](#10-troubleshooting) · [Build from source](#11-development)

## 1. Install and start

Download a Windows x64 installer from the repository's
[Releases page](https://github.com/saptarshi-nxt/clipbord/releases). Check the
release version: this guide describes 1.1.1, and older installers may not include
all features. Build the current source if its version is newer than the release.

1. Run the installer for your Windows account.
2. Open Clipbord and complete the welcome screens.
3. Copy some text or an image. It should appear under **Recent**.
4. Select an entry to inspect it in **Clip Preview**.

Microsoft Edge WebView2 Runtime is required. The installer can download it if it
is missing, which needs an internet connection. Node.js, Rust and Visual Studio
are development tools; they are not required to run an installed app.

Closing the window hides Clipbord to the system tray. Recording continues until
you pause it or choose **Quit** from the tray menu. **Launch at sign-in** and
**Start minimised** are optional under Settings.

Before updating, export a backup. Install the newer version using the same
Windows account; history remains in the existing app-data directory. Check
Settings → About for the installed version. Signing information is specific to
each release; a development certificate does not establish public publisher trust.

## 2. Find and reuse clips

### Browse, search and copy

- **Recent** shows saved history, with pinned items first and the remaining items
  ordered by their latest activity.
- **Pinned** collects items you have pinned with the pin button.
- Search filters the selected collection using saved text, preview text and OCR
  output. Press **Ctrl + K** to focus search when it is available.
- Select a row to see its preview, source application, size and copy count.
- Choose **Copy** to put the saved content back on the Windows clipboard, then
  press **Ctrl + V** in the destination application.
- List and grid buttons change the history layout. Main-window item gaps match
  the top and side panel inset; Quick Paste keeps its compact layout.

Identical copies share one entry and increase its copy counter. Pinning protects
an item from ordinary unpinned-history pruning, but not from explicit deletion or
**Clear everything**.

### Quick Paste

1. Press **Ctrl + Shift + V** to open the compact picker.
2. Search or select a clip. Use arrow keys when the history has keyboard focus.
3. Press **Enter** to copy the selection and close the picker.
4. Return to the destination and press **Ctrl + V**.

The current picker copies to the clipboard; it does not inject a paste keystroke
into another application. Change its global shortcut in Settings and restart
Clipbord. If another app owns that shortcut, choose a different one.

### Automatic and custom folders

| Folder | Typical content |
| --- | --- |
| Links | Standalone web addresses |
| Code | Source code |
| Images | Captured screenshots and supported copied image files |
| Files | Copied file paths/lists |
| Contacts | Contact information |
| Colours | Literal colour values |
| Data / Tables | Structured data and tabular content |
| Notes / Web / Chats | General text, linked prose and conversations |
| Locked | Clips encrypted through the vault |

Classification is heuristic and can be imperfect. AI classification is a
separate optional pass. A screenshot of code may be placed under Code while
retaining its image preview and original image copy behaviour.

Use the **+** beside **Your folders** to create a named folder and choose its
colour. Right-clicking a custom folder offers deletion with confirmation; its
clips return to Notes. The current UI does not provide drag-and-drop filing or
folder renaming.

## 3. Previews and OCR

**Images.** The preview displays stored image bytes. Windows OCR runs locally in
the background when an OCR recogniser is installed. Recognised text appears
below the image and becomes searchable. The **OCR** button retries recognition
for the selected image. OCR availability is shown in Settings → Backup & data.

**Code.** Code/Data clips load a syntax highlighter on demand. Choose automatic
detection, an explicit language or Plain text. Use **Wrap lines** for long lines.
Indentation and original content are preserved. Clips over 100,000 characters
use plain text to keep the interface responsive.

**Colours.** Literal HEX, RGB/RGBA and HSL/HSLA values display a colour swatch and
the original code. Transparent colours use a checkerboard. Copy retains the
original saved value.

OCR and AI image classification are independent: Windows OCR can work with AI
off. AI screenshot classification requires an image-capable provider/model and
the separate screenshot-sharing toggle.

## 4. AI classification

### What enabling AI does

AI is **off by default**. The app always saves and classifies locally first.
When enabled, new text clips enter a bounded background queue for your chosen
provider. Existing history is not uploaded automatically, and repeated copies
are not automatically resubmitted.

**Include screenshots and images** separately permits uploading resized images.
They may contain private information. Text is limited to its first 16 KB on a
UTF-8 boundary; image uploads are resized to at most 1280 pixels on their longest
edge. Locked clips, file lists and likely text secrets are excluded. Secret
detection is heuristic, not a guarantee that content is safe to send.

AI selects an existing automatic folder. It does not modify the saved payload.
Invalid output, unavailable models, rate limits and network errors retain local
classification. A clip moved, locked or otherwise changed while a request is
running is not overwritten by that request's result.

### Configure a provider

1. Open **Settings → AI classification** and select a provider.
2. Check its **API base URL**. Foundry needs your own resource URL; Bedrock needs
   your AWS region. Custom/local providers need an OpenAI-compatible endpoint.
3. Enter that provider's **API key**. Local loopback servers may omit the key.
4. Choose **Fetch models**, filter the catalog and select a model, or type a
   model/deployment ID directly.
5. Optionally choose **Add custom model** to keep that ID in this configuration's
   selectable custom-model list. Save is required to persist additions/removals.
6. Choose **Test connection**. It sends a synthetic text sample and, if image
   sharing is selected, a small synthetic image. It does not send saved history.
7. Enable **Automatically classify new clips** and, if wanted, image sharing.
   Choose **Save AI settings** to apply the configuration.

Fetch and Test use the draft values. They do not save them or enable AI.
Changing providers resets the draft sharing toggles. Saved settings remain
active until Save is pressed. Changing the provider or endpoint does not reuse
the old saved key: enter the appropriate credential for the new destination.

### Included providers

| Provider | Endpoint and authentication | Model discovery |
| --- | --- | --- |
| OpenAI | `https://api.openai.com/v1`; API key via bearer authentication | `/models`; select a chat-capable model you can access |
| Anthropic | `https://api.anthropic.com/v1`; native Messages API with Anthropic key | `/models`, with bounded pagination |
| OpenRouter | `https://openrouter.ai/api/v1`; OpenRouter API key for classification | Live catalog with model-price and image-input metadata where supplied |
| Sarvam | `https://api.sarvam.ai/v2`; subscription key | Current V2 model catalog |
| AWS Bedrock | Preset: `https://bedrock-mantle.us-east-1.api.aws/v1`; **Bedrock API key/bearer token** | Mantle `/v1/models`; Runtime does not expose this models API |
| Microsoft Azure Foundry | Your resource's `/openai/v1` endpoint and resource API key | Catalog availability varies; inference may require your deployment name |
| Custom / local | Your OpenAI-compatible base URL; HTTPS remotely, HTTP permitted on loopback | `/models` if the server supports it; manual IDs work without discovery |

Bedrock support here uses its OpenAI-compatible Chat Completions route. It does
not implement AWS access-key/secret SigV4 signing or the native Converse API.
Some Bedrock models require `/openai/v1` rather than `/v1`; consult their model
cards. For a Runtime endpoint, enter the supported model/inference-profile ID
manually. Foundry's listed model IDs may differ from your deployed resource names.

Provider references: [OpenAI Chat Completions](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create),
[Anthropic Messages](https://platform.claude.com/docs/en/api/messages/create),
[OpenRouter models](https://openrouter.ai/docs/api/api-reference/models/list-all-models-and-their-properties),
[Sarvam V2](https://docs.sarvam.ai/api/token-factory/chat-completions),
[Bedrock endpoints](https://docs.aws.amazon.com/bedrock/latest/userguide/inference-chat-completions.html),
[Foundry models](https://learn.microsoft.com/en-us/rest/api/microsoft-foundry/azureopenai/models).

### Free models and custom models

Provider presets are included in Clipbord at no charge. This does **not** mean
that every provider offers free API inference. Billing, credits, quotas, model
access and data-retention policies belong to the provider.

OpenRouter's **Show free models only** filter displays catalog entries whose
reported input and output token prices are both zero. Unknown prices are not
labelled free. Availability and quotas can change; other charges may apply.
Clipbord never silently falls back to a different paid model.

Custom model IDs are labels for models already served by your endpoint. Adding
one does not download, train, deploy or grant access to a model. Choose a
vision-capable model for screenshots. Test verifies a sample request; the model
must also follow the requested classification JSON format.

### Reclassify an existing clip

With AI enabled, select an eligible clip and choose **Classify with AI** in its
preview. That action sends the selected clip to the configured provider.
Screenshot reclassification also requires image sharing. Settings shows pending
requests and the latest result/error.

### Keys and disabling AI

Keys are protected with Windows DPAPI for the current user, stored outside the
history database and excluded from ZIP backups. The settings API returns only
whether a key is configured. A blank key field preserves a saved key for the
same provider/endpoint. Use **Remove saved key when saving** to delete it from
the active configuration; remote classification requires a key while enabled.

Turning AI off stops new requests and invalidates queued/in-flight results. It
cannot recall data already sent. Configure AI again after migration to a
different Windows account or computer; DPAPI keys are not portable credentials.

## 5. Text tools and snippets

Select a non-image clip and use **Transform**. Available tools include case and
naming conversions, line sorting/deduplication, JSON formatting/minification,
Base64, URL encoding, SHA-256 and markup stripping.

- Click a transform to preview its result without replacing the saved content.
- Shift-click a transform to send the result directly to the clipboard.
- The Result panel also has a Copy button.

Under **Snippets**, save a label, trigger and body. A trigger such as `sig`
expands when copied as `;sig`. Expansion happens while the clipboard entry is
captured; it is not a system-wide typed-text expander. Copy the resulting saved
snippet from history when you want to reuse it.

## 6. Encrypted vault

Ordinary history is local plaintext. The vault encrypts selected text clips with
AES-256-GCM using an Argon2id-derived key.

1. Open Settings → Vault and unlock/initialise it with a passphrase. New vaults
   require at least 12 characters and reject very repetitive passphrases.
2. Select a text clip and choose **Lock** to encrypt its stored content.
3. Use the Locked folder and unlock the vault to inspect encrypted entries.

**Reveal** displays decrypted text without rewriting it to ordinary storage.
**Unlock** on an individual clip removes its encryption and returns it to
ordinary history. For normal copying, decrypt the individual clip first; the
current Copy action does not automatically substitute a revealed preview for
the encrypted stored payload.

Locking the vault drops its in-memory key. It does not delete encrypted clips.
Keep the passphrase and `vault.salt` safe: losing either can make existing clips
unrecoverable. Locked clips are excluded from AI requests.

## 7. Backup, restore and migration

### Export/import history

Open Settings → Backup & data. **Export** creates a ZIP containing saved clip
records, image blobs, custom folders, snippets and ordinary settings. Keep it
private: ordinary clipboard content is not encrypted by the ZIP exporter.

**Import** merges records and skips clip hashes already present. It also imports
ordinary settings. Restart after importing if startup or shortcut behaviour needs
to be reapplied. AI provider settings and API keys are deliberately excluded.

**Vault migration limitation:** ZIP exports contain encrypted clip records but
do not include `vault.salt`. Preserve that file separately, together with the
vault passphrase. Importing a ZIP alone is not a complete encrypted-vault migration.

### Complete local data backup

For a complete snapshot, quit Clipbord from the tray and copy the entire data
directory to a private backup location. Quitting first avoids a partial SQLite
WAL snapshot. Preserve every file, including `vault.salt`, images and any SQLite
WAL/SHM files still present. Restore a full snapshot only while the app is closed;
restoring replaces the destination's existing history rather than merging it.

```text
%LOCALAPPDATA%\app.clipbord.desktop\
├── clipbord.db          History, folders, snippets and ordinary settings
├── clipbord.db-wal      SQLite write-ahead log, when present
├── clipbord.db-shm      SQLite shared-memory file, when present
├── blobs\              Captured image files
├── vault.salt          Required for the existing encrypted vault
├── ai-settings.json    AI configuration and Windows-protected credential, if saved
└── clipbord.log         Bounded local diagnostics
```

Re-enter your AI key on a different Windows account/machine. Do not publish this
directory or include it in bug reports.

## 8. Recording, limits and statistics

| Setting | Behaviour |
| --- | --- |
| Record clipboard / Pause | Control new capture; existing history stays available |
| Record images | Control screenshot/image capture |
| Skip likely secrets | Heuristically skip recognised secret patterns; not a complete secret detector |
| Collapse duplicates | Repeats are stored as a counter; the current database deduplicates by content hash even when this toggle is off |
| Maximum clips | Retain at most this many unpinned entries; pinned entries are additional |
| Keep for (days) | Prune unpinned entries by original capture age; 0 means no age limit |
| Max image size | Skip image captures over the configured byte limit |
| Appearance | Choose dark or light mode |

Pruning runs after capture. Locking a clip does not exempt it from ordinary
unpinned pruning; pin items you want to retain. Explicit deletion still applies.

Statistics reports currently saved history: unique clips, total copy counters,
pinned clips, content bytes and clip types. It is not a lifetime activity report.
Content bytes exclude application files, WebView2 and database overhead. Deleted
clips no longer contribute to the report. Use Refresh if needed.

## 9. Keyboard reference

| Keys | Action |
| --- | --- |
| Ctrl + Shift + V | Open Quick Paste (configurable; restart after changes) |
| Ctrl + K | Focus the history search field |
| Up / Down | Move selection while history has keyboard focus |
| Enter | Copy selected entry; hide Quick Paste if open |
| Delete | Delete selected entry while history has keyboard focus |
| Escape | Clear main-window search, or hide Quick Paste |

Input fields and controls keep their normal editing keyboard behaviour. Use the
sidebar Settings button; its displayed Ctrl+, hint is not currently implemented
as a global shortcut.

## 10. Troubleshooting

| Symptom | What to check |
| --- | --- |
| New copies do not appear | Recording is enabled, capture is not paused, the image-size limit is sufficient, and secret filtering has not excluded the text |
| Quick Paste does not open | Restart after changing the shortcut; check for another app using it |
| Clip is copied but not pasted | Press Ctrl+V in the destination; Quick Paste does not inject a paste keystroke |
| Screenshot text is missing | Check OCR availability and install the appropriate Windows OCR language pack; retry OCR on the image |
| Model list is unavailable | Check endpoint/key and provider selection. Some servers and Bedrock Runtime do not expose model discovery; enter a model ID manually |
| AI authentication fails | Use the selected provider's API credential, confirm model access and billing, and re-enter the key after changing endpoint |
| AI model not found | Use an exact model/deployment ID that is served in your region/resource and supports the selected API route |
| AI rejects screenshots | Choose an image-capable model, enable image sharing, then Test connection |
| AI response is invalid | Use a model capable of returning classification JSON; local classification remains in place |
| AI rate limit/quota error | Check the provider account or free-tier limits; pending failures retain local results |
| Vault no longer decrypts after migration | Check that you preserved the original vault.salt and passphrase; a ZIP alone does not carry the salt |
| Elevated application behaves differently | Capture/paste is limited by Windows user-session and integrity boundaries |

To report a bug, include the app version, Windows version, reproduction steps
and expected result in an [issue](https://github.com/saptarshi-nxt/clipbord/issues).
Remove private clipboard content and credentials from screenshots/logs. Never
attach the history database, AI settings file or a full backup publicly.

## 11. Development

Install Node.js 22+, Rust stable for `x86_64-pc-windows-msvc`, Visual Studio 2022
Build Tools with Desktop development with C++ and a Windows SDK, plus WebView2.

```powershell
git clone https://github.com/saptarshi-nxt/clipbord.git
cd clipbord
npm ci
npm run tauri dev
```

`npm run dev` serves the browser shell for frontend work. Clipboard capture,
Windows key protection, OCR and native commands require Tauri.

```powershell
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run build
npm run tauri build -- --bundles nsis
```

The installer is generated under `src-tauri/target/release/bundle/nsis/`.
Public source does not require a machine-specific signing certificate. Supply
your own local signing configuration for signed builds; do not commit keys,
certificates, provider credentials or clipboard data.

See the [project layout](../README.md#inside-the-project),
[security notes](../SECURITY.md), [verification record](../VERIFICATION.md) and
[artwork record](../ASSETS.md) for further implementation details.
