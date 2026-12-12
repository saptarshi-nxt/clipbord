import {lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState} from 'react';
import {
  Clipboard, Clock3, Pin, PinOff, Link, Code2, Image as ImageIcon, Files, Contact, Palette,
  Database, AlignLeft, MessageSquare, Globe, Table2, LockKeyhole, Search, Settings as SettingsIcon,
  ChartNoAxesColumn, ShieldCheck, Keyboard, ArrowRight, Minus, Square, X, Folder, Plus, LayoutGrid,
  List, SlidersHorizontal, Trash2, Copy, Wand2, ScanText, Lock, Unlock, Download, Upload,
  FolderPlus, AlertTriangle, Check, ChevronLeft, Sun, Moon, ImageOff, BrainCircuit,
} from 'lucide-react';
import {getCurrentWindow} from '@tauri-apps/api/window';
import icon from '../assets/icon.png';
import emptyArt from '../assets/empty-history.png';
import lockedArt from '../assets/locked.png';
import {strings as s} from './lib/strings';
import {Spinner} from './lib/icons';
import StatsPane from './components/StatsPane';
import AiSettings from './components/AiSettings';
import {
  api, inTauri, listen, clipImageSrc, relativeTime, formatBytes, KIND_LABELS,
  type Clip, type FolderCount, type Settings, type Snippet, type Transform, type AiStatus,
} from './lib/api';

const CodePreview = lazy(() => import('./components/CodePreview'));

const ICONS: Record<string, typeof Link> = {
  link: Link, code: Code2, image: ImageIcon, files: Files, contact: Contact, palette: Palette,
  database: Database, text: AlignLeft, clipboard: Clipboard, message: MessageSquare, globe: Globe,
  table: Table2, lock: LockKeyhole, folder: Folder,
};

/** Kept in step with Cargo.toml and package.json. */
const APP_VERSION = '1.1.1';

type View = 'recent' | 'pinned' | 'settings' | 'stats' | 'snippets' | string;

