---
name: doc-check
description: 'Cross-check the Foxonar docs (glossary, design doc, open questions) and report mismatches, contradictions and gaps. Use when asked 「矛盾点はない？」「矛盾はない？」「ずれてない？」「突き合わせて」「整合性を確かめて」「用語の使い方は合ってる？」, at a design milestone, or after writing decisions into the docs.'
---

# Doc check

Run a script and two read-only agents, verify what they find, then report to the owner. **Write saved reports, questions and the final report in Japanese.**

## 1. Run the script

```bash
python scripts/doc_check.py --todo
```

It finds errors (broken links, unclosed code blocks, glossary order), warnings (banned words, leftover 「論点 X」), translation drift, and lists the 「決めること」 in `docs/todo.ja.md`.

## 2. Run both agents in parallel

Start both in one message with the Agent tool.

- `term-guardian`: are words used as the glossary defines them?
- `design-verifier`: contradictions, decisions not written down, unhandled cases

**Scope.** Default to changes since the last check. Check everything only at a design milestone, when the owner says 「全部」, or when there is no earlier report. The last checked commit is in the header of the newest report in `.claude/state/doc-check/`.

```bash
ls .claude/state/doc-check/
git diff <last checked commit> -- docs/
```

Give each agent:

- the scope: the diff itself, with "focus on the changed lines and read other docs only to compare", or "everything"
- the script output, so it does not repeat those findings
- "Every finding needs file:line and an exact quote. Report in Japanese."

## 3. Save the reports

Before verifying, save each report unedited, so it survives a context summary. The folder is git-ignored.

- `.claude/state/doc-check/YYYY-MM-DD-HHMM-term-guardian.md`
- `.claude/state/doc-check/YYYY-MM-DD-HHMM-design-verifier.md`

Start each file with this header. The next check reads the commit from it.

```markdown
- 日時：YYYY-MM-DD HH:MM
- コミット：<git rev-parse --short HEAD>（文書に未コミットの変更があれば「＋未コミットの変更」）
- 範囲：変えた所（git diff <commit> -- docs/）／全部
```

## 4. Verify every finding

Do not trust the agents. Read each quoted line yourself. Check that the quote is there and that it really conflicts with a decision in context. Drop what you cannot confirm, or mark it 「未確認」.

## 5. Report to the owner

Use bullets with `file:line`, in three groups:

1. **すぐ直せる書き間違い**: links, symbols, wording, or copying an existing decision to where it is missing
2. **判断が要るもの**: glossary changes, conflicting decisions, new words, unhandled cases. Offer them as candidates for `docs/todo.ja.md`
3. **宿題の数**: the count, and what was added or removed. List them all only if asked

### Asking for decisions

Abstract questions do not get useful answers. Use AskUserQuestion, at most 4 questions at a time, most important first. Each question needs:

- a concrete timeline in a code block, with file names, job names, trigger settings and times
- a one-line meaning of each glossary term it uses
- why a user would set things up this way
- what happens in the example under each option

Put the recommended option first and label it 「（おすすめ）」. If the owner does not follow, or doubts it can happen, give 2 or 3 more concrete cases instead of rephrasing.

Bad: 「依存先が移動したあとのジョブは、無視でよいですか？」

Good:

```
トリガー T：inbox・作成・*.pdf
  ジョブ A：report.pdf を done\ へ移動する
  ジョブ B：Slack に「届いた」と知らせる（B は A に依存）

A が成功 → B は始める直前に C:\inbox\report.pdf を確かめる → もう無い → B は無視

A が成功したとき、B を走らせますか？
```

### Fixing

- Fix group 1 only when the owner asks. Rerun step 1 until there are 0 errors.
- Do not fix group 2. Glossary changes go into `docs/todo.ja.md` first and wait for the owner's decision.
