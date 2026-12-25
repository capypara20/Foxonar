use crate::conf::{Change, Filter, TriggerConf};
use globset::{GlobBuilder, GlobMatcher};
use regex::{Regex, RegexBuilder};
use std::{error::Error, path::Path};

/// 大文字と小文字を区別しないか。Windows だけ区別しない（設計書 4.3「設定の部品のつながり」）
const IGNORE_CASE: bool = cfg!(windows);

/// 変化がトリガーに合うかを調べる部品。設定のトリガー 1 つから 1 つ作る
pub struct Trigger {
    conf: TriggerConf,
    /// フィルタを書いていなければ None（どの名前にも合う）
    filter: Option<NameMatcher>,
}

impl Trigger {
    /// フィルタの書き方が正しくなければエラーを返す
    ///
    /// 変化のたびに作り直さなくて済むよう、フィルタはここで 1 回だけ組み立てる。
    pub fn new(conf: TriggerConf) -> Result<Self, Box<dyn Error>> {
        let filter = match &conf.filter {
            Some(filter) => Some(NameMatcher::new(filter, IGNORE_CASE)?),
            None => None,
        };
        Ok(Self { conf, filter })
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
    /// 名前変更・移動では、path に変更後のパスを渡す（設計書 6.1「名前変更・移動とフィルタ」）。
    ///
    /// どの監視フォルダの変化かは見ない。呼ぶ側が target_folder_id で先に選ぶ。
    pub fn matches(&self, kinds: &[Change], path: &Path) -> bool {
        kinds.iter().any(|kind| self.conf.changes.contains(kind))
            && self.filter.as_ref().is_none_or(|f| f.is_match(path))
    }
}

/// 組み立て済みのフィルタ
enum NameMatcher {
    Glob(GlobMatcher),
    Regex(Regex),
}

impl NameMatcher {
    /// ignore_case を引数にするのは、どちらの OS でも両方の動きをテストできるようにするため
    fn new(filter: &Filter, ignore_case: bool) -> Result<Self, Box<dyn Error>> {
        match filter {
            Filter::Glob(pattern) => {
                let glob = GlobBuilder::new(pattern)
                    .case_insensitive(ignore_case)
                    .build()?;
                Ok(Self::Glob(glob.compile_matcher()))
            }
            Filter::Regex(pattern) => {
                let regex = RegexBuilder::new(pattern)
                    .case_insensitive(ignore_case)
                    .build()?;
                Ok(Self::Regex(regex))
            }
        }
    }