export default function App() {
  const popup = new URLSearchParams(location.search).has('popup');

  const [welcome, setWelcome] = useState(() => !localStorage.getItem('clipbord-welcomed'));
  const [step, setStep] = useState(0);
  const [view, setView] = useState<View>('recent');
  const [clips, setClips] = useState<Clip[]>([]);
  const [folders, setFolders] = useState<FolderCount[]>([]);
  const [query, setQuery] = useState('');
  const [selected, setSelected] = useState<number | null>(null);
  const [paused, setPaused] = useState(false);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [aiStatus, setAiStatus] = useState<AiStatus | null>(null);
  const [snippets, setSnippets] = useState<Snippet[]>([]);
  const [transforms, setTransforms] = useState<Transform[]>([]);
  const [ocrReady, setOcrReady] = useState(false);
  const [toast, setToast] = useState<{kind: 'ok' | 'err'; text: string} | null>(null);
  const [loading, setLoading] = useState(true);
  const [viewMode, setViewMode] = useState<'list' | 'grid'>('list');
  const [vault, setVault] = useState({unlocked: false, initialised: false});
  const [theme, setTheme] = useState<'dark' | 'light'>(
    () => (localStorage.getItem('clipbord-theme') as 'dark' | 'light') ?? 'dark',
  );
  const [folderDialog, setFolderDialog] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!inTauri()) return;
    let disposed = false;
    let stop: (() => void) | undefined;
    const refreshAi = async () => {
      try { const next = await api.aiStatus(); if (!disposed) setAiStatus(next); }
      catch { /* AI is optional; Settings surfaces configuration failures. */ }
    };
    void refreshAi();
    void listen('ai-status-changed', () => { void refreshAi(); }).then(fn => {
      if (disposed) fn(); else stop = fn;
    }).catch(() => {});
    return () => { disposed = true; stop?.(); };
  }, []);

  // Apply the theme to the document root and persist the choice.
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    localStorage.setItem('clipbord-theme', theme);
  }, [theme]);

  const notify = useCallback((kind: 'ok' | 'err', text: string) => {
    setToast({kind, text});
    window.setTimeout(() => setToast(null), kind === 'err' ? 6000 : 2600);
  }, []);

  // ------------------------------------------------------------- data loading

  const refresh = useCallback(async () => {
    if (!inTauri()) { setLoading(false); return; }
    try {
      const folder = view === 'settings' || view === 'stats' || view === 'snippets' ? 'recent' : view;
      const [c, f] = await Promise.all([api.listClips(folder, query), api.folderCounts()]);
      setClips(c);
      setFolders(f);
      setSelected(prev => (prev !== null && c.some(x => x.id === prev) ? prev : c[0]?.id ?? null));
    } catch (e) {
      notify('err', String(e));
    } finally {
      setLoading(false);
    }
  }, [view, query, notify]);

  useEffect(() => { void refresh(); }, [refresh]);

  useEffect(() => {
    if (!inTauri()) { setLoading(false); return; }
    (async () => {
      try {
        const [st, sn, tr, ocr, vs] = await Promise.all([
          api.getSettings(), api.listSnippets(), api.listTransforms(),
          api.ocrAvailable(), api.vaultStatus(),
        ]);
        setSettings(st);
        setSnippets(sn);
        setTransforms(tr);
        setOcrReady(ocr);
        setVault(vs);
        setPaused(await api.isPaused());
      } catch (e) { notify('err', String(e)); }
    })();
  }, [notify]);

  // Live updates when the backend captures something.
  useEffect(() => {
    if (!inTauri()) return;
    const unlisteners: Array<() => void> = [];
    (async () => {
      unlisteners.push(await listen('clips-changed', () => { void refresh(); }));
      unlisteners.push(await listen('snippets-changed', () => { void api.listSnippets().then(setSnippets); }));
      unlisteners.push(await listen('capture-paused', e => setPaused(Boolean(e.payload))));
      unlisteners.push(await listen('settings-changed', () => { void api.getSettings().then(setSettings); }));
      unlisteners.push(await listen('open-settings', () => setView('settings')));
    })();
    return () => unlisteners.forEach(f => f());
  }, [refresh]);

  // Keyboard: focus search, navigate, copy, delete.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      const interactive = target?.closest('input, textarea, select, button:not(.clip-row), [contenteditable="true"]');
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault(); searchRef.current?.focus(); return;
      }
      if (e.key === 'Escape') {
        if (popup) { void getCurrentWindow().hide(); return; }
        if (query) { setQuery(''); return; }
      }
      if (interactive) return;
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        if (!clips.length) return;
        const i = clips.findIndex(c => c.id === selected);
        const next = e.key === 'ArrowDown'
          ? Math.min(clips.length - 1, i + 1)
          : Math.max(0, i - 1);
        setSelected(clips[next < 0 ? 0 : next].id);
      }
      if (e.key === 'Enter' && selected !== null) { e.preventDefault(); void doCopy(selected, true); }
      if (e.key === 'Delete' && selected !== null) { e.preventDefault(); void doDelete(selected); }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [clips, selected, query, popup]);

  // ------------------------------------------------------------------ actions

  async function doCopy(id: number, closeAfter = false) {
    try {
      await api.copyClip(id);
      notify('ok', s.copied);
      if (closeAfter && popup) await getCurrentWindow().hide();
    } catch (e) { notify('err', String(e)); }
  }

  async function doDelete(id: number) {
    try { await api.deleteClip(id); await refresh(); }
    catch (e) { notify('err', String(e)); }
  }

  async function togglePin(clip: Clip) {
    try { await api.pinClip(clip.id, !clip.pinned); await refresh(); }
    catch (e) { notify('err', String(e)); }
  }

  async function togglePause() {
    const next = !paused;
    setPaused(next);
    try { await api.setPaused(next); } catch (e) { notify('err', String(e)); }
  }

  async function saveSettings(patch: Partial<Settings>) {
    if (!settings) return;
    const next = {...settings, ...patch};
    setSettings(next);
    try { await api.saveSettings(next); notify('ok', 'Settings saved'); }
    catch (e) { notify('err', String(e)); }
  }

  async function applyTransform(clip: Clip, id: string, copy: boolean) {
    try {
      if (copy) { await api.transformCopy(clip.id, id); notify('ok', 'Transformed and copied'); }
      else { const out = await api.transformText(clip.id, id); setTransformPreview(out); }
    } catch (e) { notify('err', String(e)); }
  }

  const [transformPreview, setTransformPreview] = useState<string | null>(null);

  const selectedClip = useMemo(
    () => clips.find(c => c.id === selected) ?? null,
    [clips, selected],
  );

  const recentNav = [
    {id: 'recent', label: s.recent, Icon: Clock3},
    {id: 'pinned', label: s.pinned, Icon: Pin},
  ];

  const autoFolders = folders.filter(f => f.auto && f.id !== 'locked');
  const lockedFolder = folders.find(f => f.id === 'locked');
  const userFolders = folders.filter(f => !f.auto);

  const heading = view === 'settings' ? s.settings
    : view === 'stats' ? s.stats
    : view === 'snippets' ? s.snippets
    : view === 'recent' ? s.recent
    : view === 'pinned' ? s.pinned
    : folders.find(f => f.id === view)?.name ?? view;

  // -------------------------------------------------------------- render bits

  const titlebar = !popup && (
    <header className="titlebar" data-tauri-drag-region>
      <div data-tauri-drag-region>
        <img src={icon} alt=""/>
        <span>{s.appName}</span>
        <span className="title-divider">/</span>
        <span className="muted">Your personal clipboard</span>
      </div>
      <div className="window-actions">
        <button aria-label={s.minimize} onClick={() => inTauri() && void getCurrentWindow().minimize()}><Minus size={14}/></button>
        <button aria-label={s.maximize} onClick={() => inTauri() && void getCurrentWindow().toggleMaximize()}><Square size={12}/></button>
        <button aria-label={s.close} onClick={() => inTauri() && void getCurrentWindow().hide()}><X size={16}/></button>
      </div>
    </header>
  );

  const sidebar = !popup && (
    <aside className="sidebar">
      <div className="brand">
        <img src={icon} alt=""/>
        <div><strong>{s.appName}</strong><small>{s.local}</small></div>
        <span className="version">{APP_VERSION}</span>
      </div>
      <nav aria-label="Clipboard folders">
        {recentNav.map(({id, label, Icon}) => (
          <button key={id} className={view === id ? 'nav-item active' : 'nav-item'} onClick={() => setView(id)}>
            <Icon size={17}/><span>{label}</span>
            <span className="count">{id === 'pinned' ? clips.filter(c => c.pinned).length || '' : ''}</span>
          </button>
        ))}

        <div className="nav-caption">
          <span className="nav-caption-label">{s.folders}</span>
          <span className="auto-badge">AUTO</span>
        </div>
        {autoFolders.map(f => {
          const Icon = ICONS[f.icon] ?? Folder;
          return (
            <button key={f.id} className={view === f.id ? 'nav-item active' : 'nav-item'} onClick={() => setView(f.id)}>
              <Icon size={17} style={{color: f.colour}}/><span>{f.name}</span>
              <span className="count">{f.count || ''}</span>
            </button>
          );
        })}

        {lockedFolder && (
          <button className={view === 'locked' ? 'nav-item active' : 'nav-item'} onClick={() => setView('locked')}>
            <LockKeyhole size={17} style={{color: lockedFolder.colour}}/>
            <span>{lockedFolder.name}</span>
            <span className="count">{vault.unlocked ? (lockedFolder.count || '') : <Lock size={11}/>}</span>
          </button>
        )}

        <div className="nav-caption">
          {s.custom}
          <button aria-label="Create folder" onClick={() => setFolderDialog(true)}><Plus size={14}/></button>
        </div>
        {userFolders.map(f => (
          <button key={f.id} className={view === f.id ? 'nav-item active' : 'nav-item'}
            onClick={() => setView(f.id)}
            onContextMenu={e => { e.preventDefault(); void removeFolder(f); }}>
            <Folder size={17} style={{color: f.colour}}/><span>{f.name}</span>
            <span className="count">{f.count || ''}</span>
          </button>
        ))}
        <button className="nav-item muted" onClick={() => setFolderDialog(true)}>
          <FolderPlus size={17}/><span>Create a folder</span><Plus size={14}/>
        </button>
      </nav>

      <div className="sidebar-bottom">
        <button className={view === 'snippets' ? 'nav-item active' : 'nav-item'} onClick={() => setView('snippets')}>
          <Wand2 size={17}/><span>{s.snippets}</span>
          <span className="count">{snippets.length || ''}</span>
        </button>
        <button className={view === 'stats' ? 'nav-item active' : 'nav-item'} onClick={() => setView('stats')}>
          <ChartNoAxesColumn size={17}/><span>{s.stats}</span>
        </button>
        <button className={view === 'settings' ? 'nav-item active' : 'nav-item'} onClick={() => setView('settings')}>
          <SettingsIcon size={17}/><span>{s.settings}</span><kbd>Ctrl ,</kbd>
        </button>
        <button
          className="nav-item"
          onClick={() => setTheme(theme === 'dark' ? 'light' : 'dark')}
          aria-label={theme === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'}
        >
          {theme === 'dark' ? <Sun size={17}/> : <Moon size={17}/>}
          <span>{theme === 'dark' ? 'Light mode' : 'Dark mode'}</span>
        </button>
        <button className="recording" onClick={() => void togglePause()}>
          <span className={paused ? 'status-dot paused' : 'status-dot'}/>
          {paused ? s.paused : s.recording}
          <span className="toggle-hint">{paused ? 'Resume' : 'Pause'}</span>
        </button>
      </div>
    </aside>
  );

  const clipRow = (clip: Clip) => {
    const Icon = ICONS[clipFolderIcon(clip, folders)] ?? AlignLeft;
    const isSel = clip.id === selected;
    const src = clipImageSrc(clip);
    return (
      <button
        key={clip.id}
        className={isSel ? 'clip-row selected' : 'clip-row'}
        onClick={() => { setSelected(clip.id); setTransformPreview(null); }}
        onDoubleClick={() => void doCopy(clip.id, true)}
      >
        <span className="clip-icon" style={{color: folderColour(clip, folders)}}>
          {clip.kind === 'image' && src
            ? <Thumb clip={clip} fallback={<ImageOff size={16}/>}/>
            : <Icon size={17}/>}
        </span>
        <span className="clip-body">
          <span className="clip-preview">{clip.locked ? '🔒 Encrypted clip' : clip.preview || '(empty)'}</span>
          <span className="clip-meta">
            <span className={`kind-badge kind-${clip.kind}`}>{KIND_LABELS[clip.kind]}</span>
            {clip.sourceApp && <span className="muted">· {clip.sourceApp}</span>}
            <span className="muted">· {relativeTime(clip.updatedAt)}</span>
            {clip.copyCount > 1 && <span className="muted">· ×{clip.copyCount}</span>}
          </span>
        </span>
        <span className="clip-actions" onClick={e => e.stopPropagation()}>
          <button title={clip.pinned ? s.unpin : s.pin} aria-label={clip.pinned ? s.unpin : s.pin}
            onClick={() => void togglePin(clip)}>
            {clip.pinned ? <Pin size={14}/> : <PinOff size={14}/>}
          </button>
          <button title={s.copy} aria-label={s.copy} onClick={() => void doCopy(clip.id, popup)}><Copy size={14}/></button>
          <button title={s.remove} aria-label={s.remove} onClick={() => void doDelete(clip.id)}><Trash2 size={14}/></button>
        </span>
      </button>
    );
  };

  const contentPane = (
    <main className="content-pane">
      <div className="content-heading">
        <div>
          <h1>{heading}</h1>
          <p>{view === 'stats' ? s.statistics.description : 'Everything you copy, a little more organised.'}</p>
        </div>
        {view === 'stats' ? <span className="stats-header-badge"><ShieldCheck size={14}/>{s.statistics.local}</span> : <div className="view-switch">
          <button aria-label="List view" className={viewMode === 'list' ? 'selected' : ''} onClick={() => setViewMode('list')}><List size={17}/></button>
          <button aria-label="Grid view" className={viewMode === 'grid' ? 'selected' : ''} onClick={() => setViewMode('grid')}><LayoutGrid size={17}/></button>
        </div>}
      </div>

      {view !== 'settings' && view !== 'stats' && view !== 'snippets' && (
        <>
          <div className="search-line">
            <Search size={18}/>
            <input
              ref={searchRef}
              autoFocus={popup}
              aria-label={s.search}
              placeholder={s.search}
              value={query}
              onChange={e => setQuery(e.target.value)}
            />
            {query && <button aria-label="Clear search" onClick={() => setQuery('')}><X size={14}/></button>}
            <kbd>Ctrl K</kbd>
            <button aria-label="Search filters" title="Search covers clip text and OCR output"><SlidersHorizontal size={16}/></button>
          </div>

          <div className="list-toolbar">
            <span>{s.allClips} <span className="muted">{clips.length}</span></span>
            <span className="muted">{query ? 'Filtered' : 'Newest first'}</span>
          </div>

          {loading ? (
            <div className="empty-state"><Spinner name="ring" size={22}/><p className="muted">{s.loading}</p></div>
          ) : clips.length === 0 ? (
            <div className="empty-state">
              <img src={view === 'locked' ? lockedArt : emptyArt} alt=""/>
              <h2>{query ? s.noResults : view === 'locked' ? 'Your vault is empty.' : s.emptyTitle}</h2>
              <p>{query ? 'Try a different search term.' : view === 'locked'
                ? 'Lock a clip to encrypt it with AES-256 and keep it out of the normal history.'
                : s.emptyBody}</p>
              {!query && view !== 'locked' && (
                <div className="shortcut-pill"><Keyboard size={16}/><span>Quick paste</span><kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>V</kbd></div>
              )}
            </div>
          ) : (
            <div className={viewMode === 'grid' ? 'clip-list grid' : 'clip-list'}>
              {clips.map(clipRow)}
            </div>
          )}
        </>
      )}

      {view === 'settings' && settings && (
        <SettingsPane settings={settings} ocrReady={ocrReady} vault={vault}
          onSave={saveSettings} notify={notify} onVaultChange={setVault}
          theme={theme} onThemeChange={setTheme} />
      )}

      {view === 'stats' && (
        <StatsPane onBrowse={() => setView('recent')} />
      )}

      {view === 'snippets' && (
        <SnippetsPane snippets={snippets} notify={notify}
          onReload={async () => setSnippets(await api.listSnippets())} />
      )}

      <footer className="content-footer">
        <ShieldCheck size={14}/>
        <span>{aiStatus?.enabled ? 'Saved locally. AI classification enabled.' : 'Private by design. Saved locally.'}</span>
        <span className="footer-right">{clips.length} {clips.length === 1 ? 'clip' : 'clips'}</span>
      </footer>
    </main>
  );

  const previewPane = !popup && view !== 'settings' && view !== 'stats' && view !== 'snippets' && (
    <aside className="preview-pane">
      <div className="preview-heading">{s.preview}</div>
      {selectedClip ? (
        <ClipPreview
          clip={selectedClip} folders={folders} transforms={transforms} vault={vault}
          ocrReady={ocrReady} transformPreview={transformPreview}
          aiStatus={aiStatus}
          onCopy={() => void doCopy(selectedClip.id)} notify={notify}
          onTransform={(t, copy) => void applyTransform(selectedClip, t, copy)}
          onClosePreview={() => setTransformPreview(null)}
          onRefresh={refresh} onVaultChange={setVault}
        />
      ) : (
        <>
          <div className="preview-empty">
            <div className="preview-symbol"><Clipboard size={25}/></div>
            <h3>{s.nothingSelected}</h3>
            <p>{s.selectPreview}</p>
          </div>
          <div className="preview-tips">
            <span>MAKE YOURSELF AT HOME</span>
            <p><kbd>â†‘</kbd> <kbd>â†“</kbd> to browse your clips</p>
            <p><kbd>Enter</kbd> to copy a clip</p>
            <p><kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>V</kbd> to paste anywhere</p>
          </div>
        </>
      )}
    </aside>
  );

  async function createFolder(name: string, colour: string) {
    try {
      await api.createFolder(name, colour);
      await refresh();
      setFolderDialog(false);
      notify('ok', `Folder "${name}" created`);
    } catch (e) {
      notify('err', String(e));
      throw e;
    }
  }

  async function removeFolder(f: FolderCount) {
    if (!window.confirm(`Delete the folder "${f.name}"? Its clips move to Notes.`)) return;
    try { await api.deleteFolder(f.id); if (view === f.id) setView('recent'); await refresh(); }
    catch (e) { notify('err', String(e)); }
  }

  return (
    <div className={popup ? 'popup-shell' : 'app-shell'}>
      {titlebar}
      {toast && (
        <div className={`toast ${toast.kind}`} role="status">
          {toast.kind === 'ok' ? <Check size={14}/> : <AlertTriangle size={14}/>}
          <span>{toast.text}</span>
        </div>
      )}
      <div className="workspace">
        {sidebar}
        {contentPane}
        {previewPane}
      </div>

      {welcome && !popup && (
        <WelcomeFlow step={step} setStep={setStep} onFinish={async () => {
          if (inTauri()) { try { await api.completeWelcome(); } catch { /* first run only */ } }
          localStorage.setItem('clipbord-welcomed', '1');
          setWelcome(false);
        }}/>
      )}

      {folderDialog && !popup && (
        <FolderDialog
          existing={folders.filter(f => !f.auto).map(f => f.name.toLowerCase())}
          onCancel={() => setFolderDialog(false)}
          onCreate={createFolder}
        />
      )}
    </div>
  );
}

