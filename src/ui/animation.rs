// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Port of ui/animation.cpp. Call frame() while rendering the owning GPUI
//! entity; GPUI owns the clock, frame callbacks, and their window lifetime.
use std::time::Duration;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Easing {
    Linear,
    #[default]
    InOutCubic,
    OutCubic,
    OutSine,
    InOutQuad,
    OutQuad,
    InQuad,
}
impl Easing {
    pub fn sample(self, t: f64) -> f64 {
        match self {
            Self::Linear => t,
            Self::InOutCubic => {
                if t < 0.5 {
                    4. * t * t * t
                } else {
                    1. - (-2. * t + 2.).powi(3) / 2.
                }
            }
            Self::OutCubic => 1. - (1. - t).powi(3),
            Self::OutSine => (t * std::f64::consts::FRAC_PI_2).sin(),
            Self::InOutQuad => {
                if t < 0.5 {
                    2. * t * t
                } else {
                    1. - (-2. * t + 2.).powi(2) / 2.
                }
            }
            Self::OutQuad => 1. - (1. - t).powi(2),
            Self::InQuad => t * t,
        }
    }
}
pub struct Animation {
    pub duration: Duration,
    pub easing: Easing,
    pub loops: i32,
    pub alternating: bool,
    pub on_update: Option<Box<dyn FnMut(f64)>>,
    pub on_finished: Option<Box<dyn FnMut()>>,
    running: bool,
    paused: bool,
    start_ns: Option<u64>,
    elapsed_ns: u64,
    #[cfg(feature = "gpui-fast")]
    epoch: Option<std::time::Instant>,
}
impl Default for Animation {
    fn default() -> Self {
        Self {
            duration: Duration::from_millis(250),
            easing: Default::default(),
            loops: 1,
            alternating: false,
            on_update: None,
            on_finished: None,
            running: false,
            paused: false,
            start_ns: None,
            elapsed_ns: 0,
            #[cfg(feature = "gpui-fast")]
            epoch: None,
        }
    }
}
impl Animation {
    pub const INFINITE: i32 = -1;
    pub fn new() -> Self {
        Self::default()
    }
    pub fn start(&mut self) {
        self.running = true;
        self.paused = false;
        self.start_ns = None;
        self.elapsed_ns = 0;
    }
    pub fn stop(&mut self) {
        self.running = false;
        self.paused = false;
    }
    pub fn is_running(&self) -> bool {
        self.running
    }
    pub fn pause(&mut self) {
        if self.running {
            self.paused = true;
        }
    }
    pub fn resume(&mut self) {
        if self.running && self.paused {
            self.paused = false;
            self.start_ns = None;
        }
    }
    pub fn tick(&mut self, t: u64) -> Option<f64> {
        if !self.running || self.paused {
            return None;
        }
        let start = *self
            .start_ns
            .get_or_insert_with(|| t.saturating_sub(self.elapsed_ns));
        self.elapsed_ns = t.saturating_sub(start);
        let cycles = self.elapsed_ns as f64 / (self.duration.as_nanos() as f64).max(1.);
        let finished = self.loops != Self::INFINITE && cycles >= f64::from(self.loops);
        let v = if finished {
            self.stop();
            if self.alternating && self.loops % 2 == 0 {
                0.
            } else {
                1.
            }
        } else {
            let cycle = cycles.floor();
            let t = cycles - cycle;
            self.easing
                .sample(if self.alternating && (cycle as i64) % 2 == 1 {
                    1. - t
                } else {
                    t
                })
        };
        if let Some(cb) = &mut self.on_update {
            cb(v);
        }
        if finished && let Some(cb) = &mut self.on_finished {
            cb();
        }
        Some(v)
    }
    #[cfg(feature = "gpui-fast")]
    pub fn frame(&mut self, w: &gpui::Window, cx: &gpui::App) -> Option<f64> {
        let now = cx.background_executor().now();
        let base = *self.epoch.get_or_insert(now);
        let value = self.tick(now.duration_since(base).as_nanos().min(u64::MAX as u128) as u64);
        if self.running && !self.paused {
            w.request_animation_frame();
        }
        value
    }
}
