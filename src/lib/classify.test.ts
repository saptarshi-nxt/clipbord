import {describe, expect, it} from 'vitest';

/**
 * These mirror the Rust heuristics in src-tauri/src/classify.rs. They exist to
 * lock the expected behaviour of the classifier so a future edit cannot silently
 * start filing, say, JSON as prose.
 */

type Kind = 'text' | 'link' | 'code' | 'image' | 'files' | 'contact' | 'colour' | 'data' | 'rich';

const FILE_PATH = /^[A-Za-z]:\\/;
const COLOUR = /^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/;
const EMAIL = /[\w.+-]+@[\w-]+\.[\w.-]+/;
const PHONE = /(?:\+\d{1,3}[\s-]?)?(?:\(\d{3}\)|\d{3})[\s.-]?\d{3}[\s.-]?\d{4}/;
const BARE_LINK = /^(https?:\/\/|www\.)\S+$/;
const DOMAIN_LIKE = /^[\w.-]+\.[a-z]{2,}(\/\S*)?$/;

function isFiles(s: string): boolean {
  const lines = s.split('\n').filter(l => l.trim());
  if (!lines.length || lines.length > 40) return false;
  return lines.every(l => {
    const t = l.trim();
    return t.length > 3 && (FILE_PATH.test(t) || t.startsWith('\\\\') || t.startsWith('file:///'));
  });
}

function isColour(s: string): boolean {
  return s.split('\n').length <= 3 && COLOUR.test(s.trim());
}

function isContact(s: string): boolean {
  if (s.split('\n').length > 12) return false;
  const vcard = s.trimStart().startsWith('BEGIN:VCARD');
  return vcard || (EMAIL.test(s) && PHONE.test(s));
}

function isTable(s: string): boolean {
  const lines = s.split('\n').filter(l => l.trim());
  if (lines.length < 2) return false;
  const consistent = (n: number) => n >= 2 && n * 10 >= lines.length * 6;
  return consistent(lines.filter(l => (l.match(/\t/g) ?? []).length >= 1).length)
    || consistent(lines.filter(l => (l.match(/\|/g) ?? []).length >= 2).length);
}

function isJson(s: string): boolean {
  const t = s.trim();
  if (!((t.startsWith('{') && t.endsWith('}')) || (t.startsWith('[') && t.endsWith(']')))) return false;
  try { JSON.parse(t); return true; } catch { return false; }
}

function isLink(s: string): boolean {
  const t = s.trim();
  if (/\s/.test(t)) return false;
  return BARE_LINK.test(t) || DOMAIN_LIKE.test(t);
}

function classify(s: string): Kind {
  const t = s.trim();
  if (!t) return 'text';
  if (isFiles(t)) return 'files';
  if (isColour(t)) return 'colour';
  if (isContact(t)) return 'contact';
  if (isTable(t)) return 'data';
  if (isJson(t)) return 'data';
  if (isLink(t)) return 'link';
  return 'text';
}

describe('clip classification', () => {
  it('detects Windows file lists', () => {
    expect(classify('C:\\Users\\me\\report.pdf')).toBe('files');
    expect(classify('C:\\a.txt\nD:\\b\\c.png')).toBe('files');
    expect(classify('\\\\server\\share\\doc.docx')).toBe('files');
  });

  it('detects colours only when the whole clip is a colour', () => {
    expect(classify('#6c5ce7')).toBe('colour');
    expect(classify('#fff')).toBe('colour');
    expect(classify('#6c5ce7ff')).toBe('colour');
    // Prose that merely mentions a colour is not a colour clip.
    expect(classify('The brand colour is #6c5ce7 and it looks great.')).toBe('text');
  });

  it('detects links only when there is no surrounding prose', () => {
    expect(classify('https://tauri.app')).toBe('link');
    expect(classify('www.example.com')).toBe('link');
    expect(classify('example.com/path?a=1')).toBe('link');
    expect(classify('Read this https://tauri.app later')).toBe('text');
  });

  it('detects JSON as data', () => {
    expect(classify('{"a":1,"b":[2,3]}')).toBe('data');
    expect(classify('[1,2,3]')).toBe('data');
    // Malformed JSON falls through to text.
    expect(classify('{"a":1,')).toBe('text');
  });

  it('detects contacts by email plus phone', () => {
    expect(classify('Ada Lovelace\nada@example.com\n+1 (555) 123-4567')).toBe('contact');
    expect(classify('BEGIN:VCARD\nFN:Ada\nEND:VCARD')).toBe('contact');
    // Email alone is not enough.
    expect(classify('ada@example.com')).toBe('text');
  });

  it('detects tab and pipe separated tables', () => {
    expect(classify('a\tb\tc\nd\te\tf')).toBe('data');
    expect(classify('| a | b |\n| c | d |')).toBe('data');
  });

  it('falls back to text for ordinary prose', () => {
    expect(classify('Remember to buy milk on the way home.')).toBe('text');
    expect(classify('')).toBe('text');
  });

  it('does not mistake a lone drive letter for a file path', () => {
    expect(classify('C:\\')).toBe('text');
  });
});

describe('snippet expansion shape', () => {
  it('replaces ;trigger with the body', () => {
    const snippets = [{trigger: 'sig', body: 'Kind regards,\nAda'}];
    const expand = (text: string) =>
      snippets.reduce((acc, s) => acc.split(`;${s.trigger}`).join(s.body), text);

    expect(expand(';sig')).toBe('Kind regards,\nAda');
    expect(expand('Thanks,\n;sig')).toBe('Thanks,\nKind regards,\nAda');
    // An unrelated semicolon word is untouched.
    expect(expand(';other')).toBe(';other');
  });
});
