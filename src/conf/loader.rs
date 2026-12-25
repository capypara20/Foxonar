use std::{
    collections::HashSet,
    error::Error,
    fmt,
    fs::read_to_string,
    hash::Hash,
    path::{Path, PathBuf},
};

use serde::de::DeserializeOwned;
use toml::de::DeTable;

use crate::conf::{BaseConf, JobTriggerConf};

/// 2 つの設定ファイルを読んだもの
#[derive(Debug)]
pub struct Conf {
    /// foxonar.toml の中身
    pub base: BaseConf,
    /// hooks.toml の中身
    pub hooks: JobTriggerConf,
}

impl Conf {
    /// foxonar.toml と、その隣の hooks.toml を読む（設計書 4.5「設定ファイルの形」）
    pub fn load(foxonar_toml: &Path) -> Result<Self, ConfError> {
        let base = Source::read(foxonar_toml)?;
        let hooks = Source::read(&foxonar_toml.with_file_name("hooks.toml"))?;
        Self::from_sources(&base, &hooks)
    }

    /// ファイルを読むところと分けておく。テストで、本物のファイルを作らずに済む
    fn from_sources(base: &Source, hooks: &Source) -> Result<Self, ConfError> {
        let conf = Self {
            base: base.parse()?,
            hooks: hooks.parse()?,
        };
        conf.check_same_id(base, hooks)?;
        conf.check_targets(hooks)?;
        Ok(conf)
    }

    /// 同じ種類で同じ ID が 2 つあれば失敗にする（設計書 4.5「設定ファイルの形」）
    ///
    /// 種類が違えば、同じ ID でもよい
    fn check_same_id(&self, base: &Source, hooks: &Source) -> Result<(), ConfError> {
        let folders = self.base.folder.iter().map(|f| &f.id);
        if let Some((i, id)) = find_same(folders) {
            let message = format!("監視フォルダの ID `{}` が 2 つあります", id.0);
            return Err(base.error_at("folder", i, "id", None, message));
        }
        let triggers = self.hooks.trigger.iter().map(|t| &t.id);
        if let Some((i, id)) = find_same(triggers) {
            let message = format!("トリガーの ID `{}` が 2 つあります", id.0);
            return Err(hooks.error_at("trigger", i, "id", None, message));
        }
        let jobs = self.hooks.job.iter().map(|j| &j.id);
        if let Some((i, id)) = find_same(jobs) {
            let message = format!("ジョブの ID `{}` が 2 つあります", id.0);
            return Err(hooks.error_at("job", i, "id", None, message));
        }
        Ok(())
    }

    /// トリガーが、無い監視フォルダやジョブを指していれば失敗にする（設計書 4.2「読み直し」）
    fn check_targets(&self, hooks: &Source) -> Result<(), ConfError> {
        for (i, trigger) in self.hooks.trigger.iter().enumerate() {
            let folder = &trigger.target_folder_id;
            if !self.base.folder.iter().any(|f| f.id == *folder) {
                let message = format!("監視フォルダ `{}` が foxonar.toml にありません", folder.0);
                return Err(hooks.error_at("trigger", i, "target_folder_id", None, message));
            }
            for (k, job) in trigger.jobs.iter().enumerate() {
                if !self.hooks.job.iter().any(|j| j.id == *job) {
                    let message = format!("ジョブ `{}` が hooks.toml にありません", job.0);
                    return Err(hooks.error_at("trigger", i, "jobs", Some(k), message));
                }
            }
        }
        Ok(())
    }
}

/// 前に出てきたものと同じものを探し、何番目か（0 から）と一緒に返す
fn find_same<T: Eq + Hash>(items: impl Iterator<Item = T>) -> Option<(usize, T)> {
    let mut seen = HashSet::new();
    for (i, item) in items.enumerate() {
        if seen.contains(&item) {
            return Some((i, item));
        }
        seen.insert(item);
    }
    None
}

