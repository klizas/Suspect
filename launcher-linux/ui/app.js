// SPDX-License-Identifier: GPL-3.0-or-later
// The window. Plain DOM: text always goes in as text, never as markup.
'use strict';
const T = window.__TAURI__;
const win = T.window.getCurrentWindow();
const $ = (id) => document.getElementById(id);

// ---- words ----

// Windows' language until the settings are read.
const languageNames = {
  en: 'English', es: 'Español', fr: 'Français', pt: 'Português (Brasil)', ru: 'Русский',
  de: 'Deutsch', ro: 'Română', ar: 'العربية', it: 'Italiano', tr: 'Türkçe',
  pl: 'Polski', zh: '简体中文', ja: '日本語',
};
let lang;
function applyLanguage(locale) {
  const code = String(locale || '').toLowerCase().split(/[-_]/)[0];
  lang = Object.hasOwn(languageNames, code) ? code : 'en';
  document.documentElement.lang = lang === 'zh' ? 'zh-Hans' : lang === 'pt' ? 'pt-BR' : lang;
  document.documentElement.dir = lang === 'ar' ? 'rtl' : 'ltr';
}
applyLanguage(navigator.language);
const S = { page: 'play', boot: null, checks: [], engine: { state: 'idle' }, down: null, update: null, updateError: '', picked: new Set() };

function say(key, ...args) {
  const pair = TEXT[key];
  if (!pair) return key;
  return (window.SUSPECT_LOCALES?.[lang]?.[key] || pair[lang === 'es' ? 1 : 0]).replace(/\{(\d)\}/g, (_, i) => args[i] ?? '');
}
const has = (key) => key in TEXT;
const num = (v, digits = 0) => (v == null ? '-' : Number(v).toLocaleString(lang === 'en' ? 'en-GB' : document.documentElement.lang, { minimumFractionDigits: digits, maximumFractionDigits: digits }));
const gb = (mb) => num(mb / 1024, mb % 1024 && mb < 102400 ? 1 : 0);
const bytes = (n) => (n == null ? '-' : n >= 1 << 30 ? `${num(n / 2 ** 30, 1)} GB` : n >= 1 << 20 ? `${num(n / 2 ** 20)} MB` : `${num(n / 1024)} KB`);
const when = (s) => (s ? new Date(s * 1000).toLocaleString(lang === 'en' ? 'en-GB' : document.documentElement.lang, { dateStyle: 'medium', timeStyle: 'short' }) : '-');
const words = (o) => (o && (o[lang] || o.en)) || '';
const value = (v) => (has(`v_${v}`) ? say(`v_${v}`) : v);

function errorText(e) {
  const text = String(e?.message ?? e);
  const at = text.indexOf(':');
  const code = at > 0 ? text.slice(0, at) : text;
  const key = S.boot?.os === 'linux' && has(`e_${code}_linux`) ? `e_${code}_linux` : `e_${code}`;
  return has(key) && code ? say(key, at > 0 ? text.slice(at + 1) : '') : say('e_', text);
}

// ---- DOM ----

function h(tag, attrs, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'class') el.className = v;
    else if (k === 'value' || k === 'checked' || k === 'disabled') el[k] = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  el.append(...children.flat(3).filter((c) => c != null && c !== false));
  return el;
}

const ICONS = {
  play: 'M7 4.5v15l12-7.5z', graphics: 'M3 5h18v11H3zM9 20h6M12 16v4', nvidia: 'M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4',
  proton: 'M12 12h.01M5.3 5.3a9.5 3.8 45 1 0 13.4 13.4a9.5 3.8 45 1 0-13.4-13.4M18.7 5.3a9.5 3.8-45 1 0-13.4 13.4a9.5 3.8-45 1 0 13.4-13.4',
  performance: 'M4 17a8 8 0 1 1 16 0M12 17l4-6', mods: 'M4 4h7v7H4zM4 13h7v7H4zM13 13h7v7h-7zM16.5 4v7M13 7.5h7', bench: 'M5 20V10M12 20V4M19 20v-7', saves: 'M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6',
  storage: 'M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3zM4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3', versions: 'M12 3l9 5-9 5-9-5zM3 12l9 5 9-5M3 16l9 5 9-5',
  diag: 'M3 12h4l3-8 4 16 3-8h4', news: 'M4 5h13v14H6a2 2 0 0 1-2-2zM17 9h3v8a2 2 0 0 1-2 2M7 9h7M7 13h7M7 16h4', settings: 'M4 7h10M18 7h2M4 17h2M10 17h10M14 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0M6 17a2 2 0 1 0 4 0 2 2 0 1 0-4 0',
  discord: 'M4 5h16v11H11l-5 4v-4H4zM9 10.5h.01M12 10.5h.01M15 10.5h.01', ok: 'M4 12.5l5 5L20 6.5', info: 'M12 11v6M12 7h.01M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0', warn: 'M12 4l9 16H3zM12 10v5M12 17.5h.01', block: 'M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M8 8l8 8M16 8l-8 8', no: 'M6 12h12',
};
function icon(name) {
  const NS = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(NS, 'path');
  path.setAttribute('d', ICONS[name]);
  svg.append(path);
  return svg;
}

const btn = (text, onclick, cls = '', more = {}) => h('button', { type: 'button', class: `btn ${cls}`, onclick, ...more }, text);
const panel = (title, sub, ...rest) => h('section', { class: 'panel' }, title && h('h2', null, title), sub && h('p', { class: 'sub' }, sub), rest);
const head = (key, ...actions) => h('div', { class: 'head' }, h('div', null, h('h1', null, say(`nav_${key}`)), has(`${key}_sub`) && h('p', null, say(`${key}_sub`))), actions.length ? h('div', { class: 'row-flex' }, actions) : null);

function toast(text, bad) {
  const el = h('div', { class: `toast ${bad ? 'bad' : ''}` }, text);
  $('toasts').append(el);
  setTimeout(() => el.remove(), bad ? 9000 : 3200);
}

/** A question in the window's own dialog. Resolves to true/false, or with `input` to the text/null. */
function dialog(text, { input, yes = say('ok'), no = say('cancel'), danger } = {}) {
  return new Promise((resolve) => {
    const before = document.activeElement;
    const field = input != null ? h('input', { type: 'text', value: input, maxlength: 48, 'aria-label': text }) : null;
    const end = (answer) => {
      $('modal').hidden = true;
      $('modal').replaceChildren();
      document.removeEventListener('keydown', keys);
      before?.focus?.();
      resolve(answer);
    };
    const go = () => end(field ? field.value.trim() : true);
    const stop = () => end(field ? null : false);
    const keys = (e) => {
      if (e.key === 'Escape') stop();
      if (e.key === 'Enter' && field) go();
    };
    const first = btn(no, stop);
    $('modal').replaceChildren(h('div', { class: 'dialog', role: 'dialog', 'aria-modal': 'true', 'aria-label': text }, h('p', null, text), field, h('div', { class: 'row-flex' }, first, btn(yes, go, danger ? 'danger' : 'primary'))));
    $('modal').hidden = false;
    document.addEventListener('keydown', keys);
    (field || first).focus();
  });
}
async function ask(text, options) {
  return dialog(text, options);
}

const call = (name, args) => T.core.invoke(name, args);
/** Runs a command; its error is shown. Undefined when it failed. */
async function attempt(name, args) {
  try {
    return (await call(name, args)) ?? null;
  } catch (e) {
    toast(errorText(e), true);
    return undefined;
  }
}

// ---- state ----

const cfg = () => S.boot.config;
async function reload(again = false) {
  const b = await attempt('boot', { again });
  if (b) S.boot = b;
  applyLanguage(b?.config.lang || S.boot?.windows_lang || 'en');
  return b;
}
async function refreshChecks() {
  S.checks = (await attempt('get_checks')) || [];
}
async function save(change) {
  change(cfg());
  const kept = await attempt('save_config', { config: cfg() });
  if (kept) S.boot.config = kept;
}
/** Saves and draws again what depends on it. */
async function saveAndReload(change) {
  await save(change);
  await reload();
  draw();
}

// ---- the options ----

/** `withDefault` null: no "as in the game" entry. */
function choice(current, values, label, onpick, withDefault = say('as_game')) {
  const all = [...(withDefault === null ? [] : [['', withDefault]]), ...values.map((v) => [v, label(v)])];
  if (all.length <= 5) {
    const seg = h('div', { class: 'seg', role: 'group' });
    seg.append(...all.map(([v, text]) => h('button', {
      type: 'button', class: v === '' ? 'def' : '', 'aria-pressed': String(v === (current || '')),
      onclick: (e) => {
        for (const b of seg.children) b.setAttribute('aria-pressed', String(b === e.currentTarget));
        onpick(v);
      },
    }, text)));
    return seg;
  }
  return h('select', { onchange: (e) => onpick(e.target.value) }, all.map(([v, text]) => h('option', { value: v, selected: v === (current || '') }, text)));
}

function optionRow(name, hint, control, isSet) {
  const label = h('div', null, h('div', { class: 'name' }, name), hint && h('div', { class: 'hint' }, hint));
  control.setAttribute('aria-label', name);
  return h('div', { class: `opt ${isSet ? 'set' : ''}` }, label, control);
}

/** What a frame generation count gives on this card ('': what it says), as `options::generation` puts it. */
const fgNote = (v) => S.boot.options.find((o) => o.key === 'frame_generation')?.notes?.[v] || '';

/** A value as shown; an output size with its shape ("3440x1440 · 21:9"), a frame generation count with what it gives. */
function optionValue(key) {
  return (v) => {
    if (v === 'default') return say('v_default');
    if (key === 'resolution' && S.boot.screen.sizes[v]) return `${v} · ${S.boot.screen.sizes[v]}`;
    if (key === 'frame_generation' && fgNote(v)) return `${value(v)} · ${say(`fgn_${fgNote(v)}`)}`;
    return value(v);
  };
}

/** What generates the frames on this card, and up to what count. */
function fgHint() {
  const b = S.boot;
  const f = b.pc.features;
  if (f.frame_generation >= 6) return say('fg_rtx50');
  if (f.frame_generation_why === 'hags') return say('fg_hags');
  if (b.mfg_unlocker?.there) return [f.frame_generation >= 2 && say('fg_rtx40_own'), say('fg_unlocked')].filter(Boolean).join(' ');
  return say(f.frame_generation >= 2 ? 'fg_rtx40' : 'fg_fsr');
}

/** What a row's words say of this card in particular. */
function cardHint(key) {
  if (key === 'frame_generation') return fgHint();
  if (key === 'neural_rendering' && S.boot.pc.features.neural_rendering === 'driver') return say('nr_driver');
  return '';
}

