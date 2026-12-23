//! Keeps the store up to date without bursts of requests.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};

use crate::forge::{Forge, Page, Problem};
use crate::store::Store;

const INTERVAL_SECS: i64 = 10 * 60;
const JITTER_SECS: i64 = 60;
/// How often to look again while the user has to install something or log in.
const SETUP_SECS: i64 = 60;
const MAX_BACKOFF_SECS: i64 = 60 * 60;
const OVERLAP: SignedDuration = SignedDuration::from_hours(24);
/// How far back, and how often, to look for repositories that moved.
const MOVES: SignedDuration = SignedDuration::from_hours(31 * 24);
const MOVES_SECS: i64 = 24 * 60 * 60;
const HISTORY: SignedDuration = SignedDuration::from_hours(400 * 24);
/// Pause between the pages of one sync.
const PAGE_PAUSE: Duration = Duration::from_secs(3);
/// Pause between history windows.
const BACKFILL_SECS: i64 = 15;
/// The thread's timer stops while the Mac sleeps, so due times are checked against the clock this often.
const TICK: Duration = Duration::from_secs(20);

type Fetch<'a> = dyn Fn(Timestamp, Timestamp, Option<&str>) -> Result<Page, Problem> + 'a;

/// Runs until `refresh` disconnects. A message on it asks for a sync now.
pub fn run(forge: Forge, path: PathBuf, refresh: Receiver<()>, publish: impl Fn(&Store)) {
    let mut store = Store::load(&path);
    publish(&store);
    let mut failures = 0;
    let mut due = Timestamp::now().as_second();
    loop {
        let now = Timestamp::now();
        if now.as_second() >= due {
            let save = |store: &Store| {
                if let Err(e) = store.save(&path) {
                    eprintln!("couldn't save {}: {e}", path.display());
                }
                publish(store);
            };
            let pause = || std::thread::sleep(PAGE_PAUSE);
            let result = forge.host().and_then(|host| {
                store.set_host(&host);
                let fetch = |after: Timestamp, before: Timestamp, cursor: Option<&str>| {
                    forge.fetch_page(&host, after, before, cursor)
                };
                step(&mut store, now, forge.window(), &fetch, &pause, &save)
            });
            failures = if result.is_ok() { 0 } else { failures + 1 };
            store.problem = result.as_ref().err().cloned();
            save(&store);
            due = Timestamp::now().as_second() + delay(&result, failures, now.subsec_nanosecond());
        }
        match refresh.recv_timeout(TICK) {
            Ok(()) => due = 0,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn delay(result: &Result<Step, Problem>, failures: u32, seed: i32) -> i64 {
    match result {
        Ok(Step::MoreHistory) => BACKFILL_SECS,
        Ok(Step::UpToDate) => INTERVAL_SECS + i64::from(seed.unsigned_abs()) % JITTER_SECS,
        // Soon after the user fixes it, the city should fill up.
        Err(Problem::NoCli | Problem::LoggedOut) => SETUP_SECS,
        Err(Problem::Other(_)) => (60 << failures.saturating_sub(1).min(6)).min(MAX_BACKOFF_SECS),
    }
}

#[derive(Debug, PartialEq)]
enum Step {
    MoreHistory,
    UpToDate,
}

/// Fetches what is new if that is due, otherwise one more window of history.
fn step(
    store: &mut Store,
    now: Timestamp,
    window: SignedDuration,
    fetch: &Fetch,
    pause: &dyn Fn(),
    save: &dyn Fn(&Store),
) -> Result<Step, Problem> {
    let now_s = now.as_second();
    let fresh = store
        .synced_to
        .is_some_and(|s| now_s - s < INTERVAL_SECS / 2);
    if !fresh || store.covered_from.is_none() {
        let check_moves = store.moves_checked.is_none_or(|c| now_s - c >= MOVES_SECS);
        let from = match store.synced_to {
            Some(s) => {
                let from = Timestamp::from_second(s).map_err(|e| e.to_string())? - OVERLAP;
                if check_moves {
                    from.min(now - MOVES)
                } else {
                    from
                }
            }
            None => now - window,
        };
        fetch_range(store, from, now, fetch, pause, save)?;
        store.synced_to = Some(now_s);
        if check_moves {
            store.moves_checked = Some(now_s);
        }
        store.covered_from.get_or_insert(from.as_second());
    } else if let Some(covered) = store
        .covered_from
        .filter(|c| *c > (now - HISTORY).as_second())
    {
        let to = Timestamp::from_second(covered).map_err(|e| e.to_string())?;
        fetch_range(store, to - window, to, fetch, pause, &|_| {})?;
        store.covered_from = Some((to - window).as_second());
    }
    let done = store
        .covered_from
        .is_some_and(|c| c <= (now - HISTORY).as_second());
    Ok(if done {
        Step::UpToDate
    } else {
        Step::MoreHistory
    })
}

fn fetch_range(
    store: &mut Store,
    from: Timestamp,
    to: Timestamp,
    fetch: &Fetch,
    pause: &dyn Fn(),
    save: &dyn Fn(&Store),
) -> Result<(), Problem> {
    let mut cursor = None;
    loop {
        let page = fetch(from, to, cursor.as_deref())?;
        store.merge(page.mrs);
        cursor = page.next;
        if cursor.is_none() {
            return Ok(());
        }
        save(store);
        pause();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Mr;
    use std::cell::RefCell;

    const WINDOW: SignedDuration = SignedDuration::from_hours(30 * 24);

    fn now() -> Timestamp {
        "2026-12-22T08:44:00Z".parse().unwrap()
    }
    fn mr(iid: u64) -> Mr {
        Mr {
            repo_id: "1".into(),
            repo: "a/b".into(),
            iid,
            merged_at: iid as i64,
            added: 1,
            deleted: 0,
        }
    }

    #[test]
    fn first_sync_then_history_until_complete() {
        let mut store = Store::default();
        let calls = RefCell::new(Vec::new());
        let fetch = |a: Timestamp, b: Timestamp, _: Option<&str>| {
            calls.borrow_mut().push((a, b));
            Ok(Page {
                mrs: vec![],
                next: None,
            })
        };
        while step(&mut store, now(), WINDOW, &fetch, &|| {}, &|_| {}).unwrap() == Step::MoreHistory
        {
        }
        let calls = calls.into_inner();
        assert_eq!(calls[0], (now() - WINDOW, now()));
        assert!(
            calls.windows(2).all(|w| w[1].1 == w[0].0),
            "windows must be contiguous"
        );
        assert_eq!(calls.len(), 14);
    }

    #[test]
    fn looks_for_moved_repositories_once_a_day() {
        let mut store = Store::default();
        let calls = RefCell::new(Vec::new());
        let fetch = |from: Timestamp, to: Timestamp, _: Option<&str>| {
            calls.borrow_mut().push(to.duration_since(from));
            Ok(Page {
                mrs: vec![],
                next: None,
            })
        };
        let hour = SignedDuration::from_hours(1);
        for hours in [0, 1, 24, 25] {
            let now = now() + hour * hours;
            step(&mut store, now, WINDOW, &fetch, &|| {}, &|_| {}).unwrap();
        }
        assert_eq!(
            calls.into_inner(),
            [WINDOW, OVERLAP + hour, MOVES, OVERLAP + hour]
        );
    }

    #[test]
    fn a_failed_page_leaves_the_sync_point_alone() {
        let mut store = Store::default();
        (store.synced_to, store.covered_from) = (Some(0), Some(0));
        let fetch = |_: Timestamp, _: Timestamp, cursor: Option<&str>| match cursor {
            None => Ok(Page {
                mrs: vec![mr(1)],
                next: Some("2".into()),
            }),
            Some(_) => Err(Problem::Other("boom".into())),
        };
        assert!(step(&mut store, now(), WINDOW, &fetch, &|| {}, &|_| {}).is_err());
        assert_eq!(store.synced_to, Some(0));
        assert_eq!(store.mrs.len(), 1);
    }

    #[test]
    fn errors_back_off_up_to_an_hour() {
        let secs = |n| delay(&Err(Problem::Other(String::new())), n, 0);
        assert_eq!([secs(1), secs(2), secs(3), secs(9)], [60, 120, 240, 3600]);
        assert_eq!(delay(&Err(Problem::LoggedOut), 9, 0), SETUP_SECS);
    }
}
