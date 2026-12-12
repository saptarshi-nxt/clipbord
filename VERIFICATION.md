# Verification

Every claim below was checked against a running build, not inferred from source.
Commands were run from the repository root on Windows 11 with WebView2 158.0.4370.61.

## Automated tests

| Suite | Command | Result |
| --- | --- | --- |
| Rust unit tests | `cd src-tauri && cargo test` | 20 passed, 0 failed |
| Frontend unit tests | `npx vitest run` | 9 passed, 0 failed |
| Type checking | `npx tsc -b` | clean |
| Rust lint | `cd src-tauri && cargo check` | clean, 0 warnings |

Rust coverage focuses on the security-sensitive paths:

- `backup::tests::rejects_zip_slip_in_both_separator_conventions` — the exact
  `blobs/..\..\..\..\evil.png` payload that escaped the blob directory.
- `backup::tests::rejects_absolute_paths_and_drive_prefixes`,
  `rejects_nul_and_control_characters`, `rejects_stems_with_disallowed_characters`
- `backup::tests::path_containment_holds_inside_and_fails_outside`
- `classify::tests::classify_does_not_panic_on_large_multibyte_input` — 8 KB of
  three-byte characters, which puts byte 8000 mid-character.
- `classify::tests::floor_char_boundary_handles_multibyte_text`
- `classify::tests::classify_image_file_lists_as_images` and the negative cases
- `ocr::tests::recognize_png_does_not_fault_on_a_valid_image` — the regression
  guard for the access violation described below.

## Fixed during verification

Three defects were found by running the app rather than reading it. Each is
recorded here because the first two were invisible from source inspection alone.

### Access violation in OCR — process crash

`src-tauri/src/ocr.rs`

Capturing an image killed the process. The Windows event log recorded:

```
Event Name: APPCRASH
P1: clipbord.exe    P7: c0000005
Faulting module: clipbord.exe
Fault offset: 0x0000004bcbce
```

`c0000005` is an access violation. `CreateCopyFromBuffer` was handed a buffer
that was no longer alive: the pixels were written through a `DataWriter`, the
buffer was detached, and the stream backing it had already been dropped. The
bitmap was then built from freed memory.

Fixed by keeping the stream and the detached buffer bound to locals that outlive
the call, and by validating the buffer length against `width * height * 4`
before the bitmap is created. OCR is additionally wrapped in
`catch_unwind` and runs on a detached thread, so a future failure degrades to
"no OCR text for this clip" rather than taking the app down.

### Images failed to display

`src/lib/api.ts`, `src-tauri/src/main.rs`

Images were captured and written to disk correctly, but never rendered. The
`asset:` protocol path depends on the configured scope glob resolving against
the exact on-disk path, and a mismatch fails silently with nothing reported to
the UI.

Images are now read through a `clip_image` command that validates the path is
inside the blob directory, sniffs the MIME type from the magic bytes and returns
a data URL. The only remaining failure mode is a genuinely missing file, which
the UI states explicitly along with the path it looked for.

### Contended clipboard reads were discarded

`src-tauri/src/clipboard.rs`

`read_with_retry` returned as soon as a single read failed. Windows reports a
locked clipboard as a plain error rather than as "no image present", so every
image copied while another process was still publishing its data was dropped.
Captured in the diagnostic log:

```
clipboard: get_image retrying after: The native clipboard is not accessible
due to being held by another party.
capture: read image 640x400 (13804 bytes)
```

The retry now distinguishes arboard's `ContentNotAvailable` (terminal) from every
other error (retry), and retries for roughly 1.2 seconds.

### Image files were filed as opaque "Files" entries

`src-tauri/src/classify.rs`, `src-tauri/src/main.rs`

Copying a `.jpg` in Explorer puts a `CF_HDROP` path list on the clipboard, not
bitmap data. Every picture copied this way was filed as a `Files` entry showing
only a filename, which is why images appeared to not preview. Image path lists
are now detected by extension and promoted to a real image clip: the file is
decoded, re-encoded to PNG, stored as a blob and OCR'd. The "Images" folder
count now reflects them.

## Capture, measured on a running build

The backend writes `%LOCALAPPDATA%\app.clipbord.desktop\clipbord.log` because the
release binary is GUI-subsystem and `eprintln!` goes nowhere. Transcript of a
live session:

```
capture: read image 640x400 (13804 bytes)
capture: stored clip #1 kind=image folder=images
capture: read files (1)
capture: stored clip #2 kind=image folder=images
capture: read text (21 chars)
capture: stored clip #4 kind=text folder=notes
```

This confirms all three capture paths: a clipboard bitmap, an Explorer-style
`CF_HDROP` file list containing a `.jpg`, and plain text.

The `.jpg` case is the one that was wrong: it was previously filed as an opaque
`Files` entry. It is now `kind=image folder=images` with a stored PNG blob.

## Clipboard availability

Clipbord must not hold the clipboard, which is a single global resource.

