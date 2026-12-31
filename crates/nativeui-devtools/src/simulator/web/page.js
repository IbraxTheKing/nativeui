// L'appareil : écran, fenêtres, barres, feuilles, clavier, et le lien avec
// l'application.
'use strict';

const screenEl = document.getElementById('screen'), phoneEl = document.getElementById('phone'), fitEl = document.getElementById('fit');
let status, island, home, keyboardOn = true, keyboardEl = null, away = null;

// ── Lien avec l'application ─────────────────────────────────────────────
// Les événements partent dans l'ordre, un envoi à la fois.

const queue = [];
let sending = false;
async function pump() {
  if (sending) return;
  sending = true;
  while (queue.length) {
    const batch = queue.splice(0);
    try { await fetch('evenements', { method: 'POST', body: JSON.stringify(batch) }); } catch { break; }
  }
  sending = false;
}
S.send = e => {
  // Seul le dernier défilement d'une zone compte.
  const l = queue.at(-1);
  if (l && e[0] === 'sim' && e[1] === 'scroll' && l[1] === 'scroll' && l[2] === e[2]) queue.pop();
  queue.push(e);
  if (e[0] !== 'sim' && !['Scroll', 'Touch', 'Pointer'].includes(e[0])) log(`${e[0]} ${label(S.widgets.get(e[1]))} ${e.slice(2).map(v => JSON.stringify(v)).join(' ')}`);
  queueMicrotask(pump);
};
const sim = (...a) => S.send(['sim', ...a]);

function label(w) {
  if (!w) return '';
  const t = w.props.AccessibleName || w.props.Text || w.props.Title || '';
  return w.kind + (t ? ` « ${t.slice(0, 40)} »` : '');
}
const journal = document.getElementById('journal');
function log(t, cls) {
  const d = document.createElement('div');
  d.textContent = t;
  if (cls) d.className = cls;
  journal.prepend(d);
  if (journal.childElementCount > 300) journal.lastChild.remove();
}

const HANDLE = {
  reset() {
    S.widgets.clear();
    S.chrome.clear();
    S.shown = [];
    screenEl.replaceChildren();
    status = $('div', '', screenEl);
    status.id = 'status';
    island = $('div', '', screenEl);
    island.id = 'island';
    home = $('div', '', screenEl);
    home.id = 'home';
    keyboardEl = away = null;
  },
  screen(s) { setScreen(s); },
  create(id, kind, horizontal) {
    const w = { id, kind, horizontal, props: {}, classes: new Set(), children: [], parent: null, el: $('div', 'w'), w: 0, h: 0 };
    w.el.dataset.id = id;
    w.host = w.el;
    // Rien ne se voit avant d'avoir reçu sa place.
    w.el.style.display = 'none';
    if (kind === 'Window') window_(w);
    else if (kind === 'Dialog' || kind === 'Popover') popup(w);
    else if (kind === 'ScrollArea') scroller(w);
    S.widgets.set(id, w);
    S.dirty.add(w);
  },
  set(id, name, value) {
    const w = S.widgets.get(id);
    if (!w) return;
    if (name === 'StyleClass') w.classes.add(value);
    else if (name === 'Focus') { after.push(() => focus(w)); return; }
    else if (name === 'PopupMenu') { popupMenu(w, value); return; }
    else if (name === 'Toast') { toast(w, value); return; }
    else if (name === 'ScrollOffset') { after.push(() => { w.el.scrollTop = value; }); return; }
    else if (name === 'ListItemsSplice') { const l = [...w.props.ListItems || []]; l.splice(value[0], value[1], ...value[2]); w.props.ListItems = l; }
    else {
      if (name === 'CurrentPage' && w.kind === 'Stack' && w.props.CurrentPage !== value) moving.push([w, value]);
      // Une case d'une liste vaut la première entrée, comme sur iOS.
      if (name === 'Items' && w.kind === 'ComboBox' && value.length && w.props.SelectedIndex == null) w.props.SelectedIndex = 0;
      w.props[name] = value;
    }
    S.dirty.add(w);
    if (name === 'Enabled') below(w, x => S.dirty.add(x));
    if (name === 'Text') for (const x of S.widgets.values()) if (x.props.AccessibleLabelledBy === id) S.dirty.add(x);
  },
  insert(parent, child, index) {
    const p = S.widgets.get(parent), c = S.widgets.get(child);
    if (!p || !c) return;
    const next = S.widgets.get(p.children[index]);
    p.host.insertBefore(c.el, next && next.el.parentNode === p.host ? next.el : null);
    p.children.splice(index, 0, child);
    c.parent = parent;
    if (p.props.AnimatedChildren) after.push(() => appear(c.el, 'Crossfade'));
    below(c, x => S.dirty.add(x));
    if (p.inner) p.host.append(p.inner);
  },
  remove(parent, child) {
    const p = S.widgets.get(parent), c = S.widgets.get(child);
    if (p) p.children = p.children.filter(x => x !== child);
    if (c) { c.parent = null; c.el.remove(); }
  },
  destroy(id) {
    const w = S.widgets.get(id);
    if (!w) return;
    if (w.parent != null) HANDLE.remove(w.parent, id);
    (w.root || w.el).remove();
    S.widgets.delete(id);
    S.chrome.delete(id);
    S.dirty.delete(w);
  },
  present(id) {
    const w = S.widgets.get(id);
    if (!w) return;
    S.shown = S.shown.filter(x => x !== w);
    S.shown.push(w);
    if (w.closing) { clearTimeout(w.closing); w.closing = null; w.root.classList.remove('closing'); }
    screenEl.append(w.root);
    if (w.kind === 'Dialog') document.activeElement?.blur();
    S.dirty.add(w);
  },
  close(id) {
    const w = S.widgets.get(id);
    if (!w) return;
    S.shown = S.shown.filter(x => x !== w);
    if (w.kind === 'Window') return w.root.remove();
    if (w.root.contains(document.activeElement)) document.activeElement.blur();
    w.root.classList.add('closing');
    w.closing = setTimeout(() => { w.root.remove(); w.root.classList.remove('closing'); w.closing = null; }, 220);
  },
  frames(list) {
    for (const [id, f] of list) {
      const w = S.widgets.get(id);
      if (!w) continue;
      w.el.style.display = f ? '' : 'none';
      if (!f) continue;
      const extra = JSON.stringify(f[4]), sized = w.w !== f[2] || w.h !== f[3];
      Object.assign(w.el.style, { left: px(f[0]), top: px(f[1]), width: px(f[2]), height: px(f[3]) });
      [w.x, w.y, w.w, w.h, w.extra] = f;
      if (w.kind === 'ScrollArea') after.push(() => w.sync());
      else if (sized || w.extraText !== extra) S.dirty.add(w);
      w.extraText = extra;
    }
  },
  chrome(id, c) {
    S.chrome.set(id, c);
    const w = S.widgets.get(id);
    if (w) S.dirty.add(w);
  },
  scrolled(id, y) { after.push(() => { const w = S.widgets.get(id); if (w) w.el.scrollTop = y; }); },
  ask(id, what, d) { ASK[what](id, d); },
  answered(id) { document.querySelector(`[data-ask="${id}"]`)?.remove(); },
  copy(t) { navigator.clipboard?.writeText(t).catch(() => {}); },
  open(uri) { if (/^(https?|mailto|tel|sms|maps):/i.test(uri)) window.open(uri, '_blank', 'noreferrer'); log(`${L('Ouvre', 'Opens')} ${uri}`); },
  notify(title, body, granted) {
    // iOS ne montre rien au premier plan ni sans autorisation.
    log(`${L('Notification', 'Notification')} « ${title} » ${granted ? '' : L('(sans autorisation : invisible sur iOS)', '(no permission: invisible on iOS)')}`, granted ? '' : 'refused');
    if (granted && away) banner(title, body);
    else if (granted) log(L('Application au premier plan : iOS n\'affiche pas la notification.', 'App in the foreground: iOS does not show the notification.'));
  },
  announce(t) { document.querySelector('.caption')?.remove(); const c = $('div', 'caption', screenEl, t); c.setAttribute('role', 'status'); setTimeout(() => c.remove(), 3500); },
  share(d) { ASK.share(d); },
  blur() { document.activeElement?.blur(); },
  refused(id, kind, prop) { log(L(`iOS n'applique pas ${prop} à ${kind}`, `iOS does not apply ${prop} to ${kind}`), 'refused'); },
};
let after = [], moving = [];

