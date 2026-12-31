# AI と回すループの説明書（持ち主向け）

Foxonar で Claude Code などの AI と一緒に作業するための、しくみの説明である。
AI 向けの決まりは [AGENTS.md](../AGENTS.md) に書いてある。

## ループエンジニアリングとは

- 毎回 AI に「確かめて」「直して」と指示を打つ代わりに、**AI が自分で確かめ、直すしくみ**を作ること
- 2026 年 6 月ごろから広まった言葉。プロンプト（指示文）→ コンテキスト（渡す情報）→ ハーネス（道具立て）の次の段階
- 大事なのは「合格の基準を機械で判定できること」。判定できないことは、人（持ち主）が決める

## 全体の形（3 段）

```mermaid
flowchart BT
  subgraph base["1. 土台：みんなが読む決まり"]
    agents["AGENTS.md<br>AI 共通の説明書"]
    docs["docs/<br>用語集・設計書・宿題一覧"]
  end
  subgraph tools["2. 道具：手順とチェック役"]
    skills["スキル<br>doc-check"]
    subagents["エージェント<br>term-guardian / design-verifier"]
    script["scripts/doc_check.py<br>合格の基準"]
  end
  subgraph loop["3. ループ：自分で回るしくみ"]
    hooks["フック<br>自動で確かめる"]
  end
  base --> tools --> loop
```

## 1 回の会話の中で、どう回るか

```mermaid
flowchart TD
  start(["会話の始まり"]) --> ss["SessionStart フック<br>突き合わせの件数を読み込む"]
  ss --> work["Claude が作業する"]
  work --> edit{"docs/・.github/・AGENTS.md・<br>CONTRIBUTING.md を書き換えた？"}
  edit -- はい --> post["PostToolUse フック<br>doc_check.py を走らせる"]
  post -- エラーあり --> fix["Claude がその場で直す"]
  fix --> post
  post -- エラーなし --> work
  edit -- いいえ --> done{"返事を終える？"}
  work --> done
  done --> stop["Stop フック<br>エラーは無い？"]
  stop -- 引っかかった（1 回だけ） --> work
  stop -- OK --> finish(["持ち主に報告"])
```

- **内側のループ**（書く → 確かめる → 直す）は、フックが自動で回す
- **Stop フック**は「終わる前の最後の確認」。同じ理由では 1 回しか止めないので、止まり続けることはない
- 用語集の中身に関わるものは、AI は直さずに持ち主に報告する（決めるのは持ち主）

## 部品の一覧

| 部品 | 場所 | 役割 |
|---|---|---|
| AGENTS.md | [../AGENTS.md](../AGENTS.md) | AI 共通の説明書。Claude Code も Copilot や Codex もこれを読む。Claude Code は `CLAUDE.md` があるとこちらを読まないので、`CLAUDE.md` は置かない |
| CONTRIBUTING.md | [../CONTRIBUTING.md](../CONTRIBUTING.md) | Issue・ブランチ・コミット・PR の書き方。人にも AI にも同じ決まりを当てはめる |
| 突き合わせスクリプト | [../scripts/doc_check.py](../scripts/doc_check.py) | 機械で分かるずれを見つける。設計書の節を指す番号と名前は、コードのコメントまで見る。**合格の基準** |
| コミットメッセージの確認 | [../scripts/check_msg.py](../scripts/check_msg.py) | タイトルの長さや改行の幅が、決まった形式に合っているか、AI の署名が付いていないかを確かめる |
| スキル doc-check | [skills/doc-check/SKILL.md](skills/doc-check/SKILL.md) | スクリプト＋エージェント 2 人で文書を突き合わせる手順。ふだんは前回からの差分だけを調べる。報告は `.claude/state/doc-check/` に残る |
| エージェント term-guardian | [agents/term-guardian.md](agents/term-guardian.md) | 用語の番人（読むだけ） |
| エージェント design-verifier | [agents/design-verifier.md](agents/design-verifier.md) | 設計の検証役（読むだけ）。書いた本人とは別の目。見るのは文書どうしの食い違いで、OS やクレートの実際の動きと合うかは見ない。それは、作る前に確かめる（[AGENTS.md](../AGENTS.md)「設計書は、確かめながら使う」） |
| フック | [settings.json](settings.json)、[hooks/](hooks/) | 上の図のとおり自動で動く。`settings.json` の `attribution` で、Claude Code がコミットに自分の署名を付けないようにもしている |

## 使い方

Claude Code の入力欄で、スラッシュに続けてスキルの名前を打つと呼べる。普通の言葉で頼んでも、Claude が合うスキルを選ぶ。

| 打つもの | 普通の言葉の例 | 何が起きるか |
|---|---|---|
| `/doc-check` | 「矛盾はない？」 | スクリプト → エージェント 2 人 → 報告を保存 → 裏取り → 報告（判断が要るものは、具体例つきで 4 問ずつ聞く） |

ターミナルで直接確かめることもできる。

```bash
python scripts/doc_check.py --todo
```

## 外側のループ（これから足せるもの）

今あるのは「1 回の会話の中のループ」。次の段階は、会話をまたいで AI が自分で次の仕事を始めるループである。

| しくみ | 使い方の例 | 向いていること |
|---|---|---|
| `/goal` | `/goal doc_check.py がエラー 0 で終わる` | 条件を満たすまで、Claude が自分で続ける |
| `/loop` | `/loop 30m /doc-check` | 決まった間隔で同じことを繰り返す（PC を閉じると止まる） |
| `/schedule` | 「毎朝 9 時に突き合わせて」 | クラウドで定期的に動かす |

- **注意：トークン代**。回すたびに文書を読み直すので、使った量が増える。最初は短い回数で試す
- **合格の基準が機械で判定できない仕事**（設計を決める、など）は、ループに向かない。持ち主が決める

## 新しい部品の足し方

- **スキル**：`.claude/skills/<名前>/SKILL.md` を作る。先頭の `description` に「いつ使うか」を具体的に書くと、Claude が自分で選ぶ
- **エージェント**：`.claude/agents/<名前>.md` を作る。`tools:` で使える道具を絞る（読むだけなら `Read, Grep, Glob`）
- **フック**：`.claude/hooks/` に Python のスクリプトを置き、`settings.json` に登録する。終了コード 2 で、標準エラーの文が Claude に届く
- **実装が始まったら**：Stop フックに `cargo fmt --check`・`cargo clippy`・`cargo test` を足すと、「テストが通るまで終われない」ループになる

## 注意

- フックは Python で書いている。Linux で `python` が無い（`python3` しか無い）ときは、`settings.json` の `python` を `python3` に変える
- フックを一時的に止めたいときは、`.claude/settings.local.json` に `{"disableAllHooks": true}` と書く（このファイルは git に入らない）
- `.claude/notes.md` と `.claude/notes-ai.md` は、手元だけの作業メモで、git には入らない。あれば、SessionStart フックが「まだやっていないこと」の節を読み込む
- フックの覚え書き（同じ注意を繰り返さないため）と、doc-check のエージェントの報告は `.claude/state/` にある。git には入らない
- `.claude/README.md`（このファイル）は、書き換えても PostToolUse フックの対象ではない（リンク切れは `doc_check.py` で分かる）
