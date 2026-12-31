<p align="center">
  <img src="assets/icon.png" width="128" alt="Foxonar のアイコン（フォルダから顔を出した狐）">
</p>

<h1 align="center">Foxonar</h1>

<p align="center">フォルダを監視し、条件一致でジョブを自動実行するツール（Web UI付き）</p>

<p align="center">日本語 | <a href="README.en.md">English</a></p>

## 概要

Foxonar は、指定したフォルダを監視し、条件に一致するファイルやフォルダを検知すると定義済みのジョブを自動実行します。
コピーや移動、任意のプログラム実行などに対応しており、検知内容や実行結果は Web UI から確認できます。

> [!NOTE]
> **まだ作り始めたところです。** 今できるのは、フォルダを見張って変化を表示するところまでで、ジョブはまだ走りません。決まったことは [設計書](docs/design.ja.md) にまとめています。

## 動きの例

```
C:\inbox に cat.jpg が来た
  │  書き込みが終わるのを待つ
  ▼
トリガー「写真が来たら」（監視フォルダ inbox・作成・*.jpg）に合う
  │
  ├─ ジョブ「サムネイル」 ─┐
  └─ ジョブ「バックアップ」┘ 並行に走る
        │
        ▼
結果はランログに残り、ブラウザの画面（Web UI）で見られる
```

## できること（予定）

- Windows と Linux（画面のないサーバーも含む）で、フォルダの中の作成・変更・削除・名前変更・移動を見分けます。
- ファイルの書き込みが終わり、中身がそろってから、ジョブを走らせます。
- ジョブでは、コピー・移動・削除と、プログラムの起動ができます。
- 検知した変化とジョブの結果を、すべてログに残します。
- ファイルが来たとき、ジョブが成功・失敗したときに、デスクトップ通知を出せます。
- 設定は TOML のファイルでも、ブラウザの画面でも書けます。書き換えると自動で読み直します。

## 文書

| 文書 | 中身 |
|---|---|
| [設計書](docs/design.ja.md)（[英訳](docs/design.md)） | 決まった「どうやるか」 |
| [用語集](docs/glossary.ja.md)（[英訳](docs/glossary.md)） | Foxonar で使う言葉の意味 |
| [宿題一覧](docs/todo.ja.md) | まだ決めていないことと、その案 |
| [図つきのページ](docs/flow/flow.html) | 外部設計（使う人から見えるもの）と内部設計（中のしくみ）を、図で見られます。変化が届いてからランが終わるまでは、動く図で追えます。GitHub では HTML のまま表示されるので、clone かダウンロードをして、ブラウザで開いてください |

日本語の文書が正本です。英訳と食い違うときは、日本語版に従います。

## 開発

Rust 1.101.0 を使います（`rust-toolchain.toml` で決めています）。PR を出すと、GitHub Actions が Linux と Windows の両方でテストします。

Linux で Windows 向けの .exe をビルドするときは、mingw-w64 を入れてから、次のコマンドを使います。

```bash
cargo build --target x86_64-pc-windows-gnu
```

AI エージェント（Claude Code など）と一緒に設計しています。AI 向けの説明書は [AGENTS.md](AGENTS.md)、Issue・コミット・PR の書き方は [CONTRIBUTING.md](CONTRIBUTING.md) です。

## ライセンス

ライセンスは MIT と Apache-2.0 で、使う人が好きなほうを選べます（[LICENSE-MIT](LICENSE-MIT)、[LICENSE-APACHE](LICENSE-APACHE)）。企業でも使え、変えて使ってもかまいません。

Foxonar に送ってもらった変更（プルリクエストなど）は、とくに断りが無ければ、同じ 2 つのライセンスで公開します。