/** What the game's own file holds for a row left "as in the game": what the next start uses. */
function inGame(key) {
  const g = S.boot.in_game;
  const v = g.values[key];
  return v == null ? '' : say(g.profile.includes(key) ? 'in_game_profile' : 'in_game_now', optionValue(key)(v));
}

/** Why a row cannot do its work with what is set now, by the engine's own rules (null: it can). */
function blocked(key) {
  const b = S.boot;
  const upscaler = cfg().options.upscaler || b.in_game.values.upscaler || 'default';
  const missing = b.nvidia_files?.missing || [];
  if (key === 'ray_reconstruction') {
    if (!['dlss', 'default'].includes(upscaler)) return 'why_rr_upscaler';
    if (['dlss/nvngx_dlss.dll', 'dlss/nvngx_dlssd.dll'].some((f) => missing.includes(f))) return 'why_rr_files';
  }
  if (key === 'neural_rendering' || key === 'neural_rendering_scale') {
    if (upscaler === 'off') return 'why_nr_upscaler';
    if (!b.neural_model) return 'why_nr_model';
  }
  if (key === 'frame_generation') {
    if (upscaler === 'off') return 'why_fg_upscaler';
    // Where FSR generates (no NVIDIA generation here), its runtime comes with the engine.
    if (fgNote('2x') === 'fsr' && b.chosen && !b.fsr_runtime) return 'why_fg_fsr_files';
  }
  return null;
}

/** The Ultrawide row's words: the screen, and what the choice `pick` does at the next start. */
function ultrawideHint(pick) {
  const s = S.boot.screen;
  const parts = [s.aspect ? say('uw_screen', `${s.width} × ${s.height}`, s.aspect) : say('uw_no_screen'), say('uw_supported')];
  const will = s.will[pick];
  if (will === 'shape') parts.push(say('uw_shape', optionValue('resolution')(s.size)));
  else if (will === 'wide') parts.push(say('uw_will_on'));
  else if (pick === 'auto' && s.aspect) parts.push(say(s.wide ? 'uw_auto_picked' : 'uw_auto_flat'));
  else parts.push(say('uw_will_off'));
  return parts.join(' ');
}

/** Rows whose choice changes what other rows of the window say. */
const REDRAWS = ['resolution', 'upscaler', 'neural_rendering'];

/** A row that is on but will not do all it says is marked; its words say why. */
function markBlocked(row, key) {
  row.querySelector('.name .tag')?.remove();
  const of = key === 'neural_rendering_scale' ? 'neural_rendering' : key;
  const now = cfg().options[of] || S.boot.in_game.values[of];
  const on = key === 'frame_generation' ? !!now && !['off', 'default'].includes(now) : now === 'on';
  if (!on) return;
  let tag = blocked(key) ? 'why_tag' : '';
  if (!tag && key === 'frame_generation' && fgNote(now) === 'stays_2x') tag = 'fg_tag_2x';
  if (!tag && of === 'neural_rendering' && S.boot.pc.features.neural_rendering === 'driver') tag = 'nr_tag_driver';
  if (tag) row.querySelector('.name').append(' ', h('span', { class: 'tag warn' }, say(tag)));
}

function gameOption(o) {
  const set = o.key in cfg().options;
  const wide = o.key === 'ultrawide';
  // The ultrawide row always shows a value: the game's when nothing is chosen here.
  const current = wide ? cfg().options[o.key] || S.boot.in_game.values[o.key] : cfg().options[o.key];
  const hintText = () => {
    const why = blocked(o.key);
    const words = [wide ? ultrawideHint(cfg().options[o.key] || S.boot.in_game.values[o.key]) : has(`h_${o.key}`) && say(`h_${o.key}`), cardHint(o.key), !wide && !(o.key in cfg().options) && inGame(o.key), why && say(why)];
    return words.filter(Boolean).join(' ');
  };
  const row = optionRow(say(`o_${o.key}`), hintText() || null, choice(current, o.values, optionValue(o.key), async (v) => {
    row.classList.toggle('set', v !== '');
    await save((c) => {
      if (v) c.options[o.key] = v;
      else delete c.options[o.key];
    });
    if (REDRAWS.includes(o.key)) {
      await reload();
      draw();
      return;
    }
    const text = hintText();
    let hint = row.querySelector('.hint');
    if (!hint && text) row.firstChild.append(hint = h('div', { class: 'hint' }));
    if (hint) hint.textContent = text;
    markBlocked(row, o.key);
  }, wide ? null : say('as_game')), set);
  markBlocked(row, o.key);
  return row;
}

/** `more`: rows of the launcher's own put after a group's game menu rows ({group: () => rows}). */
function optionPanels(page, more = {}) {
  const groups = new Map();
  for (const o of S.boot.options.filter((o) => o.page === page)) {
    if (!groups.has(o.group)) groups.set(o.group, []);
    groups.get(o.group).push(o);
  }
  return [...groups].map(([g, rows]) => panel(say(`g_${g}`), null, rows.map(gameOption), more[g]?.()));
}

/** The player's own MFG Unlocker (`unlocker.rs`): a file they downloaded themselves; this launcher neither ships nor downloads it. */
function unlockerRow() {
  const u = S.boot.mfg_unlocker;
  const choose = async () => {
    const path = await T.dialog.open({ filters: [{ name: 'DLL', extensions: ['dll'] }] });
    if (path && (await attempt('mfg_unlocker_set', { path })) !== undefined) {
      await reload();
      draw();
    }
  };
  const control = h('div', { class: 'row-flex' }, btn(say(u ? 'mfg_change' : 'mfg_choose'), choose), u && btn(say('mfg_remove'), () => saveAndReload((c) => { c.mfg_unlocker = ''; }), 'quiet'));
  const row = optionRow(say('o_mfg_unlocker'), say('h_mfg_unlocker'), control, !!u?.there);
  if (u) {
    row.querySelector('.name').append(' ', h('span', { class: `tag ${u.there ? 'on' : 'warn'}` }, say(u.there ? 'mfg_on' : 'mfg_gone')));
    row.firstChild.append(...[h('p', { class: 'path', style: 'margin-top:6px' }, u.path), u.there && h('p', { class: 'path' }, `SHA-256 ${u.sha256}`),
      h('div', { class: 'hint' }, u.there ? (u.signed ? say('mfg_signed', u.signer || '-') : say(S.boot.os === 'linux' ? 'mfg_unchecked' : 'mfg_unsigned')) : errorText(u.why))].filter(Boolean));
  }
  return row;
}

function resetButton(page) {
  return btn(say('reset_page'), () => saveAndReload((c) => {
    for (const o of S.boot.options.filter((o) => o.page === page)) delete c.options[o.key];
    if (page === 'graphics') c.picture = '';
  }), 'quiet');
}

const toggle = (key, name, sub) => optionRow(say(name), sub && say(sub), h('input', { type: 'checkbox', class: 'switch', checked: cfg()[key], onchange: (e) => save((c) => { c[key] = e.target.checked; }) }));

// ---- pages ----

const PAGES = {};

const working = () => ['preparing', 'running'].includes(S.engine.state) || S.boot.running === 'suspect';

function eta(s) {
  if (s == null) return '';
  return say('eta', s >= 90 ? say('minutes', Math.round(s / 60)) : say('seconds', s));
}

/** Without the driver's profile an NVIDIA card may be lost in the middle of a game: offered before the
 * first start of this run, and the game starts whatever the answer is. */
async function offerProfile() {
  if (S.profileOffered || S.checks.find((c) => c.code === 'driver_profile')?.level !== 'warn') return;
  S.profileOffered = true;
  if (!(await ask(say('driver_profile_q'), { yes: say('driver_profile_do'), no: say('driver_profile_skip') }))) return;
  if ((await attempt('driver_profile')) !== undefined) toast(say('driver_profile_done'));
  await refreshChecks();
}

async function doPlay(safe, quick = false) {
  if (!quick) S.quick = null;
  await offerProfile();
  S.engine = { state: 'preparing', stage: '' };
  draw();
  if ((await attempt('play', { safe })) === undefined) {
    S.engine = { state: 'idle' };
    draw();
  }
}

/** The last settings the engine played well with; the former ones are kept beside them. */
async function backToStable() {
  if (!(await ask(say('stable_q', when(S.boot.stable)), { yes: say('stable_go') }))) return;
  if ((await attempt('stable_restore')) === undefined) return;
  await reload();
  toast(say('stable_done'));
  draw();
}

async function chooseGame() {
  const path = await T.dialog.open({ directory: true });
  if (path && (await attempt('set_game', { path })) !== undefined) {
    await reload();
    await refreshChecks();
    draw();
  }
}

function playButton() {
  const b = S.boot;
  const e = S.engine;
  const blocked = S.checks.some((c) => c.level === 'block');
  if (e.state === 'preparing') {
    const pct = e.total ? (100 * e.done) / e.total : 0;
    return [h('button', { class: 'play', disabled: true }, h('i', { class: 'fill', style: `width:${pct}%` }), h('span', null, say('preparing'))),
      h('div', { class: 'progress' },
        h('div', { class: 'spread note num' }, h('span', null, `${say(`stage_${e.stage || ''}`)}${e.total ? `: ${num(e.done)} / ${num(e.total)}` : e.done ? `: ${num(e.done)}` : ''}`), h('span', null, eta(e.eta_s))),
        h('div', { class: 'spread' }, h('div', { class: 'meter', style: 'flex:1' }, h('i', { style: `width:${pct}%` })), btn(say('cancel'), () => attempt('cancel_prepare'), 'quiet')))];
  }
  if (working()) return [h('button', { class: 'play', disabled: true }, h('span', null, say('playing')))];
  if (!b.game_ok) return [h('button', { class: 'play', onclick: chooseGame }, h('span', null, say('choose_game')))];
  if (!b.chosen && S.down) return [h('button', { class: 'play', disabled: true }, h('span', null, say('v_getting'))), downPanel()];
  if (!b.chosen && b.engine_online) return [h('button', { class: 'play', onclick: getEngine }, h('span', null, say('v_get')))];
  if (!b.chosen) return [h('button', { class: 'play', onclick: () => go('versions') }, h('span', null, say('go_versions')))];
  return [h('button', { class: 'play', disabled: blocked, onclick: () => doPlay(false) }, icon('play'), h('span', null, say('play')))];
}

function playText() {
  const b = S.boot;
  if (S.engine.state === 'preparing') return say('play_first');
  if (working()) return say('play_running');
  if (!b.game_ok) return say('play_no_game');
  if (!b.chosen) return b.engine_online ? say('play_get_engine', bytes(b.engine_online.size)) : say('play_no_engine');
  if (S.checks.some((c) => c.level === 'block')) return say('play_blocked');
  return b.prepared ? say('play_ready') : say('play_first');
}

