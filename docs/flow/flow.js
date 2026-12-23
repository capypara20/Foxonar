// 「動きの流れ」の図（flow.html）を動かす部分。中身は flow-data.js にある。図の切り替えは pages.js。
// file:// で開いても動くように、モジュールにせず、ふつうのスクリプトとして読み込む。

const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
const fmt = (s) => esc(s).replace(/`([^`]+)`/g, '<code>$1</code>');

// GitHub の見出しのアンカーと同じ作り方（記号を消し、空白を - にする）
const slug = (s) => s.toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, '').replace(/\s/g, '-');
const refLink = (r) => `<a class="ref" href="${DESIGN_URL}#${encodeURIComponent(slug(REF[r]))}" target="_blank" rel="noopener">設計書：${esc(REF[r].replace(/^[\d.]+ /, ''))}</a>`;

const LEG = 750;      // 札が線 1 本を進む時間（ミリ秒）
const STAGGER = 280;  // 同じ線を続けて通る札の間
const RES = { 成功: 'ok', 失敗: 'ng', 無視: 'muted', 待っている: 'muted', 走っている: 'accent' };

const narrowScreen = window.matchMedia('(max-width: 640px)');
const lessMotion = window.matchMedia('(prefers-reduced-motion: reduce)');

let sc = 0, k = 0, sel = null;
let playing = false, timer = 0;
let opened = false;  // 「動きの流れ」の図を出しているか
let gen = 0;  // 段が変わるたびに増やす。古い段の動きは、これを見て止まる
let dg = null; // 今の図の部品（箱・線・札を置く所）

/* ---------- 図を組み立てる ---------- */

// 箱の場所 [x, y, 幅, 高さ] と線（折れ線の点）を、例の chain から計算する
function layout(s) {
  const tall = narrowScreen.matches, n = s.chain.length, box = {}, line = {};
  if (tall) {
    s.chain.forEach((id, i) => { box[id] = [34, 16 + i * 92, 180, 58]; });
    const side = (id, of) => { box[id] = [254, box[of][1] - 3, 134, 64]; };
    side('dlog', 'change'); side('stop', 'trigger'); side('rlog', 'run');
  } else {
    const gap = 40, top = (s.extra || []).includes('run-pending') ? 44 : 8, w = (1080 - (n - 1) * gap) / n;
    s.chain.forEach((id, i) => { box[id] = [10 + i * (w + gap), top, w, 68]; });
    const under = (id, of) => { box[id] = [box[of][0], top + 130, w, 66]; };
    under('dlog', 'change'); under('stop', 'trigger'); under('rlog', 'run');
  }
  const mid = (id) => { const [x, y, w, h] = box[id]; return [x + w / 2, y + h / 2]; };
  // となりの箱へまっすぐ
  const join = (a, b) => {
    const [ax, ay, aw, ah] = box[a], [bx, by] = box[b], [mx, my] = mid(a);
    line[a + '-' + b] = Math.abs(ay - by) < 5 ? [[ax + aw, my], [bx, my]] : [[mx, ay + ah], [mx, by]];
  };
  for (let i = 1; i < n; i++) join(s.chain[i - 1], s.chain[i]);
  join('change', 'dlog'); join('trigger', 'stop'); join('run', 'rlog');
  for (const e of s.extra || []) {
    const [a, b] = e.split('-'), [ax, ay, , ah] = box[a], [bx, by] = box[b], [amx, amy] = mid(a), [bmx, bmy] = mid(b);
    if (e === 'run-pending') line[e] = tall ? [[ax, amy], [14, amy], [14, bmy], [bx, bmy]] : [[amx, ay], [amx, 16], [bmx, 16], [bmx, by]];
    else line[e] = tall ? [[ax + 180, amy], [bmx, amy], [bmx, by]] : [[amx, ay + ah], [amx, bmy], [bx, bmy]];
  }
  return { w: tall ? 404 : 1100, h: tall ? 16 + n * 92 - 18 : box.rlog[1] + 72, box, line, mid };
}

const SVGNS = 'http://www.w3.org/2000/svg';
function el(tag, attrs, parent) {
  const e = document.createElementNS(SVGNS, tag);
  for (const a in attrs) e.setAttribute(a, attrs[a]);
  if (parent) parent.appendChild(e);
  return e;
}

function shape(kind, x, y, w, h, parent) {
  if (kind === 'db') {
    const e = 6, rx = w / 2;
    el('path', { class: 'shape', d: `M${x},${y + e} A${rx},${e} 0 0 1 ${x + w},${y + e} V${y + h - e} A${rx},${e} 0 0 1 ${x},${y + h - e} Z` }, parent);
    el('path', { class: 'shape lid', d: `M${x},${y + e} A${rx},${e} 0 0 0 ${x + w},${y + e}` }, parent);
  } else if (kind === 'dec') {
    const c = 14;
    el('polygon', { class: 'shape', points: `${x + c},${y} ${x + w - c},${y} ${x + w},${y + h / 2} ${x + w - c},${y + h} ${x + c},${y + h} ${x},${y + h / 2}` }, parent);
  } else {
    el('rect', { class: 'shape', x, y, width: w, height: h, rx: kind === 'end' ? h / 2 : 12 }, parent);
  }
}

function buildDiagram(s) {
  const L = layout(s), svg = $('#flow');
  svg.setAttribute('viewBox', `0 0 ${L.w} ${L.h}`);
  svg.textContent = '';
  const defs = el('defs', {}, svg);
  for (const c of ['idle', 'done', 'active']) {
    const m = el('marker', { id: 'm-' + c, viewBox: '0 0 10 10', refX: 9, refY: 5, markerWidth: 10, markerHeight: 10, markerUnits: 'userSpaceOnUse', orient: 'auto' }, defs);
    el('path', { d: 'M0,0 L10,5 L0,10 z', class: 'mk-' + c }, m);
  }
  const lines = el('g', {}, svg), boxes = el('g', {}, svg), tokens = el('g', { 'aria-hidden': 'true' }, svg);
  dg = { L, tokens, node: {}, edge: {} };
  for (const id in L.line) {
    const extra = (s.extra || []).includes(id) || id === 'trigger-stop';
    dg.edge[id] = { g: el('path', { d: 'M' + L.line[id].map((p) => p.join(',')).join(' L') }, lines), extra };
  }
  for (const id in L.box) {
    const N = NODES[id], [x, y, w, h] = L.box[id], cx = x + w / 2, cy = y + h / 2 + (N.shape === 'db' ? 7 : 0);
    const g = el('g', { tabindex: 0, role: 'button', 'aria-label': N.label + 'の説明' }, boxes);
    shape(N.shape, x, y, w, h, g);
    el('text', { x: cx, y: cy - 4, class: 'lbl' }, g).textContent = N.label;
    const sub = el('text', { x: cx, y: cy + 16, class: 'sub' }, g);
    const pick = () => { sel = sel === id ? null : id; drawInfo(); paint(); };
    g.addEventListener('click', pick);
    g.addEventListener('keydown', (ev) => { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); pick(); } });
    dg.node[id] = { g, sub };
  }
}

/* ---------- 今の様子（どの箱・線が光っているか） ---------- */

let view = null;
const newView = () => ({ node: {}, edge: {}, tag: {}, busy: new Set(), ng: false });

// 段のはじめ：前の段で光っていたものを「通った」に変え、at の箱を光らせる
function begin(st, v) {
  for (const o of [v.node, v.edge]) for (const id in o) o[id] = 'done';
  v.busy = new Set(st.busy || []);
  v.ng = false;
  for (const id of st.at || []) arrive(id, st, v, !(st.go || []).length || !(st.go || []).flat().some(([e]) => e.endsWith('-' + id)));
}
function arrive(id, st, v, withTag = true) {
  v.node[id] = 'active';
  if (withTag && st.tags && st.tags[id]) v.tag[id] = st.tags[id];
}
function leave(leg, st, v) {
  for (const [e] of leg) { v.edge[e] = 'active'; v.node[e.split('-')[0]] = 'done'; }
}
function land(leg, st, v) {
  for (const [e] of leg) arrive(e.split('-')[1], st, v);
  if (st.ng) v.ng = true;
}

// 動かさずに、k 段目が終わったところの様子を作る
function viewAfter(s, upto) {
  const v = newView();
  for (let i = 0; i <= upto; i++) {
    const st = s.steps[i];
    begin(st, v);
    for (const leg of st.go || []) { leave(leg, st, v); land(leg, st, v); }
  }
  return v;
}

function paint() {
  for (const id in dg.node) {
    const { g, sub } = dg.node[id], state = view.node[id] || 'idle';
    const busy = view.busy.has(id) && state !== 'idle';
    g.setAttribute('class', `node ${state}${busy ? ' busy' : ''}${view.ng && id === 'rlog' ? ' ng' : ''}${sel === id ? ' sel' : ''}`);
    sub.textContent = view.tag[id] || NODES[id].sub;
  }
  for (const id in dg.edge) {
    const { g, extra } = dg.edge[id], state = view.edge[id] || 'idle';
    g.setAttribute('class', `edge ${state}${extra ? ' dash' : ''}`);
    g.setAttribute('marker-end', `url(#m-${state})`);
  }
}

