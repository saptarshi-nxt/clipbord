import {useEffect, useState} from 'react';
import {AlertCircle, BrainCircuit, Check, Download, FlaskConical, Plus, X} from 'lucide-react';
import {api, listen, type AiStatus, type AiUpdate, type AiModel, type AiProvider} from '../lib/api';
import {AI_PROVIDERS} from '../lib/ai-providers';
import '../styles/ai-settings.css';

export default function AiSettings() {
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [draft, setDraft] = useState<AiUpdate | null>(null);
  const [key, setKey] = useState('');
  const [removeKey, setRemoveKey] = useState(false);
  const [busy, setBusy] = useState<'save' | 'test' | 'fetch' | null>(null);
  const [models, setModels] = useState<AiModel[]>([]);
  const [search, setSearch] = useState('');
  const [freeOnly, setFreeOnly] = useState(false);
  const [feedback, setFeedback] = useState<{error: boolean; text: string} | null>(null);

  useEffect(() => {
    let disposed = false;
    let stop: (() => void) | undefined;
    const refresh = async () => {
      try {
        const next = await api.aiStatus();
        if (!disposed) {
          setStatus(next);
          setDraft(current => current ?? fromStatus(next));
        }
      } catch (e) { if (!disposed) setFeedback({error: true, text: String(e)}); }
    };
    void refresh();
    void listen('ai-status-changed', () => { void refresh(); }).then(fn => {
      if (disposed) fn(); else stop = fn;
    }).catch(e => { if (!disposed) setFeedback({error: true, text: String(e)}); });
    return () => { disposed = true; stop?.(); };
  }, []);

  function change(patch: Partial<AiUpdate>) {
    if (patch.baseUrl !== undefined) { setModels([]); setKey(''); setRemoveKey(false); }
    setDraft(current => current ? {...current, ...patch} : current);
    setFeedback(null);
  }

  function fromStatus(next: AiStatus): AiUpdate {
    return {provider: next.provider ?? 'custom', customModels: next.customModels ?? [], enabled: next.enabled, baseUrl: next.baseUrl, model: next.model, sendImages: next.sendImages, apiKey: null};
  }

  function chooseProvider(id: AiProvider) {
    const preset = AI_PROVIDERS.find(p => p.id === id)!;
    setDraft({provider: id, baseUrl: preset.baseUrl, model: preset.model, customModels: [], enabled: false, sendImages: false, apiKey: null});
    setKey(''); setRemoveKey(false); setModels([]); setSearch(''); setFreeOnly(false); setFeedback(null);
  }

  function addCustomModel() {
    if (!draft) return;
    const model = draft.model.trim();
    if (!model || model.length > 200 || /[\x00-\x1f]/.test(model)) { setFeedback({error: true, text: 'Enter a model ID of 1–200 characters.'}); return; }
    if (draft.customModels.length >= 100) { setFeedback({error: true, text: 'You can save up to 100 custom model IDs.'}); return; }
    change({model, customModels: [...new Set([...draft.customModels, model])]});
    setFeedback({error: false, text: 'Custom model added to this configuration. Save AI settings to keep it.'});
  }

  async function submit(action: 'save' | 'test' | 'fetch') {
    if (!draft) return;
    setBusy(action);
    setFeedback(null);
    const update = {...draft, apiKey: removeKey ? '' : key.trim() || null};
    try {
      if (action === 'fetch') {
        const result = await api.fetchAiModels(update);
        setModels(result.models);
        setFeedback({error: false, text: `${result.models.length} models fetched. ${result.note}`});
      } else if (action === 'test') {
        setFeedback({error: false, text: await api.testAiConnection(update)});
      } else {
        const next = await api.saveAiSettings(update);
        setStatus(next);
        setKey('');
        setRemoveKey(false);
        setDraft(fromStatus(next));
        setFeedback({error: false, text: next.enabled ? 'Saved. New clips will be classified in the background.' : 'Saved. AI is off; classification stays on this device.'});
      }
    } catch (e) { setFeedback({error: true, text: String(e)}); }
    finally { setBusy(null); }
  }

  return <section className="settings-card ai-settings" aria-labelledby="ai-settings-title">
    <div className="ai-heading"><BrainCircuit size={17}/><h2 id="ai-settings-title">AI classification</h2><span>Optional</span></div>
    <p className="setting-note">Choose a provider, fetch its model catalog or add a custom model. Provider presets are included at no charge; API usage, credits and free-tier limits are set by each provider. Local classification is kept if AI fails.</p>
    {!draft ? <p role="status">{feedback?.text ?? 'Loading AI settings…'}</p> : <form onSubmit={e => { e.preventDefault(); void submit('save'); }}>
      <fieldset disabled={busy !== null}>
        <div className="ai-fields ai-provider-field">
          <label htmlFor="ai-provider">Provider
            <select id="ai-provider" value={draft.provider} onChange={e => chooseProvider(e.target.value as AiProvider)}>
              {AI_PROVIDERS.map(p => <option key={p.id} value={p.id}>{p.name}</option>)}
            </select>
            <small>{AI_PROVIDERS.find(p => p.id === draft.provider)?.note}</small>
          </label>
        </div>
        <label className="setting-row">
          <div><strong>Automatically classify new clips</strong><small>When enabled, copied text is sent to the configured provider. Existing history is not uploaded automatically.</small></div>
          <input type="checkbox" checked={draft.enabled} onChange={e => change({enabled: e.target.checked})}/>
        </label>
        <div className="ai-fields">
          <label htmlFor="ai-base-url">API base URL
            <input id="ai-base-url" type="url" required value={draft.baseUrl} placeholder="https://api.openai.com/v1" spellCheck={false} onChange={e => change({baseUrl: e.target.value})}/>
            <small>Use your provider’s API base, including /v1 or /v2 when required. Requests use the selected provider’s format. HTTPS is required except for localhost.</small>
          </label>
          <label htmlFor="ai-model">Model ID
            <input id="ai-model" required maxLength={200} value={draft.model} placeholder="Your provider’s exact model ID" spellCheck={false} onChange={e => change({model: e.target.value})}/>
            <small>Enter any supported model/deployment ID, or select one below. Screenshots require image input support.</small>
            <button type="button" className="ai-add-model" onClick={addCustomModel} disabled={!draft.model.trim() || draft.customModels.includes(draft.model.trim())}><Plus size={13}/>Add custom model</button>
          </label>
          <label htmlFor="ai-api-key">API key
            <input id="ai-api-key" type="password" autoComplete="off" maxLength={4096} value={key} disabled={removeKey} placeholder={status?.keyConfigured && status.provider === draft.provider && status.baseUrl === draft.baseUrl.trim().replace(/\/+$/, '') ? 'Key saved — leave blank to keep it' : 'Enter API key for this endpoint'} spellCheck={false} onChange={e => { setKey(e.target.value); setFeedback(null); }}/>
            <small>Protected with Windows encryption for this user account. Excluded from history backups. Localhost servers can be used without a key.</small>
          </label>
        </div>
        <div className="ai-model-catalog">
          <div className="ai-catalog-tools">
            <button type="button" onClick={() => void submit('fetch')} disabled={!draft.baseUrl.trim()}><Download size={14}/>{busy === 'fetch' ? 'Fetching…' : 'Fetch models'}</button>
            <input aria-label="Filter models" type="search" placeholder="Filter model names…" value={search} onChange={e => setSearch(e.target.value)}/>
            {draft.provider === 'openrouter' && <label className="ai-free-filter"><input type="checkbox" checked={freeOnly} onChange={e => setFreeOnly(e.target.checked)}/>Show free models only</label>}
          </div>
          <label className="ai-model-picker" htmlFor="ai-model-picker">Available models
            <select id="ai-model-picker" value="" onChange={e => { if(e.target.value) change({model: e.target.value}); }}>
              <option value="">Choose a model — current: {draft.model || 'none'}</option>
              {models.filter(m => (!freeOnly || m.free) && `${m.id} ${m.name}`.toLowerCase().includes(search.toLowerCase())).map(m => <option key={m.id} value={m.id}>{m.name} · {m.id}{m.free ? ' · Free input/output tokens' : ''}{m.vision === true ? ' · Vision' : ''}</option>)}
              {!freeOnly && draft.customModels.filter(id => !models.some(m => m.id === id) && id.toLowerCase().includes(search.toLowerCase())).map(id => <option key={id} value={id}>{id} · Custom</option>)}
            </select>
          </label>
          {freeOnly && !models.some(m => m.free) && <p className="setting-note">Fetch the catalog to find current zero-price models. No paid model will be selected automatically.</p>}
          <p className="setting-note">Fetching sends your credentials to this endpoint, but no clipboard content. Listed models may require account access; use Test connection to check the selected model.</p>
          {draft.customModels.length > 0 && <div className="ai-custom-models" aria-label="Custom models">{draft.customModels.map(id => <span key={id}><button type="button" onClick={() => change({model: id})}>{id}</button><button type="button" aria-label={`Remove custom model ${id}`} onClick={() => change({customModels: draft.customModels.filter(m => m !== id)})}><X size={12}/></button></span>)}</div>}
        </div>
        {status?.keyConfigured && <label className="ai-remove-key"><input type="checkbox" checked={removeKey} onChange={e => { setRemoveKey(e.target.checked); setFeedback(null); }}/><span>Remove saved key when saving (remote providers require a key while enabled)</span></label>}
        <label className="setting-row">
          <div><strong>Include screenshots and images</strong><small>Also send resized images (up to 1280 px) to the provider. Images may contain private information. Requires a vision-capable model.</small></div>
          <input type="checkbox" checked={draft.sendImages} onChange={e => change({sendImages: e.target.checked})}/>
        </label>
        <p className="ai-disclosure">Text is limited to the first 16 KB per clip. Locked clips, file lists and likely text secrets are excluded. Providers may charge for requests. Turning AI off stops new requests and discards pending results; it cannot recall data already sent.</p>
        <div className="ai-form-actions">
          <button type="button" onClick={() => void submit('test')}><FlaskConical size={14}/>{busy === 'test' ? 'Testing…' : 'Test connection'}</button>
          <button className="primary" type="submit"><Check size={14}/>{busy === 'save' ? 'Saving…' : 'Save AI settings'}</button>
        </div>
        <p className="setting-note ai-test-note">Testing sends a synthetic sample{draft.sendImages ? ' and a small generated test image' : ''}, never your saved clips. Test uses the values above; Save applies them.</p>
      </fieldset>
    </form>}
    {feedback && draft && <p className={feedback.error ? 'ai-feedback ai-feedback-error' : 'ai-feedback'} role={feedback.error ? 'alert' : 'status'}>{feedback.error ? <AlertCircle size={15}/> : <Check size={15}/>}<span>{feedback.text}</span></p>}
    {status && <div className="ai-runtime" role="status"><strong>{status.pending > 0 ? `${status.pending} request${status.pending === 1 ? '' : 's'} pending` : status.enabled ? 'AI enabled' : 'AI disabled'}</strong><span>{status.message}</span>{status.lastCompleted && <small>Last classified {new Date(status.lastCompleted).toLocaleString()}</small>}</div>}
  </section>;
}
