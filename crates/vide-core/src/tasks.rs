//! Timers and background work.

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::Duration;

use crate::reactive::{self, ScopeKey};
use crate::tree::{Shared, Waker};

type Done = Box<dyn FnOnce()>;

struct Timer {
    due: Duration,
    every: Option<Duration>,
    cancelled: Rc<Cell<bool>>,
    scope: ScopeKey,
    run: Box<dyn FnMut()>,
}

struct Task {
    cancelled: Rc<Cell<bool>>,
    scope: ScopeKey,
    poll: Box<dyn FnMut() -> Option<Done>>,
}

/// Per-window timers and pending background results.
#[derive(Default)]
pub(crate) struct Tasks {
    timers: Vec<Timer>,
    tasks: Vec<Task>,
    pub waker: Option<Waker>,
}

/// Controls a timer or background task. Dropping it leaves the work running.
#[derive(Clone)]
pub struct TaskHandle(pub(crate) Rc<Cell<bool>>);

impl fmt::Debug for TaskHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TaskHandle").field(&self.0.get()).finish()
    }
}

impl TaskHandle {
    /// Stops the timer, or discards the result of background work.
    pub fn cancel(&self) {
        self.0.set(true);
    }

    /// Returns `true` if the work was cancelled or its owner was removed.
    pub fn is_cancelled(&self) -> bool {
        self.0.get()
    }
}

impl Tasks {
    pub fn add_timer(
        &mut self,
        due: Duration,
        every: Option<Duration>,
        scope: ScopeKey,
        cancelled: Rc<Cell<bool>>,
        run: Box<dyn FnMut()>,
    ) {
        self.timers.retain(|t| !t.cancelled.get());
        self.timers.push(Timer {
            due,
            every,
            cancelled,
            scope,
            run,
        });
    }

    pub fn next_due(&self) -> Option<Duration> {
        self.timers
            .iter()
            .filter(|t| !t.cancelled.get())
            .map(|t| t.due)
            .min()
    }

    pub fn pending(&self) -> usize {
        self.tasks.iter().filter(|t| !t.cancelled.get()).count()
    }

    pub fn spawn<T: Send + 'static>(
        &mut self,
        scope: ScopeKey,
        cancelled: Rc<Cell<bool>>,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(T) + 'static,
    ) {
        let (tx, rx) = channel::<T>();
        let waker = self.waker.clone();
        let spawned = std::thread::Builder::new()
            .name("vide-worker".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
                match result {
                    Ok(v) => {
                        let _ = tx.send(v);
                    }
                    Err(_) => tracing::error!("background task panicked"),
                }
                drop(tx);
                if let Some(w) = waker {
                    w();
                }
            });
        if let Err(e) = spawned {
            tracing::error!("could not start a background thread: {e}");
            cancelled.set(true);
            return;
        }
        let mut done = Some(done);
        let flag = cancelled.clone();
        self.tasks.push(Task {
            cancelled,
            scope,
            poll: Box::new(move || match rx.try_recv() {
                Ok(v) => {
                    let f = done.take()?;
                    Some(Box::new(move || f(v)) as Done)
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    flag.set(true);
                    None
                }
            }),
        });
    }
}

/// Runs due timers and delivers finished background work.
pub(crate) fn run(tree: &Shared) {
    let _hold = reactive::hold();
    let (mut due, finished) = {
        let mut t = tree.borrow_mut();
        let now = t.now;
        let tasks = &mut t.tasks;
        tasks.timers.retain(|t| !t.cancelled.get());
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut tasks.timers)
            .into_iter()
            .partition(|t| t.due <= now);
        tasks.timers = later;
        let mut finished = Vec::new();
        tasks.tasks.retain_mut(|task| {
            if task.cancelled.get() {
                return false;
            }
            if let Some(f) = (task.poll)() {
                finished.push((task.scope, task.cancelled.clone(), f));
                return false;
            }
            !task.cancelled.get()
        });
        (due, finished)
    };
    for (scope, cancelled, f) in finished {
        if !cancelled.get() {
            reactive::in_scope(scope, f);
        }
    }
    due.sort_by_key(|t| t.due);
    for mut timer in due {
        if timer.cancelled.get() {
            continue;
        }
        reactive::in_scope(timer.scope, &mut timer.run);
        if let Some(every) = timer.every
            && !timer.cancelled.get()
        {
            let mut t = tree.borrow_mut();
            // Skip missed ticks instead of firing in a burst.
            timer.due = t.now.saturating_add(every);
            t.tasks.timers.push(timer);
        }
    }
}