/* ---------- 札を動かす ---------- */

const textWidth = (s) => [...s].reduce((w, c) => w + (c.charCodeAt(0) < 256 ? 7.6 : 13), 0);
const ease = (t) => (t < .5 ? 2 * t * t : 1 - (2 - 2 * t) ** 2 / 2);
const legTime = (leg) => LEG + STAGGER * (Math.max(...leg.map(([e]) => leg.filter(([x]) => x === e).length)) - 1);

function moveToken(edge, text, delay, bad) {
  const [a, b] = edge.split('-'), pts = [dg.L.mid(a), ...dg.L.line[edge], dg.L.mid(b)];
  const route = el('path', { d: 'M' + pts.map((p) => p.join(',')).join(' L'), fill: 'none' }, dg.tokens);
  const len = route.getTotalLength(), w = textWidth(text) + 18;
  const g = el('g', { class: 'token' + (bad ? ' ng' : ''), opacity: 0 }, dg.tokens);
  el('rect', { x: -w / 2, y: -13, width: w, height: 26, rx: 13 }, g);
  el('text', { y: 5 }, g).textContent = text;
  return (ms) => {
    const t = Math.min(Math.max((ms - delay) / LEG, 0), 1), p = route.getPointAtLength(len * ease(t));
    // 図の端で切れないようにする
    const x = Math.min(Math.max(p.x, w / 2 + 2), dg.L.w - w / 2 - 2);
    g.setAttribute('transform', `translate(${x},${p.y})`);
    g.setAttribute('opacity', ms < delay || t === 1 ? 0 : Math.min(1, t * 8, (1 - t) * 8));
  };
}

