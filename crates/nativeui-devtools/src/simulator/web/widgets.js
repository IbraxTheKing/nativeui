// Dessin des contrôles : ce qu'UIKit montre pour chaque type de widget. Les
// cadres viennent de l'application ; ici, seulement l'intérieur.
'use strict';

const S = {
  widgets: new Map(), screen: { safe: [0, 0, 0, 0], textScale: 1 }, chrome: new Map(), shown: [], releve: null,
  dirty: new Set(), send: () => {}, fr: true,
};
const L = (fr, en) => S.fr ? fr : en;

function $(tag, cls, parent, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  if (parent) parent.append(e);
  return e;
}
function button(cls, parent, label, f) {
  const b = $('button', cls, parent);
  b.type = 'button';
  if (label) b.setAttribute('aria-label', label);
  if (f) b.onclick = f;
  return b;
}
const px = v => v + 'px';
function css(argb) {
  const n = argb >>> 0;
  return `rgba(${n >> 16 & 255},${n >> 8 & 255},${n & 255},${(n >>> 24) / 255})`;
}
function tone(t) {
  return { Accent: 'var(--accent)', Success: 'var(--systemGreenColor)', Warning: 'var(--systemOrangeColor)', Error: 'var(--systemRedColor)', Dim: 'var(--secondaryLabelColor)' }[t] || 'var(--labelColor)';
}

// ── Textes ──────────────────────────────────────────────────────────────
// Chaque ligne a la largeur qu'elle aurait sur l'iPhone : l'écart entre la
// police d'iOS (relevée) et celle du navigateur se répartit entre les lettres.

const UI = '-apple-system, "Inter NUI", sans-serif';
const MONO = 'ui-monospace, "SF Mono", Menlo, "Cascadia Mono", Consolas, "DejaVu Sans Mono", monospace';
const FACES = {
  Body: ['label', 400], LargeTitle: ['label-large', 700], Title: ['label-title', 700], Heading: ['label-heading', 600], Strong: ['label-strong', 700],
  Caption: ['label-caption', 400], Numeric: ['label-numeric', 600], Display: ['label-numeric', 600, 40], Monospace: ['label-mono', 400],
};
const tables = {};
function table(name) {
  if (!tables[name]) {
    const codes = [];
    for (let c = 0x20; c < 0x7f; c++) codes.push(String.fromCharCode(c));
    for (let c = 0xa0; c < 0x180; c++) codes.push(String.fromCharCode(c));
    codes.push(...'–—‘’“”•…€−→');
    const r = S.releve['police-' + name];
    tables[name] = { size: r.size, line: r.line, adv: new Map(codes.map((c, i) => [c, r.advances[i]])) };
  }
  return tables[name];
}
function font(style, size, fixed) {
  const [name, weight, own] = FACES[style] || FACES.Body;
  const t = table(name);
  const s = (size || own || t.size) * (fixed ? 1 : S.screen.textScale);
  return { t, weight, size: s, line: t.line * s / t.size, family: style === 'Monospace' ? MONO : UI, tnum: style === 'Numeric' };
}
const ruler = document.createElement('canvas').getContext('2d');
const widths = new Map();
function spacing(text, f, italic) {
  const n = [...text].length;
  if (n < 2) return 0;
  let wanted = 0;
  for (const c of text) {
    const a = f.t.adv.get(c);
    if (a == null) return 0;
    wanted += a;
  }
  wanted = wanted / 100 * f.size / f.t.size;
  const spec = `${italic ? 'italic ' : ''}${f.weight} ${f.size}px ${f.family}`, key = spec + text;
  let real = widths.get(key);
  if (real == null) {
    ruler.font = spec;
    real = ruler.measureText(text).width;
    if (widths.size > 5000) widths.clear();
    widths.set(key, real);
  }
  return Math.max(-.12 * f.size, Math.min(.12 * f.size, (wanted - real) / n));
}
function styleText(e, f) {
  e.style.fontFamily = f.family;
  e.style.fontSize = px(f.size);
  e.style.fontWeight = f.weight;
  e.style.lineHeight = px(f.line);
  if (f.tnum) e.style.fontVariantNumeric = 'tabular-nums';
}
/// Une ligne de texte.
function text(value, f, parent, cls) {
  const e = $('span', 't ' + (cls || ''), parent, value);
  styleText(e, f);
  e.style.letterSpacing = px(spacing(value, f));
  return e;
}

// ── Symboles ────────────────────────────────────────────────────────────

const SHAPES = {
  left: 'M15 4 7 12l8 8', right: 'm9 4 8 8-8 8', up: 'm4 15 8-8 8 8', down: 'm4 9 8 8 8-8', close: 'M5 5l14 14M19 5 5 19', check: 'm4 13 5 5L20 6',
  search: 'M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13ZM15.5 15.5 21 21', more: 'M5 12h.01M12 12h.01M19 12h.01', side: 'M4 5h16v14H4zM9.5 5v14',
  updown: 'm7 9 5-5 5 5M7 15l5 5 5-5', plus: 'M12 5v14M5 12h14', minus: 'M5 12h14', circle: 'M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19Z',
  share: 'M12 15V3M8 6.5 12 3l4 3.5M7 10H5v11h14V10h-2', shift: 'M12 4 4 12h4v7h8v-7h4z', back: 'M8 5h13v14H8l-6-7zM11 9l6 6M17 9l-6 6',
};
const DISCS = { ok: ['M6.5 12.5l3.5 3.5 7.5-8', 1], info: ['M12 11v6M12 7h.01', 1], warn: ['M12 9v5M12 17h.01', 0], error: ['M8.5 8.5l7 7M15.5 8.5l-7 7', 1] };
function symbol(name, size, weight) {
  const d = DISCS[name];
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('viewBox', '0 0 24 24');
  s.setAttribute('width', size);
  s.setAttribute('height', size);
  s.setAttribute('aria-hidden', 'true');
  s.innerHTML = d
    ? `<path fill="currentColor" d="${d[1] ? 'M12 1.5a10.5 10.5 0 1 0 0 21 10.5 10.5 0 0 0 0-21Z' : 'M12 2 23 21.5H1Z'}"/><path fill="none" stroke="#fff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" d="${d[0]}"/>`
    : `<path fill="none" stroke="currentColor" stroke-width="${name === 'more' ? 3.4 : weight || 2.1}" stroke-linecap="round" stroke-linejoin="round" d="${SHAPES[name]}"/>`;
  return s;
}
const paths = new Map();
/// Icône de NativeUI. iOS montre un SF Symbol, qu'Apple ne permet pas
/// d'utiliser ailleurs : la page montre le dessin embarqué dans NativeUI.
function icon(name, size) {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('viewBox', '0 0 256 256');
  s.setAttribute('width', size);
  s.setAttribute('height', size);
  s.setAttribute('aria-hidden', 'true');
  const p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  p.setAttribute('fill', 'currentColor');
  s.append(p);
  if (!paths.has(name)) paths.set(name, fetch('icone/' + name).then(r => r.ok ? r.text() : ''));
  paths.get(name).then(d => p.setAttribute('d', d));
  return s;
}