function checkLine(c) {
  let key = `c_${c.code}`;
  if (c.level === 'ok' && has(`${key}_ok`)) key += '_ok';
  if (c.level === 'warn' && has(`${key}_low`)) key += '_low';
  return h('li', { class: `${c.level}-c` }, icon(c.level), h('span', null, say(key, c.value)));
}

function fact(list, name, text) {
  if (text) list.push(h('dt', null, name), h('dd', null, text));
}

function pcPanel() {
  const { pc } = S.boot;
  const c = pc.card;
  const rows = [];
  if (c) {
    fact(rows, say('pc_arch'), c.arch_name);
    fact(rows, say('pc_class'), `${S.boot.effective_tier}${S.boot.effective_tier === 24 ? '+' : ''} GB`);
    fact(rows, say('pc_driver'), c.driver);
  }
  fact(rows, say('pc_screen'), pc.width ? `${pc.width} × ${pc.height}${pc.refresh ? `, ${pc.refresh} Hz` : ''}` : '');
  fact(rows, say('pc_cpu'), pc.cpu);
  fact(rows, '', pc.cores ? say('pc_cores', pc.cores, pc.threads) : '');
  fact(rows, say('pc_ram'), pc.ram_mb ? say('pc_free', gb(pc.ram_mb), gb(pc.free_ram_mb)) : '');
  return panel(c ? c.name.replace('NVIDIA ', '') : say('your_pc'), null,
    c && h('div', { style: 'margin:10px 0 16px' },
      h('div', { class: 'meter', role: 'img', 'aria-label': say('pc_budget', gb(c.budget_mb), gb(c.vram_mb)) }, h('i', { style: `width:${Math.min(100, (100 * c.budget_mb) / (c.vram_mb || 1))}%` })),
      h('p', { class: 'note num', style: 'margin-top:6px' }, say('pc_budget', gb(c.budget_mb), gb(c.vram_mb)))),
    h('dl', { class: 'facts' }, rows), pc.hybrid && h('p', { class: 'note', style: 'margin-top:12px' }, say('pc_hybrid')));
}

const stat = (name, text) => h('div', { class: 'stat' }, h('b', null, text), h('span', null, name));
const realFps = (s) => s.stats?.avg_fps ?? s.summary.real_fps;

function lastPanel(s) {
  if (!s) return panel(say('last_session'), say('no_session_yet'));
  const p = panel(say('last_session'), `${when(s.id)} · ${say(`end_${s.outcome}`)}`, h('div', { class: 'stats' },
    stat(say('m_real_fps'), num(realFps(s), 1)), stat(say('m_low1'), num(s.stats?.low1_fps, 1)), stat(say('m_p95_ms'), s.stats ? `${num(s.stats.p95_ms, 1)} ms` : '-'),
    stat(say('m_vram'), s.summary.vram_peak_mb ? `${gb(s.summary.vram_peak_mb)} GB` : '-')));
  p.append(h('div', { style: 'margin-top:14px' }, btn(say('nav_diag'), () => { S.open = s.id; go('diag'); })));
  return p;
}

PAGES.play = async () => {
  const b = S.boot;
  const sessions = (await attempt('session_list')) || [];
  const bad = b.last_bad && !working() && b.game_ok && b.chosen;
  return [
    h('section', { class: 'hero' },
      h('div', { class: 'hero-copy' },
        h('div', { class: 'edition' }, 'NVIDIA Edition'),
        h('h1', null, h('span', null, 'VIctory '), 'Suspect'),
        h('p', { class: 'sub', id: 'play-text' }, playText()),
        h('div', { id: 'play-slot' }, playButton())),
      b.chosen && h('button', { type: 'button', class: 'engine-link', onclick: () => go('versions') },
        say('engine'), ' ', b.chosen, icon('versions'))),
    S.quick && h('div', { class: `callout ${S.quick === 'prepare_first' ? '' : 'bad'}`, style: 'margin-top:16px' }, h('span', null, S.quick === 'prepare_first' ? say('quick_prepare') : say('quick_failed', errorText(S.quick)))),
    bad && b.descriptor_heap_advice && h('div', { class: 'callout bad', style: 'margin-top:16px' }, h('span', null, say('ad_descriptor_heap')), h('div', { class: 'row-flex', style: 'flex-shrink:0' }, btn(say('nav_proton'), () => go('proton')))),
    bad && h('div', { class: 'callout bad', style: 'margin-top:16px' }, h('span', null, say('play_safe_why', say(`end_${b.last_bad.outcome}`).toLowerCase())), h('div', { class: 'row-flex', style: 'flex-shrink:0' }, b.stable && btn(say('stable_go'), backToStable, 'quiet'), btn(say('play_safe'), () => doPlay(true)))),
    h('div', { class: 'cols dashboard' },
      h('section', { class: 'panel' }, h('h2', null, say('before_play')), h('ul', { class: 'checks' }, S.checks.map(checkLine)),
        b.chosen && b.game_ok && !b.prepared && !working() && h('div', { style: 'margin-top:16px' }, btn(say('prepare_now'), async () => {
          S.engine = { state: 'preparing', stage: '' };
          draw();
          if ((await attempt('prepare')) === undefined) S.engine = { state: 'idle' };
        }))),
      pcPanel(), lastPanel(sessions[0])),
  ];
};

PAGES.graphics = async () => {
  const b = S.boot;
  const s = b.suggestion;
  const cards = ['', ...b.pictures].map((p) => h('button', {
    type: 'button', class: 'card', 'aria-pressed': String(p === cfg().picture),
    onclick: async (e) => {
      for (const c of e.currentTarget.parentNode.children) c.setAttribute('aria-pressed', String(c === e.currentTarget));
      // The rows a profile sets say so: drawn again with it.
      await saveAndReload((c) => { c.picture = p; });
    },
  }, h('b', null, say(`p_${p}`)), h('span', null, say(`pd_${p}`))));
  const filePicture = b.in_game.values.picture_mode;
  const list = [say(`p_${s.picture}`), ...s.options.map(([k, v]) => `${say(`o_${k}`)}: ${value(v)}`)].join(', ');
  return [head('graphics', resetButton('graphics')), h('div', { class: 'stack' },
    b.pc.card && h('section', { class: 'panel spread' }, h('div', null, h('h2', null, say('suggested', s.tier)), h('p', { class: 'sub' }, list), h('p', { class: 'note', style: 'margin-top:4px' }, say('suggested_sub'))),
      btn(say('apply'), async () => {
        await saveAndReload((c) => {
          c.picture = s.picture;
          for (const [k, v] of s.options) c.options[k] = v;
        });
        toast(say('applied'));
      }, 'primary')),
    panel(say('profile'), say('profile_sub'), h('div', { class: 'cards' }, cards),
      !cfg().picture && filePicture && h('p', { class: 'note', style: 'margin-top:10px' }, say('in_game_now', say(`p_${filePicture}`)))), optionPanels('graphics'))];
};

async function addFiles(directory) {
  const path = await T.dialog.open(directory ? { directory: true } : { filters: [{ name: 'ZIP', extensions: ['zip'] }] });
  const now = path && (await attempt('nvidia_files_add', { path }));
  if (now) {
    toast(now.missing.length ? say('files_state', now.present, now.total) : say('done'), now.missing.length > 0);
    await reload();
    draw();
  }
}

PAGES.nvidia = async () => {
  const b = S.boot;
  const f = b.pc.features;
  const n = b.nvidia_files;
  const files = n && n.present === n.total;
  // Named only when some are there: with none, the steps of `files_sub` say what to do.
  const partial = n && n.present > 0 && n.missing.length > 0;
  // `ready`: the files it needs are there; `need` says which when they are not.
  const cap = (key, works, why, ready = files, need = 'cap_files') => h('div', { class: `cap ${works ? (ready ? 'yes' : 'part') : ''}` }, icon(works ? (ready ? 'ok' : 'warn') : 'no'), h('div', null, h('b', null, say(`cap_${key}`)), h('span', null, works ? say(ready ? 'cap_yes' : need) : why)));
  // NVIDIA's own generation, else FSR's at 2x (every RTX card); more than NVIDIA's limits only through the player's MFG Unlocker.
  const native = f.frame_generation >= 2;
  const hags = f.frame_generation_why === 'hags';
  const unlocked = b.mfg_unlocker?.there && f.dlss && !hags;
  const found = await attempt('import_look');
  const profile = S.checks.find((c) => c.code === 'driver_profile')?.level;
  return [head('nvidia', resetButton('nvidia')), h('div', { class: 'stack' },
    panel(say('caps'), b.pc.card?.name, h('div', { class: 'caps' },
      cap('dlss', f.dlss, say('cap_no')), cap('dlaa', f.dlaa, say('cap_no')), cap('ray_reconstruction', f.ray_reconstruction, say('cap_no')), cap('reflex', f.reflex, say('cap_no')),
      cap('fg', f.dlss, say('cap_no'), native && files, native ? 'cap_files' : hags ? 'cap_fg_hags' : 'cap_fg_fsr'),
      cap('mfg', f.frame_generation >= 3 || unlocked, hags ? say('cap_hags') : say('cap_mfg_why'), f.frame_generation >= 3 && files, f.frame_generation >= 3 ? 'cap_files' : 'cap_mfg_unlocker'),
      cap('dlss5', !!f.neural_rendering, say('cap_no'), b.neural_model && f.neural_rendering === 'native', b.neural_model ? 'cap_nr_driver' : 'cap_nr_model'))),
    f.dlss && panel(say('files'), say('files_sub'), n && h('p', { class: files ? 'good' : '', style: 'margin-bottom:12px' }, say('files_state', n.present, n.total)),
      partial && h('p', { class: 'note', style: 'margin-bottom:12px' }, say('files_missing', n.missing.map((m) => m.split('/').pop()).join(', '))),
      !files && !b.chosen && h('p', { class: 'note', style: 'margin-bottom:12px' }, say('files_need_engine')),
      // NVIDIA's release page opens in the player's browser; the launcher downloads nothing (`link`).
      !files && h('div', { class: 'row-flex' }, !b.chosen && btn(say('go_versions'), () => go('versions'), 'primary'), btn(say('files_sdk_page'), () => attempt('open_link', { which: 'streamline' })),
        btn(say('files_zip'), () => addFiles(false), b.chosen ? 'primary' : '', { disabled: !b.chosen }), btn(say('files_folder'), () => addFiles(true), '', { disabled: !b.chosen }),
        found?.nvidia_files && btn(say('files_bogdy'), async () => {
          if (await attempt('import_bring', { parts: ['nvidia'] })) toast(say('done'));
          await reload();
          draw();
        }, '', { disabled: !b.chosen }))),
    optionPanels('nvidia', { fg: unlockerRow }),
    b.os !== 'linux' && panel(say('driver_profile'), say('driver_profile_sub'),
      profile && h('p', { class: profile === 'ok' ? 'good' : '', style: 'margin-bottom:12px' }, say(profile === 'ok' ? 'driver_profile_is' : 'driver_profile_not')),
      profile !== 'ok' && btn(say('driver_profile_do'), async () => {
        if ((await attempt('driver_profile')) !== undefined) toast(say('driver_profile_done'));
        await refreshChecks();
        draw();
      }, profile ? 'primary' : '', { disabled: !b.chosen })),
    // Intel's XeSS is the game menu's choice only, never a row here (`options.rs`): where its files go.
    // The launcher sets no SUSPECT_XESS_PATH, so the engine looks in `xess\` beside its program.
    panel(say('v_xess'), say('xess_note'), b.chosen && h('p', { class: 'path', style: 'margin-bottom:12px' }, [b.home, 'versions', b.chosen, 'xess'].join(b.os === 'linux' ? '/' : '\\')),
      b.chosen && btn(say('open_folder'), () => attempt('open_folder', { which: 'versions' }), 'quiet')))];
};

