# 作業メモ（AI の基盤）

AI と回すしくみ（AGENTS.md、CLAUDE.md、`.claude/` のスキル・エージェント・フック、`scripts/`）について、次の会話で要ることだけを書く。設計の話は [notes.md](notes.md)。
2026-12-23 より前の細かい経緯は、git の履歴にある（`git show 2b5d2c0:.claude/notes-ai.md`）。

## 覚えておくこと

- フックは、`CLAUDE_PROJECT_DIR` ではなく、届いた `cwd` から git に聞いて作業フォルダを決める。`CLAUDE_PROJECT_DIR` は、worktree の会話でも元のフォルダを指すため
- worktree の会話でも、動くのは元のフォルダのフック。フックの直しは、元のフォルダのブランチに入ってから効く
- doc-check のエージェントは重い（1 人 約 17 万トークン・約 10 分）。ふだんは前回からの差分だけを調べる
- grill の問いは、1 回に 4 問まで。残りの数を先に言い、「次に回す」を選べるようにすると進みやすかった
- 2 つの会話で同じ文書を同時に直すと、作業メモと AGENTS.md がぶつかりやすい。書く会話は worktree を分ける
- `docs/archive/`（昔の議論の記録）は git に入っていない。要るときは `git show 6fb7703:docs/archive/decisions-2026-10.ja.md`
- 図つきのページは、Linux の PC では、イメージ `browser-check:local` の中のブラウザ（Chromium・Firefox・WebKit）で確かめられる。Python の playwright で動かし、画面も撮れる
  - 無くなったら、`mcr.microsoft.com/playwright/python:v1.66.1-noble` に `pip install --break-system-packages playwright==1.66.1` を足して作り直す（版をそろえないと、ブラウザが見つからない）

## まだやっていないこと

- 2 つの会話を同時に動かすときの決まりを、AGENTS.md に書くか（Roze に聞く）
- 図つきのページ（`docs/flow/`）は、機械では人の名前しか調べていない。設計書を変えたら、人かエージェントが読んで確かめる
- Stop フックに `cargo fmt --check`・`cargo clippy`・`cargo test` を足す
- AGENTS.md の「この Windows の場所」は、今の Linux の clone には当てはまらない。直すか Roze に聞く
