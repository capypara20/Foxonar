use std::{
    error::Error,
    path::Path,
    sync::mpsc::RecvTimeoutError,
    time::{Duration, Instant},
};

// 一旦notifyの使い方を学ぶ
use foxonar::{conf::loader::Conf, logic::debounce::Debouncer, sys::watch};

pub fn main() -> Result<(), Box<dyn Error>> {
    // 設定ファイル取得。起動の引数が決まるまでは、リポジトリの中の見本を読む
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/foxonar.toml");
    let conf = match Conf::load(Path::new(path)) {
        Ok(conf) => conf,
        Err(e) => {
            // ? で返すと、行を示す図が崩れて出るので、ここで出して終わる
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    eprintln!("{conf:#?}");
    let target_path: Vec<&str> = conf.base.folder.iter().map(|f| f.path.as_str()).collect();

    // 監視開始。_watcher は使わないが、捨てると見張りが止まるので持ち続ける
    let (_watcher, rx) = watch::start(&target_path)?;
    // デバウンス時間は仮に 500ms（既定の値は宿題一覧の「デバウンス時間」で決める）
    let mut debouncer = Debouncer::new(Duration::from_millis(500));

    loop {
        // 何も届かなくても 100ms ごとに目を覚まし、デバウンス時間が過ぎたかを見る
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(event)) => {
                if let Some(kind) = watch::to_os_event_kind(&event.kind) {
                    // 時計を見るのは main の役目。debounce には時刻を渡すだけ
                    let now = Instant::now();
                    for path in event.paths {
                        debouncer.push(path, kind, now);
                    }
                }
            }
            Ok(Err(e)) => eprintln!("error: {e:?}"),
            Err(RecvTimeoutError::Timeout) => {}
            // 受け取り役が止まったら、もう何も届かないので抜ける
            Err(RecvTimeoutError::Disconnected) => break,
        }

        for (path, change) in debouncer.flush(Instant::now()) {
            println!("{change:?} {}", path.display());
        }
    }

    Ok(())
}