function vramPanel() {
  const v = cfg().vram;
  const set = (change) => save((c) => change(c.vram));
  const number = (key) => optionRow(say(`vram_${key}`), null, h('input', { type: 'number', min: 0, step: 1, value: v[key], onchange: (e) => set((x) => { x[key] = Math.max(0, Math.round(Number(e.target.value) || 0)); }) }));
  const seg = h('div', { class: 'seg', style: 'margin-bottom:12px' }, ['auto', 'engine', 'custom'].map((p) => h('button', { type: 'button', 'aria-pressed': String(v.profile === p), onclick: () => saveAndReload((c) => { c.vram.profile = p; }) }, say(`vram_${p}`))));
  return panel(say('vram'), say('vram_sub'), seg, h('p', null, say(`vram_${v.profile}_d`)), h('p', { class: 'note', style: 'margin-top:6px' }, say('vram_effective', S.boot.effective_tier)),
    v.profile === 'custom' && h('div', { style: 'margin-top:10px' }, optionRow(say('vram_guard'), null, h('input', { type: 'checkbox', class: 'switch', checked: v.guard, onchange: (e) => set((x) => { x.guard = e.target.checked; }) })),
      ['target_pct', 'kept_mips_mb', 'stream_budget_mb', 'card_budget_mb', 'inflate_cache_mb'].map(number)));
}

PAGES.performance = async () => {
  const aim = { fps: 'on', stutter: '', vram: '', stability: 'warn' };
  return [head('performance', resetButton('performance')), h('div', { class: 'stack' }, optionPanels('performance'), vramPanel(), profilePanel(),
    panel(say('exp'), say('exp_sub'), S.boot.experiments.map((x) => {
      const control = choice(cfg().experiments[x.key], x.values, (v) => (has(`ev_${v}`) ? say(`ev_${v}`) : `${v} ms`), async (v) => {
        row.classList.toggle('set', v !== '');
        await save((c) => {
          if (v) c.experiments[x.key] = v;
          else delete c.experiments[x.key];
        });
      }, say('exp_off'));
      const row = optionRow(say(`x_${x.key}`), say(`xd_${x.key}`), control, x.key in cfg().experiments);
      row.querySelector('.name').append(' ', h('span', { class: `tag ${aim[x.aim]}` }, say(`aim_${x.aim}`)));
      if (x.since) row.querySelector('.name').append(' ', h('span', { class: 'tag' }, say('exp_since', x.since)));
      return row;
    })))];
};

// ---- benchmarks ----

// Whether engine version `v` (1.0.1, 1.0.0-beta.2) is `since` or later; a pre-release comes before its release.
function versionAtLeast(v, since) {
  const [core, pre] = String(v || '').split('-');
  const a = core.split('.').map((n) => Number(n) || 0), b = since.split('.').map((n) => Number(n) || 0);
  for (let i = 0; i < 3; i++) if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) > (b[i] || 0);
  return !pre;
}

// ---- the performance profiles (`engine::PROFILES`) ----

// Every switch any profile sets.
const profileKeys = () => [...new Set(S.boot.profiles.flatMap((p) => Object.keys(p.set)))];
// The profile the player's experiments make ("current" with none of them); null for another mix.
function profileNow() {
  const ex = cfg().experiments, keys = profileKeys();
  return S.boot.profiles.find((p) => keys.every((k) => (ex[k] || '') === (p.set[k] || '')))?.key ?? null;
}
// The first engine version that reads all of a profile's switches ('' for every one).
const profileSince = (p) => Object.keys(p.set).map((k) => S.boot.experiments.find((e) => e.key === k)?.since || '').reduce((m, s) => (s && (!m || versionAtLeast(s, m)) ? s : m), '');
const chosenVersion = () => S.boot.engines.find((e) => e.tag === S.boot.chosen)?.version;
// A benchmark side: its profile's switches, and the others empty, so that one the player chose is not in that run.
const profileSide = (p) => Object.fromEntries(profileKeys().map((k) => [k, p.set[k] || '']));
const translates = (p) => 'SUSPECT_SHADER_PACK_101' in p.set;

function profilePanel() {
  const now = profileNow();
  const p = S.boot.profiles.find((x) => x.key === now);
  const since = p ? profileSince(p) : '';
  const pick = (key) => saveAndReload((c) => {
    for (const k of profileKeys()) delete c.experiments[k];
    Object.assign(c.experiments, S.boot.profiles.find((x) => x.key === key).set);
  });
  const seg = h('div', { class: 'seg', style: 'margin-bottom:12px' }, S.boot.profiles.map((x) => h('button', { type: 'button', class: x.key === 'current' ? 'def' : '', 'aria-pressed': String(now === x.key), onclick: () => pick(x.key) }, say(`pf_${x.key}`))));
  return panel(say('pf'), say('pf_sub'), seg, h('p', null, now ? say(`pfd_${now}`) : say('pf_custom')),
    p && Object.keys(p.set).length > 0 && h('p', { class: 'note', style: 'margin-top:6px' }, Object.entries(p.set).map(([k, v]) => `${k}=${v}`).join(' ')),
    p && translates(p) && h('p', { class: 'note', style: 'margin-top:6px' }, say('pf_prep')),
    since && !versionAtLeast(chosenVersion(), since) && h('p', { class: 'note', style: 'margin-top:6px;color:var(--warn)' }, say('pf_old', since)));
}

function benchForm() {
  const b = S.boot;
  const f = S.form || (S.form = { what: 'switch', x: b.experiments[0].key, v: b.experiments[0].values[0], pa: 'current', pb: 'shader_pack', order: 'abba', cache: 'warm', rounds: 1, skip_s: 60, length_s: 180, name: '', route: '' });
  const pa = b.profiles.find((p) => p.key === f.pa), pb = b.profiles.find((p) => p.key === f.pb);
  // The switches of a profile reach only an engine that reads them (the launcher leaves them out of an older one).
  const since = [pa, pb].filter(Boolean).map(profileSince).reduce((m, s) => (s && (!m || versionAtLeast(s, m)) ? s : m), '');
  const profileOld = f.what === 'profile' && since && !versionAtLeast(chosenVersion(), since);
  const profileSame = f.what === 'profile' && (!pa || !pb || pa === pb);
  const again = (change) => { change(f); draw(); };
  const seg = (key, values) => h('div', { class: 'seg' }, values.map(([v, text]) => h('button', { type: 'button', 'aria-pressed': String(f[key] === v), onclick: () => again(() => { f[key] = v; }) }, text)));
  const field = (label, control) => h(control.className === 'seg' ? 'div' : 'label', { class: 'field' }, say(label), control);
  const text = (key, ph, wide) => h('label', { class: wide ? 'wide' : '' }, say(`bench_${key}`), h('input', { type: 'text', value: f[key], maxlength: 120, placeholder: ph || '', oninput: (e) => { f[key] = e.target.value; } }));
  const number = (key, label, min, max) => field(label, h('input', { type: 'number', min, max, value: f[key], onchange: (e) => { f[key] = Math.min(max, Math.max(min, Number(e.target.value) || min)); } }));
  const select = (key, label, values) => field(label, h('select', { onchange: (e) => again(() => { f[key] = e.target.value; if (key === 'x') f.v = b.experiments.find((x) => x.key === f.x).values[0]; }) }, values.map(([v, t]) => h('option', { value: v, selected: v === f[key] }, t))));
  const x = b.experiments.find((e) => e.key === f.x);
  const tags = b.engines.map((e) => [e.tag, e.tag]);
  const create = async () => {
    const A = { name: 'A', set: {}, engine: '' };
    const B = { name: 'B', set: {}, engine: '' };
    let title = '';
    if (f.what === 'switch') { B.set[f.x] = f.v; title = say(`x_${f.x}`); }
    if (f.what === 'guard') { A.set.SUSPECT_NV_VRAM_GUARD = '0'; B.set.SUSPECT_NV_VRAM_GUARD = '1'; title = 'VRAM Guard'; }
    if (f.what === 'profile' && pa && pb) { A.set = profileSide(pa); B.set = profileSide(pb); title = `${say(`pf_${pa.key}`)} / ${say(`pf_${pb.key}`)}`; }
    if (f.what === 'engine') { A.engine = f.ea || tags[0]?.[0] || ''; B.engine = f.eb || tags[1]?.[0] || ''; title = `${A.engine} / ${B.engine}`; }
    const plan = { name: f.name.trim() || title, route: f.route.trim(), variants: [A, B], order: f.order, cache: f.cache, skip_s: f.skip_s, length_s: f.length_s };
    if ((await attempt('bench_new', { plan, rounds: f.rounds })) !== undefined) { S.form = null; draw(); }
  };
  return panel(say('bench_new'), null, h('div', { class: 'form' }, text('name'), field('bench_what', seg('what', [['switch', say('bench_w_switch')], ['profile', say('bench_w_profiles')], ['guard', say('bench_w_guard')], ['engine', say('bench_w_engine')]])),
    f.what === 'switch' && select('x', 'bench_w_switch', b.experiments.map((e) => [e.key, say(`x_${e.key}`)])), f.what === 'switch' && x.values.length > 1 && select('v', 'm_change', x.values.map((v) => [v, has(`ev_${v}`) ? say(`ev_${v}`) : `${v} ms`])),
    f.what === 'profile' && [['pa', 'A'], ['pb', 'B']].map(([k, l]) => h('label', null, `${say('bench_w_profile')} ${l}`, h('select', { onchange: (e) => again(() => { f[k] = e.target.value; }) }, b.profiles.map((p) => h('option', { value: p.key, selected: f[k] === p.key }, say(`pf_${p.key}`)))))),
    f.what === 'engine' && [['ea', 'A'], ['eb', 'B']].map(([k, l], i) => h('label', null, `${say('engine')} ${l}`, h('select', { onchange: (e) => { f[k] = e.target.value; } }, tags.map(([v, t], at) => h('option', { value: v, selected: f[k] ? f[k] === v : at === i }, t))))),
    field('bench_order', seg('order', [['abba', 'ABBA'], ['ab', 'AB']])), field('bench_cache', seg('cache', [['warm', say('bench_warm')], ['cold', say('bench_cold')]])),
    number('rounds', 'bench_rounds', 1, 6), number('skip_s', 'bench_skip', 0, 600), number('length_s', 'bench_length', 30, 1800), text('route', say('bench_route_ph'), true)),
  f.what === 'profile' && !profileSame && [['A', pa], ['B', pb]].map(([l, p]) => h('p', { class: 'note', style: 'margin-bottom:6px' }, `${l}: ${say(`pfd_${p.key}`)}`)),
  f.what === 'profile' && !profileSame && (translates(pa) || translates(pb)) && h('p', { class: 'note', style: 'margin-bottom:12px' }, say('pf_prep')),
  profileSame && h('p', { class: 'note', style: 'margin-bottom:12px;color:var(--warn)' }, say('pf_same')),
  profileOld && h('p', { class: 'note', style: 'margin-bottom:12px;color:var(--warn)' }, say('pf_old', since)),
  f.cache === 'cold' && h('p', { class: 'note', style: 'margin-bottom:12px' }, say('bench_cold_note')), btn(say('bench_create'), create, 'primary', { disabled: !!(profileOld || profileSame) }));
}