// ── Contrôles ───────────────────────────────────────────────────────────

const isOff = w => { for (; w; w = S.widgets.get(w.parent)) if (w.props.Enabled === false) return true; return false; };
const emit = (name, w, ...args) => S.send([name, w.id, ...args]);
const holds = { Label: 1, Badge: 1, RichText: 1, Button: 1, CheckBox: 1, Icon: 1 };

const RENDER = {
  Label(w, p) {
    const f = font(p.TextStyle || 'Body'), x = w.extra;
    const align = { Center: 'center', End: 'right' }[p.HAlign] || '';
    const lines = x && x.lines ? x.lines.map(l => l.map(r => r[1]).join('')) : [(p.Text || '').split('\n')[0]];
    w.el.replaceChildren();
    for (const l of lines) text(l || ' ', f, w.el).style.textAlign = align;
    w.el.style.color = p.Foreground != null ? css(p.Foreground) : tone(p.Tone);
  },
  RichText(w, p) {
    w.el.replaceChildren();
    const spans = p.Spans || [], base = font(p.TextStyle || 'Body');
    const lines = w.extra && w.extra.lines || [];
    w.el.style.color = p.Foreground != null ? css(p.Foreground) : tone(p.Tone);
    w.el.style.userSelect = p.Selectable === false ? '' : 'text';
    lines.forEach((l, i) => {
      const row = $('div', 't', w.el);
      row.style.lineHeight = px(w.extra.heights[i]);
      row.style.overflow = 'visible';
      if (!l.length) row.textContent = ' ';
      for (const [at, t] of l) {
        const s = spans[at] || {}, link = s.link && /^(https?|mailto|tel):/i.test(s.link);
        const e = $(link ? 'a' : s.code ? 'code' : 'span', link ? 'link' : '', row, t);
        const f = s.code ? font('Monospace', base.size * .95 / S.screen.textScale) : s.bold ? font('Strong', base.size / S.screen.textScale) : base;
        styleText(e, f);
        e.style.lineHeight = 'inherit';
        e.style.letterSpacing = px(spacing(t, f, s.italic));
        if (s.italic) e.style.fontStyle = 'italic';
        if (s.strike) e.style.textDecoration = 'line-through';
        if (link) { e.href = s.link; e.target = '_blank'; e.rel = 'noreferrer'; }
      }
    });
  },
  Badge(w, p) {
    const f = font('Caption');
    w.el.replaceChildren();
    const t = text(p.Text || '', f, w.el);
    t.style.textAlign = 'center';
    t.style.lineHeight = px(w.h || 22);
    w.el.style.borderRadius = '99px';
    w.el.style.color = p.Foreground != null ? css(p.Foreground) : tone(p.Tone);
    w.el.style.background = p.Background != null ? css(p.Background) : `color-mix(in srgb, ${tone(p.Tone || 'Dim')} 16%, transparent)`;
  },
  Button(w, p) {
    const b = w.inner || (w.inner = button('button', w.el, '', () => p.ButtonMenu ? openMenu(w.el, w.props.ButtonMenu, id => emit('ActionTriggered', w, id)) : emit('Clicked', w)));
    p = w.props;
    b.onclick = () => w.props.ButtonMenu ? openMenu(w.el, w.props.ButtonMenu, id => emit('ActionTriggered', w, id)) : emit('Clicked', w);
    let style = p.ButtonStyle || 'Standard';
    if (p.Checked && style !== 'Accent') style = 'Tonal';
    const plain = style === 'Flat' || style === 'Link', bare = !p.Text;
    b.replaceChildren();
    if (p.Icon) b.append(icon(p.Icon, p.IconSize || 17));
    if (!bare) text(p.Text, font(p.TextStyle || (plain ? 'Body' : 'Strong')), b);
    b.setAttribute('aria-label', p.AccessibleName || p.Text || p.Tooltip || p.Icon || '');
    if (p.Checked != null) b.setAttribute('aria-pressed', !!p.Checked);
    b.disabled = isOff(w);
    b.style.padding = p.Compact ? '0 10px' : bare ? '0' : '0 16px';
    b.style.justifyContent = style === 'Flat' && !bare ? 'flex-start' : '';
    b.style.borderRadius = p.CornerRadius != null ? px(p.CornerRadius) : '99px';
    b.classList.toggle('glass', style === 'Glass');
    let bg = '', fg = 'var(--labelColor)';
    if (style === 'Accent') { bg = 'var(--accent)'; fg = 'var(--on-accent)'; }
    else if (style === 'Destructive') { bg = 'var(--systemRedColor)'; fg = '#fff'; }
    else if (style === 'Tonal') { bg = 'color-mix(in srgb, var(--accent) 18%, transparent)'; fg = 'var(--accent)'; }
    else if (style === 'Link') fg = 'var(--accent)';
    else if (style === 'Standard') bg = 'var(--secondarySystemFillColor)';
    if (p.Foreground != null) fg = css(p.Foreground); else if (p.Tone && p.Tone !== 'Neutral') fg = tone(p.Tone);
    const own = p.Background ?? p.Tint;
    if (own != null) bg = css(own);
    if (b.disabled) { fg = 'var(--tertiaryLabelColor)'; if (bg) bg = 'var(--tertiarySystemFillColor)'; }
    b.style.background = bg;
    b.style.color = fg;
  },
  CheckBox(w, p) {
    const b = w.inner || (w.inner = button('check', w.el));
    b.onclick = () => change(w, 'Checked', !w.props.Checked, 'Toggled');
    b.setAttribute('role', 'checkbox');
    b.setAttribute('aria-checked', !!p.Checked);
    b.disabled = isOff(w);
    b.replaceChildren();
    const i = $('span', 'icon', b);
    i.style.color = p.Checked ? 'var(--accent)' : 'var(--secondaryLabelColor)';
    i.append(symbol(p.Checked ? 'ok' : 'circle', 20 * S.screen.textScale, 1.8));
    text(p.Text || '', font('Body'), b);
    if (!p.Text && p.AccessibleName) b.setAttribute('aria-label', p.AccessibleName);
  },
  Switch(w, p) {
    const b = w.inner || (w.inner = button('switch', w.el));
    if (!b.firstChild) $('i', '', b);
    b.onclick = () => change(w, 'Checked', !w.props.Checked, 'Toggled');
    b.setAttribute('role', 'switch');
    b.setAttribute('aria-checked', !!p.Checked);
    name(b, w);
    b.disabled = isOff(w);
    w.el.classList.toggle('off', b.disabled);
  },
  Slider(w, p) {
    let e = w.inner;
    if (!e) {
      e = w.inner = $('div', 'slider', w.el);
      $('i', '', $('div', 'rail', e));
      $('div', 'knob', e);
      e.tabIndex = 0;
      e.setAttribute('role', 'slider');
      const put = v => {
        const [min, max, step] = w.props.Range || [0, 1, 0];
        if (step > 0) v = min + Math.round((v - min) / step) * step;
        v = Math.max(min, Math.min(max, v));
        if (v !== w.props.Value) change(w, 'Value', v, 'ValueChanged');
      };
      const drag = ev => {
        const r = e.getBoundingClientRect(), k = r.width / e.offsetWidth, half = 19 * k;
        let part = (ev.clientX - r.left - half) / (r.width - 2 * half);
        if (S.screen.rtl) part = 1 - part;
        const [min, max] = w.props.Range || [0, 1, 0];
        put(min + Math.max(0, Math.min(1, part)) * (max - min));
      };
      e.onpointerdown = ev => { if (isOff(w)) return; ev.stopPropagation(); e.setPointerCapture(ev.pointerId); drag(ev); };
      e.onpointermove = ev => { if (e.hasPointerCapture(ev.pointerId)) drag(ev); };
      e.onkeydown = ev => {
        const by = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[ev.key];
        if (!by || isOff(w)) return;
        const [min, max, step] = w.props.Range || [0, 1, 0];
        ev.preventDefault();
        put((w.props.Value ?? min) + by * (step || (max - min) / 10));
      };
    }
    const [min, max] = p.Range || [0, 1, 0], v = p.Value ?? min;
    const part = max > min ? Math.max(0, Math.min(1, (v - min) / (max - min))) : 0;
    e.querySelector('.rail i').style.width = part * 100 + '%';
    const k = e.querySelector('.knob');
    k.style[S.screen.rtl ? 'right' : 'left'] = `calc(${part} * (100% - 38px))`;
    e.setAttribute('aria-valuemin', min);
    e.setAttribute('aria-valuemax', max);
    e.setAttribute('aria-valuenow', v);
    name(e, w);
    w.el.classList.toggle('off', isOff(w));
  },
  ProgressBar(w, p) {
    const e = w.inner || (w.inner = $('div', 'progress', w.el));
    if (!e.firstChild) $('i', '', e);
    const [min, max] = p.Range || [0, 1, 0];
    e.setAttribute('role', 'progressbar');
    e.setAttribute('aria-valuenow', p.Value ?? min);
    e.firstChild.style.width = (max > min ? Math.max(0, Math.min(1, ((p.Value ?? min) - min) / (max - min))) : 0) * 100 + '%';
    e.firstChild.style.background = tone(p.Tone || 'Accent');
    name(e, w);
  },
  LineEdit: field, PasswordField: field, SearchField: field,
  TextEdit(w, p) {
    let e = w.inner;
    if (!e) {
      e = w.inner = $('textarea', '', w.el);
      e.style.padding = '10px 13px';
      e.oninput = () => { w.props.Text = e.value; emit('TextChanged', w, e.value); };
    }
    const f = font(p.TextStyle || 'Body');
    styleText(e, f);
    if (e.value !== (p.Text || '')) e.value = p.Text || '';
    e.readOnly = isOff(w);
    e.style.color = p.Foreground != null ? css(p.Foreground) : tone(p.Tone);
    e.style.background = p.Framed === false ? 'transparent' : 'var(--tertiarySystemFillColor)';
    e.style.borderRadius = p.Framed === false ? '0' : '10px';
    name(e, w);
  },
  NumberField(w, p) {
    let e = w.inner;
    const range = () => w.props.Range || [0, 100, 1];
    if (!e) {
      e = w.inner = $('div', 'info', w.el);
      e.style.padding = '2px 0';
      const box = $('div', 'field', e), i = $('input', '', box);
      i.style.textAlign = 'center';
      i.inputMode = 'decimal';
      const put = v => {
        const [min, max] = range();
        v = Math.max(min, Math.min(Math.max(min, max), v));
        if (v !== (w.props.Value ?? 0)) change(w, 'Value', v, 'ValueChanged');
        else render(w);
      };
      i.onblur = () => { const v = parseFloat(i.value.trim().replace(',', '.')); isNaN(v) ? render(w) : put(v); };
      i.onkeydown = ev => { if (ev.key === 'Enter') i.blur(); };
      const s = $('div', 'stepper', e);
      for (const [by, n] of [[-1, 'minus'], [1, 'plus']])
        button('', s, by < 0 ? L('Diminuer', 'Decrement') : L('Augmenter', 'Increment'), () => put(+((w.props.Value ?? 0) + by * (range()[2] || 1)).toFixed(6))).append(symbol(n, 18));
    }
    const i = e.querySelector('input');
    styleText(i, font('Body'));
    if (document.activeElement !== i) i.value = (p.Value ?? 0).toFixed(p.Digits || 0);
    const off = isOff(w);
    i.disabled = off;
    const [min, max] = range(), v = p.Value ?? 0, [less, more] = e.querySelectorAll('button');
    less.disabled = off || v <= min;
    more.disabled = off || v >= max;
    less.style.opacity = less.disabled ? .35 : '';
    more.style.opacity = more.disabled ? .35 : '';
    name(i, w);
  },
  ComboBox(w, p) {
    const b = w.inner || (w.inner = button('button', w.el));
    const items = p.Items || [];
    b.onclick = () => openMenu(w.el, { entries: items.map((t, i) => ({ id: i, title: t, enabled: true, checked: i === w.props.SelectedIndex || null })) },
      i => { if (i !== w.props.SelectedIndex) change(w, 'SelectedIndex', i, 'SelectionChanged'); });
    b.replaceChildren();
    text(items[p.SelectedIndex] || '', font('Body'), b);
    b.append(symbol('updown', 13));
    b.style.cssText = 'border-radius:99px;background:var(--secondarySystemFillColor);color:var(--accent);gap:4px;padding:0 10px';
    b.setAttribute('aria-haspopup', 'menu');
    b.disabled = isOff(w);
    if (p.AccessibleName) b.setAttribute('aria-label', `${p.AccessibleName}, ${items[p.SelectedIndex] || ''}`);
    w.el.classList.toggle('off', b.disabled);
  },
  Segmented(w, p) {
    const e = w.inner || (w.inner = $('div', 'segments', w.el));
    e.setAttribute('role', 'radiogroup');
    name(e, w);
    e.replaceChildren();
    (p.Items || []).forEach((t, i) => {
      const b = button('', e, '', () => { if (i !== w.props.SelectedIndex) change(w, 'SelectedIndex', i, 'SelectionChanged'); });
      b.setAttribute('role', 'radio');
      b.setAttribute('aria-checked', i === p.SelectedIndex);
      b.disabled = isOff(w);
      const f = font('Heading', 13, true);
      if (i !== p.SelectedIndex) f.weight = 500;
      text(t, f, b).style.maxWidth = '100%';
    });
    w.el.classList.toggle('off', isOff(w));
  },
  DatePicker(w, p) {
    const b = w.inner || (w.inner = button('pill', w.el));
    const now = new Date(), [y, m, d] = p.Date || [now.getFullYear(), now.getMonth() + 1, now.getDate()];
    const at = new Date(y, m - 1, d);
    b.replaceChildren();
    text(at.toLocaleDateString(S.fr ? 'fr-FR' : 'en-US', { day: 'numeric', month: 'short', year: 'numeric' }), font('Body'), b);
    b.onclick = () => openCalendar(w, at);
    b.disabled = isOff(w);
    w.el.classList.toggle('off', b.disabled);
    if (p.AccessibleName) b.setAttribute('aria-label', p.AccessibleName);
  },
  Spinner(w, p) {
    w.el.replaceChildren();
    if (p.Checked === false) return;
    const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    s.setAttribute('viewBox', '0 0 20 20');
    s.setAttribute('class', 'spin');
    s.innerHTML = [...Array(8)].map((_, i) => `<path stroke="currentColor" stroke-width="2.2" stroke-linecap="round" opacity="${(.25 + i * .1).toFixed(2)}" d="M10 2.2v3.6" transform="rotate(${i * 45} 10 10)"/>`).join('');
    w.el.append(s);
  },
  Icon(w, p) {
    w.el.replaceChildren();
    w.el.classList.add('icon');
    if (p.Icon) w.el.append(icon(p.Icon, p.IconSize || 20));
    w.el.style.color = p.Foreground != null ? css(p.Foreground) : tone(p.Tone);
  },
  Image(w, p) {
    const d = p.ImageData;
    const c = w.inner || (w.inner = $('canvas', '', w.el));
    c.style.cssText = `width:100%;height:100%;display:block;object-fit:${w.classes.has('cover') ? 'cover' : 'contain'}`;
    w.el.style.overflow = w.classes.has('cover') || p.CornerRadius != null ? 'hidden' : '';
    if (p.AccessibleName) { c.setAttribute('role', 'img'); c.setAttribute('aria-label', p.AccessibleName); }
    if (!d) { c.width = c.height = 1; w.version = null; return; }
    if (w.version === d[0]) return;
    w.version = d[0];
    fetch(`bloc/i${w.id}/${d[0]}`).then(r => r.arrayBuffer()).then(b => {
      if (w.version !== d[0] || b.byteLength < d[1] * d[2] * 4 || !d[1] || !d[2]) return;
      c.width = d[1];
      c.height = d[2];
      c.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(b, 0, d[1] * d[2] * 4), d[1], d[2]), 0, 0);
    });
  },
  ItemList: rows, Tree: rows,
  Separator(w) { w.el.style.background = 'var(--separatorColor)'; },
  Card(w, p) {
    const s = w.el.style, r = px(p.CornerRadius ?? 16);
    const group = [...w.classes].find(c => c.startsWith('group-'));
    s.borderRadius = { 'group-first': `${r} ${r} 0 0`, 'group-middle': '0', 'group-last': `0 0 ${r} ${r}` }[group] || r;
    const own = p.Background ?? p.Tint, m = p.Material && p.Material !== 'Solid';
    w.el.classList.toggle('glass', !!m);
    const base = S.grouped ? 'var(--secondarySystemGroupedBackgroundColor)' : 'var(--secondarySystemBackgroundColor)';
    s.background = own != null ? css(own) : m ? '' : base;
  },
  TabView(w, p) {
    const e = w.inner || (w.inner = $('div', 'strip', w.el));
    e.setAttribute('role', 'tablist');
    e.replaceChildren();
    (p.Tabs || []).forEach((t, i) => {
      const on = i === (p.CurrentPage || 0);
      const b = button('', e, '', () => { if (i !== (w.props.CurrentPage || 0)) change(w, 'CurrentPage', i, 'SelectionChanged'); });
      b.setAttribute('role', 'tab');
      b.setAttribute('aria-selected', on);
      const ic = t.icon || t[2];
      if (ic) b.append(icon(ic, 14));
      text((t.modified ? '• ' : '') + t.title, font('Body'), b);
      if (t.closable) button('', e, `${L('Fermer', 'Close')} ${t.title}`, () => emit('TabCloseRequested', w, i)).append(symbol('close', 11));
    });
  },
  Expander(w, p) {
    const b = w.inner || (w.inner = button('head press', w.el));
    b.onclick = () => change(w, 'Expanded', !w.props.Expanded, 'Toggled');
    b.style.height = px(w.extra && w.extra.header || 48);
    b.setAttribute('aria-expanded', !!p.Expanded);
    b.disabled = isOff(w);
    b.replaceChildren();
    const t = $('span', 'texts', b);
    text(p.Title || '', font('Body'), t);
    if (p.Subtitle) text(p.Subtitle, font('Caption'), t).style.color = 'var(--secondaryLabelColor)';
    b.append(symbol(p.Expanded ? 'up' : 'down', 17));
    w.el.style.cssText += ';border-radius:12px;overflow:hidden;background:var(--secondarySystemBackgroundColor)';
  },
  InfoBar(w, p) {
    const e = w.inner || (w.inner = $('div', 'info', w.el));
    const t = !p.Tone || p.Tone === 'Neutral' ? 'Accent' : p.Tone;
    e.replaceChildren();
    const i = $('span', 'icon', e);
    i.style.color = tone(t);
    i.append(symbol({ Success: 'ok', Warning: 'warn', Error: 'error' }[t] || 'info', 20));
    const box = $('div', 'texts', e);
    const block = (s, style) => { const d = $('div', '', box, s), f = font(style); styleText(d, f); d.style.letterSpacing = px(spacing(s, f)); d.style.overflowWrap = 'anywhere'; };
    if (p.Title) block(p.Title, 'Strong');
    if (p.Text || p.Subtitle) block(p.Text || p.Subtitle, 'Body');
    if (p.InfoAction) { const b = button('press', e, '', () => emit('DialogResponse', w, p.InfoAction[0])); b.style.color = 'var(--accent)'; text(p.InfoAction[1], font('Body'), b); }
    if (p.Closable) { const b = button('press', e, L('Fermer', 'Close'), () => emit('CloseRequested', w)); b.style.color = 'var(--accent)'; b.append(symbol('close', 18)); }
    w.el.style.cssText += `;border-radius:12px;background:color-mix(in srgb, ${tone(t)} 14%, transparent)`;
  },
  Splitter(w) {
    const at = w.extra && w.extra.handle;
    let h = w.inner;
    if (!h) {
      h = w.inner = $('div', 'handle', w.el);
      $('i', '', h);
      h.onpointerdown = e => { e.stopPropagation(); h.setPointerCapture(e.pointerId); };
      h.onpointermove = e => {
        if (!h.hasPointerCapture(e.pointerId)) return;
        const r = w.el.getBoundingClientRect(), k = r.width / w.w, main = w.horizontal ? w.w : w.h;
        let p = (w.horizontal ? e.clientX - r.left : e.clientY - r.top) / k;
        if (w.horizontal && S.screen.rtl) p = main - p;
        const first = p - 8;
        emit('SplitMoved', w, Math.max(0, Math.min(main - 16, w.props.SplitKeep === 'End' ? main - 16 - first : first)));
      };
    }
    h.hidden = at == null;
    if (at == null) return;
    h.style.cssText = w.horizontal ? `left:${at - 8}px;top:0;width:16px;height:100%;cursor:col-resize` : `top:${at - 8}px;left:0;height:16px;width:100%;cursor:row-resize`;
    h.firstChild.style.cssText = w.horizontal ? 'left:8px;width:.5px;height:100%' : 'top:8px;height:.5px;width:100%';
  },
  Canvas: (w) => canvas(w),
  Native(w) {
    if (!w.inner) w.inner = $('div', 'native', w.el, L('Vue UIKit de l\'application : visible sur un iPhone ou le simulateur d\'Apple.', 'UIKit view of the app: visible on an iPhone or Apple\'s simulator.'));
  },
};