function runLeg(leg, st, my) {
  return new Promise((done) => {
    const seen = {}, moves = leg.map(([e, text]) => {
      seen[e] = (seen[e] ?? -1) + 1;
      return moveToken(e, text, seen[e] * STAGGER, st.ng);
    });
    const total = legTime(leg);
    let t0 = null;
    const frame = (now) => {
      if (my !== gen) return;
      t0 ??= now;
      moves.forEach((f) => f(now - t0));
      if (now - t0 < total) requestAnimationFrame(frame);
      else { dg.tokens.textContent = ''; done(); }
    };
    requestAnimationFrame(frame);
  });
}

async function animate(s, st, my) {
  view = k ? viewAfter(s, k - 1) : newView();
  begin(st, view);
  paint();
  for (const leg of st.go || []) {
    leave(leg, st, view); paint();
    await runLeg(leg, st, my);
    if (my !== gen) return;
    land(leg, st, view); paint();
  }
  if (playing) {
    // 読む時間を、説明の長さに合わせて取る
    timer = setTimeout(() => {
      if (k < s.steps.length - 1) go(sc, k + 1, true);
      else { playing = false; drawNav(); }
    }, 1200 + 45 * st.b.length + (st.ev ? 1500 : 0));
  }
}

/* ---------- 図のほかの所 ---------- */

// 今の段で増えた・書き換わった行だけを出す。札がログに着くのに合わせて現れる
function drawLog(s, st, moving) {
  const all = new Map();
  s.steps.slice(0, k + 1).forEach((x) => (x.r || []).forEach((r) => all.set(r.id, { ...all.get(r.id), ...r })));
  const wait = (log) => {
    if (!moving) return 0;
    let t = 0, at = 0;
    for (const leg of st.go || []) { t += legTime(leg); if (leg.some(([e]) => e.endsWith('-' + log))) at = t; }
    return at;
  };
  const row = (log, cells, i) => `<div class="row" style="animation-delay:${wait(log) + i * 120}ms"><b>${log === 'dlog' ? '検知ログ' : 'ランログ'}</b>${cells}</div>`;
  let html = '';
  if (st.ev) html += `<div class="row ev"><b>届いた OS イベント</b><pre>${st.ev.map(esc).join('\n')}</pre></div>`;
  html += (st.d || []).map((r, i) => row('dlog', `<span>検知 ${r.id}</span><span class="res accent">${esc(r.c)}</span><code>${esc(r.p)}</code>`, i)).join('');
  html += (st.r || []).map((x, i) => {
    const r = all.get(x.id);
    return row('rlog', `<span>ラン ${r.id}</span><span class="res ${RES[r.r]}">${esc(r.r)}</span><span>${esc(r.j)}</span><span class="why">${x.e ? esc(x.e) : `もとは検知 ${r.d}`}</span>`, i);
  }).join('');
  $('#log').innerHTML = html;
}

