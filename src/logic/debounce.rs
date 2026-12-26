use crate::conf::Change;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// 受け取る OS イベントの種類
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsEventKind {
    Created,
    Changed,
    Deleted,
}

/// デバウンスで待っている 1 パス分の状態
pub struct PathState {
    /// はじめ（最初の OS イベントの前）にパスがあったか
    existed_at_start: bool,
    /// 今（最後の OS イベントの後）パスがあるか
    exists_now: bool,
    /// 最後に OS イベントを受け取った時刻
    last_at: Instant,
}

impl PathState {
    /// 最初の OS イベントから状態を作る
    fn new(kind: OsEventKind, at: Instant) -> Self {
        Self {
            // Created だけは「その前は無かった」ことを表す
            existed_at_start: kind != OsEventKind::Created,
            exists_now: kind != OsEventKind::Deleted,
            last_at: at,
        }
    }

    /// 同じパスの OS イベントをまとめる
    fn merge(&mut self, kind: OsEventKind, at: Instant) {
        self.exists_now = kind != OsEventKind::Deleted;
        self.last_at = at;
    }

    /// 最後の OS イベントからデバウンス時間が過ぎ、変化として検知してよいかの判定
    fn is_ready(&self, now: Instant, debounce_time: Duration) -> bool {
        now >= self.last_at + debounce_time
    }

    /// 最初と最後の状態を元に、結果的な変化を出力
    fn into_changes(self) -> Vec<Change> {
        match (self.existed_at_start, self.exists_now) {
            (false, false) => vec![Change::Create, Change::Delete],
            (false, true) => vec![Change::Create],
            (true, false) => vec![Change::Delete],
            (true, true) => vec![Change::Modify],
        }
    }
}

pub struct Debouncer {
    /// デバウンス時間
    window_time: Duration,
    /// 状態管理
    states: HashMap<PathBuf, PathState>,
    /// もうまとめ終わり、次の flush で出すのを待っている変化
    /// 時刻は、最後に OS イベントを受け取った時刻
    closed: Vec<(Instant, PathBuf, Change)>,
}

impl Debouncer {
    pub fn new(debounce_time: Duration) -> Self {
        Self {
            window_time: debounce_time,
            states: HashMap::new(),
            closed: Vec::new(),
        }
    }
    /// OS イベントを受け取ったら、そのパスの状態を作るか、まとめる
    pub fn push(&mut self, path: PathBuf, kind: OsEventKind, at: Instant) {
        // flush が遅れていても、デバウンス時間が過ぎた状態にはまとめない。
        // デバウンス時間が 0 のときは必ずここを通るので、何もまとめないことになる
        if let Some(state) = self.states.get(&path)
            && state.is_ready(at, self.window_time)
        {
            self.close(&path);
        }

        if let Some(state) = self.states.get_mut(&path) {
            state.merge(kind, at);
        } else {
            self.states.insert(path, PathState::new(kind, at));
        }
    }

    /// 1 つのパスの状態を消し、まとめた変化を closed に移す
    fn close(&mut self, path: &Path) {
        if let Some(state) = self.states.remove(path) {
            let last_at = state.last_at;
            for change in state.into_changes() {
                self.closed.push((last_at, path.to_path_buf(), change));
            }
        }
    }

    /// いちばん近い締め切り（次に flush を呼ぶとよい時刻）。待っているものが無ければ None
    ///
    /// コアのループが、この時刻まで眠って待つために使う。
    pub fn next_deadline(&self) -> Option<Instant> {
        let waiting = self.states.values().map(|state| state.last_at);
        let closed = self.closed.iter().map(|(last_at, _, _)| *last_at);
        waiting
            .chain(closed)
            .min()
            .map(|last_at| last_at + self.window_time)
    }

    /// デバウンス時間が過ぎたパスの状態を、変化にして消す
    ///
    /// 最後の OS イベントが古い順に返す。
    pub fn flush(&mut self, now: Instant) -> Vec<(PathBuf, Change)> {
		let mut ready_to_path: Vec<PathBuf> = Vec::new();
		for (path, state) in &self.states {
			if state.is_ready(now, self.window_time) {
				ready_to_path.push(path.to_path_buf())
			}
		}

		for path in ready_to_path {
			self.close(&path);
		}

		// HashMap から取り出す順は毎回変わるので、並べ直す。sort_by は同じものどうしの
		// 順を変えないので、同じパスの「作成と削除」は入れ替わらない
		let mut closed = std::mem::take(&mut self.closed);
		closed.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
		closed
			.into_iter()
			.map(|(_, path, change)| (path, change))
			.collect()
	}
}

#[cfg(test)]
mod tests {
    use super::OsEventKind::{Changed, Created, Deleted};
    use super::*;

    const WINDOW: Duration = Duration::from_millis(500);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// 1 つのパスに OS イベントを 10ms おきに送り、まとめた結果を返す
    fn debounce(kinds: &[OsEventKind]) -> Vec<Change> {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(WINDOW);
        let mut at = start;
        for kind in kinds {
            at += ms(10);
            debouncer.push(PathBuf::from("a.txt"), *kind, at);
        }
        let changes = debouncer.flush(at + WINDOW);
        changes.into_iter().map(|(_, change)| change).collect()
    }