/// Nom lu par les aides techniques : celui donné, sinon l'étiquette liée.
function name(e, w) {
  const l = S.widgets.get(w.props.AccessibleLabelledBy);
  const n = w.props.AccessibleName || l && l.props.Text || w.props.Placeholder || '';
  if (n) e.setAttribute('aria-label', n);
}

/// Valeur changée du doigt : la page la montre tout de suite.
function change(w, prop, value, event) {
  w.props[prop] = value;
  render(w);
  emit(event, w, value);
}

function field(w, p) {
  let e = w.inner;
  if (!e) {
    e = w.inner = $('div', 'field', w.el);
    if (w.kind === 'SearchField') { const i = $('span', 'icon', e); i.style.cssText = 'width:36px;color:var(--secondaryLabelColor)'; i.append(symbol('search', 17)); }
    else e.style.paddingLeft = '12px';
    const i = $('input', '', e);
    i.type = w.kind === 'PasswordField' ? 'password' : 'text';
    i.autocomplete = 'off';
    i.spellcheck = false;
    i.oninput = () => { w.props.Text = i.value; clear.hidden = !i.value; emit('TextChanged', w, i.value); };
    // Entrée ferme le clavier, sauf si l'application donne le focus ailleurs.
    i.onkeydown = ev => { if (ev.key === 'Enter' && !ev.isComposing) { emit('Activated', w); i.blur(); } };
    const clear = button('clear', e, L('Effacer', 'Clear'), () => { i.value = ''; i.oninput(); i.focus(); });
    clear.tabIndex = -1;
    clear.append(symbol('error', 17));
    clear.onpointerdown = ev => ev.preventDefault();
  }
  const i = e.querySelector('input');
  styleText(i, font('Body'));
  if (i.value !== (p.Text || '')) i.value = p.Text || '';
  i.placeholder = p.Placeholder || '';
  i.disabled = isOff(w);
  e.querySelector('.clear').hidden = !i.value;
  const [input] = p.Keyboard || ['Text'];
  i.inputMode = { Number: 'numeric', Decimal: 'decimal', Phone: 'tel', Email: 'email', Url: 'url' }[input] || 'text';
  name(i, w);
  w.el.classList.toggle('off', i.disabled);
}

