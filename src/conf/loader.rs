use std::{
    error::Error,
    fmt,
    fs::read_to_string,
    path::{Path, PathBuf},
};

use serde::de::DeserializeOwned;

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
        Ok(Self {
            base: base.parse()?,
            hooks: hooks.parse()?,
        })
    }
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
}
