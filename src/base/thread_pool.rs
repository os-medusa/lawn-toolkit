// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Lazy worker threads. Work runs to completion; dropping the Job suppresses
//! its foreground result. Completion handlers stay on the origin loop (may use Rc).
use super::event_loop::{EventLoop, LoopHandle};
use std::{
    collections::VecDeque,
    rc::{Rc, Weak},
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};
type Work = Box<dyn FnOnce() + Send>;
struct Queue {
    jobs: VecDeque<Work>,
    idle: usize,
    stopping: bool,
    threads: Vec<JoinHandle<()>>,
}
struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
}
pub struct ThreadPool {
    max: usize,
    shared: Arc<Shared>,
}
struct State {
    canceled: AtomicBool,
    finished: AtomicBool,
}
#[must_use = "drop cancels delivery; detach to let the result arrive"]
#[derive(Default)]
pub struct Job {
    state: Option<Arc<State>>,
    ev: Weak<EventLoop>,
    id: u64,
}
impl Job {
    pub fn is_pending(&self) -> bool {
        self.state.as_ref().is_some_and(|s| {
            !s.canceled.load(Ordering::Acquire) && !s.finished.load(Ordering::Acquire)
        })
    }
    pub fn cancel(&mut self) {
        if let Some(s) = self.state.take() {
            s.canceled.store(true, Ordering::Release);
            if let Some(ev) = self.ev.upgrade() {
                ev.cancel_local(self.id)
            }
        }
    }
    pub fn detach(&mut self) {
        self.state = None
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel()
    }
}
struct Pending {
    handle: LoopHandle,
    id: u64,
    armed: bool,
}
impl Drop for Pending {
    fn drop(&mut self) {
        if self.armed {
            let id = self.id;
            self.handle.post(move |ev| ev.cancel_local(id));
        }
    }
}
impl ThreadPool {
    pub fn new(max: usize) -> Self {
        Self {
            max: max.max(1),
            shared: Arc::new(Shared {
                queue: Mutex::new(Queue {
                    jobs: VecDeque::new(),
                    idle: 0,
                    stopping: false,
                    threads: vec![],
                }),
                wake: Condvar::new(),
            }),
        }
    }
    pub fn global() -> &'static Self {
        static INSTANCE: OnceLock<ThreadPool> = OnceLock::new();
        INSTANCE.get_or_init(|| Self::new(thread::available_parallelism().map_or(1, |n| n.get())))
    }
    pub fn post(&self, work: impl FnOnce() + Send + 'static) {
        let mut q = self.shared.queue.lock().unwrap();
        if q.stopping {
            return;
        }
        q.jobs.push_back(Box::new(work));
        if q.idle == 0 && q.threads.len() < self.max {
            let shared = self.shared.clone();
            q.threads.push(thread::spawn(move || {
                loop {
                    let job = {
                        let mut q = shared.queue.lock().unwrap();
                        q.idle += 1;
                        let mut q = shared
                            .wake
                            .wait_while(q, |s| !s.stopping && s.jobs.is_empty())
                            .unwrap();
                        q.idle -= 1;
                        if q.stopping {
                            return;
                        }
                        q.jobs.pop_front().unwrap()
                    };
                    job();
                }
            }));
        }
        drop(q);
        self.shared.wake.notify_one()
    }
    pub fn run<T: Send + 'static>(
        &self,
        ev: &Rc<EventLoop>,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(T) + 'static,
    ) -> Job {
        let state = Arc::new(State {
            canceled: false.into(),
            finished: false.into(),
        });
        let result = Arc::new(Mutex::new(None));
        let id = ev.reserve_local({
            let state = state.clone();
            let slot = result.clone();
            move |_| {
                if !state.canceled.load(Ordering::Acquire) {
                    state.finished.store(true, Ordering::Release);
                    if let Some(v) = slot.lock().unwrap().take() {
                        done(v)
                    }
                }
            }
        });
        let mut pending = Pending {
            handle: ev.handle(),
            id,
            armed: true,
        };
        self.post(move || {
            *result.lock().unwrap() = Some(work());
            pending.armed = false;
            // Keep the cancellation guard owned by the queued task: dropPosted discards its local callback too.
            let mut on_drop = Pending {
                handle: pending.handle.clone(),
                id,
                armed: true,
            };
            pending.handle.post(move |ev| {
                on_drop.armed = false;
                ev.run_local(id);
                drop(on_drop);
            });
            drop(pending);
        });
        Job {
            state: Some(state),
            ev: Rc::downgrade(ev),
            id,
        }
    }
    pub fn shutdown(&self) {
        let (saved, threads) = {
            let mut q = self.shared.queue.lock().unwrap();
            q.stopping = true;
            (std::mem::take(&mut q.jobs), std::mem::take(&mut q.threads))
        };
        drop(saved);
        self.shared.wake.notify_all();
        for worker in threads {
            let _ = worker.join();
        }
    }
}
impl Drop for ThreadPool {
    fn drop(&mut self) {
        self.shutdown()
    }
}