// ── Listes ──────────────────────────────────────────────────────────────

function lines(w) {
  const p = w.props;
  if (w.kind !== 'Tree') return (p.ListItems || []).map((r, i) => ({ title: r[0], sub: r[1], icon: r[2], indent: r[3], tint: null, on: p.SelectedIndex === i }));
  const below = new Map(), out = [];
  for (const t of p.TreeItems || []) below.set(t.parent, [...below.get(t.parent) || [], t]);
  const walk = (parent, level) => {
    for (const t of below.get(parent) || []) {
      out.push({ title: t.title, sub: t.subtitle, icon: t.icon, indent: level, badge: t.badge, open: below.has(t.id) ? !!t.expanded : null, item: t, on: p.SelectedItem === t.id });
      if (t.expanded) walk(t.id, level + 1);
    }
  };
  walk(null, 0);
  return out;
}

function row(r, height, compact) {
  const e = $('div', 'row-item');
  e.style.height = px(height);
  e.style.paddingLeft = px(16 + 20 * (r.indent || 0));
  if (r.icon) {
    const i = $('span', 'icon', e);
    i.style.color = r.tint != null ? css(r.tint) : 'var(--secondaryLabelColor)';
    i.append(icon(r.icon, compact ? 15 : 20));
  }
  const t = $('span', 'texts', e);
  text(r.title, font('Body'), t);
  if (r.sub) text(r.sub, font('Body', 15), t, 'sub');
  if (r.badge) text(r.badge[0], font('Caption'), e).style.color = tone(r.badge[1] === 'Neutral' ? 'Dim' : r.badge[1]);
  return e;
}