function below(w, f) {
  f(w);
  for (const c of w.children) { const x = S.widgets.get(c); if (x) below(x, f); }
}

function receive(list) {
  for (const [name, ...args] of list) HANDLE[name]?.(...args);
  for (const w of S.dirty) {
    if (w.kind === 'Window' || w.kind === 'Dialog') bars(w);
    else if (w.kind === 'Popover') place(w);
    render(w);
  }
  S.dirty.clear();
  const jobs = after;
  after = [];
  jobs.forEach(f => f());
  for (const [w, page] of moving) {
    const c = S.widgets.get(w.children[page]);
    if (c) appear(c.el, w.props.StackTransition);
  }
  moving = [];
}

/// Page ou élément qui vient d'apparaître (`uikit/widgets.rs`, `appear`).
function appear(e, kind) {
  if (kind === 'None' || S.screen.reducedMotion || !e.isConnected) return;
  const from = ({ SlideForward: 25, SlideBack: -25 }[kind] || 0) * (S.screen.rtl ? -1 : 1);
  e.animate([{ opacity: 0, translate: `${from}% 0` }, {}], { duration: 250, easing: 'ease-out' });
}

function focus(w) {
  const e = w.area || w.el.querySelector('input,textarea');
  if (e) e.focus();
}

// ── Écran ───────────────────────────────────────────────────────────────

function setScreen(s) {
  const text = s.textScale !== S.screen.textScale;
  S.screen = s;
  S.fr = s.french;
  document.documentElement.lang = s.french ? 'fr' : 'en';
  document.title = `${s.name} · ${L('simulateur', 'simulator')}`;
  Object.assign(screenEl.style, { width: px(s.width), height: px(s.height), borderRadius: px(s.radius) });
  phoneEl.style.borderRadius = px(s.radius + 11);
  phoneEl.style.padding = s.top === 'Plain' && !s.pad ? (s.landscape ? '16px 74px' : '74px 16px') : s.pad ? '20px' : '11px';
  if (s.top === 'Plain') phoneEl.style.borderRadius = '44px';
  for (const [k, v] of Object.entries(S.releve.couleurs)) screenEl.style.setProperty('--' + k, v[s.dark ? 1 : 0]);
  screenEl.style.setProperty('--accent', s.accent != null ? css(s.accent) : 'var(--systemBlueColor)');
  screenEl.style.setProperty('--on-accent', s.accentDark ? '#121212' : '#fff');
  screenEl.classList.toggle('dark', s.dark);
  screenEl.classList.toggle('contrast', s.highContrast);
  screenEl.classList.toggle('still', s.reducedMotion);
  screenEl.classList.toggle('rtl', s.rtl);
  screenEl.dir = s.rtl ? 'rtl' : 'ltr';

  // Barre d'état, îlot et trait d'accueil.
  const [top] = s.safe, phone = !s.pad && s.top !== 'Plain';
  status.replaceChildren();
  status.hidden = s.landscape && !s.pad;
  const mid = phone ? (s.top === 'Island' ? 32 : 26) : 10;
  const time = $('div', 'time', status, new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }));
  const size = phone ? 17 : 12;
  time.style.cssText = `top:${mid - 11}px;line-height:22px;font-size:${size}px;` + (phone ? `left:0;width:${(s.width - 126) / 2}px` : s.pad ? 'left:24px' : 'left:0;right:0');
  const signs = $('div', 'signs', status);
  signs.style.cssText = `top:${mid - 6}px;height:12px;` + (phone ? `right:0;width:${(s.width - 126) / 2}px;justify-content:center` : 'right:10px');
  signs.innerHTML = '<svg width="19" height="12" viewBox="0 0 19 12" fill="currentColor"><rect y="8" width="3.2" height="4" rx="1"/><rect x="5.2" y="5.6" width="3.2" height="6.4" rx="1"/><rect x="10.4" y="3" width="3.2" height="9" rx="1"/><rect x="15.6" width="3.2" height="12" rx="1"/></svg>'
    + '<svg width="17" height="12" viewBox="0 0 17 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M1.5 4.3a10 10 0 0 1 14 0M4.2 7a6 6 0 0 1 8.6 0"/><path d="M8.5 10h.01" stroke-width="3"/></svg>'
    + '<svg width="27" height="13" viewBox="0 0 27 13"><rect x=".5" y=".5" width="23" height="12" rx="3.8" fill="none" stroke="currentColor" opacity=".4"/><rect x="2" y="2" width="20" height="9" rx="2.5" fill="currentColor"/><path d="M25 4.5v4c.9-.3 1.5-1.1 1.5-2s-.6-1.700-1.500-2Z" fill="currentColor" opacity=".5"/></svg>';
  island.hidden = !phone;
  const iw = s.top === 'Island' ? 125 : 160, ih = s.top === 'Island' ? 37 : 32, iy = s.top === 'Island' ? 14 : 0;
  island.style.cssText = s.landscape ? `width:${ih}px;height:${iw}px;left:${iy}px;top:${(s.height - iw) / 2}px` : `width:${iw}px;height:${ih}px;top:${iy}px;left:${(s.width - iw) / 2}px`;
  if (s.top === 'Notch') island.style.borderRadius = s.landscape ? '0 20px 20px 0' : '0 0 20px 20px';
  home.hidden = !s.safe[2];
  const hw = s.pad ? 260 : s.landscape ? 200 : 139;
  home.style.cssText = `width:${hw}px;left:${(s.width - hw) / 2}px;bottom:8px`;
  if (away) goHome(true);
  tools();
  fit();
  drawKeyboard();
  for (const w of S.widgets.values()) if (text || w.kind === 'Window' || w.kind === 'Dialog' || w.kind === 'Popover' || w.kind === 'Card') S.dirty.add(w);
}