function benchPanel({ plan, next, results }) {
  const ready = results.some((r) => r.a.runs && r.b.runs);
  // A switch given empty is left out of that side's runs (a profile it is not given): not shown.
  // Each side's build is fixed when the plan is made: its tag and the start of its SHA-256.
  const build = (v) => (v.tag ? `${v.tag} (${(v.exe_sha256 || '').slice(0, 8)})` : v.engine);
  const what = plan.variants.map((v, i) => `${'AB'[i]}: ${[build(v), ...Object.entries(v.set).filter(([, x]) => x !== '').map(([k, x]) => `${k}=${x}`)].filter(Boolean).join(' ') || say('exp_off')}`).join('  ·  ');
  const cell = (s, key) => (s.runs ? num(s.median, key === 'over_50' ? 0 : 1) : '-');
  const cls = { better: 'on', worse: 'bad', unclear: '', few: 'warn' };
  return panel(plan.name, plan.route, h('p', { class: 'path', style: 'margin-bottom:12px' }, what), h('p', { class: 'note', style: 'margin-bottom:12px' }, `${plan.order.toUpperCase()} · ${say(`bench_${plan.cache}`)} · ${plan.length_s} s${plan.driver ? ` · ${say('pc_driver')} ${plan.driver}` : ''}`),
    h('div', { class: 'tw' }, h('table', null, h('tr', null, h('th', null, say('bench_run_col')), h('th', { class: 'r' }, say('m_real_fps')), h('th', { class: 'r' }, say('m_low1')), h('th', { class: 'r' }, say('m_p95_ms')), h('th', null, ''), h('th', null, '')),
      plan.runs.map((r, i) => h('tr', null, h('td', { title: r.exe_sha256 ? `${r.engine} · SHA-256 ${r.exe_sha256}` : '' }, `${i + 1} ${'AB'[r.side]}`), h('td', { class: 'r' }, num(r.stats?.avg_fps, 1)), h('td', { class: 'r' }, num(r.stats?.low1_fps, 1)), h('td', { class: 'r' }, r.stats ? `${num(r.stats.p95_ms, 1)} ms` : '-'),
        h('td', { class: 'note' }, r.excluded ? say(`ex_${r.excluded}`) : r.session ? '' : say('pending')), h('td', { class: 'r' }, r.session && btn(say('bench_again'), async () => { await attempt('bench_again', { id: plan.id, run: i }); draw(); }, 'quiet')))))),
    ready && h('div', { class: 'tw', style: 'margin-top:14px' }, h('table', null, h('tr', null, h('th', null, say('m_metric')), h('th', { class: 'r' }, 'A'), h('th', { class: 'r' }, 'B'), h('th', { class: 'r' }, say('m_change')), h('th', null, say('m_result'))),
      results.map((r) => h('tr', null, h('td', null, say(`m_${r.key}`)), h('td', { class: 'r' }, cell(r.a, r.key)), h('td', { class: 'r' }, cell(r.b, r.key)), h('td', { class: 'r' }, r.a.runs && r.b.runs ? `${r.change_pct > 0 ? '+' : ''}${num(r.change_pct, 1)} %` : '-'), h('td', null, h('span', { class: `tag ${cls[r.verdict]}` }, say(`vd_${r.verdict}`))))))),
    h('div', { class: 'row-flex', style: 'margin-top:16px' }, next != null ? btn(say('bench_run', next + 1, plan.runs.length), async () => {
      if ((await attempt('bench_run', { id: plan.id })) !== undefined) { S.engine = { state: 'preparing', stage: '' }; go('play'); }
    }, 'primary', { disabled: working() || !S.boot.game_ok || !S.boot.chosen }) : h('span', { class: 'tag on' }, say('bench_complete')),
    btn(say('yes_delete'), async () => {
      if (await ask(say('bench_remove_q'), { yes: say('yes_delete'), danger: true })) { await attempt('bench_remove', { id: plan.id }); draw(); }
    }, 'quiet danger')));
}

PAGES.bench = async () => {
  const list = (await attempt('bench_list')) || [];
  return [head('bench'), h('div', { class: 'stack' }, benchForm(), list.length ? list.map(benchPanel) : h('p', { class: 'note' }, say('bench_empty')))];
};

// ---- saved games and storage ----

async function savesDo(what, id, question, danger) {
  if (question && !(await ask(question, { danger, yes: danger ? say('yes_delete') : say('ok') }))) return;
  if ((await attempt('saves_do', { what, id: id || '' })) !== undefined) toast(say('done'));
  draw();
}

PAGES.saves = async () => {
  const s = (await attempt('saves_list')) || { slots: [], copies: [] };
  const bring = async (options) => {
    const path = await T.dialog.open(options);
    if (path) await savesDo('import', path);
  };
  return [head('saves', btn(say('saves_import_zip'), () => bring({ filters: [{ name: 'ZIP', extensions: ['zip'] }] })), btn(say('saves_import'), () => bring({ directory: true })), btn(say('saves_keep'), async () => {
    const name = await dialog(say('saves_copy_name'), { input: '' });
    if (name != null) await savesDo('keep', name);
  }, 'primary', { disabled: !s.slots.length })), h('div', { class: 'stack' },
    panel(say('saves_now'), null, s.slots.length ? h('div', { class: 'tw' }, h('table', null, s.slots.map((x) => h('tr', null, h('td', null, x.name), h('td', { class: 'note' }, when(x.modified)), h('td', { class: 'r note' }, bytes(x.bytes)), h('td', { class: 'r' }, btn(say('yes_delete'), () => savesDo('delete_slot', x.id, say('saves_q_slot', x.name), true), 'quiet danger')))))) : h('p', { class: 'note' }, say('saves_none')),
      s.slots.length > 0 && h('div', { style: 'margin-top:12px' }, btn(say('saves_start_over'), () => savesDo('start_over', '', say('saves_q_start'))))),
    panel(say('saves_copies'), null, s.copies.length ? h('div', { class: 'tw' }, h('table', null, s.copies.map((c) => h('tr', null, h('td', null, c.name, ' ', c.automatic && h('span', { class: 'tag' }, say('saves_auto'))), h('td', { class: 'note' }, when(c.created)), h('td', { class: 'r note' }, say('saves_slots', c.slots)),
      h('td', { class: 'r' }, btn(say('saves_use'), () => savesDo('restore', c.id, say('saves_q_use', c.name))), ' ', btn(say('yes_delete'), () => savesDo('delete_copy', c.id, say('saves_q_copy', c.name), true), 'quiet danger')))))) : h('p', { class: 'note' }, say('saves_no_copies'))))];
};

PAGES.storage = async () => {
  const s = await attempt('storage_state', { measure: !!S.measured });
  if (!s) return [head('storage')];
  const act = async (what, path = '', question, danger) => {
    if (question && !(await ask(question, { danger, yes: danger ? say('yes_delete') : say('ok') }))) return;
    const r = await attempt('storage_do', { what, path });
    if (r !== undefined) toast(/^\d+$/.test(r || '') ? say('st_freed', bytes(Number(r))) : say('done'));
    await reload();
    draw();
  };
  const size = (p) => h('b', { class: 'num' }, !p.exists ? say('st_empty') : p.bytes == null ? '' : bytes(p.bytes));
  const cache = s.caches[0];
  return [head('storage', btn(say('st_measure'), () => { S.measured = true; draw(); })), h('div', { class: 'stack' },
    h('section', { class: 'panel' }, h('div', { class: 'spread' }, h('h2', null, say('st_cache')), cache && size(cache)), h('p', { class: 'sub' }, say('st_cache_sub')), h('p', { class: 'path', style: 'margin:8px 0 12px' }, S.boot.cache),
      cache?.parts.length > 0 && h('p', { class: 'note num', style: 'margin-bottom:12px' }, cache.parts.map(([n, b]) => `${n} ${bytes(b)}`).join(' · ')),
      h('div', { class: 'row-flex' }, btn(say('st_move'), async () => { const p = await T.dialog.open({ directory: true }); if (p) await act('cache_folder', p); }), btn(say('st_default'), () => act('cache_default'), 'quiet'), btn(say('open_folder'), () => attempt('open_folder', { which: 'cache' }), 'quiet'), btn(say('st_delete'), () => act('delete_cache', '', say('st_q_cache'), true), 'quiet danger', { disabled: working() }))),
    h('div', { class: 'cols' },
      h('section', { class: 'panel' }, h('div', { class: 'spread' }, h('h2', null, say('st_saves')), size(s.saves)), h('p', { class: 'path', style: 'margin-top:6px' }, s.saves.path)),
      h('section', { class: 'panel' }, h('div', { class: 'spread' }, h('h2', null, say('st_settings')), size(s.settings)), h('p', { class: 'path', style: 'margin-top:6px' }, s.settings.path))),
    panel(say('st_backups'), say('st_backups_sub'), h('p', { class: 'path', style: 'margin-bottom:12px' }, s.backups), h('div', { class: 'row-flex' }, btn(say('st_backup'), () => act('backup'), 'primary'), btn(say('st_restore'), async () => { const p = await T.dialog.open({ defaultPath: s.backups, filters: [{ name: 'ZIP', extensions: ['zip'] }] }); if (p) await act('restore', p, say('st_q_restore')); }),
      btn(say('st_move'), async () => { const p = await T.dialog.open({ directory: true }); if (p) await saveAndReload((c) => { c.backups_dir = p; }); }, 'quiet'), btn(say('open_folder'), () => attempt('open_folder', { which: 'backups' }), 'quiet'))),
    panel(say('st_driver'), say('st_driver_sub'), btn(say('st_delete'), () => act('purge_driver', '', say('st_q_driver'), true), 'danger', { disabled: working() })))];
};

