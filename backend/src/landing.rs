//! Share of the work done on the files of finished torrents before they can be
//! watched, by download. Kept in memory only.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

/// Season and episode, or None for a film.
pub type Part = Option<(i32, i32)>;
pub type Shares = HashMap<Part, f64>;

static LANDINGS: Mutex<Option<HashMap<String, Shares>>> = Mutex::new(None);

fn landings() -> MutexGuard<'static, Option<HashMap<String, Shares>>> {
    LANDINGS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Work on the files of one download. Its shares are forgotten when dropped.
pub struct Landing {
    download: String,
}

impl Landing {
    pub fn new(download: &str) -> Self {
        Self {
            download: download.to_string(),
        }
    }

    /// `share` is 0 to 1. Kept in whole percents, so viewers get no message for less.
    pub fn report(&self, part: Part, share: f64) {
        landings()
            .get_or_insert_default()
            .entry(self.download.clone())
            .or_default()
            .insert(part, (share * 100.0).floor() / 100.0);
    }

    /// For a part that failed and has to start again.
    pub fn forget(&self, part: Part) {
        if let Some(shares) = landings()
            .as_mut()
            .and_then(|all| all.get_mut(&self.download))
        {
            shares.remove(&part);
        }
    }
}

impl Drop for Landing {
    fn drop(&mut self) {
        if let Some(all) = landings().as_mut() {
            all.remove(&self.download);
        }
    }
}

/// Shares of the parts already started.
pub fn shares(download: &str) -> Shares {
    landings()
        .as_ref()
        .and_then(|all| all.get(download).cloned())
        .unwrap_or_default()
}

/// One share for many parts. None as long as no part has started.
pub fn overall(parts: &[Option<f64>]) -> Option<f64> {
    parts.iter().any(Option::is_some).then(|| {
        let sum: f64 = parts.iter().flatten().sum();
        sum / parts.len() as f64
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_last_as_long_as_the_landing() {
        let landing = Landing::new("shares_last");
        landing.report(Some((1, 2)), 0.437);
        landing.report(None, 1.0);
        let now = shares("shares_last");
        assert_eq!(now.get(&Some((1, 2))), Some(&0.43));
        assert_eq!(now.get(&None), Some(&1.0));

        landing.forget(None);
        assert_eq!(shares("shares_last").len(), 1);
        drop(landing);
        assert!(shares("shares_last").is_empty());
    }

    #[test]
    fn waiting_parts_count_as_nothing_done() {
        assert_eq!(overall(&[None, None]), None);
        assert_eq!(overall(&[]), None);
        assert_eq!(overall(&[Some(1.0), Some(0.5), None, None]), Some(0.375));
    }
}
