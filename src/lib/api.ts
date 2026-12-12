import {invoke, isTauri, convertFileSrc} from '@tauri-apps/api/core';
import {listen, type UnlistenFn} from '@tauri-apps/api/event';

export type ClipKind = 'text' | 'link' | 'code' | 'image' | 'files' | 'contact' | 'colour' | 'data' | 'rich';

export interface Clip {
  id: number;
  hash: string;
  kind: ClipKind;
  folder: string;
  content: string | null;
  preview: string;
  blobPath: string | null;
  byteSize: number;
  sourceApp: string | null;
  ocrText: string | null;
  pinned: boolean;
  locked: boolean;
  copyCount: number;
  createdAt: number;
  updatedAt: number;
  expiresAt: number | null;
}

export interface FolderCount {
  id: string;
  name: string;
  colour: string;
  icon: string;
  auto: boolean;
  count: number;
}

export interface Settings {
  recordEnabled: boolean;
  recordImages: boolean;
  maxItems: number;
  retentionDays: number;
  shortcut: string;
  startMinimised: boolean;
  launchAtLogin: boolean;
  ignoreSensitive: boolean;
  skipDuplicates: boolean;
  maxBlobMb: number;
  theme: string;
}

export interface Snippet { id: string; trigger: string; body: string; label: string }
export interface Transform { id: string; label: string; group: string }
export interface VaultStatus { unlocked: boolean; initialised: boolean }

export interface AiStatus {
  provider: AiProvider; customModels: string[];
  enabled: boolean; baseUrl: string; model: string; sendImages: boolean;
  keyConfigured: boolean; pending: number; message: string; lastCompleted: number | null;
}
export interface AiUpdate {
  provider: AiProvider; customModels: string[];
  enabled: boolean; baseUrl: string; model: string; sendImages: boolean;
  apiKey: string | null;
}
export type AiProvider = 'openai' | 'anthropic' | 'openrouter' | 'sarvam' | 'bedrock' | 'azure' | 'custom';
export interface AiModel {id: string; name: string; free: boolean; vision: boolean | null}
export interface AiModelList {models: AiModel[]; note: string}

export interface Stats {
  total: number;
  pinned: number;
  bytes: number;
  copies: number;
  oldest: number | null;
  byKind: Record<string, number>;
}

/** True when running inside the Tauri shell rather than a plain browser. */
export const inTauri = () => isTauri();

export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) throw new Error(`Clipbord must run as the desktop app (${cmd}).`);
  return invoke<T>(cmd, args);
}

export const api = {
  aiStatus: () => call<AiStatus>('ai_status'),
  fetchAiModels: (update: AiUpdate) => call<AiModelList>('fetch_ai_models', {update}),
  saveAiSettings: (update: AiUpdate) => call<AiStatus>('save_ai_settings', {update}),
  testAiConnection: (update: AiUpdate) => call<string>('test_ai_connection', {update}),
  classifyWithAi: (id: number) => call<void>('classify_with_ai', {id}),
  listClips: (folder: string, query: string) =>
    call<Clip[]>('list_clips', {folder, query: query.trim() ? query : null}),
  getClip: (id: number) => call<Clip | null>('get_clip', {id}),
  folderCounts: () => call<FolderCount[]>('folder_counts'),
  copyClip: (id: number) => call<void>('copy_clip', {id}),
  deleteClip: (id: number) => call<void>('delete_clip', {id}),
  pinClip: (id: number, pinned: boolean) => call<void>('pin_clip', {id, pinned}),
  moveClip: (id: number, folder: string) => call<void>('move_clip', {id, folder}),
  clearHistory: (keepPinned: boolean) => call<number>('clear_history', {keepPinned}),
  createFolder: (name: string, colour: string) => call<string>('create_folder', {name, colour}),
  deleteFolder: (id: string) => call<void>('delete_folder', {id}),
  getSettings: () => call<Settings>('get_settings'),
  saveSettings: (settings: Settings) => call<void>('save_settings', {settings}),
  autostartStatus: () => call<{enabled: boolean; supported: boolean}>('autostart_status'),
  setPaused: (paused: boolean) => call<void>('set_paused', {paused}),
  isPaused: () => call<boolean>('is_paused'),
  stats: () => call<Stats>('stats'),
  completeWelcome: () => call<void>('complete_welcome'),
  listTransforms: () => call<Transform[]>('list_transforms'),
  transformText: (id: number, transform: string) => call<string>('transform_text', {id, transform}),
  transformCopy: (id: number, transform: string) => call<string>('transform_copy', {id, transform}),
  listSnippets: () => call<Snippet[]>('list_snippets'),
  saveSnippet: (snippet: Snippet) => call<void>('save_snippet', {snippet}),
  deleteSnippet: (id: string) => call<void>('delete_snippet', {id}),
  ocrClip: (id: number) => call<string>('ocr_clip', {id}),
  ocrAvailable: () => call<boolean>('ocr_available'),
  vaultStatus: () => call<VaultStatus>('vault_status'),
  vaultUnlock: (passphrase: string) => call<boolean>('vault_unlock', {passphrase}),
  vaultLock: () => call<void>('vault_lock'),
  lockClip: (id: number) => call<void>('lock_clip', {id}),
  revealClip: (id: number) => call<string>('reveal_clip', {id}),
  unlockClip: (id: number) => call<void>('unlock_clip', {id}),
  exportBackup: () => call<string>('export_backup'),
  importBackup: () => call<string>('import_backup'),
  dataDir: () => call<string>('data_dir'),
  clipImage: (id: number) => call<string>('clip_image', {id}),
};

export type {UnlistenFn};
export {listen};

/**
 * Render a stored image clip.
 *
 * `convertFileSrc` looked like the natural choice, but the `asset:` protocol
 * depends on the configured scope glob resolving against the exact on-disk path,
 * and when it does not match the image simply fails to load with nothing
 * surfaced to the UI. The image bytes are therefore read through a command that
 * validates the path and returns a data URL, which cannot silently fail.
 *
 * The blob path is still exposed for display in the details panel.
 */
export function clipImageSrc(clip: Clip): string | null {
  if (!clip.blobPath) return null;
  // Kept for the settings/details view so the stored location stays visible.
  return clip.blobPath;
}

export function relativeTime(ms: number): string {
  const diff = Date.now() - ms;
  if (diff < 45_000) return 'just now';
  const mins = Math.round(diff / 60_000);
  if (mins < 60) return `${mins}m ago`;
  const hours = Math.round(mins / 60);
  if (hours < 24) return `${hours}h ago`;
  const days = Math.round(hours / 24);
  if (days < 7) return `${days}d ago`;
  return new Date(ms).toLocaleDateString(undefined, {month: 'short', day: 'numeric'});
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
  return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

export const KIND_LABELS: Record<ClipKind, string> = {
  text: 'Text', link: 'Link', code: 'Code', image: 'Image', files: 'File',
  contact: 'Contact', colour: 'Colour', data: 'Data', rich: 'Rich text',
};