// ---- versions ----

async function checkUpdates(quiet) {
  if (!S.boot.updates_configured) return;
  try {
    S.update = await call('update_check');
    S.updateError = '';
  } catch (e) {
    S.updateError = errorText(e);
    if (!quiet) toast(S.updateError, true);
  }
  nav();
}

const downPanel = () => S.down && h('div', { id: 'down', style: 'margin-top:12px' }, h('div', { class: 'spread note num' }, h('span', null, say('downloading', S.down.what)), h('span', null, `${bytes(S.down.done)} / ${bytes(S.down.total)}`)), h('div', { class: 'spread' }, h('div', { class: 'meter', style: 'flex:1' }, h('i', { style: `width:${(100 * S.down.done) / (S.down.total || 1)}%` })), btn(say('cancel'), () => attempt('cancel_download'), 'quiet')));

/** The engine this launcher came out with: downloaded, checked, installed and chosen. */
async function getEngine() {
  if (S.down) return;
  S.down = { what: `VIctory Suspect ${S.boot.engine_online.tag}`, done: 0, total: S.boot.engine_online.size };
  draw();
  const r = await attempt('engine_download');
  S.down = null;
  if (r !== undefined) toast(say('done'));
  await reload();
  await refreshChecks();
  draw();
}

PAGES.versions = async () => {
  const b = S.boot;
  const add = async (options) => {
    const path = await T.dialog.open(options);
    if (path && (await attempt('engine_add_local', { path }))) { toast(say('done')); await reload(); draw(); }
  };
  const get = async (name, args, what) => {
    S.down = { what, done: 0, total: 0 };
    draw();
    const r = await attempt(name, args);
    S.down = null;
    if (r !== undefined) toast(say('done'));
    await reload();
    draw();
  };
  const m = S.update?.manifest;
  const fresh = (m?.engines || []).filter((e) => !b.engines.some((i) => i.tag === e.tag));
  return [head('versions', btn(say('v_add_folder'), () => add({ directory: true }), 'quiet'), btn(say('v_add_zip'), () => add({ filters: [{ name: 'ZIP', extensions: ['zip'] }] }))), h('div', { class: 'stack' },
    b.update_failed && h('div', { class: 'callout' }, say('v_failed', b.update_failed)),
    panel(say('v_installed'), null, b.engines.length ? h('div', { class: 'tw' }, h('table', null, b.engines.map((e) => h('tr', null, h('td', null, h('b', null, e.tag), ' ', e.tag === b.chosen && h('span', { class: 'tag on' }, say('v_in_use'))), h('td', null, h('span', { class: 'tag' }, say(`v_${['signed', 'official'].includes(e.source) ? e.source : 'local'}`)), ' ', e.tag.includes('-') && h('span', { class: 'tag warn' }, say('v_prerelease'))),
      h('td', { class: 'note' }, when(e.installed)), h('td', { class: 'r' }, e.tag !== b.chosen && btn(say('v_use'), async () => { await attempt('engine_select', { tag: e.tag }); await reload(); await refreshChecks(); draw(); }), ' ',
        btn(say('v_remove'), async () => { if (await ask(say('v_q_remove', e.tag), { yes: say('yes_delete'), danger: true })) { await attempt('engine_remove', { tag: e.tag }); await reload(); draw(); } }, 'quiet danger')))))) : h('p', { class: 'note' }, say(b.engine_online ? 'v_none_get' : 'v_none')),
      b.engine_online && h('div', { class: 'opt' }, h('div', null, h('div', { class: 'name' }, `VIctory Suspect ${b.engine_online.tag}`), h('div', { class: 'hint' }, bytes(b.engine_online.size))), btn(say('v_get'), getEngine, 'primary', { disabled: !!S.down })), !b.updates_configured && downPanel()),
    panel(say('v_updates'), null, !b.updates_configured ? h('p', { class: 'note' }, say('v_not_configured')) : [
      optionRow(say('v_channel'), null, h('div', { class: 'seg' }, ['stable', 'experimental'].map((c) => h('button', { type: 'button', 'aria-pressed': String(cfg().channel === c), onclick: async () => { await save((x) => { x.channel = c; }); S.update = null; await checkUpdates(); draw(); } }, say(`v_${c}`))))),
      fresh.map((e) => h('div', { class: 'opt' }, h('div', null, h('div', { class: 'name' }, e.tag), h('div', { class: 'hint' }, words(e.notes) || bytes(e.size))), btn(say('v_install'), () => get('engine_install', { tag: e.tag }, e.tag), 'primary', { disabled: !!S.down }))),
      m && !fresh.length && h('p', { class: 'note' }, say('v_up_to_date')), S.updateError && h('p', { class: 'badt' }, S.updateError), downPanel(), h('div', { style: 'margin-top:14px' }, btn(say('v_check'), async () => { await checkUpdates(); draw(); }))],
    ),
    h('section', { class: 'panel spread' }, h('div', null, h('h2', null, say('v_launcher')), h('p', { class: 'sub' }, S.update?.launcher_newer ? say('v_launcher_new', m.launcher.version) : S.update?.launcher_to_build ? say('v_launcher_new_linux', m.launcher.version) : say('v_launcher_now', b.version))), S.update?.launcher_newer && btn(say('v_update'), () => get('launcher_update', {}, say('v_launcher')), 'primary', { disabled: !!S.down })))];
};

// ---- diagnostics ----

function chart(values) {
  const W = 1000, H = 190, L = 34, B = 168;
  const sorted = [...values].sort((a, b) => a - b);
  const max = sorted[sorted.length - 1] || 1;
  const top = Math.min(max, Math.max(50, 2 * sorted[Math.floor(sorted.length * 0.97)]));
  const x = (i) => L + ((W - L) * i) / Math.max(1, values.length - 1);
  const y = (v) => B - ((B - 8) * Math.min(v, top)) / top;
  const NS = 'http://www.w3.org/2000/svg';
  const el = (tag, attrs, text) => {
    const n = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, v);
    if (text) n.textContent = text;
    return n;
  };
  const svg = el('svg', { viewBox: `0 0 ${W} ${H}`, preserveAspectRatio: 'none', role: 'img', 'aria-label': say('d_curve') });
  const marks = [0, 16.7, 33.3, top].filter((v, i, a) => v <= top && (i === 3 || v < top * 0.9) && a.indexOf(v) === i);
  for (const v of marks) svg.append(el('line', { x1: L, x2: W, y1: y(v), y2: y(v), stroke: '#263322', 'stroke-width': 1, 'vector-effect': 'non-scaling-stroke' }));
  svg.append(el('path', { d: values.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join(''), stroke: '#76B900', 'stroke-width': 2, 'vector-effect': 'non-scaling-stroke' }));
  values.forEach((v, i) => { if (v > top) svg.append(el('path', { d: `M${x(i) - 4} 7h8l-4-6z`, fill: '#F2B53C', stroke: 'none' })); });
  const cross = el('line', { y1: 0, y2: B, stroke: '#A6B0A3', 'stroke-width': 1, 'vector-effect': 'non-scaling-stroke', visibility: 'hidden' });
  svg.append(cross);
  const tip = h('div', { class: 'tip', hidden: true });
  const labels = marks.map((v) => h('span', { class: 'note num', style: `position:absolute;left:0;top:${y(v) - 9}px;font-size:11px` }, num(v)));
  const box = h('div', { class: 'chart' }, labels, svg, tip);
  box.addEventListener('pointermove', (e) => {
    const r = svg.getBoundingClientRect();
    const i = Math.min(values.length - 1, Math.max(0, Math.round((((e.clientX - r.left) / r.width) * W - L) / ((W - L) / Math.max(1, values.length - 1)))));
    cross.setAttribute('x1', x(i));
    cross.setAttribute('x2', x(i));
    cross.setAttribute('visibility', 'visible');
    tip.hidden = false;
    tip.textContent = `${num(values[i], 1)} ms · ${num(1000 / (values[i] || 1))} FPS`;
    tip.style.left = `${Math.min(92, Math.max(8, (100 * x(i)) / W))}%`;
  });
  box.addEventListener('pointerleave', () => { tip.hidden = true; cross.setAttribute('visibility', 'hidden'); });
  return box;
}

const unit = (key) => (key.endsWith('_ms') ? ' ms' : ['vram', 'shared'].includes(key) ? ' MB' : '');
const digits = (key) => (['vram', 'shared', 'draws'].includes(key) ? 0 : 1);

