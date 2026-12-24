# infra への依頼：図つきのページを、Tailscale の中だけで見せる

依頼した日は 2026-12-24 である。同じ日に対応済みである。

## 1. やりたいこと

Foxonar の図つきのページ（`docs/flow/`）を、スマホやノート PC から見たい。見えるのは Tailscale につないだ自分の端末だけとし、インターネットには出さない。

URL は、今ある `tailscale serve` の :443 に `/foxonar/` を足した形にする。推測されにくい文字を入れる必要は無い。

期限は付けず、公開したままにする。自動で消すしくみは要らない。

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

2. アプリの台帳（`docs/APPS.md`）に Foxonar の行を足す。

コマンドは依頼したときの案である。実際の設定は、infra のリポジトリにある。

## 4. 確かめ方

1. `tailscale serve status` で、`/foxonar/` が「tailnet only」の側にあり、前からあるパスもそのまま残っている。
2. Tailscale につないだスマホで `/foxonar/` を開くと、「図で見る Foxonar」が出て、「内部設計」に切り替えられる。
3. Tailscale を切ったスマホでは開けない。Funnel の側の `/foxonar/` でも開けない。
