// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use std::time::{Duration, Instant};
/// Reading an unstarted timer returns None, rather than exposing the platform clock epoch.
#[derive(Clone, Default, Debug)]
pub struct ElapsedTimer(Option<Instant>);
impl ElapsedTimer {
    pub fn start(&mut self) {
        self.0 = Some(Instant::now())
    }
    pub fn restart(&mut self) -> Option<Duration> {
        let now = Instant::now();
        self.0.replace(now).map(|old| now.duration_since(old))
    }
    pub fn invalidate(&mut self) {
        self.0 = None
    }
    pub fn is_valid(&self) -> bool {
        self.0.is_some()
    }
    pub fn elapsed(&self) -> Option<Duration> {
        self.0.map(|s| s.elapsed())
    }
    pub fn elapsed_ms(&self) -> Option<u128> {
        self.elapsed().map(|d| d.as_millis())
    }
    pub fn has_expired(&self, timeout: Duration) -> bool {
        self.elapsed().is_some_and(|d| d > timeout)
    }
}