async function sessionPanel(s) {
  const m = s.summary;
  const rows = [];
  const add = (key, v) => { if (v != null && v !== 0) fact(rows, say(`m_${key}`), `${num(v, digits(key))}${unit(key)}`); };
  add('real_fps', realFps(s)); add('world_fps', m.world_fps); add('presented_fps', m.presented_fps); add('low1', s.stats?.low1_fps); add('low01', s.stats?.low01_fps); add('mean_ms', s.stats?.mean_ms); add('p95_ms', s.stats?.p95_ms); add('p99_ms', s.stats?.p99_ms);
  add('prep_ms', m.prep_ms); add('gpu_ms', m.gpu_ms); add('gpu_wait_ms', m.gpu_wait_ms); add('draws', m.draws); add('shared', m.shared_peak_mb);
  fact(rows, say('m_hitches'), num(m.hitches_100));
  let curve = null;
  try { curve = await call('session_curve', { id: s.id }); } catch { /* said below */ }
  const pct = m.vram_budget_mb ? Math.round((100 * m.vram_peak_mb) / m.vram_budget_mb) : 0;
  const report = (await attempt('report_text', { id: s.id })) || '';
  return h('div', { class: 'stack' },
    panel(`${when(s.id)} · ${s.engine}`, `${say(`end_${s.outcome}`)}${m.device_error ? ` · ${m.device_error}` : ''}`,
      m.vram_budget_mb > 0 && h('div', { style: 'margin-bottom:16px' }, h('div', { class: 'spread note num', style: 'margin-bottom:5px' }, h('span', null, say('d_memory', num(m.vram_peak_mb), num(m.vram_budget_mb), pct)), h('span', null, say(`mem_${s.vram_state}`))), h('div', { class: `meter ${s.vram_state}` }, h('i', { style: `width:${Math.min(100, pct)}%` }))),
      s.advice.length > 0 && h('ul', { class: 'checks', style: 'margin-bottom:16px' }, s.advice.map((a) => h('li', { class: 'warn-c' }, icon('info'), say(`ad_${a}`)))),
      h('dl', { class: 'facts', style: 'max-width:520px' }, rows)),
    panel(say('d_curve'), curve?.length ? say('d_curve_note') : say('d_no_curve'), curve?.length > 1 && chart(curve)),
    panel(say('d_share'), say('d_share_sub'), h('div', { class: 'row-flex' }, copyButton(report), btn(say('d_zip'), () => makeZip(false)), btn(say('d_zip_dump'), async () => { if (await ask(say('d_q_dump'))) await makeZip(true); }, 'quiet')), h('pre', null, report)));
}

function copyButton(text) {
  return btn(say('d_copy_report'), async () => {
    await navigator.clipboard.writeText(text);
    toast(say('copied'));
  }, 'primary');
}
async function makeZip(dump) {
  if (await attempt('report_make', { dump })) {
    toast(say('d_zip_made'));
    attempt('open_folder', { which: 'reports' });
  }
}

function comparePanel(c) {
  const mark = (l) => (l.change_pct == null || l.higher_is_better == null || Math.abs(l.change_pct) < 1 ? '' : (l.change_pct > 0) === l.higher_is_better ? 'good' : 'badt');
  const show = (l, v) => (v == null ? '-' : `${num(v, digits(l.key))}${unit(l.key)}`);
  return panel(say('d_compare'), null, h('div', { class: 'tw' }, h('table', null, h('tr', null, h('th', null, say('m_metric')), h('th', { class: 'r' }, 'A'), h('th', { class: 'r' }, 'B'), h('th', { class: 'r' }, say('m_change'))),
    c.lines.map((l) => h('tr', null, h('td', null, say(`m_${l.key}`)), h('td', { class: 'r' }, show(l, l.a)), h('td', { class: 'r' }, show(l, l.b)), h('td', { class: `r ${mark(l)}` }, l.change_pct == null ? '-' : `${l.change_pct > 0 ? '+' : ''}${num(l.change_pct, 1)} %`))),
    c.different.map(([k, a, b]) => h('tr', null, h('td', { class: 'note' }, has(`o_${k}`) ? say(`o_${k}`) : has(`x_${k}`) ? say(`x_${k}`) : k), h('td', { class: 'r note' }, a ? value(a) : '-'), h('td', { class: 'r note' }, b ? value(b) : '-'), h('td'))))));
}

PAGES.diag = async () => {
  const all = (await attempt('session_list')) || [];
  const open = all.find((s) => s.id === S.open) || all[0];
  S.picked = new Set([...S.picked].filter((id) => all.some((s) => s.id === id)));
  const two = [...S.picked].sort((a, b) => a - b);
  const compared = two.length === 2 ? await attempt('session_compare', { a: two[0], b: two[1] }) : null;
  const log = S.log;
  return [head('diag'), h('div', { class: 'stack' },
    panel(say('d_sessions'), all.length > 1 ? say('d_compare_hint') : null, all.length ? [h('div', { class: 'tw', style: 'max-height:300px;overflow-y:auto' }, h('table', null, h('tr', null, h('th'), h('th', null, say('d_when')), h('th', null, say('d_engine')), h('th', { class: 'r' }, say('m_real_fps')), h('th', { class: 'r' }, say('m_low1')), h('th', { class: 'r' }, say('d_minutes')), h('th', null, say('d_end'))),
      all.map((s) => h('tr', { class: `pick ${s === open ? 'sel' : ''}`, onclick: () => { S.open = s.id; draw(); } }, h('td', null, h('input', { type: 'checkbox', checked: S.picked.has(s.id), 'aria-label': say('d_compare'), onclick: (e) => { e.stopPropagation(); if (S.picked.has(s.id)) S.picked.delete(s.id); else { if (S.picked.size === 2) S.picked.delete([...S.picked][0]); S.picked.add(s.id); } draw(); } })),
        h('td', null, when(s.id), s.label && h('span', { class: 'note' }, ` ${s.label}`)), h('td', null, s.engine), h('td', { class: 'r' }, num(realFps(s), 1)), h('td', { class: 'r' }, num(s.stats?.low1_fps, 1)), h('td', { class: 'r' }, num(s.summary.minutes, 1)), h('td', null, h('span', { class: `tag ${['crash', 'gpu', 'error'].includes(s.outcome) ? 'bad' : ''}` }, say(`end_${s.outcome}`))))))),
    S.picked.size > 0 && h('div', { style: 'margin-top:12px' }, btn(say('d_forget'), async () => { await attempt('session_forget', { ids: [...S.picked] }); S.picked.clear(); draw(); }, 'quiet'))] : h('p', { class: 'note' }, say('d_none'))),
    compared && comparePanel(compared), open && (await sessionPanel(open)),
    !open && panel(say('d_share'), say('d_share_sub'), btn(say('d_zip'), () => makeZip(false), 'primary')),
    h('section', { class: 'panel' }, toggle('measure', 'd_measure', 'd_measure_sub'), toggle('dred', 'd_dred', 'd_dred_sub'),
      optionRow(say('stable'), S.boot.stable ? say('stable_sub', when(S.boot.stable)) : say('stable_none'), btn(say('stable_go'), backToStable, '', { disabled: !S.boot.stable || working() }))),
    panel(say('d_log'), log?.name, h('div', { class: 'row-flex' }, btn(say('d_log_read'), async () => { S.log = await attempt('log_problems') || { lines: [] }; draw(); }), btn(say('f_logs'), () => attempt('open_folder', { which: 'logs' }), 'quiet')), log && (log.lines.length ? h('pre', null, log.lines.join('\n')) : h('p', { class: 'note', style: 'margin-top:10px' }, say('d_log_none')))))];
};

// ---- mods ----

/** Bogdy Menu comes with the engine (`mods.rs`): without a version that brings it, it cannot be put in place, and one
 * an earlier start put there can still be turned off. */
PAGES.mods = async () => {
  const { available, placed, own } = S.boot.mods;
  const there = available || placed;
  const keys = [['F2', 'mk_menu'], ['F3', 'mk_clean'], ['F4', 'mk_ghost'], ['F11', 'mk_noclip'], ['F12', 'mk_first'], [say('mk_home_key'), 'mk_spooner'], ['Tab', 'mk_pin']];
  return [head('mods'), h('div', { class: 'stack' },
    panel('Bogdy Menu', say(available ? 'mm_about' : 'mm_unavailable'), there && [
      toggle('mod_menu', 'mm_switch', 'mm_switch_sub'),
      h('p', { class: 'note', style: 'margin:14px 0' }, say('mm_story')),
      h('dl', { class: 'facts', style: 'max-width:420px' }, keys.map(([key, does]) => [h('dt', null, key), h('dd', null, say(does))]))]),
    panel(say('mo_title'), say('mo_sub'), own.length > 0 && h('p', { class: 'note', style: 'margin-bottom:12px' }, own.join(', ')), btn(say('mo_open'), () => attempt('open_folder', { which: 'mods' }))),
    there && panel(say('mm_credits'), say('mm_credits_text'), btn(say('mm_licences'), () => attempt('open_folder', { which: 'menu_licences' }), 'quiet')))];
};

// ---- news, settings, discord ----

PAGES.news = async () => {
  const m = S.update?.manifest;
  const news = m?.news || [];
  if (news[0] && cfg().news_seen !== news[0].id) { await save((c) => { c.news_seen = news[0].id; }); nav(); }
  return [head('news'), h('div', { class: 'stack' }, news.map((n) => panel(words(n.title), n.date, h('p', { style: 'white-space:pre-line;max-width:72ch' }, words(n.body)))),
    panel(`${say('news_local')} ${S.boot.label || S.boot.version}`, null, h('ul', { class: 'checks' }, ['news_l1', 'news_l2', 'news_l3', 'news_l4', 'news_l5'].map((k) => h('li', { class: 'ok-c' }, icon(k === 'news_l5' ? 'info' : 'ok'), say(k))))),
    !news.length && h('p', { class: 'note' }, say(S.boot.updates_configured ? 'news_none' : 'news_offline')))];
};

/** The add-ons as the player's own game files show them; nothing here checks a licence. */
function addonsPanel() {
  const b = S.boot;
  const why = (a) => (a.state === 'installed' ? say('dlc_found_in', a.folder) : !b.game_ok && a.state === 'not_found' ? say('dlc_why_no_game') : say(`dlc_why_${a.state}`));
  const tag = (a) => h('span', { class: `tag ${a.state === 'installed' ? 'on' : ''}`, style: 'justify-self:end' }, say(a.state === 'installed' ? 'dlc_installed' : 'dlc_not_detected'));
  return panel(say('dlc_title'), say('dlc_sub'), b.addons.map((a) => optionRow(say(`dlc_${a.key}`), why(a), tag(a))),
    h('p', { class: 'note', style: 'margin-top:12px' }, say('dlc_licence')));
}

/** Start without the launcher: a desktop shortcut with `--play` (as VODKA's launcher makes) and the same `--play` for Steam, which Linux also adds to Steam itself. */
async function quickPanel() {
  const linux = S.boot.os === 'linux';
  const there = !linux && await attempt('shortcut_look');
  const change = async (name) => {
    const done = await attempt(name);
    if (done) toast(say(`sc_${done.state}`, done.name));
    draw();
  };
  const copy = btn(say('copy'), async () => {
    await navigator.clipboard.writeText(S.boot.quick_command);
    toast(say('copied'));
  });
  const toSteam = async () => {
    const done = await attempt('steam_add');
    if (done) toast(say(`sc_steam_${done.state}`));
  };
  return panel(say('sc_title'), say('sc_sub'),
    !linux && optionRow(say('sc_desktop'), there ? say('sc_on_desktop', there) : say('sc_desktop_sub'), there ? btn(say('sc_remove'), () => change('shortcut_remove')) : btn(say('sc_make'), () => change('shortcut_make'))),
    optionRow(say('sc_steam'), say(linux ? 'sc_steam_sub_linux' : 'sc_steam_sub'), linux ? h('div', { class: 'row-flex' }, btn(say('sc_steam_add'), toSteam), copy) : copy),
    h('p', { class: 'path', style: 'margin-top:4px' }, S.boot.quick_command),
    h('p', { class: 'note', style: 'margin-top:12px' }, say('sc_prepare_note')));
}