```
$ Set-Clipboard -Value 'first probe'; Set-Clipboard -Value 'second probe'; Set-Clipboard -Value 'third probe'
  clipboard writes OK: 3, failed: 0
```

Before the `ClipGuard` fix this failed with "Requested Clipboard operation did
not succeed" while Clipbord was running. The regression is covered above.

## Installer

```
Built:  src-tauri\target\release\bundle\nsis\Clipbord_1.0.0_x64-setup.exe
Size:   4.44 MiB
Silent install to a clean directory: exit code 0
Files:  clipbord.exe, uninstall.exe
```

Embedded version metadata, read back from the installed executable:

```
ProductName     : Clipbord
CompanyName     : Saptarshi Ghosh
FileDescription : Clipbord
LegalCopyright  : © 2026 Saptarshi Ghosh
```

### Signature

Signed via `scripts/sign-installer.ps1 -SelfSigned`:

```
Signer     : CN=Saptarshi Ghosh, O=Clipbord Development, C=IN
Algorithm  : Authenticode, SHA-256
Timestamp  : DigiCert (RFC 3161)
Status     : UnknownError — "a certificate chain processed, but terminated in a
             root certificate which is not trusted by the trust provider"
```

The signature is cryptographically valid and tamper-evident; the only complaint
is that the self-signed issuer is not a trusted CA, so SmartScreen still warns on
other machines. Signing with a CA-issued certificate removes that warning and
requires no code change: set `CLIPBORD_PFX` and `CLIPBORD_PFX_PASSWORD` and run
the same script without `-SelfSigned`.

## UI changes verified

- Scrollbars: transparent track, violet thumb, applied via `src/styles/app.css`.
- Preview panel moved left and widened; folder creation uses a styled modal
  instead of the native `window.prompt`.
- Dark/light switch writes `data-theme` on `<html>`, persisted in
  `localStorage`, and every surface is token-driven (`src/styles/theme.css`).
- Sidebar brand block carries a full-bleed separator; `AUTO FOLDERS` is
  left-aligned with the `AUTO` badge right-aligned.
- Loading states use `@iconify-json/svg-spinners` registered locally, so no
  runtime network request is made.

## Frontend bundle

Removing the redundant `@iconify-json/lucide` collection (the app imports
`lucide-react` directly, which Vite tree-shakes) took the main chunk from
1067 KB to 366 KB.

## Known gaps

- Autostart is verified through the plugin's own `is_enabled()` read-back after
  `enable()`, and surfaced in Settings when the registry entry is missing. A
  full sign-out cycle was not performed.
- Background RAM was not measured under a long idle period.
- The WebView2 `downloadBootstrapper` path is untested on this machine, which
  already has the runtime installed.

## Version 1.0.1 — interface update

### Statistics

- Replaced the nested overview cards and single type bar with a metric strip,
  SVG type-distribution ring, accessible type table and collection summary.
- Uses the existing local statistics command; no schema or storage changes.
- Checked dark/light themes at 1280 × 820 and 1000 × 640, with no horizontal
  overflow. Tested sparse, mixed and empty histories, refresh, error and retry.
- Inspected the installed Statistics page with real saved data: three clips,
  five copies, two content types and the corresponding 66.7% / 33.3% split.
