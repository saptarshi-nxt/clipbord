import {useMemo, useState} from 'react';
import {WrapText} from 'lucide-react';
import hljs from 'highlight.js/lib/core';
import javascript from 'highlight.js/lib/languages/javascript';
import typescript from 'highlight.js/lib/languages/typescript';
import rust from 'highlight.js/lib/languages/rust';
import python from 'highlight.js/lib/languages/python';
import json from 'highlight.js/lib/languages/json';
import sql from 'highlight.js/lib/languages/sql';
import bash from 'highlight.js/lib/languages/bash';
import xml from 'highlight.js/lib/languages/xml';
import css from 'highlight.js/lib/languages/css';
import cpp from 'highlight.js/lib/languages/cpp';
import csharp from 'highlight.js/lib/languages/csharp';
import java from 'highlight.js/lib/languages/java';
import go from 'highlight.js/lib/languages/go';
import yaml from 'highlight.js/lib/languages/yaml';
import markdown from 'highlight.js/lib/languages/markdown';
import {strings as s} from '../lib/strings';
import '../styles/code-preview.css';

const grammars = {javascript, typescript, rust, python, json, sql, bash, xml, css, cpp, csharp, java, go, yaml, markdown};
for (const [name, grammar] of Object.entries(grammars)) hljs.registerLanguage(name, grammar);
const languages = Object.keys(grammars);
const labels: Record<string, string> = {
  javascript: 'JavaScript', typescript: 'TypeScript', rust: 'Rust', python: 'Python',
  json: 'JSON', sql: 'SQL', bash: 'Shell', xml: 'HTML / XML', css: 'CSS',
  cpp: 'C / C++', csharp: 'C#', java: 'Java', go: 'Go', yaml: 'YAML', markdown: 'Markdown',
};

export default function CodePreview({text}: {text: string}) {
  const [language, setLanguage] = useState('auto');
  const [wrap, setWrap] = useState(false);
  const large = text.length > 100_000;
  const highlighted = useMemo(() => {
    if (large || language === 'plaintext') return null;
    try {
      // Detect on a bounded sample; highlight only once for each selected clip/language.
      const detected = language === 'auto' ? hljs.highlightAuto(text.slice(0, 8000), languages).language : language;
      return detected ? {language: detected, html: hljs.highlight(text, {language: detected, ignoreIllegals: true}).value} : null;
    } catch { return null; }
  }, [text, language, large]);
  const lines = text ? text.split('\n').length : 0;

  return <div className="code-preview">
    <div className="code-preview-toolbar">
      <select aria-label={s.codeLanguage} value={language} onChange={e => setLanguage(e.target.value)} disabled={large}>
        <option value="auto">{highlighted ? `${s.codeAuto} · ${labels[highlighted.language]}` : s.codeAuto}</option>
        <option value="plaintext">{s.codePlain}</option>
        {languages.map(name => <option key={name} value={name}>{labels[name]}</option>)}
      </select>
      <span>{lines.toLocaleString()} {s.codeLines}</span>
      <button aria-label={s.codeWrap} title={s.codeWrap} aria-pressed={wrap} onClick={() => setWrap(!wrap)}><WrapText size={15}/></button>
    </div>
    <pre className={wrap ? 'code-preview-source code-preview-wrap' : 'code-preview-source'} aria-label={s.codePreview}>
      {highlighted
        // Highlight.js escapes the source before producing its own token spans.
        // Never put raw clipboard HTML into this rendering path.
        ? <code className="hljs" dangerouslySetInnerHTML={{__html: highlighted.html}}/>
        : <code>{text}</code>}
    </pre>
    {large && <p className="code-preview-note">{s.codeLarge}</p>}
  </div>;
}
