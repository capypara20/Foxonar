use crate::conf::{Change, TriggerConf};

/// 変化がトリガーに合うかを調べる部品。設定のトリガー 1 つから 1 つ作る
pub struct Trigger {
    conf: TriggerConf,
}

impl Trigger {
    pub fn new(conf: TriggerConf) -> Self {
        Self { conf }
    }

    /// もとの設定。合ったあとに、走らせるジョブを知るために使う
    pub fn conf(&self) -> &TriggerConf {
        &self.conf
    }

    /// 1 つの変化がトリガーに合うか
    ///
    /// 種類を複数受け取るのは、「名前変更でも移動でもある」1 つの変化があるため
    /// （設計書 5.4「名前変更・移動のまとめ方」）。どれか 1 つでも合えばよい。
    ///
    /// どの監視フォルダの変化かは見ない。呼ぶ側が target_folder_id で先に選ぶ。
    pub fn matches(&self, kinds: &[Change]) -> bool {
        kinds.iter().any(|kind| self.conf.changes.contains(kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conf::JobTriggerConf;

    /// 設定ファイルと同じ書き方から、トリガーの設定を作る
    fn conf(changes: &str) -> TriggerConf {
        let text = format!(
            r#"
            [[trigger]]
            id = "t"
            target_folder_id = "inbox"
            changes = {changes}
            jobs = ["j"]
            "#
        );
        let mut hooks: JobTriggerConf = toml::from_str(&text).unwrap();
        hooks.trigger.remove(0)
    }

    // ---- 変化の種類 ----

    #[test]
    fn matches_only_listed_changes() {
        let t = Trigger::new(conf(r#"["create", "rename"]"#));
        assert!(t.matches(&[Change::Create]));
        assert!(t.matches(&[Change::Rename]));
        assert!(!t.matches(&[Change::Modify]));
        assert!(!t.matches(&[Change::Delete]));
        assert!(!t.matches(&[Change::Move]));
    }

    // 名前も場所も変わった変化には、名前変更のトリガーも移動のトリガーも反応する
    // （設計書 5.4「名前変更・移動のまとめ方」）
    #[test]
    fn rename_and_move_matches_either() {
        let both = [Change::Rename, Change::Move];
        assert!(Trigger::new(conf(r#"["rename"]"#)).matches(&both));
        assert!(Trigger::new(conf(r#"["move"]"#)).matches(&both));
        assert!(!Trigger::new(conf(r#"["create"]"#)).matches(&both));
    }
}