function fit() {
  const r = document.getElementById('stage').getBoundingClientRect();
  const w = phoneEl.offsetWidth, h = phoneEl.offsetHeight;
  S.k = Math.min(1, (r.width - 32) / w, (r.height - 32) / h) || 1;
  fitEl.style.transform = `scale(${S.k}) translate(-50%, -50%)`;
}
addEventListener('resize', fit);

// ── Fenêtres et barres ──────────────────────────────────────────────────

function window_(w) {
  w.root = $('div', 'window');
  w.root.append(w.el);
  w.edge = $('div', 'edge', w.root);
  w.nav = $('nav', 'navbar', w.root);
  w.tabs = $('div', 'tabbar', w.root);
  w.scrim = $('div', 'scrim', w.root);
  w.side = $('div', 'side', w.root);
  w.scrim.onclick = () => drawer(w, false);
  // Le geste Retour, depuis le bord gauche.
  let from = null;
  w.root.addEventListener('pointerdown', e => { const r = screenEl.getBoundingClientRect(); from = (S.screen.rtl ? r.right - e.clientX : e.clientX - r.left) / S.k < 24 && w.props.BackEnabled ? e.clientX : null; }, true);
  w.root.addEventListener('pointerup', e => { if (from != null && Math.abs(e.clientX - from) / S.k > 90) emit('BackRequested', w); from = null; }, true);
}
const drawer = (w, on) => emit('SidebarToggled', w, on);

function barButton(parent, title, content, f, off) {
  const b = button('', parent, title, f);
  if (typeof content === 'string') { b.classList.add('text'); text(content, font('Body', 17, true), b); } else b.append(content);
  b.disabled = !!off;
  return b;
}

/// Boutons d'un même côté : iOS 26 les réunit dans une seule capsule de verre.
function group(row, items) {
  const g = $('div', 'group' + (items.length ? ' glass' : ''), row);
  for (const [title, content, f, off] of items) barButton(g, title, content, f, off);
  return g;
}

function bars(w) {
  const c = S.chrome.get(w.id), p = w.props;
  if (!c) return;
  if (c.kind === 'sheet') return sheetBars(w, c);
  const s = S.screen, [top, right, bottom, left] = s.safe;
  Object.assign(w.el.style, { left: px(c.x), top: px(c.y), width: px(c.w), height: px(c.h), display: '' });
  w.nav.hidden = !c.bar;
  if (c.bar) {
    const goLeft = [], goRight = [];
    const items = p.Navigation && !w.classes.has('tabs') ? [...p.Navigation[0], ...p.Navigation[1]] : [];
    if (p.BackEnabled) goLeft.push([L('Retour', 'Back'), symbol(s.rtl ? 'right' : 'left', 20, 2.4), () => emit('BackRequested', w)]);
    else if (c.over) goLeft.push([L('Fermer', 'Close'), symbol('close', 17, 2.4), () => emit('CloseRequested', w)]);
    else if (items.length) goLeft.push(['Menu', symbol('side', 21), () => drawer(w, s.width >= 840 ? !c.permanent : !c.drawer)]);
    const actions = p.ToolbarActions || [], apart = w.classes.has('tabs') && !goLeft.length && actions.length > 1, more = [];
    for (const a of actions) {
      const it = [a.title, a.icon ? icon(a.icon, 20) : a.title, () => emit('ActionTriggered', w, a.id), !a.enabled];
      if (a.primary && goRight.length < 3) (apart && !goLeft.length ? goLeft : goRight).push(it);
      else more.push({ id: a.id, title: a.title, icon: a.icon, enabled: a.enabled });
    }
    for (const m of p.MenuBar || []) more.push(m);
    // `rightBarButtonItems` part du bord : le menu est tout à droite.
    goRight.reverse();
    if (more.length) goRight.push([L('Plus d\'options', 'More options'), symbol('more', 22), e => openMenu(e.currentTarget, { entries: more }, id => emit('ActionTriggered', w, id))]);
    const search = w.nav.querySelector('.search');
    const row = $('div', 'row');
    row.style.cssText = `height:${c.barHeight}px;padding:0 ${16 + right}px 0 ${16 + left}px`;
    group(row, goLeft);
    titles(row, p.PageTitle || p.Title || '', p.Subtitle);
    group(row, goRight);
    w.nav.style.top = px(top);
    w.nav.style.left = c.permanent && !s.rtl ? px(c.side + left) : 0;
    w.nav.style.right = c.permanent && s.rtl ? px(c.side + right) : 0;
    if (w.nav.querySelector('.row')) w.nav.querySelector('.row').replaceWith(row); else w.nav.prepend(row);
    if (p.Search == null) search?.remove();
    else {
      let box = search;
      if (!box) {
        box = $('div', 'search', w.nav);
        box.append(symbol('search', 17));
        const i = $('input', '', box);
        i.oninput = () => emit('SearchChanged', w, i.value);
        i.onkeydown = e => { if (e.key === 'Enter') i.blur(); };
      }
      const i = box.querySelector('input');
      i.placeholder = p.Search;
      i.setAttribute('aria-label', p.Search);
      styleText(i, font('Body', 17, true));
    }
  }
  w.edge.style.height = px(c.bar ? top + c.barHeight + (p.Search != null ? c.searchHeight : 0) : top);
  tabs(w, c, bottom);
  side(w, c);
  if (S.fadeOf) S.fadeOf(w);
}

function titles(row, title, sub) {
  const t = $('div', 'titles', row);
  text(title, font('Heading', 17, true), t).setAttribute('role', 'heading');
  if (sub) text(sub, font('Caption', 12, true), t, 'sub');
}

function tabs(w, c, bottom) {
  w.tabs.hidden = !c.tabs;
  if (!c.tabs) return;
  const [items, footer] = w.props.Navigation || [[], []], at = items.some(i => i.id === w.props.SelectedNavigation) ? w.props.SelectedNavigation : items[0]?.id;
  w.tabs.classList.toggle('top', c.tabsTop);
  w.tabs.style.cssText = c.tabsTop ? `left:0;right:0;top:${S.screen.safe[0] + 4}px` : `left:21px;right:21px;bottom:${Math.max(bottom - 13, 8)}px`;
  w.tabs.replaceChildren();
  const bar = $('div', 'tabs glass', w.tabs);
  bar.setAttribute('role', 'tablist');
  for (const i of items) {
    const b = button('', bar, i.title, () => { if (w.props.SelectedNavigation !== i.id) { w.props.SelectedNavigation = i.id; bars(w); } emit('NavigationSelected', w, i.id); });
    b.setAttribute('role', 'tab');
    b.setAttribute('aria-selected', i.id === at);
    if (i.icon) b.append(icon(i.icon, c.tabsTop ? 18 : 24));
    const f = font('Heading', c.tabsTop ? 15 : 10, true);
    text(i.title, f, b);
    if (i.badge) $('span', 'badge', b, i.badge);
  }
  if (footer.length) button('loupe glass', w.tabs, footer[0].title, () => emit('NavigationSelected', w, footer[0].id)).append(symbol('search', 24));
}