    // 設計書 5.3「デバウンスのまとめ方」の 7 通りの表。1 行が表の 1 行にあたる
    #[test]
    fn merge_by_start_and_end() {
        // （はじめ・切り替わりの数・おわり, 届く OS イベント, まとめた結果）
        let table: [(&str, &[OsEventKind], &[Change]); 7] = [
            ("ある・0・ある", &[Changed], &[Change::Modify]),
            ("ある・1・無い", &[Deleted], &[Change::Delete]),
            ("ある・2・ある", &[Deleted, Created], &[Change::Modify]),
            (
                "ある・3・無い",
                &[Deleted, Created, Deleted],
                &[Change::Delete],
            ),
            ("無い・1・ある", &[Created], &[Change::Create]),
            (
                "無い・2・無い",
                &[Created, Deleted],
                &[Change::Create, Change::Delete],
            ),
            (
                "無い・3・ある",
                &[Created, Deleted, Created],
                &[Change::Create],
            ),
        ];
        for (row, kinds, expected) in table {
            assert_eq!(debounce(kinds), expected, "{row}");
        }
    }

    // 書き込みの Changed がいくつ挟まっても、結果は変わらない
    #[test]
    fn changed_in_between_does_not_matter() {
        assert_eq!(debounce(&[Changed, Changed, Changed]), [Change::Modify]);
        assert_eq!(debounce(&[Created, Changed, Changed]), [Change::Create]);
        assert_eq!(debounce(&[Changed, Deleted]), [Change::Delete]);
        assert_eq!(
            debounce(&[Created, Changed, Deleted]),
            [Change::Create, Change::Delete]
        );
    }

    // デバウンス時間は、最後の OS イベントから数え直す
    #[test]
    fn window_restarts_at_last_event() {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(WINDOW);
        let path = PathBuf::from("big.zip");
        debouncer.push(path.clone(), Created, start);
        debouncer.push(path.clone(), Changed, start + ms(400));

        // 最初から 500ms では、まだ出ない
        assert_eq!(debouncer.flush(start + ms(500)), []);
        assert_eq!(debouncer.flush(start + ms(899)), []);
        // 最後から 500ms ちょうどで出る。出したものは消える
        assert_eq!(debouncer.flush(start + ms(900)), [(path, Change::Create)]);
        assert_eq!(debouncer.flush(start + ms(2000)), []);
    }

    // 違うパスは、まとめない
    #[test]
    fn paths_are_independent() {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(WINDOW);
        debouncer.push(PathBuf::from("a.txt"), Created, start);
        debouncer.push(PathBuf::from("b.txt"), Deleted, start + ms(100));

        assert_eq!(
            debouncer.flush(start + ms(500)),
            [(PathBuf::from("a.txt"), Change::Create)]
        );
        assert_eq!(
            debouncer.flush(start + ms(600)),
            [(PathBuf::from("b.txt"), Change::Delete)]
        );
    }

    // デバウンス時間より長く間が空いたら、flush が遅れても、別の変化にする
    #[test]
    fn late_event_is_another_change() {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(WINDOW);
        let path = PathBuf::from("a.txt");
        debouncer.push(path.clone(), Created, start);
        debouncer.push(path.clone(), Changed, start + ms(600));

        assert_eq!(
            debouncer.flush(start + ms(1100)),
            [(path.clone(), Change::Create), (path, Change::Modify)]
        );
    }

    // デバウンス時間が 0 なら、まとめない
    #[test]
    fn zero_window_does_not_merge() {
        let now = Instant::now();
        let mut debouncer = Debouncer::new(Duration::ZERO);
        let path = PathBuf::from("a.txt");
        for kind in [Created, Changed, Changed] {
            debouncer.push(path.clone(), kind, now);
        }

        let changes: Vec<Change> = debouncer.flush(now).into_iter().map(|c| c.1).collect();
        assert_eq!(changes, [Change::Create, Change::Modify, Change::Modify]);
    }

    // 最後の OS イベントが古い順に出る。同じ時刻なら、パスの順
    #[test]
    fn flush_is_ordered() {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(WINDOW);
        let names = ["e", "d", "c", "b", "a"];
        for (i, name) in names.iter().enumerate() {
            debouncer.push(PathBuf::from(name), Changed, start + ms(i as u64));
        }
        debouncer.push(PathBuf::from("0"), Created, start + ms(4));
        debouncer.push(PathBuf::from("0"), Deleted, start + ms(4));

        let changes = debouncer.flush(start + ms(1000));
        let expected = [
            ("e", Change::Modify),
            ("d", Change::Modify),
            ("c", Change::Modify),
            ("b", Change::Modify),
            ("0", Change::Create),
            ("0", Change::Delete),
            ("a", Change::Modify),
        ]
        .map(|(name, change)| (PathBuf::from(name), change));
        assert_eq!(changes, expected);
    }

    // いちばん近い締め切りを返す。その時刻に flush すると、必ず何か出る
    #[test]
    fn next_deadline_is_nearest() {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(WINDOW);
        assert_eq!(debouncer.next_deadline(), None);

        debouncer.push(PathBuf::from("a.txt"), Created, start);
        debouncer.push(PathBuf::from("b.txt"), Created, start + ms(100));
        assert_eq!(debouncer.next_deadline(), Some(start + ms(500)));

        // a.txt の締め切りが延びたので、b.txt のほうが近くなる
        debouncer.push(PathBuf::from("a.txt"), Changed, start + ms(200));
        assert_eq!(debouncer.next_deadline(), Some(start + ms(600)));
        assert_eq!(debouncer.flush(start + ms(600)).len(), 1);

        assert_eq!(debouncer.next_deadline(), Some(start + ms(700)));
        assert_eq!(debouncer.flush(start + ms(700)).len(), 1);
        assert_eq!(debouncer.next_deadline(), None);
    }

    // まとめ終わって出すのを待っている変化があれば、もう過ぎた時刻を返す（眠りすぎない）
    #[test]
    fn next_deadline_counts_closed_changes() {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(WINDOW);
        debouncer.push(PathBuf::from("a.txt"), Created, start);
        debouncer.push(PathBuf::from("a.txt"), Changed, start + ms(600));
        assert_eq!(debouncer.next_deadline(), Some(start + ms(500)));
    }
}