/**
 * Folder creation dialog. Replaces the native `window.prompt`, which the
 * WebView2 shell renders as an unstyled browser chrome box that ignores the
 * app's theme entirely.
 */
function FolderDialog({
  existing, onCancel, onCreate,
}: {
  existing: string[];
  onCancel: () => void;
  onCreate: (name: string, colour: string) => Promise<void>;
}) {
  const PALETTE = ['#72a9ff', '#a995ff', '#f3a0cf', '#e5b474', '#76d5bc', '#ef9b8c', '#82b7ea', '#7fcfa5'];
  const [name, setName] = useState('');
  const [colour, setColour] = useState(PALETTE[0]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => { inputRef.current?.focus(); }, []);

  const trimmed = name.trim();

  async function submit() {
    if (!trimmed) { setError('Give the folder a name.'); return; }
    if (existing.includes(trimmed.toLowerCase())) {
      setError('A folder with that name already exists.');
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await onCreate(trimmed, colour);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="dialog-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) onCancel(); }}>
      <section
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="folder-dialog-title"
        onKeyDown={e => {
          if (e.key === 'Escape') onCancel();
          if (e.key === 'Enter') void submit();
        }}
      >
        <div className="dialog-head">
          <span className="dialog-head-icon"><FolderPlus size={20}/></span>
          <div>
            <h2 id="folder-dialog-title">New folder</h2>
            <p>Group clips your own way. You can rename or delete it later.</p>
          </div>
        </div>

        <div className="dialog-field">
          <label htmlFor="folder-name">Folder name</label>
          <input
            id="folder-name"
            ref={inputRef}
            value={name}
            maxLength={48}
            placeholder="e.g. Client work"
            onChange={e => { setName(e.target.value); setError(null); }}
          />
        </div>

        <div className="dialog-field">
          <label>Colour</label>
          <div className="dialog-swatches">
            {PALETTE.map(c => (
              <button
                key={c}
                type="button"
                className={c === colour ? 'swatch selected' : 'swatch'}
                style={{background: c}}
                aria-label={`Colour ${c}`}
                aria-pressed={c === colour}
                onClick={() => setColour(c)}
              />
            ))}
          </div>
        </div>

        <div className="dialog-preview">
          <Folder size={16} style={{color: colour}}/>
          <span>{trimmed || 'Untitled folder'}</span>
        </div>

        {error && <p className="dialog-error"><AlertTriangle size={14}/>{error}</p>}

        <div className="dialog-actions">
          <button type="button" onClick={onCancel}>Cancel</button>
          <button type="button" className="primary" onClick={() => void submit()} disabled={busy || !trimmed}>
            {busy ? <Spinner name="ring" size={14}/> : <Check size={14}/>}Create folder
          </button>
        </div>
      </section>
    </div>
  );
}

// ------------------------------------------------------------------- helpers

/**
 * Load a stored image clip as a displayable data URL.
 *
 * The bytes come from the backend rather than the `asset:` protocol so that a
 * failure is always an explicit error with a message, never a silently broken
 * image element.
 */
function useClipImage(clip: Clip): {src: string | null; error: string | null; loading: boolean} {
  const [src, setSrc] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (clip.kind !== 'image' || !clip.blobPath) {
      setSrc(null);
      setError(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);
    api.clipImage(clip.id)
      .then(url => { if (!cancelled) { setSrc(url); setError(null); } })
      .catch(e => { if (!cancelled) { setSrc(null); setError(String(e)); } })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [clip.id, clip.kind, clip.blobPath]);

  return {src, error, loading};
}

/**
 * Full preview of a stored image clip, with explicit loading and error states.
 */
function PreviewImage({clip}: {clip: Clip}) {
  const {src, error, loading} = useClipImage(clip);
  const [decodeFailed, setDecodeFailed] = useState(false);

  useEffect(() => { setDecodeFailed(false); }, [src]);

  if (loading) {
    return (
      <div className="preview-image-status">
        <Spinner name="ring" size={20}/>
        <span>Loading image…</span>
      </div>
    );
  }
  if (error || decodeFailed || !src) {
    return (
      <div className="preview-image-missing">
        <ImageOff size={26}/>
        <strong>Image unavailable</strong>
        <span>{error ?? (decodeFailed ? 'The webview could not decode this image.' : 'The stored file could not be read.')}</span>
        {clip.blobPath && <code className="preview-image-path">{clip.blobPath}</code>}
      </div>
    );
  }
  return (
    <img
      src={src}
      alt={clip.preview || 'Stored image'}
      className="preview-image"
      onError={() => setDecodeFailed(true)}
    />
  );
}

/**
 * List-row thumbnail for an image clip, falling back to an icon on failure.
 */
function Thumb({clip, fallback}: {clip: Clip; fallback: React.ReactNode}) {
  const {src} = useClipImage(clip);
  if (!src) return <>{fallback}</>;
  return <img src={src} alt="" className="clip-thumb" loading="lazy"/>;
}

function clipFolderIcon(clip: Clip, folders: FolderCount[]): string {
  if (clip.locked) return 'lock';
  const f = folders.find(x => x.id === clip.folder);
  if (f) return f.icon;
  const map: Record<string, string> = {
    link: 'link', code: 'code', image: 'image', files: 'files', contact: 'contact',
    colour: 'palette', data: 'database', text: 'text', rich: 'text',
  };
  return map[clip.kind] ?? 'text';
}

function folderColour(clip: Clip, folders: FolderCount[]): string {
  if (clip.locked) return '#dbac73';
  return folders.find(x => x.id === clip.folder)?.colour ?? '#a6b0c4';
}

// ------------------------------------------------------------------ subviews

function WelcomeFlow({step, setStep, onFinish}: {step: number; setStep: (n: number) => void; onFinish: () => void}) {
  const titles = [s.welcomeTitle, s.shortcutTitle, s.privacyTitle];
  const bodies = [s.welcomeBody, s.shortcutBody, s.privacyBody];
  return (
    <div className="modal-backdrop">
      <section className="welcome-dialog" role="dialog" aria-modal="true" aria-labelledby="welcome-title">
        <div className="welcome-art"><img src={step === 1 ? emptyArt : icon} alt=""/></div>
        <div className="eyebrow">{s.welcome}</div>
        <h1 id="welcome-title">{titles[step]}</h1>
        <p>{bodies[step]}</p>
        {step === 1 && <div className="shortcut-demo"><kbd>Ctrl</kbd><span>+</span><kbd>Shift</kbd><span>+</span><kbd>V</kbd></div>}
        <div className="welcome-bottom">
          <div className="step-dots">{[0, 1, 2].map(i => <span key={i} className={i === step ? 'current' : ''}/>)}</div>
          <div className="welcome-actions">
            {step > 0 && <button onClick={() => setStep(step - 1)}><ChevronLeft size={16}/>{s.back}</button>}
            <button className="primary" onClick={() => (step === 2 ? onFinish() : setStep(step + 1))}>
              {step === 2 ? s.start : s.next}<ArrowRight size={16}/>
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}

function ClipPreview({
  clip, folders, transforms, vault, ocrReady, transformPreview, aiStatus,
  onCopy, onTransform, onClosePreview, onRefresh, onVaultChange, notify,
}: {
  clip: Clip; folders: FolderCount[]; transforms: Transform[]; vault: {unlocked: boolean; initialised: boolean};
  ocrReady: boolean; transformPreview: string | null;
  aiStatus: AiStatus | null;
  onCopy: () => void; onTransform: (id: string, copy: boolean) => void;
  onClosePreview: () => void; onRefresh: () => Promise<void>;
  onVaultChange: (v: {unlocked: boolean; initialised: boolean}) => void;
  notify: (k: 'ok' | 'err', t: string) => void;
}) {
  const [revealed, setRevealed] = useState<string | null>(null);
  const [pass, setPass] = useState('');
  const [busy, setBusy] = useState(false);
  const [group, setGroup] = useState<string>('all');
  const src = clipImageSrc(clip);
  const colourValue = !clip.locked ? clip.content?.trim() ?? '' : '';
  const colour = colourValue.length <= 128 && /^(#[0-9a-f]{3,8}|(?:rgb|hsl)a?\([^()]+\))$/i.test(colourValue)
    && CSS.supports('color', colourValue) ? colourValue : null;

  useEffect(() => { setRevealed(null); }, [clip.id]);

  const groups = useMemo(() => Array.from(new Set(transforms.map(t => t.group))), [transforms]);
  const shown = group === 'all' ? transforms : transforms.filter(t => t.group === group);

  async function reveal() {
    setBusy(true);
    try { setRevealed(await api.revealClip(clip.id)); }
    catch (e) { notify('err', String(e)); }
    finally { setBusy(false); }
  }

  async function unlockVault() {
    setBusy(true);
    try {
      await api.vaultUnlock(pass);
      setPass('');
      onVaultChange({unlocked: true, initialised: true});
      notify('ok', 'Vault unlocked');
      setRevealed(await api.revealClip(clip.id));
    } catch (e) { notify('err', String(e)); }
    finally { setBusy(false); }
  }

  return (
    <div className="preview-body">
      <div className="preview-actions">
        <button className="primary" onClick={onCopy}><Copy size={14}/>{s.copy}</button>
        {aiStatus?.enabled && !clip.locked && clip.kind !== 'files' && (clip.kind !== 'image' || aiStatus.sendImages) && (
          <button onClick={async () => {
            try { await api.classifyWithAi(clip.id); notify('ok', 'Queued for AI classification. See Settings for request status.'); }
            catch (e) { notify('err', String(e)); }
          }} title="Send this clip to your configured AI provider"><BrainCircuit size={14}/>Classify with AI</button>
        )}
        {clip.kind === 'image' && ocrReady && (
          <button onClick={async () => {
            setBusy(true);
            try { const t = await api.ocrClip(clip.id); notify('ok', t ? `OCR found ${t.split(/\s+/).length} words` : 'No text found in that image'); }
            catch (e) { notify('err', String(e)); }
            finally { setBusy(false); }
          }} disabled={busy}><ScanText size={14}/>OCR</button>
        )}
        {vault.unlocked && !clip.locked && clip.kind !== 'image' && (
          <button onClick={async () => {
            try { await api.lockClip(clip.id); await onRefresh(); notify('ok', 'Clip encrypted'); }
            catch (e) { notify('err', String(e)); }
          }}><Lock size={14}/>{s.lock}</button>
        )}
        {clip.locked && (
          <button onClick={async () => {
            try { await api.unlockClip(clip.id); await onRefresh(); notify('ok', 'Clip decrypted'); }
            catch (e) { notify('err', String(e)); }
          }}><Unlock size={14}/>{s.unlock}</button>
        )}
      </div>

      <div className="preview-content">
        {clip.locked && !revealed ? (
          <div className="vault-gate">
            <LockKeyhole size={22}/>
            <p>This clip is encrypted with AES-256-GCM.</p>
            {vault.initialised && !vault.unlocked ? (
              <>
                <input type="password" placeholder={s.vaultPassphrase} value={pass}
                  onChange={e => setPass(e.target.value)}
                  onKeyDown={e => { if (e.key === 'Enter') void unlockVault(); }}/>
                <button className="primary" onClick={() => void unlockVault()} disabled={busy || !pass}>
                  {busy ? <Spinner name="ring" size={14}/> : <Unlock size={14}/>}{s.unlockVault}
                </button>
              </>
            ) : (
              <button className="primary" onClick={() => void reveal()} disabled={busy}>
                {busy ? <Spinner name="ring" size={14}/> : <Unlock size={14}/>}Reveal
              </button>
            )}
          </div>
        ) : clip.kind === 'image' && src ? (
          <>
            <PreviewImage clip={clip}/>
            {clip.ocrText && (
              <div className="ocr-block">
                <span className="ocr-label"><ScanText size={13}/> Text found in this image</span>
                <pre>{clip.ocrText}</pre>
              </div>
            )}
          </>
        ) : colour ? (
          <figure className="colour-preview">
            <div className="colour-preview-swatch" role="img" aria-label={`${s.colourSwatch}: ${colour}`}>
              <span style={{backgroundColor: colour}} aria-hidden="true"/>
            </div>
            <figcaption><Palette size={14} aria-hidden="true"/><code aria-label={s.colourValue}>{colour}</code></figcaption>
          </figure>
        ) : clip.kind === 'code' || clip.kind === 'data' ? (
          <Suspense fallback={<pre className="preview-text">{revealed ?? clip.content ?? ''}</pre>}>
            <CodePreview key={clip.id} text={revealed ?? clip.content ?? ''}/>
          </Suspense>
        ) : (
          <pre className="preview-text">{revealed ?? clip.content ?? '(no content)'}</pre>
        )}
      </div>

      {clip.kind !== 'image' && (
        <div className="transform-panel">
          <div className="transform-head">
            <Wand2 size={13}/><span>{s.transforms}</span>
            <select value={group} onChange={e => setGroup(e.target.value)} aria-label="Transform group">
              <option value="all">All</option>
              {groups.map(g => <option key={g} value={g}>{g}</option>)}
            </select>
          </div>
          <div className="transform-grid">
            {shown.map(t => (
              <button key={t.id} title={`${t.label} — click to apply, shift-click to copy`}
                onClick={e => onTransform(t.id, e.shiftKey)}>
                {t.label}
              </button>
            ))}
          </div>
          {transformPreview !== null && (
            <div className="transform-out">
              <div className="transform-out-head">
                <span>Result</span>
                <span>
                  <button onClick={() => { void navigator.clipboard.writeText(transformPreview); notify('ok', s.copied); }}>Copy</button>
                  <button onClick={onClosePreview}>Close</button>
                </span>
              </div>
              <pre>{transformPreview}</pre>
            </div>
          )}
        </div>
      )}

      <div className="preview-meta">
        <span><strong>Type</strong> {KIND_LABELS[clip.kind]}</span>
        <span><strong>Size</strong> {formatBytes(clip.byteSize)}</span>
        <span><strong>Copied</strong> {clip.copyCount}×</span>
        <span><strong>Added</strong> {relativeTime(clip.createdAt)}</span>
        {clip.sourceApp && <span><strong>From</strong> {clip.sourceApp}</span>}
        {clip.blobPath && <span className="path" title={clip.blobPath}><strong>Stored</strong> {clip.blobPath}</span>}
      </div>
    </div>
  );
}

function SettingsPane({
  settings, ocrReady, vault, onSave, notify, onVaultChange, theme, onThemeChange,
}: {
  settings: Settings; ocrReady: boolean; vault: {unlocked: boolean; initialised: boolean};
  onSave: (p: Partial<Settings>) => Promise<void>; notify: (k: 'ok' | 'err', t: string) => void;
  onVaultChange: (v: {unlocked: boolean; initialised: boolean}) => void;
  theme: 'dark' | 'light'; onThemeChange: (t: 'dark' | 'light') => void;
}) {
  const [shortcut, setShortcut] = useState(settings.shortcut);
  const [dir, setDir] = useState('');
  const [busy, setBusy] = useState(false);
  const [autostart, setAutostart] = useState<boolean | null>(null);

  useEffect(() => {
    void api.dataDir().then(setDir).catch(() => setDir(''));
    void api.autostartStatus().then(s => setAutostart(s.enabled)).catch(() => setAutostart(null));
  }, []);

  const toggle = (key: keyof Settings) => (e: React.ChangeEvent<HTMLInputElement>) =>
    void onSave({[key]: e.target.checked} as Partial<Settings>);

  return (
    <div className="settings-pane">
      <AiSettings/>
      <section className="settings-card">
        <h2>Recording</h2>
        <label className="setting-row">
          <div><strong>Record clipboard</strong><small>Capture what you copy while Clipbord runs.</small></div>
          <input type="checkbox" checked={settings.recordEnabled} onChange={toggle('recordEnabled')}/>
        </label>
        <label className="setting-row">
          <div><strong>Record images</strong><small>Store screenshots and copied images as PNG files.</small></div>
          <input type="checkbox" checked={settings.recordImages} onChange={toggle('recordImages')}/>
        </label>
        <label className="setting-row">
          <div><strong>Skip likely secrets</strong><small>Ignore private keys and API tokens.</small></div>
          <input type="checkbox" checked={settings.ignoreSensitive} onChange={toggle('ignoreSensitive')}/>
        </label>
        <label className="setting-row">
          <div><strong>Collapse duplicates</strong><small>Repeat copies bump a counter instead of adding a row.</small></div>
          <input type="checkbox" checked={settings.skipDuplicates} onChange={toggle('skipDuplicates')}/>
        </label>
      </section>

      <section className="settings-card">
        <h2>History limits</h2>
        <label className="setting-row">
          <div><strong>Maximum clips</strong><small>Oldest unpinned clips are pruned past this count.</small></div>
          <input type="number" min={50} max={200000} value={settings.maxItems}
            onChange={e => void onSave({maxItems: Number(e.target.value) || 5000})}/>
        </label>
        <label className="setting-row">
          <div><strong>Keep for (days)</strong><small>0 keeps clips forever.</small></div>
          <input type="number" min={0} max={3650} value={settings.retentionDays}
            onChange={e => void onSave({retentionDays: Number(e.target.value) || 0})}/>
        </label>
        <label className="setting-row">
          <div><strong>Max image size (MB)</strong><small>Larger images are skipped.</small></div>
          <input type="number" min={1} max={512} value={settings.maxBlobMb}
            onChange={e => void onSave({maxBlobMb: Number(e.target.value) || 32})}/>
        </label>
        <div className="setting-row">
          <div><strong>Danger zone</strong><small>Remove clips from this device.</small></div>
          <div className="row-actions">
            <button onClick={async () => {
              if (!window.confirm('Delete all unpinned clips?')) return;
              try { const n = await api.clearHistory(true); notify('ok', `Removed ${n} clips`); }
              catch (e) { notify('err', String(e)); }
            }}><Trash2 size={14}/>Clear unpinned</button>
            <button className="danger" onClick={async () => {
              if (!window.confirm('Delete ALL clips, including pinned?')) return;
              try { const n = await api.clearHistory(false); notify('ok', `Removed ${n} clips`); }
              catch (e) { notify('err', String(e)); }
            }}><Trash2 size={14}/>Clear everything</button>
          </div>
        </div>
      </section>

      <section className="settings-card">
        <h2>Shortcut & startup</h2>
        <label className="setting-row">
          <div><strong>Quick paste shortcut</strong><small>Restart Clipbord after changing this.</small></div>
          <div className="row-actions">
            <input value={shortcut} onChange={e => setShortcut(e.target.value)} spellCheck={false}/>
            <button onClick={() => void onSave({shortcut})} disabled={shortcut === settings.shortcut}>Apply</button>
          </div>
        </label>
        <label className="setting-row">
          <div>
            <strong>Launch at sign-in</strong>
            <small>
              Start Clipbord automatically, minimised to the tray.
              {autostart !== null && !autostart && settings.launchAtLogin
                && ' Not currently registered with Windows.'}
            </small>
          </div>
          <input type="checkbox" checked={settings.launchAtLogin} onChange={toggle('launchAtLogin')}/>
        </label>
        <label className="setting-row">
          <div><strong>Start minimised</strong><small>Open straight to the tray without the window.</small></div>
          <input type="checkbox" checked={settings.startMinimised} onChange={toggle('startMinimised')}/>
        </label>
        <div className="setting-row">
          <div><strong>Appearance</strong><small>Light or dark theme, remembered between launches.</small></div>
          <div className="row-actions">
            <button
              className={theme === 'dark' ? 'primary' : ''}
              onClick={() => onThemeChange('dark')}
              aria-pressed={theme === 'dark'}
            ><Moon size={14}/>Dark</button>
            <button
              className={theme === 'light' ? 'primary' : ''}
              onClick={() => onThemeChange('light')}
              aria-pressed={theme === 'light'}
            ><Sun size={14}/>Light</button>
          </div>
        </div>
      </section>

      <section className="settings-card">
        <h2>Vault</h2>
        <p className="setting-note">
          Locked clips are encrypted with AES-256-GCM using a key derived from your passphrase with Argon2id.
          There is no recovery if you forget it.
        </p>
        <div className="setting-row">
          <div><strong>Status</strong><small>{vault.unlocked ? 'Unlocked this session' : 'Locked'}</small></div>
          <div className="row-actions"><VaultControl vault={vault} notify={notify} onVaultChange={onVaultChange}/></div>
        </div>
      </section>

      <section className="settings-card">
        <h2>Backup & data</h2>
        <div className="setting-row">
          <div><strong>Export / import</strong><small>Zip archive of history, folders, snippets and settings.</small></div>
          <div className="row-actions">
            <button disabled={busy} onClick={async () => {
              setBusy(true);
              try { notify('ok', await api.exportBackup()); } catch (e) { notify('err', String(e)); }
              finally { setBusy(false); }
            }}><Download size={14}/>Export</button>
            <button disabled={busy} onClick={async () => {
              setBusy(true);
              try { notify('ok', await api.importBackup()); } catch (e) { notify('err', String(e)); }
              finally { setBusy(false); }
            }}><Upload size={14}/>Import</button>
          </div>
        </div>
        <div className="setting-row">
          <div><strong>Data folder</strong><small className="path">{dir || 'resolving…'}</small></div>
        </div>
        <div className="setting-row">
          <div><strong>Windows OCR</strong><small>{ocrReady ? 'Available — images become searchable.' : 'No OCR language pack installed.'}</small></div>
        </div>
      </section>

      <section className="settings-card">
        <h2>About</h2>
        <div className="about-block">
          <img src={icon} alt="" className="about-logo"/>
          <div>
            <strong className="about-name">{s.appName} {APP_VERSION}</strong>
            <p className="about-tagline">{s.tagline}</p>
            <p className="about-dev">
              Developed by <strong>Saptarshi Ghosh</strong>
            </p>
            <p className="about-legal">© 2026 Saptarshi Ghosh. Released under the MIT licence.</p>
          </div>
        </div>
      </section>
    </div>
  );
}

function VaultControl({vault, notify, onVaultChange}: {
  vault: {unlocked: boolean; initialised: boolean};
  notify: (k: 'ok' | 'err', t: string) => void;
  onVaultChange: (v: {unlocked: boolean; initialised: boolean}) => void;
}) {
  const [pass, setPass] = useState('');
  const [busy, setBusy] = useState(false);

  if (vault.unlocked) {
    return (
      <button onClick={async () => {
        await api.vaultLock();
        onVaultChange({unlocked: false, initialised: true});
        notify('ok', 'Vault locked');
      }}><Lock size={14}/>Lock vault</button>
    );
  }
  return (
    <>
      <input type="password" placeholder={vault.initialised ? 'Passphrase' : 'Choose a passphrase'}
        value={pass} onChange={e => setPass(e.target.value)}/>
      <button className="primary" disabled={busy || pass.length < 4} onClick={async () => {
        setBusy(true);
        try {
          await api.vaultUnlock(pass);
          setPass('');
          onVaultChange({unlocked: true, initialised: true});
          notify('ok', 'Vault unlocked');
        } catch (e) { notify('err', String(e)); }
        finally { setBusy(false); }
      }}>{busy ? <Spinner name="ring" size={14}/> : <Unlock size={14}/>}
        {vault.initialised ? 'Unlock' : 'Create vault'}</button>
    </>
  );
}

function SnippetsPane({snippets, notify, onReload}: {
  snippets: Snippet[]; notify: (k: 'ok' | 'err', t: string) => void; onReload: () => Promise<void>;
}) {
  const [trigger, setTrigger] = useState('');
  const [body, setBody] = useState('');
  const [label, setLabel] = useState('');

  async function add() {
    if (!trigger.trim() || !body) { notify('err', 'A snippet needs a trigger and a body.'); return; }
    try {
      await api.saveSnippet({id: '', trigger: trigger.trim().replace(/^;/, ''), body, label: label.trim()});
      setTrigger(''); setBody(''); setLabel('');
      await onReload();
      notify('ok', 'Snippet saved');
    } catch (e) { notify('err', String(e)); }
  }

  return (
    <div className="settings-pane">
      <section className="settings-card">
        <h2>New snippet</h2>
        <p className="setting-note">
          Type <kbd>;trigger</kbd> anywhere and copy it — Clipbord expands it to the body as it is captured.
        </p>
        <div className="snippet-form">
          <input placeholder="trigger" value={trigger} onChange={e => setTrigger(e.target.value)}/>
          <input placeholder="label (optional)" value={label} onChange={e => setLabel(e.target.value)}/>
          <textarea placeholder="Body text that replaces the trigger…" rows={4}
            value={body} onChange={e => setBody(e.target.value)}/>
          <button className="primary" onClick={() => void add()}><Plus size={14}/>Save snippet</button>
        </div>
      </section>

      <section className="settings-card">
        <h2>Saved snippets <span className="muted">({snippets.length})</span></h2>
        {snippets.length === 0 ? <p className="setting-note">No snippets yet.</p> : (
          <div className="snippet-list">
            {snippets.map(sn => (
              <div key={sn.id} className="snippet-row">
                <div>
                  <code>;{sn.trigger}</code>
                  {sn.label && <span className="muted"> · {sn.label}</span>}
                  <pre>{sn.body.length > 140 ? `${sn.body.slice(0, 140)}…` : sn.body}</pre>
                </div>
                <button aria-label="Delete snippet" onClick={async () => {
                  try { await api.deleteSnippet(sn.id); await onReload(); }
                  catch (e) { notify('err', String(e)); }
                }}><Trash2 size={14}/></button>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