function side(w, c) {
  w.scrim.hidden = !c.drawer;
  w.side.hidden = !c.drawer && !c.permanent;
  if (w.side.hidden) return;
  const p = w.props, [items, footer] = p.Navigation || [[], []], all = [...items, ...footer], s = S.screen;
  const near = s.rtl ? s.safe[1] : s.safe[3];
  w.side.style.width = px(c.side + near);
  w.side.style.padding = `0 0 0 ${near}px`;
  w.side.replaceChildren();
  const flow = $('div', 'flow', w.side), h = (all.some(i => i.subtitle) ? 60 : 48) * s.textScale;
  let y = s.safe[0];
  const put = (r, f) => {
    const e = row(r, h);
    e.style.top = px(y);
    y += h;
    flow.append(e);
    if (!f) return;
    e.tabIndex = 0;
    e.setAttribute('role', 'button');
    e.setAttribute('aria-selected', !!r.on);
    e.onclick = f;
    e.onkeydown = ev => { if (ev.key === 'Enter') f(); };
  };
  if (p.SidebarTitle) put({ title: p.SidebarTitle });
  for (const i of all) put({ title: i.title, sub: i.subtitle, icon: i.icon, tint: i.tint, badge: i.badge ? [i.badge, 'Dim'] : null, on: i.id === p.SelectedNavigation }, () => emit('NavigationSelected', w, i.id));
  if (c.drawer) w.side.animate([{ transform: `translateX(${s.rtl ? 100 : -100}%)` }, {}], { duration: w.opened ? 0 : 220, easing: 'ease-out' });
  w.opened = c.drawer;
}

// ── Feuilles et bulles ──────────────────────────────────────────────────

function popup(w) {
  w.root = $('div', 'layer');
  const shade = $('div', 'scrim', w.root);
  if (w.kind === 'Popover') {
    shade.style.background = 'transparent';
    shade.onclick = () => emit('CloseRequested', w);
    w.box = $('div', 'popover glass', w.root);
    w.box.append(w.el);
    return;
  }
  // L'application décide de la fermeture : toucher dehors ou tirer vers le
  // bas la demande.
  w.box = $('div', 'sheet', w.root);
  w.box.setAttribute('role', 'dialog');
  w.nav = $('div', 'navbar', w.box);
  w.box.append(w.el);
  const grab = $('div', 'grab', w.box);
  let from = null;
  grab.onpointerdown = e => { from = e.clientY; grab.setPointerCapture(e.pointerId); };
  grab.onpointermove = e => { if (from != null) w.box.style.translate = `0 ${Math.max(-20, (e.clientY - from) / S.k)}px`; };
  grab.onpointerup = e => {
    const by = (e.clientY - from) / S.k, c = S.chrome.get(w.id);
    from = null;
    w.box.style.translate = '';
    if (by < -30) sim('sheet', w.id, true);
    else if (by > 30) c?.large ? sim('sheet', w.id, false) : emit('CloseRequested', w);
  };
}

function sheetBars(w, c) {
  const s = S.screen, p = w.props;
  Object.assign(w.box.style, { width: px(c.sheetWidth), height: px(c.sheetHeight) });
  if (s.pad) Object.assign(w.box.style, { bottom: px((s.height - c.sheetHeight) / 2), borderRadius: '38px' });
  Object.assign(w.el.style, { left: px(c.x), top: px(c.y), width: px(c.w), height: px(c.h), display: '' });
  w.box.setAttribute('aria-label', p.Title || '');
  w.nav.replaceChildren();
  const row = $('div', 'row', w.nav);
  row.style.height = px(c.barHeight);
  row.style.top = '6px';
  const l = [], r = [];
  for (const b of p.ContentButtons || []) {
    const it = { b, item: [b.label, b.label, () => emit('DialogResponse', w, b.id), !b.enabled] };
    if (b.role === 'Cancel') l.push(it); else if (b.role === 'Default') r.push(it); else r.unshift(it);
  }
  group(row, l.map(x => x.item));
  titles(row, p.Title || '');
  // L'action principale est à part, pleine.
  const end = $('div', '', row);
  end.style.cssText = 'display:flex;gap:8px;pointer-events:auto';
  for (const { b, item } of r) {
    const g = group(end, [item]);
    if (b.role === 'Default') { g.classList.remove('glass'); g.classList.add('accent'); }
    if (b.role === 'Destructive') g.classList.add('danger');
  }
}

/// Bulle à côté de son ancre, dans l'écran.
function place(w) {
  const c = S.chrome.get(w.id), a = S.widgets.get(w.props.Owner);
  if (!c) return;
  Object.assign(w.el.style, { left: 0, top: 0, width: px(c.w), height: px(c.h), display: '' });
  Object.assign(w.box.style, { width: px(c.w), height: px(c.h) });
  // Sans ancre, iOS n'ouvre rien.
  w.root.hidden = !a || !a.el.isConnected;
  if (!w.root.hidden) after.push(() => near(w.box, a.el, c.w, c.h));
}

function rect(e) {
  const r = e.getBoundingClientRect(), o = screenEl.getBoundingClientRect(), k = S.k;
  return { x: (r.left - o.left) / k, y: (r.top - o.top) / k, w: r.width / k, h: r.height / k };
}
function near(e, anchor, w, h) {
  const a = rect(anchor), s = S.screen, x = Math.max(10, Math.min(s.width - w - 10, a.x + a.w / 2 - w / 2));
  let y = a.y + a.h + 8;
  if (y + h > s.height - s.safe[2] - 8) y = a.y - h - 8 > s.safe[0] ? a.y - h - 8 : Math.max(s.safe[0], s.height - s.safe[2] - 8 - h);
  Object.assign(e.style, { left: px(x), top: px(y), transformOrigin: `${a.x + a.w / 2 - x}px ${y > a.y ? 0 : h}px` });
}

function overlay(dismiss, clear) {
  const o = $('div', 'layer', screenEl), s = $('div', 'scrim', o);
  if (clear) s.style.background = 'transparent';
  if (dismiss) s.onclick = dismiss;
  return o;
}

