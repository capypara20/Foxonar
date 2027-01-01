pub mod loader;
use serde::{Deserialize, Deserializer, de::Error};

// どの struct にも deny_unknown_fields を付ける。付けないと、キーの打ち間違いが黙って無視される。
// 例えば filter を fliter と書くと、フィルタなしになり、すべてのファイルにジョブが走る

/// 監視ディレクトリ基本設定構造体(foxonar.toml)
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseConf {
    /// 監視ディレクトリ構造体
    pub folder: Vec<TargetFolderConf>,
}

/// job・trigger 設定構造体(hooks.toml)
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobTriggerConf {
    /// Trigger 設定構造体
    /// トリガーの無い監視フォルダを書いてよい（設計書 4.3「設定の部品のつながり」）ので、書かなければ空にする
    #[serde(default)]
    pub trigger: Vec<TriggerConf>,
    /// Job 設定構造体（トリガーが無ければ、ジョブも無くてよい）
    #[serde(default)]
    pub job: Vec<JobConf>,
}

/// 監視ディレクトリ構造体
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetFolderConf {
    /// 設定のID(トリガー設定で参照)
    pub id: FolderId,
    /// nameを付与するかは任意であるためOption型に
    pub name: Option<String>,
    /// 監視するパス
    pub path: String,
    /// 監視する最大の深さ
    pub max_depth: u16,
}

/// トリガー設定構造体
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerConf {
    /// 設定のID(jobで参照)
    pub id: TriggerId,
    /// nameを付与するかは人であるためOption型に
    pub name: Option<String>,
    /// 監視フォルダのID
    pub target_folder_id: FolderId,
    /// 変化の種類
    #[serde(deserialize_with = "one_or_more")]
    pub changes: Vec<Change>,
    /// フィルタ(Glob, Regex)
    pub filter: Option<Filter>,
    /// トリガーを下に実行するjobID
    #[serde(deserialize_with = "one_or_more")]
    pub jobs: Vec<JobId>,
}

/// Job設定構造体
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobConf {
    /// JobID(トリガーで参照)
    pub id: JobId,
    /// JobName(任意)
    pub name: Option<String>,
    /// 処理
    #[serde(deserialize_with = "one_or_more")]
    pub steps: Vec<Step>,
}

// 名前は書かなくてよい。書かなければ、画面やログには ID を出す（設計書 4.3「設定の部品のつながり」）
impl TargetFolderConf {
    /// 画面やログに出す名前
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id.0)
    }
}

impl TriggerConf {
    /// 画面やログに出す名前
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id.0)
    }
}

impl JobConf {
    /// 画面やログに出す名前
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id.0)
    }
}

// 監視設定ID
#[derive(Debug, Deserialize, Clone, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct FolderId(#[serde(deserialize_with = "id_text")] String);

// トリガーID
#[derive(Debug, Deserialize, Clone, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct TriggerId(#[serde(deserialize_with = "id_text")] String);

// jobID
#[derive(Debug, Deserialize, Clone, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct JobId(#[serde(deserialize_with = "id_text")] String);

/// ID の文字を確かめながら読む。使えるのは英数字と - と _ だけ（設計書 4.3「設定の部品のつながり」）
///
/// 読むときに確かめると、toml クレートがエラーに行番号を付けてくれる
fn id_text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let id = String::deserialize(deserializer)?;
    // is_alphanumeric だと「あ」なども通るので、ascii の付くほうを使う
    let usable = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if id.is_empty() || !id.chars().all(usable) {
        return Err(D::Error::custom(format!(
            "ID `{id}` は使えません。英数字と - と _ で、1 文字以上書いてください"
        )));
    }
    Ok(id)
}

/// 1 つ以上書かれているかを確かめながら読む（設計書 4.5「設定ファイルの形」）
///
/// changes・jobs・steps のどれが空でも、トリガーやジョブを書いた意味が無くなる
fn one_or_more<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let items = Vec::deserialize(deserializer)?;
    if items.is_empty() {
        return Err(D::Error::custom("1 つ以上書いてください"));
    }
    Ok(items)
}

