# Security audit

## Provider support added in 1.1.1

Provider presets and model discovery support OpenAI-compatible APIs, native
Anthropic Messages, Sarvam subscription-key authentication and Foundry API-key
authentication. Bedrock support uses its API-key-based OpenAI-compatible route;
AWS access-key/secret SigV4 signing is not implemented. The guide documents
endpoint-specific discovery and deployment limitations.

Changing a provider or endpoint invalidates automatic reuse of its saved
credential. Model discovery sends credentials to the chosen endpoint but no
clipboard data. Responses are bounded and escaped by React; provider-provided
pagination URLs are not followed. Only OpenRouter entries explicitly reporting
zero input/output token prices are labelled free. Provider inference charges,
quotas and data policies still apply. Local protocol tests cover all supported
authentication styles and Anthropic text/image payloads; no external account
credentials were supplied for live account-specific verification.

## Optional AI classification added in 1.1.0

The historical audit below predates the AI integration. The new backend sends
Chat Completions requests only when enabled in Settings (or when testing a draft
configuration with a synthetic sample). Screenshot sharing is a separate opt-in.
Local history is not uploaded in bulk. Manual classification sends only the
selected clip; automatic classification applies to newly captured clips.

- Keys are encrypted with Windows DPAPI for the current user, stored separately
  from SQLite, never returned by the settings API and excluded from ZIP backups.
- HTTPS is required except on loopback HTTP endpoints. Redirect following is
  disabled so credentials cannot be forwarded to a redirected host.
- Requests have connection and overall timeouts, a bounded queue and a 64 KB
  response limit. Text and image inputs are bounded. Failed classification leaves
  local results intact; provider error bodies are not surfaced or logged.
- Locked clips, file lists and likely text secrets are excluded. Image sharing
  may expose sensitive visible information; heuristic text filtering is not a
  guarantee that a clip is safe to send. Users choose their provider and model.
- Results accept only existing automatic folder IDs. Payloads remain unchanged;
  conditional database updates avoid overwriting moves, locks and edits made
  during a request. Disabling AI invalidates queued and in-flight results, but
  cannot retract requests already transmitted.

Backend integration tests cover local HTTP text/vision requests, key protection,
error handling, folder validation and conditional persistence. This change has
not undergone a separate independent security audit.

## Historical audit