/// 設定ファイル 1 つ分の文。エラーにファイル名を出せるように、パスと一緒に持つ
struct Source {
    path: PathBuf,
    text: String,
}

impl Source {
    fn read(path: &Path) -> Result<Self, ConfError> {
        match read_to_string(path) {
            Ok(text) => Ok(Self {
                path: path.to_path_buf(),
                text,
            }),
            Err(e) => Err(ConfError {
                path: path.to_path_buf(),
                message: e.to_string(),
            }),
        }
    }

    fn parse<T: DeserializeOwned>(&self) -> Result<T, ConfError> {
        toml::from_str(&self.text).map_err(|e| self.error(e.to_string()))
    }

    fn error(&self, message: String) -> ConfError {
        ConfError {
            path: self.path.clone(),
            message,
        }
    }

    /// `[[table]]` の index 番目（0 から）にある key を指すエラーを作る。
    /// 値が配列なら、item で何番目の要素かも指せる
    fn error_at(
        &self,
        table: &str,
        index: usize,
        key: &str,
        item: Option<usize>,
        message: String,
    ) -> ConfError {
        match self.line_of(table, index, key, item) {
            Some(line) => self.error(format!("{line} 行目：{message}")),
            None => self.error(message),
        }
    }

    /// キーの値が何行目にあるか
    ///
    /// struct には行番号が残らないので、失敗したときだけ、もう一度読んで探す
    fn line_of(&self, table: &str, index: usize, key: &str, item: Option<usize>) -> Option<usize> {
        let root = DeTable::parse(&self.text).ok()?;
        let value = root.get_ref().get(table)?.get_ref().get(index)?;
        let mut value = value.get_ref().get(key)?;
        if let Some(item) = item {
            value = value.get_ref().get(item)?;
        }
        let start = value.span().start;
        Some(self.text[..start].matches('\n').count() + 1)
    }
}

/// 読み込みの失敗。どのファイルの、何行目の、何が悪いか
#[derive(Debug)]
pub struct ConfError {
    path: PathBuf,
    /// 行番号も、この文の中に書く
    message: String,
}

impl fmt::Display for ConfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} を読み込めません\n{}",
            self.path.display(),
            self.message
        )
    }
}

