# infra への依頼：図つきのページを、Tailscale の中だけで見せる

依頼した日は 2026-12-24 である。まだ対応していない。

## 1. やりたいこと

Foxonar の図つきのページ（`docs/flow/`）を、スマホやノート PC から見たい。見えるのは Tailscale につないだ自分の端末だけとし、インターネットには出さない。

URL は、今ある `tailscale serve` の :443 に `/foxonar/` を足した形にする。推測されにくい文字を入れる必要は無い。

しばらく見られればよいので、公開してから 7 日で自動で消す。

## 2. アプリ側が用意したもの

- ファイルは `/home/capypara20/.local/state/foxonar/zu/index.html` の 1 つだけである。CSS と JavaScript も中に入っている。
- 静的な HTML なので、ポート、コンテナ、DB、秘密は使わない。動かし続けるプログラムも無い。
- 個人情報は入っていない。中身は、公開しているリポジトリの設計書を図にしたものである。

リポジトリの作業フォルダを直接見せないのは、ブランチを切り替えると中身が変わるためである。ページを直したら、アプリ側でこのファイルを置き換える。

## 3. お願いしたいこと

1. :443 に `/foxonar/` を足し、上のフォルダを見せる。Funnel と Caddy には出さない。今ある、ほかのパスは変えない。

   ```bash
   tailscale serve --bg --https=443 --set-path=/foxonar/ /home/capypara20/.local/state/foxonar/zu/
   ```

2. 7 日後に、`/foxonar/` の公開だけを自動で止め、`/home/capypara20/.local/state/foxonar/zu/` を消す。途中で PC を再起動しても、消し忘れない形にする。`tailscale serve reset` は、ほかのアプリの公開も消えるので使わない。

   ```bash
   tailscale serve --https=443 --set-path=/foxonar/ off
   ```

3. アプリの台帳（`docs/APPS.md`）に Foxonar の行を足す。

コマンドは案で、まだ試していない。infra の決まりに合う形に変えてよい。

## 4. 確かめ方

1. `tailscale serve status` で、`/foxonar/` が「tailnet only」の側にあり、前からあるパスもそのまま残っている。
2. Tailscale につないだスマホで `/foxonar/` を開くと、「図で見る Foxonar」が出て、「内部設計」に切り替えられる。
3. Tailscale を切ったスマホでは開けない。Funnel の側の `/foxonar/` でも開けない。
4. 自動で消すタイマーの、次に動く時刻が 7 日後になっている。