function openMenu(anchor, menu, pick, point) {
  const o = overlay(() => close(), true), before = document.activeElement;
  const close = () => { o.remove(); before?.focus?.({ preventScroll: true }); };
  const m = $('div', 'menu glass', o);
  m.setAttribute('role', 'menu');
  const fill = (menu, back) => {
    m.replaceChildren();
    if (back) { const b = button('', m, '', back); $('span', 'slot', b).append(symbol('left', 14)); text(menu.title, font('Heading'), b); }
    else if (menu.title) text(menu.title, font('Caption'), m, 'title');
    const ticks = menu.entries.some(e => e && e.checked != null);
    for (const e of menu.entries) {
      if (!e) { $('hr', '', m); continue; }
      const b = button(e.destructive ? 'danger' : '', m, '', () => { if (e.entries) return fill(e, () => fill(menu, back)); close(); pick(e.id); });
      b.setAttribute('role', e.checked != null ? 'menuitemcheckbox' : 'menuitem');
      if (e.checked != null) b.setAttribute('aria-checked', !!e.checked);
      b.disabled = e.enabled === false;
      if (ticks) { const t = $('span', 'slot', b); if (e.checked) t.append(symbol('check', 16)); }
      if (e.icon) $('span', 'slot', b).append(icon(e.icon, 18));
      const t = text(e.title, font('Body'), b);
      t.style.flex = 1;
      if (e.entries) b.append(symbol('right', 13));
    }
  };
  fill(menu);
  o.onkeydown = e => {
    const all = [...m.querySelectorAll('button:not(:disabled)')], i = all.indexOf(document.activeElement);
    if (e.key === 'Escape') close();
    else if (e.key === 'ArrowDown') all[(i + 1) % all.length]?.focus();
    else if (e.key === 'ArrowUp') all[(i - 1 + all.length) % all.length]?.focus();
    else return;
    e.preventDefault();
  };
  near(m, anchor, m.offsetWidth, m.offsetHeight);
  if (point) {
    const s = S.screen, w = m.offsetWidth, h = m.offsetHeight;
    m.style.left = px(Math.max(10, Math.min(s.width - w - 10, point[0])));
    m.style.top = px(Math.max(s.safe[0], Math.min(s.height - s.safe[2] - h - 8, point[1] + 6)));
  }
  m.querySelector('button')?.focus({ preventScroll: true });
}

/// Menu demandé par l'application : rempli dans le menu contextuel en cours
/// d'ouverture, sinon une feuille d'actions, comme `menus.rs`.
let opening = null;
function popupMenu(w, [menu, x, y]) {
  if (opening && opening.id === w.id) {
    const o = opening;
    opening = null;
    return openMenu(w.el, menu, id => emit('ActionTriggered', w, id), o.point);
  }
  const o = overlay(() => o.remove());
  const e = $('div', 'actions glass', o);
  const fill = menu => {
    e.replaceChildren();
    if (menu.title) $('div', 'title', e, menu.title);
    for (const i of menu.entries) {
      if (!i) continue;
      const b = button(i.destructive ? 'danger' : '', e, '', () => { if (i.entries) return fill(i); o.remove(); emit('ActionTriggered', w, i.id); });
      b.disabled = i.enabled === false;
      text((i.checked ? '✓ ' : '') + i.title + (i.entries ? ' …' : ''), font('Body'), b).style.textAlign = 'center';
    }
    text(L('Annuler', 'Cancel'), font('Heading'), button('', e, '', () => o.remove())).style.textAlign = 'center';
  };
  fill(menu);
}

function openCalendar(w, at) {
  const o = overlay(() => o.remove(), true), e = $('div', 'popover glass calendar', o);
  let y = at.getFullYear(), m = at.getMonth();
  const lang = S.fr ? 'fr-FR' : 'en-US', first = S.fr ? 1 : 0;
  const draw = () => {
    e.replaceChildren();
    const h = $('header', '', e);
    const title = new Date(y, m, 1).toLocaleDateString(lang, { month: 'long', year: 'numeric' });
    $('span', '', h, title[0].toUpperCase() + title.slice(1));
    const go = by => { m += by; const d = new Date(y, m, 1); y = d.getFullYear(); m = d.getMonth(); draw(); };
    const n = $('span', '', h);
    n.style.cssText = 'display:flex;gap:20px;color:var(--accent)';
    button('', n, L('Mois précédent', 'Previous month'), () => go(-1)).append(symbol('left', 18));
    button('', n, L('Mois suivant', 'Next month'), () => go(1)).append(symbol('right', 18));
    const g = $('div', 'days', e);
    for (let i = 0; i < 7; i++) $('span', '', g, new Date(2023, 0, 1 + first + i).toLocaleDateString(lang, { weekday: 'short' }).toUpperCase());
    for (let i = (new Date(y, m, 1).getDay() - first + 7) % 7; i > 0; i--) $('i', '', g);
    for (let d = 1; d <= new Date(y, m + 1, 0).getDate(); d++) {
      const b = button(y === at.getFullYear() && m === at.getMonth() && d === at.getDate() ? 'on' : '', g, '', () => {
        o.remove();
        w.props.Date = [y, m + 1, d];
        render(w);
        emit('DateChanged', w, y, m + 1, d);
      });
      b.textContent = d;
    }
    near(e, w.el, 320, e.offsetHeight);
  };
  draw();
}

const ASK = {
  alert(id, d) {
    const o = overlay(), e = $('div', 'alert glass', o);
    o.dataset.ask = id;
    e.setAttribute('role', 'alertdialog');
    const t = $('div', 'words', e);
    $('h2', '', t, d.title);
    if (d.message) $('p', '', t, d.message);
    let i = null;
    if (d.input) {
      i = $('input', '', e);
      i.value = d.input.text;
      i.placeholder = d.input.placeholder;
    }
    const answer = n => { o.remove(); sim('reply', id, [n, i ? i.value : '']); };
    // Annuler d'abord, l'action recommandée à droite.
    const all = d.buttons.map((b, n) => ({ n, label: b[0], role: b[1] }));
    if (!all.length) all.push({ n: null, label: 'OK', role: 'Default' });
    const side = all.length === 2;
    all.sort((a, b) => (b.role === 'Cancel') - (a.role === 'Cancel'));
    if (!side) all.reverse();
    const c = $('div', 'choices' + (side ? '' : ' stack'), e);
    for (const b of all) button(b.role === 'Default' ? 'main' : b.role === 'Destructive' ? 'danger' : '', c, '', () => answer(b.n)).textContent = b.label;
    if (i) { i.onkeydown = ev => { if (ev.key === 'Enter') c.querySelector('.main')?.click(); }; i.focus(); i.select(); }
    else c.querySelector('.main,button')?.focus({ preventScroll: true });
  },
  permission(id, d) {
    const o = overlay(), e = $('div', 'alert glass', o);
    o.dataset.ask = id;
    const t = $('div', 'words', e);
    $('h2', '', t, L(`L'application souhaite ${d.what}`, `The app would like to ${d.what}`));
    if (d.key) $('p', '', t, L(`iOS montre ici le texte de ${d.key}. Sans cette clé dans l'Info.plist, l'application s'arrête.`, `iOS shows the ${d.key} text here. Without this key in Info.plist the app is killed.`));
    const c = $('div', 'choices', e), answer = v => { o.remove(); sim('reply', id, v); };
    button('', c, '', () => answer('Blocked')).textContent = L('Refuser', 'Don\'t Allow');
    button('main', c, '', () => answer('Granted')).textContent = L('Autoriser', 'Allow');
  },
  files(id, d) {
    const o = overlay(), e = $('div', 'alert glass', o);
    o.dataset.ask = id;
    const t = $('div', 'words', e);
    $('h2', '', t, d.title || L('Fichiers', 'Files'));
    $('p', '', t, L('L\'application recevra une copie du fichier choisi sur cet ordinateur.', 'The app gets a copy of the file chosen on this computer.'));
    const i = $('input', '', e);
    i.type = 'file';
    i.hidden = true;
    i.multiple = d.several;
    i.accept = d.types.join(',');
    const c = $('div', 'choices', e), answer = v => { o.remove(); sim('reply', id, v); };
    i.onchange = async () => answer(await upload(i.files));
    button('', c, '', () => answer([])).textContent = L('Annuler', 'Cancel');
    button('main', c, '', () => i.click()).textContent = L('Parcourir…', 'Browse…');
  },
  share(d) {
    const o = overlay(() => o.remove()), e = $('div', 'actions glass', o), all = [d.text, d.url, ...d.files].filter(Boolean).join('\n');
    $('div', 'title', e, d.title || L('Partager', 'Share'));
    $('div', 'title', e, all);
    button('', e, '', () => { navigator.clipboard?.writeText(all); o.remove(); }).textContent = L('Copier', 'Copy');
    button('', e, '', () => o.remove()).textContent = L('Fermer', 'Close');
  },
};
async function upload(files) {
  const out = [];
  for (const f of files) out.push(await (await fetch('fichier/' + encodeURIComponent(f.name), { method: 'POST', body: f })).text());
  return out;
}