function drawStep(s, st) {
  $('#step').innerHTML = `<div class="stepno">${k + 1} / ${s.steps.length}</div><h3>${esc(st.t)}</h3><p>${fmt(st.b)}</p>${refLink(st.ref)}`;
}

function drawInfo() {
  $('#info').innerHTML = sel && dg.node[sel]
    ? `<b>${esc(NODES[sel].label)}</b>：${fmt(NODES[sel].info)} ${refLink(NODES[sel].ref)}`
    : '箱を押すと、その箱の説明が出る。';
}

function drawPicker() {
  $('#picker').innerHTML = SCENARIOS.map((s, i) =>
    `<button class="pick" aria-pressed="${i === sc}"><b>${esc(s.name)}</b><span>${esc(s.short)}</span></button>`).join('');
  document.querySelectorAll('.pick').forEach((b, i) => { b.onclick = () => { playing = false; pickScenario(i); }; });
  $('#setup').innerHTML = `<b>この例の設定</b>　${fmt(SCENARIOS[sc].setup)}`;
}

function drawNav() {
  const s = SCENARIOS[sc], last = k === s.steps.length - 1;
  $('#play').textContent = playing ? '❚❚ 止める' : last ? '↻ 最初から再生' : '▶ 自動で再生';
  $('#prev').disabled = k === 0;
  $('#next').disabled = last;
  $('#dots').innerHTML = s.steps.map((x, i) =>
    `<button class="dot ${i === k ? 'cur' : i < k ? 'done' : ''}" aria-label="${i + 1} 段目：${esc(x.t)}"${i === k ? ' aria-current="step"' : ''}></button>`).join('');
  document.querySelectorAll('.dot').forEach((d, i) => { d.onclick = () => { playing = false; go(sc, i, true); }; });
}

/* ---------- 進める・戻す ---------- */

function go(nsc, nk, move) {
  clearTimeout(timer);
  gen++;
  k = nk; sc = nsc;
  const s = SCENARIOS[sc], st = s.steps[k], moving = move && !lessMotion.matches;
  dg.tokens.textContent = '';
  drawStep(s, st);
  drawLog(s, st, moving);
  drawNav();
  if (moving) animate(s, st, gen);
  else {
    view = viewAfter(s, k); paint();
    if (playing) animateStill(s, st);
  }
  try { history.replaceState(null, '', `#${s.id}-${k + 1}`); } catch (e) { /* file:// で使えないブラウザもある */ }
}
// 動きを減らす設定のときの自動再生：札は動かさず、段だけを進める
function animateStill(s, st) {
  timer = setTimeout(() => {
    if (k < s.steps.length - 1) go(sc, k + 1, true);
    else { playing = false; drawNav(); }
  }, 2500 + 45 * st.b.length);
}

function pickScenario(i, step = 0, move = true) {
  sc = i; sel = null;
  buildDiagram(SCENARIOS[sc]);
  drawPicker();
  drawInfo();
  go(i, step, move);
}

const next = () => { playing = false; if (k < SCENARIOS[sc].steps.length - 1) go(sc, k + 1, true); else drawNav(); };
const prev = () => { playing = false; if (k > 0) go(sc, k - 1, false); else drawNav(); };
$('#next').onclick = next;
$('#prev').onclick = prev;
$('#play').onclick = () => {
  if (playing) { playing = false; go(sc, k, false); return; }
  playing = true;
  go(sc, k === SCENARIOS[sc].steps.length - 1 ? 0 : k, true);
};
document.addEventListener('keydown', (ev) => {
  if (!opened || ev.altKey || ev.ctrlKey || ev.metaKey) return;
  if (ev.key === 'ArrowRight') next();
  else if (ev.key === 'ArrowLeft') prev();
});
narrowScreen.addEventListener('change', () => { if (opened) { playing = false; pickScenario(sc, k, false); } });

// 図を出す・隠す（pages.js から呼ぶ）。id が無ければ、前に見ていた所から
function openPlayer(id, step) {
  const i = id ? SCENARIOS.findIndex((s) => s.id === id) : sc;
  const n = id ? Math.min(Math.max(step - 1, 0), SCENARIOS[i].steps.length - 1) : k;
  opened = true;
  playing = false;
  pickScenario(i, n, !id && n === 0);
}
function closePlayer() {
  opened = false;
  playing = false;
  clearTimeout(timer);
  gen++;
}