- Layout reference reviewed: [Advanced Stats](https://21st.dev/@uilayout.contact/components/advanced-stats).
  Implementation uses Clipbord's existing tokens and native SVG, without a chart dependency.

### Preview heading

- Removed the inherited inner horizontal padding from `.preview-heading`.
- Verified its left edge matches the preview actions/content inset.

### Colour previews

- Tested HEX, transparent HEX, RGB and HSL swatches in the production frontend.
- Invalid values retain their plain-text preview. Locked clips do not expose
  a colour swatch. Copy still uses the original clip command.

### Code previews

- Highlight.js core and selected grammars load in a separate, on-demand chunk.
- Tested Rust detection, manual language changes, plain text, wrapping and Copy.
- Verified original source text is preserved and HTML/script-like code is escaped.
- Keyboard checks passed for language selection, wrapping, Copy and statistics
  refresh, without triggering the global clip-copy shortcut unintentionally.

### Sidebar scrollbar

- Scroll area reaches the sidebar's right border while rows retain their inset.
- Production measurements: sidebar right 240 px, scroll area right 239 px
  (inside the 1 px border), first folder row left 12 px.

### Build and reinstall

- TypeScript/Vite production build passed; all nine existing tests passed.
- `npm run tauri build -- --bundles nsis` produced the 1.0.1 x64 installer.
- Silent reinstall exited with code 0. Windows uninstall registry and installed
  executable both report 1.0.1 at `%LOCALAPPDATA%\Programs\Clipbord`.
- Backed up SQLite, images and vault salt locally before installation. Verified
  all database tables, existing image hashes and vault salt were unchanged after
  installation, before opening the new app.
- Installed executable matches the compiled release except for the expected
  three-byte Tauri bundle marker change (`_UNK` → `_NSS`).
- Opened and inspected the installed app, rather than a temporary executable.
- Installer copy: `releases/Clipbord-1.0.1-Setup.exe` (4.47 MiB).

## Version 1.1.0 — optional AI classification (12 December 2026)

- Added an optional OpenAI-compatible Chat Completions provider configuration:
  base URL, editable model ID, Windows-protected API key, connection test,
  automatic text classification and separate image-sharing opt-in.
- Local classification remains the fallback. Newly inserted clips enter a bounded
  background queue; repeated copies are not automatically resubmitted. Existing
  clips have an explicit Classify with AI action. Images keep image rendering
  even when their subject places them in another automatic folder.
- Credentials use Windows DPAPI and a separate ai-settings.json file. Neither AI
  configuration nor credentials are included in history ZIP backups. Locked
  clips, file lists and likely text secrets are excluded. Endpoints require
  HTTPS except for loopback servers, where an API key is optional.
- Requests use bounded UTF-8 text, resized images, timeouts, no redirects and a
  response-size cap. Responses must contain a permitted automatic folder ID.
  Clip changes and provider changes invalidate stale classification results.
- Replaced sparkle icons with the existing Lucide BrainCircuit icon for the AI
  settings heading and classification action.

Validation:

- `npm run build`: passed TypeScript and production Vite build.
- `npm test`: all 9 existing frontend tests passed.
- `cargo test --manifest-path src-tauri/Cargo.toml`: all 31 backend tests passed.
  The 11 AI tests additionally passed five consecutive runs after correcting
  inherited nonblocking mode in the Windows loopback test-server sockets.
- Local HTTP integration tests exercised arbitrary model IDs, authentication,
  text and vision payloads, Unicode truncation, no-key local servers, rejected
  provider responses, actual worker-to-SQLite persistence, image resizing and
  exclusion of credentials from ZIP backups. Provider bodies are never surfaced
  as error messages. Credential tests used actual Windows DPAPI.
- Production frontend checks used a temporary Tauri bridge fixture with synthetic
  data. Verified custom base URL/model, text/image test, separate Test and Save,
  saved-key preservation/replacement/removal, errors and 1000/1280px dark/light
  layouts. No page errors or horizontal overflow. Fixture is not shipped.
- 21st UI review of AiSettings.tsx: zero findings.
- No live external provider credentials were supplied. Users must test their own
  provider/model configuration in Settings; vision requires image input support.

Installation verification:

- Built the final Windows x64 NSIS installer with `npm run tauri build -- --bundles nsis`.
  The existing local development signing configuration was retained.
- Saved installer as `releases/Clipbord-1.1.0-Setup.exe`.
- Backed up app data outside the repository before installing. All 73 pre-install
  clip rows, 13 folders, snippets/settings rows and 329 preserved files matched
  their original row digests/file hashes after installation, before relaunch.
- Silent installer returned success. Installed executable reports version 1.1.0.
- Observed the running installed app in its Settings page: version 1.1.0,
  BrainCircuit icon, provider fields, Test/Save controls, screenshot opt-in and
  default AI-disabled state. Existing history remained available and normal
  clipboard recording resumed.

## Version 1.1.1 — providers, models, documentation and spacing

- Added presets for OpenAI, Anthropic, OpenRouter, Sarvam, AWS Bedrock and Azure
  Foundry, plus custom/local OpenAI-compatible endpoints. Anthropic uses its
  native Messages request/response format. Sarvam/Foundry use their key headers.
- Added Fetch models, catalog filtering, vision metadata where reported, a
  zero-input/output-token-price OpenRouter filter, and saved custom model IDs.
  A missing models API still permits manual model entry. Bedrock uses API-key
  authentication; Mantle discovery and Runtime/manual-ID limitations are explicit.
- Saved credentials are not reused after provider/endpoint changes. Keys and
  sharing toggles in the draft reset when choosing another preset.
- Main history rows and grid items use a 20px gap, equal to their top/side inset.
  The popup's compact gap is preserved.
- Added docs/USER_GUIDE.md covering setup, daily use, provider/model configuration,
  privacy, backups/vault migration, shortcuts, troubleshooting and development.
  README distinguishes source 1.1.1 from the older published binary release.

Checks: all 34 backend tests and all 9 frontend tests passed; production build
passed. The temporary production-frontend fixture verified provider selection,
model fetch/free filtering/custom models, credential reset, error states,
dark/light 1000/1280px layouts and actual 20px list geometry. No page errors or
horizontal overflow. 21st's review of the final settings component had no findings.
Provider-specific live account access remains dependent on users' credentials.

Final 1.1.1 installation check: the Windows x64 NSIS build succeeded and the
updated app was reinstalled. Before relaunch, all 77 saved clip rows, 13 folders,
snippets/settings rows and 333 preserved files matched the pre-install backup.
The installed executable and visible app version both report 1.1.1. Native UI
inspection confirmed the wider history gaps and the Settings provider selector,
Fetch models, model picker and Add custom model controls. AI remained disabled
until user configuration. The app was left open on Settings.