function toast(w, [t, tint]) {
  const s = S.screen, e = $('div', 'toast', w.root);
  e.setAttribute('role', 'status');
  e.style.bottom = px(s.safe[2] + 24 + (S.chrome.get(w.id)?.tabs ? 60 : 0));
  e.style.maxWidth = px(Math.min(s.width - 40, 520));
  const d = $('div', '', e, t);
  styleText(d, font('Body'));
  d.style.color = tone(tint);
  setTimeout(() => e.animate([{}, { opacity: 0 }], 300).onfinish = () => e.remove(), 3000);
}
function banner(title, body) {
  const e = $('div', 'banner glass', screenEl);
  e.style.top = px(S.screen.safe[0]);
  $('b', '', e, title);
  $('span', '', e, body);
  e.onclick = () => { e.remove(); if (away) goHome(false); };
  setTimeout(() => e.remove(), 5000);
}

// ── Défilement ──────────────────────────────────────────────────────────

function scroller(w) {
  const e = w.el;
  e.classList.add('scroll');
  w.host = $('div', 'flow', e);
  w.host.style.transformOrigin = '0 0';
  const bar = $('div', 'bar');
  let timer = 0, height = 0;
  // Compte tenu du contenu qui passe sous les barres.
  w.sync = () => {
    const x = w.extra || {}, total = (x.content || 0) + (x.top || 0) + (x.bottom || 0);
    const end = e.scrollTop + e.clientHeight >= height - 2;
    w.host.style.height = px(total);
    w.host.style.paddingTop = 0;
    w.host.style.top = px(x.top || 0);
    // `top` décale le contenu ; la hauteur garde la course complète.
    w.host.style.marginBottom = 0;
    w.host.style.height = px(Math.max(0, total - (x.top || 0)));
    if (w.props.FollowEnd && end && total > height) e.scrollTop = total;
    height = total;
    fade();
  };
  const fade = () => {
    for (let r = e.closest('.window'); r;) { const f = r.querySelector(':scope > .edge'); if (w.classes.has('edge-to-edge') && f) f.classList.toggle('on', e.scrollTop > 6); break; }
  };
  e.addEventListener('scroll', () => {
    sim('scroll', w.id, e.scrollTop);
    fade();
    for (const x of S.widgets.values()) if (x.flow && x.lines.length > 120 && e.contains(x.el)) fill(x);
    if (!e.parentNode || height <= e.clientHeight) return;
    if (!bar.isConnected) e.parentNode.append(bar);
    const track = e.clientHeight - 6, h = Math.max(36, track * e.clientHeight / height), at = e.scrollTop / (height - e.clientHeight);
    Object.assign(bar.style, { top: px(e.offsetTop + 3 + at * (track - h)), height: px(h), right: px(e.parentNode.clientWidth - e.offsetLeft - e.clientWidth + 3) });
    bar.classList.add('on');
    clearTimeout(timer);
    timer = setTimeout(() => bar.classList.remove('on'), 700);
  });
}

// La souris fait défiler comme un doigt : glisser, élan, rebond. Le tactile a
// déjà le défilement du navigateur.
let drag = null, coast = 0, swallow = false;
screenEl.addEventListener('pointerdown', e => {
  cancelAnimationFrame(coast);
  swallow = false;
  hold(e);
  if (e.pointerType !== 'mouse' || e.button || e.target.closest('input,textarea,.handle,.grab,.menu')) return;
  const s = e.target.closest('.scroll');
  if (s) drag = { s, y: e.clientY, t: e.timeStamp, from: e.clientY, v: 0, over: 0, on: false };
});
addEventListener('pointermove', e => {
  if (held && Math.hypot(e.clientX - held.x, e.clientY - held.y) > 8) release();
  if (!drag) return;
  if (!drag.on) {
    if (Math.abs(e.clientY - drag.from) < 7) return;
    drag.on = true;
    release();
    // Une zone déjà au bout laisse défiler celle qui la contient.
    let s = drag.s;
    const down = e.clientY > drag.from;
    while (s && (s.scrollHeight <= s.clientHeight + 1 || (down ? s.scrollTop <= 0 : s.scrollTop + s.clientHeight >= s.scrollHeight - 1)) && s.parentNode.closest('.scroll')) s = s.parentNode.closest('.scroll');
    drag.s = s;
  }
  const dy = (drag.y - e.clientY) / S.k, dt = Math.max(1, e.timeStamp - drag.t), s = drag.s;
  drag.v = .7 * dy / dt + .3 * drag.v;
  drag.y = e.clientY;
  drag.t = e.timeStamp;
  const before = s.scrollTop;
  if (!drag.over) s.scrollTop += dy;
  const rest = dy - (s.scrollTop - before);
  if (Math.abs(rest) > .5 || drag.over) {
    const old = drag.over;
    drag.over += rest;
    if (old && Math.sign(old) !== Math.sign(drag.over)) drag.over = 0;
    const h = s.clientHeight, x = drag.over;
    s.firstElementChild.style.translate = `0 ${-Math.sign(x) * (1 - 1 / (Math.abs(x) * .55 / h + 1)) * h}px`;
  }
});
addEventListener('pointerup', e => {
  release();
  const d = drag;
  drag = null;
  if (!d || !d.on) return;
  swallow = true;
  setTimeout(() => { swallow = false; }, 0);
  const flow = d.s.firstElementChild;
  if (d.over) {
    flow.animate([{ translate: flow.style.translate }, { translate: '0 0' }], { duration: 420, easing: 'cubic-bezier(.2,.9,.3,1)' });
    flow.style.translate = '';
    return;
  }
  let v = e.timeStamp - d.t > 60 ? 0 : d.v, last = performance.now(), y = d.s.scrollTop;
  const step = now => {
    y += v * (now - last);
    v *= .998 ** (now - last);
    last = now;
    d.s.scrollTop = y;
    if (Math.abs(v) > .02 && y > 0 && y < d.s.scrollHeight - d.s.clientHeight) coast = requestAnimationFrame(step);
  };
  if (Math.abs(v) > .05) coast = requestAnimationFrame(step);
});
// Le clic qui termine un glissement n'en est pas un.
screenEl.addEventListener('click', e => { if (swallow) { e.stopPropagation(); e.preventDefault(); swallow = false; } }, true);