/** Linux: the Proton the game starts with, found automatically or a folder the player chose (`linux_proton`). */
function protonRow(p) {
  const set = async (path) => {
    if ((await attempt('linux_proton_set', { path })) !== undefined) {
      await reload();
      await refreshChecks();
      draw();
    }
  };
  const choose = async () => {
    const path = await T.dialog.open({ directory: true });
    if (path) await set(path);
  };
  const control = h('div', { class: 'row-flex' }, btn(say('choose'), choose), p?.chosen && btn(say('proton_auto'), () => set(''), 'quiet'));
  const row = optionRow(say('proton_row'), p && say(p.found ? (p.chosen ? 'proton_chosen' : 'proton_found') : 'proton_none', p.name), control, !!p?.chosen);
  row.firstChild.append(...[p?.path && h('p', { class: 'path', style: 'margin-top:6px' }, p.path), h('div', { class: 'hint' }, say('proton_note'))].filter(Boolean));
  return row;
}

/** Linux: `linux_descriptor_heap`, left to the launcher (no value), on or off. */
function descriptorHeapRow(p) {
  const now = cfg().linux_descriptor_heap;
  const row = optionRow(say('descriptor_heap'), say('descriptor_heap_sub'), choice(now === true ? 'on' : now === false ? 'off' : '', ['on', 'off'], (v) => say(`v_${v}`), async (v) => {
    row.classList.toggle('set', v !== '');
    await save((c) => {
      if (v) c.linux_descriptor_heap = v === 'on';
      else delete c.linux_descriptor_heap;
    });
  }, say('proton_auto')), typeof now === 'boolean');
  if (p?.found && !S.boot.descriptor_heap_used) row.firstChild.append(h('div', { class: 'hint' }, say('descriptor_heap_unused')));
  return row;
}

/** Linux only: what the game's start through Proton uses. */
PAGES.proton = async () => {
  const p = await attempt('linux_proton_look');
  return [head('proton'), h('div', { class: 'stack' }, panel(null, null, protonRow(p), descriptorHeapRow(p), toggle('linux_fault_report', 'fault_report', 'fault_report_sub')))];
};

/** The launcher's language: in Settings and, always in sight, in the side menu under Settings. */
const languageSelect = (attrs) => h('select', { ...attrs, onchange: async (event) => {
  const code = event.target.value;
  await saveAndReload((c) => { c.lang = code; });
  titleBar();
} }, [['', say(S.boot?.os === 'linux' ? 's_lang_system' : 's_lang_auto')], ...Object.entries(languageNames)].map(([code, name]) =>
  h('option', { value: code, selected: code === (cfg().lang || ''), dir: 'auto', lang: code || lang }, name)));

PAGES.settings = async () => {
  const b = S.boot;
  const found = await attempt('import_look');
  const boxes = found?.there ? [['game', !!found.game_dir], ['settings', found.settings], ['saves', found.saves], ['nvidia', found.nvidia_files && !!b.chosen]].filter(([, there]) => there).map(([k]) => [k, h('input', { type: 'checkbox', checked: true })]) : [];
  return [head('settings'), h('div', { class: 'stack' },
    panel(say('s_launcher'), null, optionRow(say('s_language'), null, languageSelect({ id: 'launcher-language' })),
      optionRow(say('s_game'), cfg().game_dir || say('s_game_none'), btn(say('choose'), chooseGame)), toggle('skip_intro', 's_skip'), toggle('close_to_game', 's_min'), b.updates_configured && toggle('check_updates', 's_updates')),
    await quickPanel(),
    addonsPanel(),
    optionPanels('settings'),
    panel(say('s_import'), say(found?.there ? 's_import_sub' : 's_import_none'), boxes.length > 0 && [h('div', { class: 'row-flex', style: 'gap:22px;margin-bottom:14px' }, boxes.map(([k, box]) => h('label', { class: 'row-flex' }, box, say(`im_${k}`)))), found.own_saves && found.saves && h('p', { class: 'note', style: 'margin-bottom:12px' }, say('im_saves_note')),
      btn(say('im_do'), async () => {
        const parts = boxes.filter(([, box]) => box.checked).map(([k]) => k);
        const done = parts.length ? await attempt('import_bring', { parts }) : null;
        if (done) toast(say('im_done', done.map((k) => say(`im_${k}`)).join(', ')));
        await reload();
        await refreshChecks();
        draw();
      }, 'primary')]),
    panel(say('s_folders'), null, h('p', { class: 'path', style: 'margin-bottom:12px' }, b.home), h('div', { class: 'row-flex' }, ['home', 'logs', 'reports'].map((w) => btn(say(`f_${w}`), () => attempt('open_folder', { which: w }))))),
    panel(say('s_about'), null, ['about_1', 'about_2', 'about_3'].map((k) => h('p', { class: 'sub', style: 'margin-top:8px' }, say(k))), h('p', { class: 'note num', style: 'margin-top:10px' }, `${say('v_launcher')} ${b.label || b.version}${b.chosen ? ` · ${say('engine')} ${b.chosen}` : ''}`), h('div', { style: 'margin-top:14px' }, btn(say('about_site'), () => attempt('open_link', { which: 'site' })))))];
};

PAGES.discord = async () => {
  const invited = await attempt('has_link', { which: 'discord' });
  const text = (await attempt('report_text', { id: null })) || '';
  return [head('discord'), h('div', { class: 'stack' }, panel(say('dc_join'), invited ? null : say('dc_none'), invited && btn(say('dc_open'), () => attempt('open_link', { which: 'discord' }), 'primary')),
    panel(say('d_share'), say('d_share_sub'), copyButton(text), h('p', { class: 'note', style: 'margin-top:12px' }, say('dc_preview')), h('pre', null, text)))];
};

// ---- frame ----

const ORDER = ['play', 'graphics', 'nvidia', 'proton', 'performance', 'mods', 'bench', 'saves', 'storage', 'versions', 'diag', 'news', 'settings', 'discord'];

function nav() {
  const news = S.update?.manifest.news?.[0];
  const dots = { versions: S.update && (S.update.launcher_newer || S.update.launcher_to_build || S.update.manifest.engines.some((e) => !S.boot.engines.some((i) => i.tag === e.tag))), news: news && cfg().news_seen !== news.id };
  const c = S.boot.pc.card;
  $('nav').replaceChildren(...ORDER.filter((p) => p !== 'proton' || S.boot.os === 'linux').flatMap((p) => [h('button', { type: 'button', 'data-view': p, 'aria-label': say(`nav_${p}`), title: say(`nav_${p}`), 'aria-current': p === S.page ? 'page' : null, onclick: () => go(p) }, icon(p), h('span', null, say(`nav_${p}`)), dots[p] && h('i', { class: 'dot' })),
    p === 'discord' && languageSelect({ class: 'nav-lang', 'aria-label': say('s_language'), title: say('s_language') })].filter(Boolean)),
    h('div', { class: 'gap' }), h('div', { class: 'nav-card' }, h('b', null, c ? c.name.replace('NVIDIA GeForce ', '') : say('c_no_nvidia')), c && `${say('pc_driver')} ${c.driver}`));
}

/** The window's own buttons, in the language chosen. */
function titleBar() {
  for (const [id, key] of [['btn-min', 'minimise'], ['btn-max', 'maximise'], ['btn-close', 'close'], ['btn-patreon', 'patreon_title']]) {
    $(id).title = say(key);
    $(id).setAttribute('aria-label', say(key));
  }
  $('btn-patreon').lastElementChild.textContent = say('patreon');
  $('tb-version').textContent = S.boot?.version || '';
}

let drawing = 0;
/** Draws the page; a later call wins over one still reading its data. */
async function draw(top) {
  const mine = ++drawing;
  const page = S.page;
  const parts = await PAGES[page]();
  if (mine !== drawing) return;
  const main = $('main');
  const at = top ? 0 : main.scrollTop;
  const el = h('div', { class: 'page' }, parts);
  if (!top) el.style.animation = 'none';
  main.replaceChildren(el);
  main.scrollTop = at;
  nav();
}

async function go(page) {
  S.page = page;
  nav();
  if (page === 'play' || page === 'nvidia') await refreshChecks();
  if (page === 'mods') await reload();
  await draw(true);
}

async function start() {
  $('splash-text').textContent = say('loading');
  $('btn-min').addEventListener('click', () => win.minimize());
  $('btn-max').addEventListener('click', () => win.toggleMaximize());
  $('btn-close').addEventListener('click', () => win.close());
  $('btn-patreon').addEventListener('click', () => attempt('open_link', { which: 'patreon' }));
  T.event.listen('engine', async ({ payload: p }) => {
    const old = S.engine;
    if (p.state === 'preparing' || p.state === 'running') {
      S.engine = p;
      // Often: only the button's part is drawn again.
      if (S.page === 'play' && old.state === p.state && $('play-slot')) $('play-slot').replaceChildren(...playButton());
      else if (S.page === 'play') draw();
      return;
    }
    S.engine = { state: 'idle' };
    S.quick = null;
    if (p.state === 'failed') toast(errorText(p.message), true);
    await reload(true);
    await refreshChecks();
    draw();
  });
  T.event.listen('session', ({ payload }) => { S.open = payload.id; });
  T.event.listen('download', ({ payload }) => {
    S.down = payload;
    if ($('down')) $('down').replaceWith(downPanel());
  });
  try {
    S.boot = await call('boot', { again: false });
  } catch (e) {
    $('splash').classList.add('failed');
    $('splash-text').textContent = `${say('loading_failed')}: ${e}`;
    return;
  }
  applyLanguage(cfg().lang || S.boot.windows_lang);
  titleBar();
  await go('play');
  $('splash').classList.add('gone');
  attempt('ready');
  // Opened by a start from a desktop shortcut or Steam: why, and the preparation it needs is started here, with its progress.
  S.quick = await attempt('quick_reason');
  if (S.quick === 'prepare_first') doPlay(false, true);
  else if (S.quick) draw();
  if (cfg().check_updates) checkUpdates(true);
}
start();
