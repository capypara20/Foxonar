// 図つきのページ（flow.html）の中身：設計書の見出しと、「動きの流れ」の図の箱と例。
// 例を直すとき・設計書と食い違っていないか確かめるときは、このファイルを見る。
// flow.js より先に読み込む（ここの const を flow.js が使う）。

const DESIGN_URL = 'https://github.com/capypara20/Foxonar/blob/main/docs/design.ja.md';

// 設計書の見出し（番号も含めて、そのまま）。GitHub の見出しへのリンクを作るのに使う
const REF = {
  overview: '2.2 動きの流れ',
  start: '2.3 起動のしかた',
  stop: '2.5 コアを止めるとき',
  web: '3.1 つなぎ方と守り方',
  files: '4.1 形式と書き手',
  reload: '4.2 読み直し',
  steps: '4.4 ステップ',
  shape: '4.5 設定ファイルの形',
  rename: '5.4 名前変更・移動のまとめ方',
  folder: '5.6 フォルダの変化',
  known: '5.7 止まっている間と、覚えている中身',
  lost: '5.8 監視フォルダを見失ったとき',
  firing: '6.2 自分が起こした変化',
  precheck: '7.2 始める直前の確かめ',
  redo: '7.6 やり直し',
  toast: '9. デスクトップ通知',
  modules: '10.2 プログラムの組み立て',
  db: '10.3 SQLite と ID',
  receive: '5.1 OS イベントの受け取り方',
  narrow: '5.2 監視フォルダの条件',
  debounce: '5.3 デバウンスのまとめ方',
  filter: '6.1 名前変更・移動とフィルタ',
  parts: '4.3 設定の部品のつながり',
  pending: '6.3 待ち表で待つもの',
  fail: '7.1 失敗と依存',
  result: '7.3 ステップの成否',
  logs: '8.1 3 つのログと保存のしかた',
  columns: '8.2 列と ID',
};

// 図の箱。sub は、例がその箱に札（tags）を付けないときに出す小さい字
const NODES = {
  os:      { label: 'OS イベント', sub: '受け取る', shape: 'proc', ref: 'receive',
             info: 'OS が返してくる「ファイルが変わった」の知らせ 1 件。まだ手を加えていないもの。' },
  narrow:  { label: '条件で絞る', sub: 'フォルダの条件', shape: 'proc', ref: 'narrow',
             info: '監視フォルダの条件に合わないものを、ここで捨てる。捨てたものは検知ログにも残らない。' },
  deb:     { label: 'デバウンス', sub: '待ってまとめる', shape: 'proc', ref: 'debounce',
             info: '同じパスの OS イベントを少し待ってまとめる。はじめとおわりの状態（無い・ある）だけを見る。' },
  change:  { label: '変化', sub: '検知する', shape: 'proc', ref: 'debounce',
             info: '1 つのパスの作成・変更・削除・名前変更・移動 1 件。' },
  trigger: { label: 'トリガー', sub: '合うか見る', shape: 'dec', ref: 'parts',
             info: 'フォルダ、変化の種類、ファイルかフォルダか、深さ、名前のフィルタの 5 つに、すべて合うかを見る。' },
  pending: { label: '待ち表', sub: '順番を待つ', shape: 'proc', ref: 'pending',
             info: '書き込みが終わり、同じパスの発火が動いていなくなるまで、パスごとに待つ所。' },
  firing:  { label: '発火', sub: 'ランを作る', shape: 'proc', ref: 'fail',
             info: 'トリガーに書いたジョブを走らせること。ジョブごとに、ランを 1 つ作る。' },
  run:     { label: 'ラン', sub: 'ジョブを実行', shape: 'proc', ref: 'fail',
             info: 'ジョブの実行 1 回分。ジョブの中のステップは、順番に 1 つずつ走る。' },
  dlog:    { label: '検知ログ', sub: '何が届いたか', shape: 'db', ref: 'logs',
             info: '検知した変化 1 件ごとの記録。トリガーに合わなかった変化も残る。' },
  stop:    { label: '終わり', sub: '合わないとき', shape: 'end', ref: 'parts',
             info: 'どのトリガーにも合わない変化は、ここで終わり。検知ログには残っている。' },
  rlog:    { label: 'ランログ', sub: '何を実行したか', shape: 'db', ref: 'columns',
             info: 'ラン 1 回ごとの記録。始めなかったときも「無視」の行と理由が残る。' },
};