function rows(w, p) {
  let e = w.inner;
  if (!e) {
    e = w.inner = $('div', 'scroll fill', w.el);
    w.flow = $('div', 'flow', e);
    w.flow.setAttribute('role', w.kind === 'Tree' ? 'tree' : 'listbox');
    e.onscroll = () => fill(w);
  }
  w.lines = lines(w);
  w.rowHeight = w.extra && w.extra.row || 48;
  w.flow.style.height = px(w.lines.length * w.rowHeight);
  name(w.flow, w);
  w.el.style.opacity = isOff(w) ? .5 : '';
  w.range = null;
  fill(w);
}

/// Ne crée que les lignes proches de l'écran, comme `UITableView`.
function fill(w) {
  const all = w.lines, h = w.rowHeight;
  let from = 0, to = all.length;
  if (to > 120) {
    const seen = document.getElementById('screen').getBoundingClientRect(), r = w.flow.getBoundingClientRect();
    const k = S.k || 1;
    from = Math.max(0, Math.floor((seen.top - r.top) / k / h) - 12);
    to = Math.min(to, Math.ceil((seen.bottom - r.top) / k / h) + 12);
  }
  if (w.range && w.range[0] <= from + 6 && w.range[1] >= Math.min(all.length, to - 6)) return;
  w.range = [from, to];
  w.flow.replaceChildren(...all.slice(from, to).map((r, n) => {
    const i = from + n, e = row(r, h, w.props.Compact);
    e.style.top = px(i * h);
    e.dataset.row = i;
    e.setAttribute('role', w.kind === 'Tree' ? 'treeitem' : 'option');
    e.setAttribute('aria-selected', r.on);
    e.setAttribute('aria-posinset', i + 1);
    e.setAttribute('aria-setsize', all.length);
    e.tabIndex = 0;
    e.onclick = () => {
      if (isOff(w)) return;
      if (w.kind !== 'Tree') return change(w, 'SelectedIndex', i, 'SelectionChanged');
      if (r.on) return emit('TreeActivated', w, r.item.id);
      change(w, 'SelectedItem', r.item.id, 'TreeSelected');
    };
    e.onkeydown = ev => { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); e.onclick(); } };
    if (r.open != null) {
      e.setAttribute('aria-expanded', r.open);
      const b = button('icon', e, r.open ? L('Replier', 'Collapse') : L('Déplier', 'Expand'), ev => {
        ev.stopPropagation();
        r.item.expanded = !r.open;
        render(w);
        emit('TreeExpanded', w, r.item.id, !r.open);
      });
      b.style.cssText = 'width:44px;height:44px;color:var(--accent)';
      b.append(symbol(r.open ? 'down' : 'right', 14));
    }
    return e;
  }));
}