/// 検知種類
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    Create,
    Modify,
    Delete,
    Rename,
    Move,
}

// 正規表現なのかGlobなのか
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Filter {
    Glob(String),
    Regex(String),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub exec: String, // 動かすプログラム
    // 引数が無いときは書かなくてよい。書かなければ空の配列にして、
    // 「引数なし」の形を 1 つにする（None と [] の 2 通りにしない）
    #[serde(default)]
    pub args: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- foxonar.toml：監視フォルダ ----

    // 設定ファイルに書いた値が、そのまま struct に入るか
    #[test]
    fn read_folder() {
        let text = r#"
            [[folder]]
            id = "inbox"
            name = "受信箱"
            path = "/data/in"
            max_depth = 2

            [[folder]]
            id = "photos"
            path = "/data/photos"
            max_depth = 0
        "#;
        let conf: BaseConf = toml::from_str(text).unwrap();

        assert_eq!(conf.folder.len(), 2);
        assert_eq!(conf.folder[0].id, FolderId("inbox".to_string()));
        assert_eq!(conf.folder[0].name, Some("受信箱".to_string()));
        assert_eq!(conf.folder[0].path, "/data/in");
        assert_eq!(conf.folder[0].max_depth, 2);
        // name は書かなくてよい（設計書 4.3「設定の部品のつながり」）
        assert_eq!(conf.folder[1].name, None);
        // 0 は「制限なし」の意味だが、読んだ時点では 0 のまま届く（設計書 4.3「設定の部品のつながり」）
        assert_eq!(conf.folder[1].max_depth, 0);
    }

    // 設計書 4.5「設定ファイルの形」の foxonar.toml の例が読めるか。'…' で囲んだ Windows のパスは、\ がそのまま残る
    #[test]
    fn read_design_example_foxonar() {
        let text = r#"
            [[folder]]
            id = "inbox"
            name = "受信箱"
            path = 'C:\in'
            max_depth = 0      # 0 は制限なし
        "#;
        let conf: BaseConf = toml::from_str(text).unwrap();
        assert_eq!(conf.folder[0].path, r"C:\in");
    }

    // max_depth は必ず書く。書かなければ読み込みの失敗（設計書 4.5「設定ファイルの形」）
    #[test]
    fn missing_max_depth_is_error() {
        let text = r#"
            [[folder]]
            id = "inbox"
            path = "/data/in"
        "#;
        let result: Result<BaseConf, _> = toml::from_str(text);
        assert!(result.is_err());
    }

    // ---- 名前 ----

    // 名前を書けばその名前、書かなければ ID を出す（設計書 4.3「設定の部品のつながり」）
    #[test]
    fn display_name_falls_back_to_id() {
        let base: BaseConf = toml::from_str(
            r#"
            [[folder]]
            id = "inbox"
            name = "受信箱"
            path = "/in"
            max_depth = 0

            [[folder]]
            id = "photos"
            path = "/photos"
            max_depth = 0
        "#,
        )
        .unwrap();
        assert_eq!(base.folder[0].display_name(), "受信箱");
        assert_eq!(base.folder[1].display_name(), "photos");

        let hooks: JobTriggerConf = toml::from_str(
            r#"
            [[trigger]]
            id = "t1"
            target_folder_id = "inbox"
            changes = ["create"]
            jobs = ["j1"]

            [[job]]
            id = "j1"
            steps = [{ exec = "ls" }]
        "#,
        )
        .unwrap();
        assert_eq!(hooks.trigger[0].display_name(), "t1");
        assert_eq!(hooks.job[0].display_name(), "j1");
    }

    // ---- hooks.toml：トリガー ----

    // 設計書 4.5「設定ファイルの形」の hooks.toml の例が、トリガーとジョブを 1 つのファイルに書いたまま読めるか
    #[test]
    fn read_design_example_hooks() {
        let text = r#"
            [[trigger]]
            id = "photos"
            name = "写真が来たら"
            target_folder_id = "inbox"    # foxonar.toml の監視フォルダ
            changes = ["create", "rename"]
            filter = { glob = "*.jpg" }
            jobs = ["thumbnail"]          # このファイルの下のジョブ

            [[job]]
            id = "thumbnail"
            name = "サムネイル"
            steps = [
              { exec = "magick", args = ['${path}', '-resize', '200x200', '${parent}\thumb_${name}'] },
            ]
        "#;
        let hooks: JobTriggerConf = toml::from_str(text).unwrap();
        let t = &hooks.trigger[0];

        assert_eq!(t.id, TriggerId("photos".to_string()));
        assert_eq!(t.name, Some("写真が来たら".to_string()));
        assert_eq!(t.target_folder_id, FolderId("inbox".to_string()));
        assert_eq!(t.changes, vec![Change::Create, Change::Rename]);
        assert_eq!(t.filter, Some(Filter::Glob("*.jpg".to_string())));
        assert_eq!(t.jobs, vec![JobId("thumbnail".to_string())]);
        // トリガーが指すジョブが、同じファイルの中にある
        assert_eq!(hooks.job[0].id, t.jobs[0]);
        // '…' の中の \ はそのまま
        assert_eq!(hooks.job[0].steps[0].args[3], r"${parent}\thumb_${name}");
    }

    // トリガーのジョブは、書いた順のまま並ぶ
    #[test]
    fn trigger_jobs_keep_order() {
        let text = r#"
            [[trigger]]
            id = "photos"
            target_folder_id = "inbox"
            changes = ["create"]
            jobs = ["thumbnail", "backup"]
        "#;
        let hooks: JobTriggerConf = toml::from_str(text).unwrap();
        assert_eq!(
            hooks.trigger[0].jobs,
            vec![JobId("thumbnail".to_string()), JobId("backup".to_string())]
        );
    }

    // 変化の種類 5 つが、すべて読めるか
    #[test]
    fn read_all_changes() {
        let text = r#"
            [[trigger]]
            id = "all"
            target_folder_id = "inbox"
            changes = ["create", "modify", "delete", "rename", "move"]
            jobs = ["j1"]
        "#;
        let hooks: JobTriggerConf = toml::from_str(text).unwrap();
        assert_eq!(
            hooks.trigger[0].changes,
            vec![
                Change::Create,
                Change::Modify,
                Change::Delete,
                Change::Rename,
                Change::Move,
            ]
        );
    }

    // フィルタは regex でも書ける。書かなければ None（設計書 4.5「設定ファイルの形」）
    #[test]
    fn read_filter_regex_and_none() {
        let text = r#"
            [[trigger]]
            id = "with-regex"
            target_folder_id = "inbox"
            changes = ["create"]
            filter = { regex = '^IMG_\d+\.jpg$' }
            jobs = ["j1"]

            [[trigger]]
            id = "no-filter"
            target_folder_id = "inbox"
            changes = ["create"]
            jobs = ["j1"]
        "#;
        let hooks: JobTriggerConf = toml::from_str(text).unwrap();
        assert_eq!(
            hooks.trigger[0].filter,
            Some(Filter::Regex(r"^IMG_\d+\.jpg$".to_string()))
        );
        assert_eq!(hooks.trigger[1].filter, None);
    }

    // 変化の種類の打ち間違いは、読み込みの失敗
    #[test]
    fn unknown_change_is_error() {
        let text = r#"
            [[trigger]]
            id = "photos"
            target_folder_id = "inbox"
            changes = ["craete"]
            jobs = ["j1"]
        "#;
        let result: Result<JobTriggerConf, _> = toml::from_str(text);
        assert!(result.is_err());
    }

    // glob と regex の両方は書けない（設計書 4.5「設定ファイルの形」）
    #[test]
    fn both_glob_and_regex_is_error() {
        let text = r#"
            [[trigger]]
            id = "photos"
            target_folder_id = "inbox"
            changes = ["create"]
            filter = { glob = "*.jpg", regex = ".*" }
            jobs = ["j1"]
        "#;
        let result: Result<JobTriggerConf, _> = toml::from_str(text);
        assert!(result.is_err());
    }

    // トリガーの無い監視フォルダを書いてよい（設計書 4.3「設定の部品のつながり」）ので、hooks.toml が空でも読める
    #[test]
    fn empty_hooks_is_ok() {
        let hooks: JobTriggerConf = toml::from_str("").unwrap();
        assert!(hooks.trigger.is_empty());
        assert!(hooks.job.is_empty());
    }

    // ---- hooks.toml：ジョブ ----

    // ステップは書いた順に並ぶ
    #[test]
    fn read_job() {
        // { } の中の改行と、最後の , は TOML 1.1 の書き方（設計書 4.5「設定ファイルの形」）
        let text = r#"
            [[job]]
            id = "thumbnail"
            name = "サムネイル"
            steps = [
              { exec = "magick", args = ['${path}', '-resize', '200x200', '${parent}/thumb_${name}'] },
              {
                exec = "upload",
                args = ['${parent}/thumb_${name}'],
              },
            ]
        "#;
        let hooks: JobTriggerConf = toml::from_str(text).unwrap();
        let j = &hooks.job[0];

        assert_eq!(j.id, JobId("thumbnail".to_string()));
        assert_eq!(j.name, Some("サムネイル".to_string()));
        assert_eq!(j.steps.len(), 2);
        assert_eq!(j.steps[0].exec, "magick");
        assert_eq!(
            j.steps[0].args,
            vec!["${path}", "-resize", "200x200", "${parent}/thumb_${name}"]
        );
        assert_eq!(j.steps[1].exec, "upload");
        // ジョブだけで、トリガーが無くても読める（設計書 4.3「設定の部品のつながり」）
        assert!(hooks.trigger.is_empty());
    }

    // args は書かなくてよい。書かなくても、空の配列を書いても、同じ「引数なし」になる（設計書 4.5「設定ファイルの形」）
    #[test]
    fn args_can_be_omitted() {
        let text = r#"
            [[job]]
            id = "no-args"
            steps = [
              { exec = "sync" },
              { exec = "sync", args = [] },
            ]
        "#;
        let hooks: JobTriggerConf = toml::from_str(text).unwrap();
        let steps = &hooks.job[0].steps;
        assert_eq!(steps[0].args, Vec::<String>::new());
        assert_eq!(steps[1].args, Vec::<String>::new());
    }

    // ---- 読み込みの失敗 ----

    // 読み込みの失敗の文を取り出す。何行目かも、この文に入っている
    fn error_of<T: serde::de::DeserializeOwned + std::fmt::Debug>(text: &str) -> String {
        toml::from_str::<T>(text).unwrap_err().to_string()
    }

    // 知らないキーは読み込みの失敗にし、何行目のどのキーかを出す（設計書 4.5「設定ファイルの形」）
    #[test]
    fn unknown_key_is_error() {
        let text = r#"
[[trigger]]
id = "photos"
target_folder_id = "inbox"
changes = ["create"]
fliter = { glob = "*.jpg" }
jobs = ["thumbnail"]
"#;
        let e = error_of::<JobTriggerConf>(text);
        assert!(e.contains("line 6"), "{e}");
        assert!(e.contains("unknown field `fliter`"), "{e}");
    }

    // 知らないキーは、どの場所に書いても失敗になる
    #[test]
    fn unknown_key_is_error_everywhere() {
        // 監視フォルダの中と、いちばん外側
        let folder = "[[folder]]\nid = 'a'\npath = '/a'\nmax_depth = 0\n";
        let e = error_of::<BaseConf>(&format!("{folder}pathh = '/b'\n"));
        assert!(e.contains("line 5") && e.contains("`pathh`"), "{e}");
        let e = error_of::<BaseConf>(&format!("{folder}[[foldr]]\n"));
        assert!(e.contains("line 5") && e.contains("`foldr`"), "{e}");

        // hooks.toml のいちばん外側、ジョブ、ステップ、フィルタ
        let e = error_of::<JobTriggerConf>("[[triger]]\n");
        assert!(e.contains("line 1") && e.contains("`triger`"), "{e}");
        let e = error_of::<JobTriggerConf>("[[job]]\nid = 'j'\nstep = []\n");
        assert!(e.contains("line 3") && e.contains("`step`"), "{e}");
        let e = error_of::<JobTriggerConf>(
            "[[job]]\nid = 'j'\nsteps = [\n  { exec = 'ls', arg = [] },\n]\n",
        );
        assert!(e.contains("line 4") && e.contains("`arg`"), "{e}");
        let e = error_of::<JobTriggerConf>("[[trigger]]\nfilter = { globb = '*' }\n");
        assert!(e.contains("line 2") && e.contains("`globb`"), "{e}");
    }

    // ID に使えるのは、英数字と - と _ だけ（設計書 4.3「設定の部品のつながり」）
    #[test]
    fn id_characters() {
        let folder = |id: &str| format!("[[folder]]\nid = '{id}'\npath = '/a'\nmax_depth = 0\n");

        for id in ["inbox", "In-Box_2", "7"] {
            let conf: BaseConf = toml::from_str(&folder(id)).unwrap();
            assert_eq!(conf.folder[0].id, FolderId(id.to_string()));
        }
        for id in ["", "in box", "in.box", "受信箱", "ｉｎｂｏｘ"] {
            let e = error_of::<BaseConf>(&folder(id));
            assert!(
                e.contains("line 2") && e.contains(&format!("`{id}`")),
                "{e}"
            );
        }
    }

    // トリガーとジョブの ID も、ほかの ID を指すところも、同じように確かめる
    #[test]
    fn id_characters_in_hooks() {
        let e = error_of::<JobTriggerConf>("[[trigger]]\nid = 'a b'\n");
        assert!(e.contains("line 2") && e.contains("`a b`"), "{e}");
        let e = error_of::<JobTriggerConf>("[[trigger]]\nid = 'a'\ntarget_folder_id = 'b/c'\n");
        assert!(e.contains("line 3") && e.contains("`b/c`"), "{e}");
        let e = error_of::<JobTriggerConf>("[[job]]\nid = 'c d'\n");
        assert!(e.contains("line 2") && e.contains("`c d`"), "{e}");
        // 配列の中の間違いは、toml クレートが配列の始まりの行を指す。どの ID かは文で分かる
        let e = error_of::<JobTriggerConf>("[[trigger]]\njobs = [\n  'ok',\n  'd e',\n]\n");
        assert!(e.contains("line 2") && e.contains("`d e`"), "{e}");
    }

    // changes・jobs・steps は 1 つ以上書く（設計書 4.5「設定ファイルの形」）
    #[test]
    fn empty_list_is_error() {
        let cases = [
            ("changes", "[[trigger]]\nid = 't'\nchanges = []\n"),
            ("jobs", "[[trigger]]\nid = 't'\njobs = []\n"),
            ("steps", "[[job]]\nid = 'j'\nsteps = []\n"),
        ];
        for (key, text) in cases {
            let e = error_of::<JobTriggerConf>(text);
            // エラーには、その行がそのまま出るので、どのキーかも分かる
            assert!(e.contains("line 3") && e.contains(key), "{e}");
            assert!(e.contains("1 つ以上"), "{e}");
        }
    }

    // 必ず書くキーが無ければ、失敗になる。確かめを足しても、書き忘れは書き忘れとして出る
    #[test]
    fn missing_list_is_error() {
        let e = error_of::<JobTriggerConf>("[[job]]\nid = 'j'\n");
        assert!(e.contains("missing field `steps`"), "{e}");
    }
}