// 例。
// chain：図の横 1 列に並べる箱（ログと「終わり」は、下に自動で付く）
// extra：その例だけで使う線
// steps の 1 つが 1 段：
//   t：題、b：説明（1〜2 文）、ref：設計書の見出し、ev：届いた OS イベント
//   at：はじめから光る箱、busy：この段の間ずっと動いている箱
//   go：札の動き。[線, 札の字] を並べたものが 1 回分で、同じ回のものは一緒に動く
//   tags：着いた箱に出す小さい字
//   d：検知ログの行、r：ランログの行（同じ ID なら書き換え）
const SCENARIOS = [
  {
    id: 'photo', name: '写真が届いた', short: '基本の流れ',
    setup: '`C:\\in` に `*.jpg` が来たら、thumbnail（縮小画像を作る）と backup（写しを取る）を走らせる',
    chain: ['os', 'narrow', 'deb', 'change', 'trigger', 'firing', 'run'],
    steps: [
      { t: 'ブラウザが写真を書き終える', at: ['os'], tags: { os: 'Created など' }, ref: 'receive',
        ev: ['Created  photo.jpg.crdownload', 'Changed  photo.jpg.crdownload   （何度も）', 'Renamed  photo.jpg.crdownload → photo.jpg'],
        b: 'ブラウザは仮の名前で書き、書き終わったら `photo.jpg` に変える。OS は、そのたびに OS イベントを返してくる。' },
      { t: '仮の名前のものを捨てる', at: ['os'], go: [[['os-narrow', 'photo.jpg']]], tags: { narrow: '仮の名前は外す' }, ref: 'filter',
        b: '`*.crdownload` は、監視フォルダの条件で外してある。外した名前からの名前変更は、`photo.jpg` の Created として扱う。' },
      { t: '1 つの変化にまとめる', at: ['narrow'],
        go: [[['narrow-deb', 'photo.jpg']], [['deb-change', '作成']], [['change-dlog', '検知 101']]],
        tags: { deb: '無い → ある', change: '作成', dlog: '検知 101' }, ref: 'debounce',
        d: [{ id: 101, c: '作成', p: 'C:\\in\\photo.jpg' }],
        b: 'OS イベントが静かになるまで待ち、作成 1 つにまとめる。検知ログには、トリガーに合わなくても残る。' },
      { t: 'トリガーに合うか見る', at: ['change'], go: [[['change-trigger', 'photo.jpg']]], tags: { trigger: '合う' }, ref: 'parts',
        b: '「作成」で、名前が `*.jpg` なので合う。合わなければ、ここで終わり。' },
      { t: '発火して、ランが 2 つ走る', at: ['trigger'],
        go: [[['trigger-firing', 'photo.jpg']], [['firing-run', 'ラン 42'], ['firing-run', 'ラン 43']], [['run-rlog', '42'], ['run-rlog', '43']]],
        tags: { firing: 'ラン 42・43', run: '2 つが並行', rlog: '走っている' }, busy: ['run'], ref: 'fail',
        r: [{ id: 42, d: 101, j: 'thumbnail', r: '走っている' }, { id: 43, d: 101, j: 'backup', r: '走っている' }],
        b: '書き込みが終わっているのを確かめてから発火し、ジョブごとにランを 1 つ作る。2 つは並行に走る。' },
      { t: '結果をランログに残す', at: ['run'], go: [[['run-rlog', '42 成功'], ['run-rlog', '43 成功']]],
        tags: { run: '終わった', rlog: '2 つとも成功' }, ref: 'columns',
        r: [{ id: 42, r: '成功' }, { id: 43, r: '成功' }],
        b: 'ランが終わったら、ランログの結果を書き換える。検知の番号から、もとの変化へたどれる。' },
    ],
  },

  {
    id: 'word', name: 'Word の保存', short: '実行中にまた保存したら',
    setup: '`C:\\docs` の `*.docx` が変更されたら、upload（クラウドへ送る）を走らせる。Word の一時ファイルは、条件で外してある',
    chain: ['os', 'deb', 'change', 'trigger', 'pending', 'firing', 'run'],
    extra: ['run-pending'],
    steps: [
      { t: 'Word で保存する', at: ['os'], tags: { os: 'Renamed など' }, ref: 'debounce',
        ev: ['Created  ~WRD0001.tmp   （新しい中身を書く）', 'Renamed  report.docx → ~WRL0002.tmp', 'Renamed  ~WRD0001.tmp → report.docx', 'Deleted  ~WRL0002.tmp'],
        b: 'Word は一時ファイルに書いてから、名前を入れ替える。`report.docx` の Changed は 1 回も届かない。' },
      { t: '変更 1 つにまとめる', at: ['os'],
        go: [[['os-deb', 'report.docx']], [['deb-change', '変更']], [['change-dlog', '検知 201']]],
        tags: { deb: 'ある → ある', change: '変更', dlog: '検知 201' }, ref: 'debounce',
        d: [{ id: 201, c: '変更', p: 'C:\\docs\\report.docx' }],
        b: '`report.docx` は「ある → 無い → ある」と動いた。はじめもおわりも「ある」なので、変更 1 つになる。' },
      { t: '発火して、ラン 50 が送り始める', at: ['change'],
        go: [[['change-trigger', 'report.docx']], [['trigger-pending', 'report.docx']], [['pending-firing', 'report.docx']], [['firing-run', 'ラン 50']], [['run-rlog', '50']]],
        tags: { trigger: '合う', pending: '待たずに通る', firing: 'ラン 50', run: '50 が送信中', rlog: '50 走っている' }, busy: ['run'], ref: 'pending',
        r: [{ id: 50, d: 201, j: 'upload', r: '走っている' }],
        b: '待ち表で、書き込みが終わっていることと、同じパスの発火が無いことを確かめてから発火する。' },
      { t: '送っている間に、もう一度保存する', at: ['os'],
        go: [[['os-deb', '2 回目']], [['deb-change', '変更']], [['change-dlog', '検知 202'], ['change-trigger', 'report.docx']], [['trigger-pending', 'report.docx']]],
        tags: { os: '2 回目の保存', change: '変更', dlog: '検知 202', trigger: '合う', pending: '50 を待つ' }, busy: ['run'], ref: 'pending',
        d: [{ id: 202, c: '変更', p: 'C:\\docs\\report.docx' }],
        b: 'ラン 50 がまだ動いているので、捨てずに待ち表で待つ。待つ間に何度保存しても、1 行にまとまる。' },
      { t: 'ラン 50 が終わり、待っていた分が走る', at: ['run', 'pending'],
        go: [[['run-rlog', '50 成功'], ['run-pending', '終わった']], [['pending-firing', 'report.docx']], [['firing-run', 'ラン 51']], [['run-rlog', '51']]],
        tags: { pending: '通る', firing: 'ラン 51', run: '51 が送信中', rlog: '51 走っている' }, busy: ['run'], ref: 'pending',
        r: [{ id: 50, r: '成功' }, { id: 51, d: 202, j: 'upload', r: '走っている' }],
        b: '待っていた変化が発火し、ラン 51 が新しい版を送る。捨てていたら、クラウドには古い版が残っていた。' },
      { t: 'ラン 51 も成功', at: ['run'], go: [[['run-rlog', '51 成功']]], tags: { run: '終わった', rlog: '51 成功' }, ref: 'columns',
        r: [{ id: 51, r: '成功' }],
        b: '2 回の保存に、ランが 2 つ。最後に保存した版が、クラウドに届いた。' },
    ],
  },

  {
    id: 'fail', name: '失敗と依存', short: '前のジョブが失敗したら',
    setup: '`C:\\in` に `*.jpg` が来たら、thumbnail・backup・upload を走らせる。upload は、backup が成功してから始める',
    chain: ['os', 'deb', 'change', 'trigger', 'firing', 'run'],
    extra: ['firing-rlog'],
    steps: [
      { t: '写真が届く', at: ['os'],
        go: [[['os-deb', 'cat.jpg']], [['deb-change', '作成']], [['change-dlog', '検知 101']]],
        tags: { change: '作成', dlog: '検知 101' }, ref: 'debounce',
        d: [{ id: 101, c: '作成', p: 'C:\\in\\cat.jpg' }],
        b: '`cat.jpg` の作成を検知する。ここまでは「写真が届いた」と同じ。' },
      { t: '2 つは走り、1 つは待つ', at: ['change'],
        go: [[['change-trigger', 'cat.jpg']], [['trigger-firing', 'cat.jpg']], [['firing-run', 'ラン 42'], ['firing-run', 'ラン 43']], [['run-rlog', '42'], ['run-rlog', '43'], ['firing-rlog', '44']]],
        tags: { trigger: '合う', firing: '44 は待っている', run: '42・43 が並行', rlog: '3 行できる' }, busy: ['run', 'firing'], ref: 'fail',
        r: [{ id: 42, d: 101, j: 'thumbnail', r: '走っている' }, { id: 43, d: 101, j: 'backup', r: '走っている' }, { id: 44, d: 101, j: 'upload', r: '待っている' }],
        b: 'ランは 3 つできる。upload（ラン 44）は、backup（ラン 43）が成功するまで始めない。' },
      { t: 'backup が失敗する', at: ['run'], go: [[['run-rlog', '43 失敗']]], tags: { run: '42 はまだ走る', rlog: '43 失敗' }, busy: ['run', 'firing'], ng: true, ref: 'result',
        r: [{ id: 43, r: '失敗', e: '終了コード 16：アクセスが拒否されました。' }],
        b: 'プログラムが、失敗の終了コードを返した。ステップが 1 つ失敗したら、そのランの残りのステップは走らない。' },
      { t: 'upload は始めない', at: ['firing'], go: [[['firing-rlog', '44 無視']]], tags: { firing: '44 は始めない', rlog: '44 無視' }, busy: ['run'], ref: 'fail',
        r: [{ id: 44, r: '無視', e: '依存先が成功しなかった（ラン 43）' }],
        b: 'backup が成功しなかったので、upload は「無視」になる。理由もランログに残る。' },
      { t: 'thumbnail は最後まで走る', at: ['run'], go: [[['run-rlog', '42 成功']]], tags: { run: '終わった', rlog: '42 成功' }, ref: 'fail',
        r: [{ id: 42, r: '成功' }],
        b: 'ほかのランが失敗しても、それに依存していないランは止まらない。' },
    ],
  },
];