// ── Canvas ──────────────────────────────────────────────────────────────

/// Relit le format de `protocol::draw_ops`, gros-boutiste.
function draw(c, buffer, mono) {
  const v = new DataView(buffer), dec = new TextDecoder();
  let at = 0, clips = 0;
  const u8 = () => v.getUint8(at++), i32 = () => (at += 4, v.getInt32(at - 4)), f = () => (at += 4, v.getFloat32(at - 4));
  const str = () => { const n = i32(); at += n; return dec.decode(new Uint8Array(buffer, at - n, n)); };
  const path = () => {
    const p = new Path2D();
    for (let n = i32(); n > 0; n--) {
      const k = u8();
      if (k === 0) p.moveTo(f(), f()); else if (k === 1) p.lineTo(f(), f());
      else if (k === 2) p.bezierCurveTo(f(), f(), f(), f(), f(), f()); else p.closePath();
    }
    return p;
  };
  const paint = () => {
    if (u8() === 0) return css(i32());
    const g = c.createLinearGradient(f(), f(), f(), f());
    for (let n = i32(); n > 0; n--) { const o = Math.max(0, Math.min(1, f())); g.addColorStop(o, css(i32())); }
    return g;
  };
  const write = (t, x, y, fnt, size) => {
    c.font = `${fnt.italic ? 'italic ' : ''}${fnt.weight} ${size}px ${fnt.family}`;
    if ('letterSpacing' in c) c.letterSpacing = px(spacing(t, { ...fnt, size }, fnt.italic));
    c.fillText(t, x, y);
  };
  while (at < v.byteLength) {
    const op = u8();
    if (op === 1) {
      const r = [f(), f(), f(), f()];
      c.fillStyle = css(i32());
      c.fillRect(...r);
    } else if (op === 2) {
      const x = f(), y = f();
      c.fillStyle = css(i32());
      const b = u8(), t = str();
      c.textAlign = 'left';
      c.textBaseline = 'alphabetic';
      write(t, x, y + mono.ascent, { ...mono, weight: b & 1 ? 700 : mono.weight, italic: b & 2 }, mono.size);
    } else if (op === 3) {
      const p = path();
      if (u8()) { c.fillStyle = paint(); c.fill(p); }
      if (u8()) {
        c.lineWidth = f();
        c.strokeStyle = paint();
        c.lineCap = ['butt', 'round', 'square'][u8()];
        c.lineJoin = ['miter', 'round', 'bevel'][u8()];
        const d = [];
        for (let n = i32(); n > 0; n--) d.push(f());
        c.setLineDash(d);
        c.stroke(p);
      }
    } else if (op === 4) {
      const x = f(), y = f(), size = f();
      c.fillStyle = css(i32());
      const weight = [400, 600, 700][u8()] || 400, align = u8(), base = u8(), tab = u8(), t = str();
      const fnt = { ...font(weight === 400 ? 'Body' : weight === 600 ? 'Heading' : 'Strong'), weight };
      if (tab) { fnt.t = table('label-numeric'); }
      const line = fnt.t.line / fnt.t.size * size, up = .952 * size;
      c.textAlign = ['left', 'center', 'right'][align] || 'left';
      c.textBaseline = 'alphabetic';
      write(t, x, [y, y - line / 2, y - line][base] + up, fnt, size);
    } else if (op === 5) {
      c.save();
      clips++;
      c.beginPath();
      c.rect(f(), f(), f(), f());
      c.clip();
    } else if (op === 6) {
      if (clips > 0) { clips--; c.restore(); }
    } else break;
  }
  while (clips-- > 0) c.restore();
}