impl Error for ConfError {}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = r#"
[[folder]]
id = "inbox"
path = "/home/roze/in"
max_depth = 0
"#;

    // 文字列から、読み込みと同じ道すじで設定を作る
    fn load_texts(base: &str, hooks: &str) -> Result<Conf, ConfError> {
        let source = |name: &str, text: &str| Source {
            path: PathBuf::from(name),
            text: text.to_string(),
        };
        Conf::from_sources(&source("foxonar.toml", base), &source("hooks.toml", hooks))
    }

    // foxonar.toml を指すと、隣の hooks.toml も読む
    #[test]
    fn load_reads_hooks_next_to_foxonar_toml() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/foxonar.toml");
        let conf = Conf::load(&path).unwrap();

        assert_eq!(conf.base.folder.len(), 1);
        assert_eq!(conf.hooks.trigger.len(), 1);
        assert_eq!(conf.hooks.job.len(), 1);
    }

    // ファイルを開けないときも、どのファイルかを出す
    #[test]
    fn missing_file_error_has_file_name() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/no-such.toml");
        let e = Conf::load(&path).unwrap_err().to_string();
        assert!(e.contains("no-such.toml"), "{e}");
    }

    // 書き間違いは、2 つのうちのどちらのファイルの、何行目かを出す
    #[test]
    fn syntax_error_has_file_name_and_line() {
        let e = load_texts("[[folder]\n", "").unwrap_err().to_string();
        assert!(e.contains("foxonar.toml") && e.contains("line 1"), "{e}");

        let e = load_texts(FOLDER, "\n[[trigger]]\nid = \n")
            .unwrap_err()
            .to_string();
        assert!(e.contains("hooks.toml") && e.contains("line 3"), "{e}");
    }

    // 最小のトリガー。1 行目が [[trigger]]、2 行目が id
    fn trigger(id: &str, folder: &str, jobs: &str) -> String {
        format!(
            "[[trigger]]\nid = '{id}'\ntarget_folder_id = '{folder}'\nchanges = ['create']\njobs = {jobs}\n"
        )
    }

    // 最小のジョブ。1 行目が [[job]]、2 行目が id
    fn job(id: &str) -> String {
        format!("[[job]]\nid = '{id}'\nsteps = [{{ exec = 'ls' }}]\n")
    }

    // 同じ種類で同じ ID が 2 つあれば失敗。2 つ目の行を出す（設計書 4.5「設定ファイルの形」）
    #[test]
    fn same_id_is_error() {
        // FOLDER は 5 行で、1 行目は空行。2 つ目の id は 5 + 3 行目
        let e = load_texts(&FOLDER.repeat(2), "").unwrap_err().to_string();
        assert!(e.contains("foxonar.toml") && e.contains("8 行目"), "{e}");
        assert!(e.contains("監視フォルダの ID `inbox`"), "{e}");

        let hooks = job("j") + &trigger("t", "inbox", "['j']").repeat(2);
        let e = load_texts(FOLDER, &hooks).unwrap_err().to_string();
        assert!(e.contains("hooks.toml") && e.contains("10 行目"), "{e}");
        assert!(e.contains("トリガーの ID `t`"), "{e}");

        let hooks = job("a") + &job("b") + &job("a");
        let e = load_texts(FOLDER, &hooks).unwrap_err().to_string();
        assert!(e.contains("hooks.toml") && e.contains("8 行目"), "{e}");
        assert!(e.contains("ジョブの ID `a`"), "{e}");
    }

    // 種類が違えば、同じ ID でもよい（設計書 4.3「設定の部品のつながり」）
    #[test]
    fn same_id_in_other_kind_is_ok() {
        let hooks = trigger("inbox", "inbox", "['inbox']") + &job("inbox");
        assert!(load_texts(FOLDER, &hooks).is_ok());
    }

    // 無い監視フォルダを指していれば失敗（設計書 4.2「読み直し」の scans の例）
    #[test]
    fn unknown_folder_id_is_error() {
        let hooks = trigger("t", "scans", "['j']") + &job("j");
        let e = load_texts(FOLDER, &hooks).unwrap_err().to_string();
        assert!(e.contains("hooks.toml") && e.contains("3 行目"), "{e}");
        assert!(e.contains("監視フォルダ `scans`"), "{e}");
    }

    // 無いジョブを指していれば失敗。2 つ目のトリガーの、2 つ目のジョブでも見つける
    #[test]
    fn unknown_job_id_is_error() {
        let hooks =
            trigger("a", "inbox", "['j']") + &trigger("b", "inbox", "['j', 'k']") + &job("j");
        let e = load_texts(FOLDER, &hooks).unwrap_err().to_string();
        assert!(e.contains("hooks.toml") && e.contains("10 行目"), "{e}");
        assert!(e.contains("ジョブ `k`"), "{e}");

        // 何行かに分けて書いた jobs では、間違えた ID のある行を出す
        let hooks = trigger("a", "inbox", "[\n  'j',\n  'k',\n]") + &job("j");
        let e = load_texts(FOLDER, &hooks).unwrap_err().to_string();
        assert!(e.contains("7 行目") && e.contains("ジョブ `k`"), "{e}");
    }

    // 指されていない監視フォルダとジョブはあってよい（設計書 4.3「設定の部品のつながり」）
    #[test]
    fn unused_folder_and_job_are_ok() {
        assert!(load_texts(FOLDER, "").is_ok());
        assert!(load_texts(FOLDER, &job("j")).is_ok());
    }
}