Audit performed with the [Cloudflare security-audit skill](https://github.com/cloudflare/security-audit-skill)
(skill installed to `~/.dsh/skills/security-audit`), using independent hunter
agents per attack surface followed by an adversarial verification pass that
re-read the source to confirm or reject every claim.

Scope: the full first-party codebase — the Rust backend, the React frontend, the
Tauri configuration and capability surface.

## Findings and fixes

### 1. Zip-slip in backup import — HIGH — fixed

`src-tauri/src/backup.rs`

Blob entries were extracted with `entry.rsplit('/').next()` and joined onto the
blob directory. `rsplit('/')` splits only on forward slashes, but a backslash is
also a path separator on Windows, so an entry named

```
blobs/..\..\..\..\evil.png
```

passed the `starts_with("blobs/")` gate and wrote outside the application data
directory. This was reproduced end to end: a crafted archive wrote
attacker-controlled bytes over a file belonging to a different application.

Impact: arbitrary file write as the current user, reachable by convincing a user
to import a malicious `.zip`.

Fix: entry names are now validated against a strict allowlist
(`is_safe_blob_entry`). Only `blobs/<alphanumeric, - or _>.png` is accepted;
any `/`, `\`, `:`, NUL, `.` or `..` component is rejected. The derived name is
re-checked to be exactly one normal path component, and the resolved parent
directory is confirmed to be inside the blob directory before writing.

### 2. Panic on multi-byte clipboard text — MEDIUM — fixed

`src-tauri/src/classify.rs`

`classify` sampled the input with `&t[..8000]`. Slicing a `&str` at a byte index
that falls inside a multi-byte UTF-8 character panics. Clipboard text is
arbitrary, so copying roughly 8 KB of CJK or emoji aborted the capture thread
and lost the clip.

Fix: added `floor_char_boundary`, which walks back to a valid UTF-8 boundary
before slicing.

### 3. Clipboard lock could be leaked — MEDIUM — fixed

`src-tauri/src/clipboard.rs`

`OpenClipboard` was matched with a `CloseClipboard` only on the success path, so
an error return between them left the clipboard open. The clipboard is a single
global resource: holding it blocks every process on the desktop, which is
exactly the symptom that was observed during testing.

Fix: an RAII `ClipGuard` closes the clipboard on every exit path, including an
unwind. The read path also no longer nests a raw clipboard handle inside an
`arboard` handle, and each format is read through its own short-lived handle with
a bounded retry.

### 4. Clipboard reads inside the message handler — MEDIUM — fixed

`src-tauri/src/clipboard.rs`

The clipboard was read directly inside the `WM_CLIPBOARDUPDATE` handler. The
process that just wrote the clipboard may still hold the lock while the
notification is broadcast, so reading there can block both parties.

Fix: the read is dispatched to a worker thread.

### 5. Untrusted size fields from the clipboard — MEDIUM — fixed

`src-tauri/src/clipboard.rs`

The `CF_HDROP` file count and the DIB image dimensions are attacker-controlled.
Both were used to size allocations directly.

Fix: the file count is bounded to 4096 and image dimensions are capped at
40 megapixels before any buffer is allocated.

### 6. Decompression bomb on import — MEDIUM — fixed

`src-tauri/src/backup.rs`

Imported entries were read with unbounded `read_to_end`.

Fix: blob entries are capped at 64 MB using both the declared size and a bounded
`take()`, and the number of scanned entries is capped at 100,000.

### 7. Weak vault passphrase minimum — MEDIUM — fixed

`src-tauri/src/vault.rs`

A 4-character minimum was enforced. Because the ciphertext and salt both sit on
disk, the vault is exposed to offline attack, and a 4-character passphrase is
recoverable in minutes regardless of KDF cost.

Fix: 12-character minimum for new vaults, plus a repetition check. Existing
vaults can still be unlocked with their original passphrase so no data is
stranded. The derived key's stack copy is now zeroed after being moved into
the key slot.

### 8. LIKE metacharacters in search — LOW — fixed

`src-tauri/src/store.rs`

The search term was correctly bound as a parameter (not injectable), but `%` and
`_` were not escaped, so searching for `%` matched every row.

Fix: `\`, `%` and `_` are escaped and the query uses `ESCAPE '\'`. Parameter
numbering was made explicit so the same value can be bound once and referenced
three times.

### 9. Over-broad asset protocol scope — LOW — fixed

`src-tauri/tauri.conf.json`

The asset protocol was scoped to two entire directories
(`$APPLOCALDATA/app.clipbord.desktop/**` and `$APPDATA/app.clipbord.desktop/**`),
exposing the database and its WAL files as well as the images.

Fix: narrowed to `$APPLOCALDATA/app.clipbord.desktop/blobs/*.png`.

### 10. CSP hardening — LOW — fixed

`src-tauri/tauri.conf.json`

Added `object-src 'none'`, `base-uri 'self'` and `form-action 'none'`.
`style-src 'unsafe-inline'` is retained for folder colours, chart values and colour
swatches. Swatches accept only bounded literal HEX/RGB/HSL values validated with
`CSS.supports`; arbitrary clipboard content is not interpreted as CSS.

## Verified safe

The verification pass actively checked these and found no exploitable defect:

- **SQL injection.** Every user-controlled value (folder name, search term) is
  bound as a parameter. The `format!` uses in `clear`, `prune` and
  `collect_blobs` interpolate only hard-coded SQL fragments, never data.
- **XSS.** React escapes ordinary clipboard text. Version 1.0.1 adds code
  highlighting: only Highlight.js's escaped token markup is passed to
  `dangerouslySetInnerHTML`, never raw clipboard HTML. Production-frontend checks
  with script and image-event payloads confirmed that they render as text rather
  than executable elements. Stored images are returned as data URLs by
  `clip_image`, which validates the canonical path is inside the blob directory
  before reading and returning the image bytes.
- **Vault cryptography.** AES-256-GCM with a fresh random 96-bit nonce per
  encryption, the authentication tag is included in the ciphertext, and the
  key is derived with Argon2id over a 16-byte random salt.
- **Regex DoS.** The regex cache is keyed by static string literals at each call
  site, so it is bounded by the number of patterns in the source, not by input.
  Classification input is bounded by the 8 KB sample.
- **Dependency surface.** `npm audit` reports zero known vulnerabilities.

## Residual risk

- Building does not automatically sign the installer. The signing helper
  supports a supplied code-signing certificate or a self-signed development
  certificate; a development certificate does not establish public trust.
  See `scripts/sign-installer.ps1`.
- `ignore_sensitive` recognises a limited set of secret formats (PEM private
  keys, AWS secret keys, Slack/GitHub/Stripe token prefixes). It is a
  convenience filter, not a guarantee, and the README says so.
- Removing a clip from the vault (`unlock_clip`) deliberately writes plaintext
  back to the database, which is what the action means. SQLite may retain older
  pages in the WAL until checkpointed; use `Clear history` to purge.