function canvas(w) {
  let c = w.inner;
  if (!c) {
    c = w.inner = $('canvas', '', w.el);
    w.el.classList.add('canvas');
    w.el.tabIndex = -1;
    canvasInput(w);
  }
  const k = Math.min(4, (window.devicePixelRatio || 1) * (S.k || 1) * 1.01), W = Math.max(1, Math.round((w.w || 0) * k)), H = Math.max(1, Math.round((w.h || 0) * k));
  const paint = () => {
    if (!w.blob) return;
    c.width = W;
    c.height = H;
    const x = c.getContext('2d');
    x.scale(k, k);
    const [family, size] = w.props.CanvasFont || ['', 14], ui = family === 'ui';
    const m = { ...font(ui ? 'Body' : 'Monospace', size, true), size };
    const r = S.releve[ui ? 'police-label' : 'police-label-mono'];
    m.ascent = r.ascender / r.size * size;
    if (family && !ui) m.family = `"${family.replace(/["\\]/g, '')}", ${MONO}`;
    draw(x, w.blob, m);
  };
  const v = w.props.DrawOps;
  if (v != null && w.version !== v) {
    w.version = v;
    fetch(`bloc/d${w.id}/${v}`).then(r => r.ok ? r.arrayBuffer() : null).then(b => { if (b && w.version === v) { w.blob = b; paint(); } });
  } else paint();
  w.el.style.overflow = w.props.CornerRadius != null ? 'hidden' : '';
  w.el.setAttribute('role', 'img');
  name(w.el, w);
  w.el.style.touchAction = 'none';
}

