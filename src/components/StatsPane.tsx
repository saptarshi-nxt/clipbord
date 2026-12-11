import {useCallback, useEffect, useRef, useState} from 'react';
import {ArrowRight, ArrowUpRight, CircleAlert, Copy, HardDrive, Layers3, Pin, RefreshCw, Repeat2} from 'lucide-react';
import {api, formatBytes, inTauri, KIND_LABELS, listen, type Stats} from '../lib/api';
import {strings} from '../lib/strings';
import '../styles/statistics.css';

const s = strings.statistics;
const number = new Intl.NumberFormat();
const percent = new Intl.NumberFormat(undefined, {style: 'percent', maximumFractionDigits: 1});
const date = new Intl.DateTimeFormat(undefined, {day: 'numeric', month: 'short', year: 'numeric'});
const time = new Intl.DateTimeFormat(undefined, {hour: '2-digit', minute: '2-digit'});
const TYPE_COLOURS: Record<string, string> = {
  text: '#9b91b9', link: '#72a9ff', code: '#a995ff', image: '#e79cc8',
  files: '#e5b474', contact: '#76d5bc', colour: '#ef9b8c', data: '#82b7ea', rich: '#8dcbaf',
};

export default function StatsPane({onBrowse}: {onBrowse: () => void}) {
  const [stats, setStats] = useState<Stats | null>(null);
  const [refreshing, setRefreshing] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [updatedAt, setUpdatedAt] = useState<number | null>(null);
  const request = useRef(0);

  const refresh = useCallback(async () => {
    const id = ++request.current;
    setRefreshing(true);
    setError(null);
    try {
      const next = await api.stats();
      if (id !== request.current) return;
      setStats(next);
      setUpdatedAt(Date.now());
    } catch (e) {
      if (id === request.current) setError(String(e));
    } finally {
      if (id === request.current) setRefreshing(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
    let disposed = false;
    let unlisten: (() => void) | undefined;
    if (inTauri()) {
      void listen('clips-changed', () => { void refresh(); }).then(stop => {
        if (disposed) stop(); else unlisten = stop;
      }).catch(e => { if (!disposed) setError(String(e)); });
    }
    return () => { disposed = true; ++request.current; unlisten?.(); };
  }, [refresh]);

  if (!stats && refreshing) return (
    <div className="stats-dashboard" aria-busy="true" aria-label={s.loading}>
      <div className="stats-skeleton-summary"/>
      <div className="stats-details"><div className="stats-skeleton-panel"/><div className="stats-skeleton-panel"/></div>
    </div>
  );

  if (!stats) return (
    <div className="stats-dashboard stats-state" role="alert">
      <CircleAlert size={26}/><h2>{s.loadError}</h2><p>{error}</p>
      <button className="stats-button" onClick={() => void refresh()}><RefreshCw size={14}/>{s.retry}</button>
    </div>
  );

  const kinds = Object.entries(stats.byKind).filter(([, count]) => count > 0).sort((a, b) => b[1] - a[1]);
  const kindTotal = kinds.reduce((sum, [, count]) => sum + count, 0);
  const repeats = Math.max(0, stats.copies - stats.total);
  let offset = 0;
  const segments = kinds.map(([kind, count]) => {
    const share = kindTotal ? count / kindTotal * 100 : 0;
    const start = offset;
    offset += share;
    return {kind, count, share, start, colour: TYPE_COLOURS[kind] ?? 'var(--accent)',
      label: KIND_LABELS[kind as keyof typeof KIND_LABELS] ?? s.other};
  });

  return (
    <div className="stats-dashboard" aria-label={strings.stats}>
      <section className="stats-summary" aria-label={s.collection}>
        <div className="stats-metric stats-metric-lead">
          <span className="stats-metric-label"><Layers3 size={15}/>{s.stored}</span>
          <strong>{number.format(stats.total)}</strong><span className="stats-metric-note">{s.storedNote}</span>
        </div>
        <div className="stats-metric">
          <span className="stats-metric-label"><Copy size={15}/>{s.copies}</span>
          <strong>{number.format(stats.copies)}</strong><span className="stats-metric-note">{s.copiesNote}</span>
        </div>
        <div className="stats-metric">
          <span className="stats-metric-label"><Pin size={15}/>{s.pinned}</span>
          <strong>{number.format(stats.pinned)}</strong><span className="stats-metric-note">{s.pinnedNote}</span>
        </div>
        <div className="stats-metric">
          <span className="stats-metric-label"><HardDrive size={15}/>{s.storage}</span>
          <strong className="stats-size">{formatBytes(stats.bytes)}</strong><span className="stats-metric-note">{s.storageNote}</span>
        </div>
      </section>

      {stats.total === 0 ? (
        <section className="stats-empty">
          <span className="stats-empty-icon"><Layers3 size={28}/></span>
          <h2>{s.emptyTitle}</h2><p>{s.emptyBody}</p>
          <button className="stats-button" onClick={onBrowse}>{s.browse}<ArrowRight size={14}/></button>
        </section>
      ) : (
        <div className="stats-details">
          <section className="stats-panel stats-mix" aria-labelledby="stats-mix-title">
            <div className="stats-panel-heading"><div><h2 id="stats-mix-title">{s.mix}</h2><p>{s.mixNote}</p></div><span className="stats-period">{s.allHistory}</span></div>
            <div className="stats-mix-body">
              <div className="stats-ring" role="img" aria-label={segments.map(x => `${x.label}: ${number.format(x.count)} (${percent.format(x.share / 100)})`).join(', ') || s.noTypes}>
                <svg viewBox="0 0 180 180" aria-hidden="true">
                  <circle className="stats-ring-track" cx="90" cy="90" r="73"/>
                  {segments.map(x => <circle key={x.kind} cx="90" cy="90" r="73" pathLength="100"
                    stroke={x.colour} strokeDasharray={`${segments.length > 1 ? Math.max(0, x.share - 1.2) : x.share} 100`}
                    strokeDashoffset={-x.start} className="stats-ring-segment"/>)}
                </svg>
                <div className="stats-ring-label"><strong>{number.format(kinds.length)}</strong><span>{kinds.length === 1 ? s.typeSingle : s.types}</span></div>
              </div>
              {segments.length ? <table className="stats-type-table">
                <thead><tr><th scope="col">{s.type}</th><th scope="col">{s.count}</th><th scope="col">{s.share}</th></tr></thead>
                <tbody>{segments.map(x => <tr key={x.kind}>
                  <th scope="row"><span className="stats-type-name"><span className="stats-type-dot" style={{background: x.colour}}/>{x.label}</span>
                    <span className="stats-type-track" aria-hidden="true"><span style={{width: `${x.share}%`, background: x.colour}}/></span></th>
                  <td>{number.format(x.count)}</td><td>{percent.format(x.share / 100)}</td>
                </tr>)}</tbody>
              </table> : <p className="stats-note">{s.noTypes}</p>}
            </div>
          </section>

          <section className="stats-panel stats-collection" aria-labelledby="stats-collection-title">
            <div className="stats-panel-heading"><h2 id="stats-collection-title">{s.collection}</h2><Repeat2 size={16}/></div>
            <div className="stats-repeat"><strong>{number.format(repeats)}</strong><span>{s.repeats}</span><p>{s.repeatsNote}</p></div>
            <dl className="stats-facts">
              <div><dt>{s.pinnedShare}</dt><dd>{percent.format(stats.total ? stats.pinned / stats.total : 0)}</dd></div>
              <div><dt>{s.averageSize}</dt><dd>{formatBytes(stats.total ? Math.round(stats.bytes / stats.total) : 0)}</dd></div>
              <div><dt>{s.since}</dt><dd>{stats.oldest ? <time dateTime={new Date(stats.oldest).toISOString()} title={new Date(stats.oldest).toLocaleString()}>{date.format(stats.oldest)}</time> : s.notYet}</dd></div>
            </dl>
            <button className="stats-browse" onClick={onBrowse}>{s.browse}<ArrowUpRight size={14}/></button>
          </section>
        </div>
      )}

      {error && <p className="stats-inline-error" role="alert"><CircleAlert size={14}/>{s.loadError} {error}</p>}
      <footer className="stats-footer">
        <p>{s.scope}</p>
        <div>{updatedAt && <span>{s.updated} <time dateTime={new Date(updatedAt).toISOString()}>{time.format(updatedAt)}</time></span>}
          <button className="stats-refresh" onClick={() => void refresh()} disabled={refreshing} aria-label={s.refresh}>
            <RefreshCw size={13} className={refreshing ? 'spin' : ''}/>{refreshing ? s.refreshing : s.refresh}
          </button>
        </div>
      </footer>
    </div>
  );
}