    /// パスのうち、名前だけに当てる
    fn is_match(&self, path: &Path) -> bool {
        // 「/」のように名前の無いパスは、どのフィルタにも合わない
        let Some(name) = path.file_name() else {
            return false;
        };
        match self {
            Self::Glob(glob) => glob.is_match(name),
            // 文字にできない名前（Linux ではありうる）も落とさず、読める所だけで比べる
            Self::Regex(regex) => regex.is_match(&name.to_string_lossy()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conf::JobTriggerConf;

    /// 設定ファイルと同じ書き方から、トリガーの設定を作る
    fn conf(changes: &str, filter: &str) -> TriggerConf {
        let text = format!(
            r#"
            [[trigger]]
            id = "t"
            target_folder_id = "inbox"
            changes = {changes}
            {filter}
            jobs = ["j"]
            "#
        );
        let mut hooks: JobTriggerConf = toml::from_str(&text).unwrap();
        hooks.trigger.remove(0)
    }

    fn trigger(changes: &str, filter: &str) -> Trigger {
        Trigger::new(conf(changes, filter)).unwrap()
    }

    /// Linux と同じく大文字と小文字を区別して、glob を名前に当てる
    fn glob_match(pattern: &str, name: &str) -> bool {
        let filter = Filter::Glob(pattern.to_string());
        let matcher = NameMatcher::new(&filter, false).unwrap();
        matcher.is_match(Path::new(name))
    }

    // ---- 変化の種類 ----

    #[test]
    fn matches_only_listed_changes() {
        let t = trigger(r#"["create", "rename"]"#, "");
        let path = Path::new("in/cat.jpg");
        assert!(t.matches(&[Change::Create], path));
        assert!(t.matches(&[Change::Rename], path));
        assert!(!t.matches(&[Change::Modify], path));
        assert!(!t.matches(&[Change::Delete], path));
        assert!(!t.matches(&[Change::Move], path));
    }

    // 名前も場所も変わった変化には、名前変更のトリガーも移動のトリガーも反応する
    // （設計書 5.4「名前変更・移動のまとめ方」）
    #[test]
    fn rename_and_move_matches_either() {
        let both = [Change::Rename, Change::Move];
        let path = Path::new("in/cat.jpg");
        assert!(trigger(r#"["rename"]"#, "").matches(&both, path));
        assert!(trigger(r#"["move"]"#, "").matches(&both, path));
        assert!(!trigger(r#"["create"]"#, "").matches(&both, path));
    }

    // ---- フィルタ ----

    // 変化の種類とフィルタの、両方に合ったときだけ合う
    #[test]
    fn needs_both_change_and_filter() {
        let t = trigger(r#"["create"]"#, r#"filter = { glob = "*.jpg" }"#);
        assert!(t.matches(&[Change::Create], Path::new("in/cat.jpg")));
        assert!(!t.matches(&[Change::Create], Path::new("in/cat.png")));
        assert!(!t.matches(&[Change::Delete], Path::new("in/cat.jpg")));
    }

    // 途中のフォルダの名前は見ない
    #[test]
    fn filter_sees_only_the_name() {
        assert!(glob_match("cat*", "in/photos/cat.jpg"));
        assert!(!glob_match("photos*", "in/photos/cat.jpg"));
        assert!(!glob_match("*", "/"));
    }

    // glob は、名前全体に合う必要がある
    #[test]
    fn glob_matches_whole_name() {
        assert!(glob_match("*.jpg", "cat.jpg"));
        assert!(!glob_match("*.jpg", "cat.jpg.tmp"));

        assert!(glob_match("{*.jpg,*.png}", "cat.jpg"));
        assert!(glob_match("{*.jpg,*.png}", "cat.png"));
        assert!(!glob_match("{*.jpg,*.png}", "cat.gif"));

        assert!(glob_match("scan_??.pdf", "scan_01.pdf"));
        assert!(!glob_match("scan_??.pdf", "scan_1.pdf"));
        assert!(!glob_match("scan_??.pdf", "scan_001.pdf"));
    }

    // 正規表現は、名前の一部に合えばよい
    #[test]
    fn regex_matches_part_of_name() {
        let filter = Filter::Regex(r"^IMG_\d{4}".to_string());
        let matcher = NameMatcher::new(&filter, false).unwrap();
        assert!(matcher.is_match(Path::new("in/IMG_1234.jpg")));
        assert!(matcher.is_match(Path::new("in/IMG_1234_edit.jpg")));
        assert!(!matcher.is_match(Path::new("in/IMG_12.jpg")));
        // ^ は名前の先頭を指す
        assert!(!matcher.is_match(Path::new("in/my_IMG_1234.jpg")));
        assert!(!matcher.is_match(Path::new("IMG_1234/cat.jpg")));
    }

    #[test]
    fn broken_regex_is_error() {
        let conf = conf(r#"["create"]"#, r#"filter = { regex = "(IMG" }"#);
        assert!(Trigger::new(conf).is_err());
    }

    #[test]
    fn broken_glob_is_error() {
        let conf = conf(r#"["create"]"#, r#"filter = { glob = "{*.jpg" }"#);
        assert!(Trigger::new(conf).is_err());
    }

    // ---- 大文字と小文字 ----

    #[test]
    fn glob_ignore_case() {
        let filter = Filter::Glob("*.jpg".to_string());
        let path = Path::new("CAT.JPG");
        assert!(NameMatcher::new(&filter, true).unwrap().is_match(path));
        assert!(!NameMatcher::new(&filter, false).unwrap().is_match(path));
    }

    #[test]
    fn regex_ignore_case() {
        let filter = Filter::Regex(r"^IMG_\d{4}".to_string());
        let path = Path::new("img_1234.jpg");
        assert!(NameMatcher::new(&filter, true).unwrap().is_match(path));
        assert!(!NameMatcher::new(&filter, false).unwrap().is_match(path));
    }

    // 同じ設定でも、Windows では合い、Linux では合わない（設計書 4.3「設定の部品のつながり」）
    #[test]
    fn case_follows_os() {
        let t = trigger(r#"["create"]"#, r#"filter = { glob = "*.jpg" }"#);
        let matched = t.matches(&[Change::Create], Path::new("in/CAT.JPG"));
        #[cfg(windows)]
        assert!(matched);
        #[cfg(unix)]
        assert!(!matched);
    }
}