const KEYS = { Enter: 'Enter', Escape: 'Escape', Tab: 'Tab', Delete: 'Delete', Backspace: 'Backspace', ArrowLeft: 'Left', ArrowRight: 'Right', ArrowUp: 'Up', ArrowDown: 'Down', Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown', Insert: 'Insert' };

function canvasInput(w) {
  // Le texte arrive par un champ invisible : clavier, collage, composition.
  const area = w.area = $('textarea', '', w.el);
  area.tabIndex = 0;
  area.setAttribute('aria-hidden', 'true');
  area.autocapitalize = area.autocomplete = 'off';
  area.spellcheck = false;
  const flush = () => {
    const t = area.value;
    area.value = '';
    t.split('\n').forEach((l, i) => {
      if (i) emit('KeyPressed', w, 'Enter', 0);
      if (l) emit('TextInput', w, l);
    });
  };
  area.oninput = e => { if (!e.isComposing) flush(); };
  area.addEventListener('compositionupdate', e => emit('TextPreedit', w, e.data, [...e.data].length));
  area.addEventListener('compositionend', () => { emit('TextPreedit', w, '', 0); flush(); });
  area.onfocus = () => emit('FocusChanged', w, true);
  area.onblur = () => emit('FocusChanged', w, false);
  area.onkeydown = e => {
    if (e.isComposing) return;
    const bits = (e.ctrlKey || e.metaKey ? 1 : 0) | (e.shiftKey ? 2 : 0) | (e.altKey ? 4 : 0);
    let k = KEYS[e.key] || (/^F\d+$/.test(e.key) ? e.key : null);
    if (bits & 1 && !k && e.key.length === 1) {
      const s = (bits & 1 ? 'C+' : '') + (bits & 2 ? 'S+' : '') + (bits & 4 ? 'A+' : '') + e.key.toLowerCase();
      if ((w.props.CapturedShortcuts || []).includes(s)) k = e.key.toLowerCase();
    }
    if (!k) return;
    e.preventDefault();
    emit('KeyPressed', w, k, bits);
  };
  const at = e => { const r = w.el.getBoundingClientRect(), k = r.width / (w.w || r.width) || 1; return [(e.clientX - r.left) / k, (e.clientY - r.top) / k]; };
  let down = null, taps = 0, last = 0, fling = 0;
  const raw = () => w.props.ReportTouch;
  w.el.addEventListener('pointerdown', e => {
    if (raw() || isOff(w) || e.button) return;
    e.stopPropagation();
    cancelAnimationFrame(fling);
    down = { p: at(e), y: 0, t: e.timeStamp, moved: false, v: 0 };
    w.el.setPointerCapture(e.pointerId);
  });
  w.el.addEventListener('pointermove', e => {
    if (!down || raw()) return;
    const p = at(e), dx = p[0] - down.p[0], dy = p[1] - down.p[1];
    if (!down.moved && Math.hypot(dx, dy) < 9) return;
    down.moved = true;
    const dt = Math.max(1, e.timeStamp - down.t);
    down.v = .7 * (-dy / dt) + .3 * down.v;
    down.p = p;
    down.t = e.timeStamp;
    emit('Scroll', w, -dx, -dy);
  });
  w.el.addEventListener('pointerup', e => {
    const d = down;
    down = null;
    if (!d || raw() || w.held) { w.held = false; return; }
    if (!d.moved) {
      taps = e.timeStamp - last < 350 ? taps % 3 + 1 : 1;
      last = e.timeStamp;
      area.focus();
      emit('Pointer', w, 'Down', ...d.p, 1, taps, 0);
      emit('Pointer', w, 'Up', ...d.p, 1, 0, 0);
      return;
    }
    // Même freinage que `UIScrollView`.
    let v = d.v, before = performance.now();
    const step = now => {
      const dt = now - before;
      before = now;
      v *= .998 ** dt;
      if (Math.abs(v) < .01) return;
      emit('Scroll', w, 0, v * dt);
      fling = requestAnimationFrame(step);
    };
    if (Math.abs(v) > .05) fling = requestAnimationFrame(step);
  });
  w.el.addEventListener('wheel', e => { if (raw()) return; e.preventDefault(); emit('Scroll', w, e.deltaX, e.deltaY); }, { passive: false });
}

/// Contacts bruts de n'importe quel widget (`ReportTouch`).
function touches(w) {
  if (w.touching) return;
  w.touching = true;
  const down = new Set();
  const go = (e, phase) => {
    if (!w.props.ReportTouch) return;
    if (phase === 0) { if (e.button) return; down.add(e.pointerId); w.el.setPointerCapture(e.pointerId); }
    else if (!down.has(e.pointerId)) return;
    if (phase > 1) down.delete(e.pointerId);
    e.stopPropagation();
    const r = w.el.getBoundingClientRect(), k = S.k || 1;
    emit('Touch', w, e.pointerId, phase, (e.clientX - r.left) / k, (e.clientY - r.top) / k, Math.round(e.timeStamp));
  };
  for (const [n, p] of [['pointerdown', 0], ['pointermove', 1], ['pointerup', 2], ['pointercancel', 3]]) w.el.addEventListener(n, e => go(e, p));
}

// ── Commun ──────────────────────────────────────────────────────────────

const ROLES = { Button: 'button', Link: 'link', Image: 'img', List: 'list', ListItem: 'listitem', CheckBox: 'checkbox', Switch: 'switch', RadioButton: 'radio', Tab: 'tab', TabList: 'tablist', TabPanel: 'tabpanel', Toolbar: 'toolbar', Dialog: 'dialog', Alert: 'alert', Status: 'status', Slider: 'slider', ProgressBar: 'progressbar', Group: 'group' };

function render(w) {
  const p = w.props, s = w.el.style;
  if (w.kind === 'Window') { S.grouped = [...S.widgets.values()].some(x => x.kind === 'Window' && x.classes.has('tabs')); w.el.style.background = p.Background != null ? css(p.Background) : ''; w.root.classList.toggle('grouped', w.classes.has('tabs')); w.root.style.background = p.Background != null ? css(p.Background) : ''; w.el.style.background = ''; return; }
  if (w.kind === 'Dialog' || w.kind === 'Popover') return;
  if (RENDER[w.kind]) RENDER[w.kind](w, p);
  if (!['Card', 'Badge', 'Button', 'NumberField', 'Expander', 'InfoBar', 'ItemList', 'Tree', 'ComboBox', 'TabView'].includes(w.kind)) {
    if ('Background' in p) s.background = p.Background != null ? css(p.Background) : w.kind === 'Separator' ? 'var(--separatorColor)' : '';
    if (p.CornerRadius != null) s.borderRadius = px(p.CornerRadius);
  }
  if ('Border' in p) s.boxShadow = p.Border ? `inset 0 0 0 ${p.Border[1]}px ${css(p.Border[0])}` : '';
  if (p.Opacity != null && !(w.kind === 'ItemList' || w.kind === 'Tree')) s.opacity = p.Opacity;
  if (p.Translation || p.Scale) {
    const [x, y] = p.Translation || [0, 0], [a, b] = p.Scale || [1, 1], o = p.TransformOrigin || [.5, .5];
    s.transform = `translate(${x}px,${y}px) scale(${a},${b})`;
    s.transformOrigin = `${o[0] * 100}% ${o[1] * 100}%`;
  }
  if (p.Tooltip && !holds[w.kind]) w.el.title = p.Tooltip;
  if (p.ReportTouch) touches(w);
  s.touchAction = p.ReportTouch ? 'none' : w.kind === 'Canvas' ? 'none' : '';
  if ('Clickable' in p) {
    w.el.classList.toggle('press', !!p.Clickable);
    w.el.onclick = p.Clickable ? e => { e.stopPropagation(); if (!isOff(w)) emit('Clicked', w); } : null;
    if (p.Clickable) {
      w.el.tabIndex = 0;
      w.el.setAttribute('role', 'button');
      w.el.onkeydown = e => { if (e.target === w.el && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); emit('Clicked', w); } };
    }
  }
  if (p.AccessibleRole) {
    const h = /^Heading\((\d)/.exec(p.AccessibleRole);
    if (h) { w.el.setAttribute('role', 'heading'); w.el.setAttribute('aria-level', h[1]); }
    else if (ROLES[p.AccessibleRole]) w.el.setAttribute('role', ROLES[p.AccessibleRole]);
  }
  if (p.AccessibleHidden != null) w.el.setAttribute('aria-hidden', p.AccessibleHidden);
  if (p.AccessibleName && !w.inner) w.el.setAttribute('aria-label', p.AccessibleName);
  if (p.AccessibleDescription) w.el.setAttribute('aria-description', p.AccessibleDescription);
}
