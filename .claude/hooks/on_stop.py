"""Stop フック：Claude が返事を終えようとしたときの、最後の確認。

コミットしていない文書の変更があるときだけ、突き合わせでエラーが無いかを確かめる
（Bash で書き換えた分も、ここで拾う）。

エラーがあれば終了コード 2 で止め、Claude にもう一度だけ動いてもらう。
同じ理由で何度も止めないように、知らせた内容を .claude/state/ に覚えておく。
"""

from __future__ import annotations

import hashlib
import sys

from _common import (
    changed_doc_files,
    load_state,
    read_input,
    run_doc_check,
    save_state,
    setup_utf8,
)


def main() -> int:
    setup_utf8()
    data = read_input()
    if data.get("stop_hook_active"):
        return 0  # このフックで一度止めたあとなので、今回は通す（止め続けない）

    if not changed_doc_files():
        return 0

    state = load_state()
    reasons: list[str] = []

    result = run_doc_check("--only-errors")
    if result.returncode == 1:
        digest = hashlib.sha1(result.stdout.encode("utf-8")).hexdigest()
        if state.get("last_error_digest") != digest:
            state["last_error_digest"] = digest
            reasons.append(
                "突き合わせでエラーがあります。自分の書き間違いなら直し、"
                "持ち主の判断が要るものは報告に含めてください。\n" + result.stdout
            )
    else:
        state.pop("last_error_digest", None)

    save_state(state)
    if not reasons:
        return 0
    sys.stderr.write("【フック：終わる前の確認】\n\n" + "\n\n".join(reasons))
    return 2


if __name__ == "__main__":
    sys.exit(main())