// ── Appui long ──────────────────────────────────────────────────────────

let held = null;
function release() { if (held) { clearTimeout(held.timer); held = null; } }
function hold(e) {
  release();
  if (e.button || e.target.closest('input,textarea,.layer .menu')) return;
  held = { x: e.clientX, y: e.clientY, timer: setTimeout(() => { held = null; if (context(e.target, e.clientX, e.clientY)) { swallow = true; drag = null; } }, 500) };
}
screenEl.addEventListener('contextmenu', e => { if (e.target.closest('input,textarea')) return; e.preventDefault(); release(); context(e.target, e.clientX, e.clientY); });
function context(target, cx, cy) {
  for (let el = target.closest('[data-id]'); el; el = el.parentElement?.closest('[data-id]')) {
    const w = S.widgets.get(+el.dataset.id);
    if (!w || isOff(w)) continue;
    const o = screenEl.getBoundingClientRect(), point = [(cx - o.left) / S.k, (cy - o.top) / S.k];
    if (w.props.ContextMenu) { w.held = true; openMenu(w.el, w.props.ContextMenu, id => emit('ActionTriggered', w, id), point); return true; }
    if (w.kind === 'Canvas' || w.kind === 'ItemList' || w.kind === 'Tree') {
      const r = el.getBoundingClientRect(), line = target.closest('[data-row]');
      opening = { id: w.id, point };
      setTimeout(() => { opening = null; }, 400);
      w.held = true;
      emit('ContextMenuRequested', w, line ? +line.dataset.row : null, (cx - r.left) / S.k, (cy - r.top) / S.k);
      return true;
    }
  }
  return false;
}

// Fichiers déposés depuis l'ordinateur.
screenEl.addEventListener('dragover', e => e.preventDefault());
screenEl.addEventListener('drop', async e => {
  e.preventDefault();
  let el = e.target.closest('[data-id]');
  while (el && !S.widgets.get(+el.dataset.id)?.props.AcceptDrops) el = el.parentElement?.closest('[data-id]');
  const w = el ? S.widgets.get(+el.dataset.id) : S.shown.find(x => x.props.AcceptDrops), line = e.target.closest('[data-row]');
  if (w && e.dataTransfer.files.length) emit('FilesDropped', w, w.kind === 'ItemList' && line ? +line.dataset.row : null, await upload(e.dataTransfer.files));
});

// ── Clavier ─────────────────────────────────────────────────────────────

const isText = e => e && (e.tagName === 'TEXTAREA' || e.tagName === 'INPUT' && e.type !== 'file');
/// Une surface dessinée sans curseur prend le focus sans clavier.
function wantsKeyboard(e) {
  if (!isText(e)) return false;
  const c = e.closest('.canvas');
  return !c || S.widgets.get(+c.dataset.id)?.props.CaretRect != null;
}
let lastFocus = null;
function focused() {
  const a = document.activeElement, on = keyboardOn && wantsKeyboard(a);
  if (on !== !!S.screen.keyboardShown) { S.screen.keyboardShown = on; sim('keyboard', on); }
  drawKeyboard();
  const el = isText(a) ? a.closest('[data-id]') : null, w = el ? +el.dataset.id : null, win = S.shown.filter(x => x.kind === 'Window').at(-1);
  if (win && w !== lastFocus) { lastFocus = w; S.send(['KeyboardFocus', win.id, w]); }
  if (on && el) setTimeout(() => reveal(a), 60);
}
document.addEventListener('focusin', focused);
document.addEventListener('focusout', () => setTimeout(focused, 0));

/// Ramène à l'écran le champ que le clavier cacherait.
function reveal(a) {
  const s = a.closest('.scroll');
  if (!s || document.activeElement !== a) return;
  const r = rect(a), top = rect(s).y, bottom = Math.min(top + s.clientHeight, S.screen.height - S.screen.keyboard);
  if (r.y + r.h > bottom - 8) s.scrollBy({ top: r.y + r.h - bottom + 12, behavior: 'smooth' });
  else if (r.y < top) s.scrollBy({ top: r.y - top - 12, behavior: 'smooth' });
}
// Toucher ailleurs ne ferme pas le clavier d'iOS : l'application en décide.
screenEl.addEventListener('mousedown', e => { if (isText(document.activeElement) && !isText(e.target)) e.preventDefault(); });

