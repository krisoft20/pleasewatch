//! Order of downloads, set by users. It applies to the torrents and to all work on
//! the files afterwards: moving, subtitles, audio and intro detection.

use crate::models::Download;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, RwLock};
use tokio::sync::oneshot;

/// Places set by users, by download id. Saved in the database, loaded at startup.
/// Finished downloads keep their place, because work on their files can go on.
static PLACES: RwLock<Option<HashMap<String, usize>>> = RwLock::new(None);

/// Sets the places of the listed downloads. Other downloads keep theirs.
pub fn set_places(places: impl IntoIterator<Item = (String, usize)>) {
    let mut map = PLACES.write().unwrap_or_else(|e| e.into_inner());
    map.get_or_insert_default().extend(places);
}

/// Smaller goes first. Downloads nobody has moved come after the ones with a place.
fn place(download: Option<&str>) -> usize {
    let map = PLACES.read().unwrap_or_else(|e| e.into_inner());
    download
        .and_then(|id| map.as_ref()?.get(id).copied())
        .unwrap_or(usize::MAX)
}

/// Downloads in the order they take their turn: by place, then the oldest first.
pub fn sorted(mut downloads: Vec<Download>) -> Vec<Download> {
    downloads.sort_by_cached_key(|d| (place(Some(&d.id)), d.created_at.clone()));
    downloads
}

/// `current` with the ids from `wanted` at the start. Ids that are not in `current`
/// and repeats are left out.
pub fn reordered(wanted: &[String], current: Vec<Download>) -> Vec<Download> {
    let mut rest = current;
    let mut out = Vec::with_capacity(rest.len());
    for id in wanted {
        if let Some(at) = rest.iter().position(|d| &d.id == id) {
            out.push(rest.remove(at));
        }
    }
    out.append(&mut rest);
    out
}

/// A limited number of jobs at a time. A free turn goes to the waiting job whose
/// download has the best place at that moment, so a reorder also moves jobs that wait.
pub struct Turns {
    inner: Mutex<Inner>,
}

struct Inner {
    free: usize,
    /// In order of arrival.
    waiting: Vec<Waiting>,
}

struct Waiting {
    download: Option<String>,
    ready: oneshot::Sender<()>,
}

/// Gives the turn back when dropped.
pub struct Turn<'a>(&'a Turns);

impl Turns {
    pub const fn new(width: usize) -> Self {
        Self {
            inner: Mutex::new(Inner {
                free: width,
                waiting: Vec::new(),
            }),
        }
    }

    /// `download` is None for work that comes from no download, for example an upload.
    /// Call it in a task that runs to its end: a turn given to a dropped caller is lost.
    pub async fn take(&self, download: Option<&str>) -> Turn<'_> {
        let waiting = {
            let mut inner = self.lock();
            if inner.free > 0 {
                inner.free -= 1;
                return Turn(self);
            }
            let (ready, waiting) = oneshot::channel();
            inner.waiting.push(Waiting {
                download: download.map(str::to_string),
                ready,
            });
            waiting
        };
        // The sender is dropped only after it has sent.
        let _ = waiting.await;
        Turn(self)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut inner = self.0.lock();
        // `min_by_key` returns the first of equal jobs, the one that came first.
        while let Some(at) =
            (0..inner.waiting.len()).min_by_key(|&i| place(inner.waiting[i].download.as_deref()))
        {
            // Sending fails when the job ended while it waited.
            if inner.waiting.remove(at).ready.send(()).is_ok() {
                return;
            }
        }
        inner.free += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn download(id: &str, created_at: &str) -> Download {
        Download {
            id: id.into(),
            media_id: String::new(),
            episode_id: None,
            magnet: String::new(),
            qbit_hash: None,
            status: "downloading".into(),
            save_path: String::new(),
            title: None,
            requested_by: None,
            created_at: created_at.into(),
            completed_at: None,
        }
    }

    fn ids(list: &[Download]) -> Vec<&str> {
        list.iter().map(|d| d.id.as_str()).collect()
    }

    #[test]
    fn moved_downloads_go_first_then_the_oldest() {
        set_places([("s-moved".to_string(), 0)]);
        let list = sorted(vec![
            download("s-new", "2026-01-03"),
            download("s-old", "2026-01-01"),
            download("s-moved", "2026-01-02"),
        ]);
        assert_eq!(ids(&list), ["s-moved", "s-old", "s-new"]);
    }

    #[test]
    fn reorder_skips_unknown_ids_and_keeps_the_rest() {
        let current = vec![download("a", ""), download("b", ""), download("c", "")];
        let wanted = ["c", "gone", "c", "a"].map(String::from);
        assert_eq!(ids(&reordered(&wanted, current)), ["c", "a", "b"]);
    }

    #[tokio::test]
    async fn a_free_turn_goes_to_the_best_place_at_that_moment() {
        let turns = Arc::new(Turns::new(1));
        let done = Arc::new(Mutex::new(Vec::new()));
        let first = turns.take(None).await;
        let mut jobs = Vec::new();
        for id in ["t-a", "t-b", "t-c"] {
            let (turns, done) = (turns.clone(), done.clone());
            jobs.push(tokio::spawn(async move {
                let _turn = turns.take(Some(id)).await;
                done.lock().unwrap().push(id);
            }));
            tokio::task::yield_now().await;
        }
        assert_eq!(turns.lock().waiting.len(), 3);
        // The reorder comes after the jobs started to wait.
        set_places([("t-c".to_string(), 0), ("t-b".to_string(), 1)]);
        drop(first);
        for job in jobs {
            job.await.unwrap();
        }
        assert_eq!(*done.lock().unwrap(), ["t-c", "t-b", "t-a"]);
        assert_eq!(turns.lock().free, 1);
    }

    #[tokio::test]
    async fn a_dropped_job_does_not_keep_the_turn() {
        let turns = Turns::new(1);
        let first = turns.take(None).await;
        {
            let gone = turns.take(None);
            tokio::pin!(gone);
            assert!(futures_poll_once(gone.as_mut()).await);
        }
        drop(first);
        assert_eq!(turns.lock().free, 1);
    }

    /// Polls once and says whether the future still waits.
    async fn futures_poll_once<F: std::future::Future>(mut f: std::pin::Pin<&mut F>) -> bool {
        std::future::poll_fn(|cx| std::task::Poll::Ready(f.as_mut().poll(cx).is_pending())).await
    }
}
