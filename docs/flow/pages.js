// 図で見る Foxonar（flow.html）の、図の切り替え。図の中身は flow.html に、動く例は flow.js にある。
// 図を足すときは、flow.html に <section class="page"> を書く。一覧はそこから作る。

const GROUPS = {
  ext: ['外部設計', '使う人から見えるもの'],
  int: ['内部設計', '中のしくみ'],
};
const pages = [...document.querySelectorAll('.page')];
let shown = null;

// それぞれの図の下に、設計書へのリンクを付ける
for (const p of pages) {
  if (!p.dataset.refs) continue;
  const box = document.createElement('p');
  box.className = 'refs';
  box.innerHTML = p.dataset.refs.split(' ').map(refLink).join('');
  p.append(box);
}

const link = (p, text, cls, cur) => `<a class="${cls}" href="#${p.id}"${cur ? ' aria-current="page"' : ''}>${text}</a>`;

function show(id) {
  // #word-3 のような印は、動く例の段を指す
  const step = id.match(/^([a-z]+)-(\d+)$/), known = step && SCENARIOS.some((s) => s.id === step[1]);
  const p = known ? pages.find((x) => 'player' in x.dataset) : pages.find((x) => x.id === id) || pages[0];
  const g = p.dataset.group, mates = pages.filter((x) => x.dataset.group === g), i = pages.indexOf(p);
  const moved = shown && shown !== p;
  shown = p;
  pages.forEach((x) => { x.hidden = x !== p; });
  $('#groups').innerHTML = Object.entries(GROUPS).map(([k, [name, sub]]) =>
    link(pages.find((x) => x.dataset.group === k), `<b>${name}</b><span>${sub}</span>`, 'group', k === g)).join('');
  $('#topics').innerHTML = mates.map((x) => link(x, x.dataset.title, 'topic', x === p)).join('');
  const side = (x, l, r) => (x ? link(x, l + x.dataset.title + r, 'btn') : '<span></span>');
  $('#turn').innerHTML = side(pages[i - 1], '◀ ', '') + side(pages[i + 1], '', ' ▶');
  if ('player' in p.dataset) openPlayer(known ? step[1] : null, known ? Number(step[2]) : 1);
  else closePlayer();
  if (moved) scrollTo(0, 0);
}

window.addEventListener('hashchange', () => show(location.hash.slice(1)));
show(location.hash.slice(1));