let shift = false, digits = false;
function drawKeyboard() {
  const a = document.activeElement;
  if (!S.screen.keyboardShown || !isText(a)) { keyboardEl?.remove(); keyboardEl = null; return; }
  if (!keyboardEl) { keyboardEl = $('div', '', screenEl); keyboardEl.id = 'keyboard'; keyboardEl.onpointerdown = e => e.preventDefault(); keyboardEl.onmousedown = e => e.preventDefault(); }
  const k = keyboardEl, w = S.widgets.get(+a.closest('[data-id]')?.dataset.id), [input, ret] = w?.props.Keyboard || ['Text', 'Default'];
  k.style.height = px(S.screen.keyboard);
  k.style.paddingBottom = px(Math.max(8, S.screen.safe[2] + 8));
  k.setAttribute('aria-hidden', 'true');
  k.replaceChildren();
  const type = t => {
    const el = document.activeElement;
    if (!isText(el)) return;
    if (t === '\b') { if (el.closest('.canvas')) return emit('KeyPressed', w, 'Backspace', 0); if (el.selectionStart === el.selectionEnd && el.selectionStart) el.setSelectionRange(el.selectionStart - 1, el.selectionEnd); el.setRangeText('', el.selectionStart, el.selectionEnd, 'end'); }
    else if (t === '\n' && el.tagName === 'INPUT') return el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    else el.setRangeText(t, el.selectionStart, el.selectionEnd, 'end');
    el.dispatchEvent(new InputEvent('input', { bubbles: true }));
  };
  const line = () => $('div', 'keys', k);
  const key = (r, t, cls, f) => { const b = button(cls || '', r, '', f || (() => { type(shift ? t.toUpperCase() : t); if (shift) { shift = false; drawKeyboard(); } })); b.tabIndex = -1; if (typeof t === 'string') b.textContent = shift && !cls ? t.toUpperCase() : t; else { b.append(t); b.style.display = 'grid'; b.style.placeItems = 'center'; } return b; };
  const erase = r => key(r, symbol('back', 22, 1.7), 'mod', () => type('\b'));
  if (input === 'Number' || input === 'Phone') {
    for (const l of ['123', '456', '789']) { const r = line(); [...l].forEach(c => key(r, c)); }
    const r = line();
    if (input === 'Phone') key(r, '+'); else $('span', '', r).style.flex = 1;
    key(r, '0');
    erase(r);
    return;
  }
  const letters = S.fr ? ['azertyuiop', 'qsdfghjklm', 'wxcvbn\''] : ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'];
  const [one, two, three] = digits || input === 'Decimal' ? ['1234567890', '-/:;()€&@"', '.,?!\''] : letters;
  let r = line();
  [...one].forEach(c => key(r, c));
  r = line();
  if (two.length < 10) $('span', 'spacer', r);
  [...two].forEach(c => key(r, c));
  if (two.length < 10) $('span', 'spacer', r);
  r = line();
  key(r, symbol('shift', 20, 1.8), 'mod', () => { shift = !shift; drawKeyboard(); }).style.opacity = digits ? .3 : 1;
  [...three].forEach(c => key(r, c));
  erase(r);
  r = line();
  key(r, digits ? 'ABC' : '123', 'mod', () => { digits = !digits; drawKeyboard(); });
  if (input === 'Email') key(r, '@');
  if (input === 'Url') { key(r, '/'); key(r, '.'); }
  key(r, ' ', 'space').textContent = L('espace', 'space');
  const go = { Done: 'OK', Next: L('suivant', 'next'), Go: L('accéder', 'go'), Search: L('rechercher', 'search'), Send: L('envoyer', 'send') }[ret] || (w?.kind === 'SearchField' ? L('rechercher', 'search') : L('retour', 'return'));
  key(r, go, 'mod go', () => type('\n'));
}

// ── Autour de l'appareil ────────────────────────────────────────────────

/// Écran d'accueil : l'application passe en arrière-plan.
function goHome(on) {
  away?.remove();
  const was = away;
  away = null;
  if (on) {
    away = $('div', 'layer', screenEl);
    away.style.cssText = 'z-index:58;background:linear-gradient(160deg,#355c9c,#8a6fb0 60%,#d99a86);display:grid;place-items:center;color:#fff';
    const b = button('', away, '', () => goHome(false));
    b.style.cssText = 'padding:20px;font-size:15px;text-align:center';
    b.textContent = L('Application en arrière-plan. Toucher pour y revenir.', 'App in the background. Tap to return.');
  }
  if (!!was !== on) { if (on) document.activeElement?.blur(); sim('suspend', on); }
}

const SIZES = [[.82, 'XS'], [.88, 'S'], [.94, 'M'], [1, 'L'], [1.12, 'XL'], [1.24, 'XXL'], [1.35, 'XXXL'], [1.65, 'AX1'], [1.94, 'AX2'], [2.35, 'AX3'], [2.76, 'AX4'], [3.12, 'AX5']];
function tools() {
  const t = document.getElementById('tools'), s = S.screen;
  if (t.contains(document.activeElement) && document.activeElement.matches('select:open')) return;
  const had = document.activeElement?.dataset?.tool;
  t.replaceChildren();
  $('h1', '', t, L('Simulateur d\'iPhone', 'iPhone simulator'));
  const choice = (title, list, value, f, tool) => {
    const l = $('label', '', t, title), e = $('select', '', l);
    e.dataset.tool = tool;
    for (const [v, n] of list) { const o = $('option', '', e, n); o.value = v; o.selected = String(v) === String(value); }
    e.onchange = () => f(e.value);
  };
  const check = (title, on, f, tool) => {
    const l = $('label', 'toggle', t), i = $('input', '', l);
    i.type = 'checkbox';
    i.checked = on;
    i.dataset.tool = tool;
    l.append(title);
    i.onchange = () => f(i.checked);
  };
  choice(L('Appareil', 'Device'), s.devices, s.device, v => sim('device', v), 'device');
  choice(L('Taille du texte', 'Text size'), SIZES, s.textScale, v => sim('textScale', +v), 'text');
  const r = $('div', 'row', t);
  const act = (n, f, tool) => { const b = button('', r, '', f); b.textContent = n; b.dataset.tool = tool; };
  act(L('Pivoter', 'Rotate'), () => sim('rotate'), 'rotate');
  act(L('Accueil', 'Home'), () => goHome(!away), 'home');
  check(L('Mode sombre', 'Dark mode'), s.deviceDark, v => sim('dark', v), 'dark');
  check(L('Contraste élevé', 'Increase contrast'), s.highContrast, v => sim('highContrast', v), 'contrast');
  check(L('Réduire les animations', 'Reduce motion'), s.reducedMotion, v => sim('reducedMotion', v), 'motion');
  check(L('Clavier à l\'écran', 'On-screen keyboard'), keyboardOn, v => { keyboardOn = v; focused(); }, 'keyboard');
  check(L('Contours', 'Outlines'), screenEl.classList.contains('frames'), v => screenEl.classList.toggle('frames', v), 'frames');
  check('Journal', !journal.hidden, v => { journal.hidden = !v; fit(); }, 'journal');
  $('p', '', t, L('Votre application tourne sur cet ordinateur. Mise en page et tailles suivent des mesures d\'iOS ' + S.releve.appareil.ios + ' ; les icônes et le rendu exact restent à vérifier sur un iPhone.',
    'Your app runs on this computer. Layout and sizes follow iOS ' + S.releve.appareil.ios + ' measurements; icons and exact rendering still need checking on an iPhone.'));
  if (had) t.querySelector(`[data-tool="${had}"]`)?.focus();
}
setInterval(() => { const t = document.querySelector('#status .time'); if (t) t.textContent = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }); }, 5000);

async function start() {
  S.releve = await (await fetch('releve.json')).json();
  // Les polices d'abord : les largeurs se mesurent avec.
  await Promise.all([400, 600, 700].map(w => document.fonts.load(`${w} 17px "Inter NUI"`)));
  const flow = new EventSource('flux');
  flow.onopen = () => document.getElementById('lost')?.remove();
  flow.onmessage = e => receive(JSON.parse(e.data));
  flow.onerror = () => {
    if (document.getElementById('lost')) return;
    const d = $('div', '', screenEl, L('L\'application s\'est arrêtée. La page reprendra si elle redémarre à la même adresse.', 'The app has stopped. This page resumes if it restarts at the same address.'));
    d.id = 'lost';
  };
}
start();
