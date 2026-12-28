//! 本物のフォルダを見張り、OS イベントが届くかを確かめる（設計書 5.1「OS イベントの受け取り方」）
//!
//! 届く数や、余分に届くものは OS によって違う。そこで「待っている 1 つが届いたか」だけを見る。

use foxonar::{logic::debounce::OsEventKind, sys::watch};
use notify::{Event, RecommendedWatcher, Result};
use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

/// 届くのを待つ上限。ふつうはすぐ届く。混んでいる CI でも落ちないように、長めにする
const LIMIT: Duration = Duration::from_secs(10);

/// テスト用の空のフォルダを作る。テストは同時に走るので、フォルダはテストごとに分ける
fn empty_folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("watch")
        .join(name);
    // 前に走らせたときのものが残っていたら消す
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn start(folder: &Path) -> (RecommendedWatcher, Receiver<Result<Event>>) {
    watch::start(&[folder.to_str().unwrap()]).unwrap()
}

/// file_name に kind の OS イベントが届くまで待つ。上限を過ぎたら、届いたものを見せて失敗する
fn wait_for(receiver: &Receiver<Result<Event>>, file_name: &str, kind: OsEventKind) {
    let deadline = Instant::now() + LIMIT;
    let mut seen = Vec::new();
    loop {
        let rest = deadline.saturating_duration_since(Instant::now());
        let Ok(event) = receiver.recv_timeout(rest) else {
            panic!("{file_name} の {kind:?} が届かない。届いたもの：{seen:#?}");
        };
        let event = event.unwrap();
        // フォルダの書き方は OS が変えることがあるので、名前だけを比べる
        let same_name = event
            .paths
            .iter()
            .any(|path| path.file_name() == Some(OsStr::new(file_name)));
        if same_name && watch::to_os_event_kind(&event.kind) == Some(kind) {
            return;
        }
        seen.push(event);
    }
}

#[test]
fn created_arrives() {
    let folder = empty_folder("created");
    let (_watcher, receiver) = start(&folder);

    fs::write(folder.join("cat.jpg"), "cat").unwrap();
    wait_for(&receiver, "cat.jpg", OsEventKind::Created);
}

// 作ったときにも Changed は届くので、ファイルは見張る前に置いておく
#[test]
fn changed_arrives() {
    let folder = empty_folder("changed");
    let file = folder.join("report.txt");
    fs::write(&file, "1").unwrap();
    let (_watcher, receiver) = start(&folder);

    fs::write(&file, "2").unwrap();
    wait_for(&receiver, "report.txt", OsEventKind::Changed);
}

#[test]
fn deleted_arrives() {
    let folder = empty_folder("deleted");
    let file = folder.join("old.txt");
    fs::write(&file, "old").unwrap();
    let (_watcher, receiver) = start(&folder);

    fs::remove_file(&file).unwrap();
    wait_for(&receiver, "old.txt", OsEventKind::Deleted);
}

// サブフォルダの中も見張る
#[test]
fn created_in_subfolder_arrives() {
    let folder = empty_folder("subfolder");
    fs::create_dir(folder.join("sub")).unwrap();
    let (_watcher, receiver) = start(&folder);

    fs::write(folder.join("sub").join("dog.jpg"), "dog").unwrap();
    wait_for(&receiver, "dog.jpg", OsEventKind::Created);
}

// 無いフォルダは、黙って飛ばさずにエラーにする
#[test]
fn missing_folder_is_error() {
    let missing = empty_folder("missing").join("nothing");
    assert!(watch::start(&[missing.to_str().unwrap()]).is_err());
}
