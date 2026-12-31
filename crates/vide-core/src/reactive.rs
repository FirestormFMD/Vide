//! Signals, memos, effects and the scopes that own them.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use slotmap::{SlotMap, new_key_type};

new_key_type! {
    struct NodeKey;
    pub(crate) struct ScopeKey;
}

/// Most effect runs in one flush before Vide assumes a cycle.
const MAX_RUNS: usize = 100_000;

static NEXT_RUNTIME: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Clean,
    /// A dependency further up may have changed.
    Check,
    Dirty,
}

type Compute = Rc<dyn Fn(NodeKey) -> bool>;
type Run = Rc<RefCell<dyn FnMut()>>;

enum Kind {
    Signal,
    Memo(Compute),
    Effect(Run),
}

struct Node {
    value: Option<Rc<RefCell<dyn Any>>>,
    kind: Kind,
    state: State,
    version: u64,
    order: u64,
    scope: ScopeKey,
    /// Dependencies and the version last seen.
    sources: Vec<(NodeKey, u64)>,
    subscribers: Vec<NodeKey>,
}

#[derive(Default)]
struct Scope {
    parent: Option<ScopeKey>,
    children: Vec<ScopeKey>,
    nodes: Vec<NodeKey>,
    cleanups: Vec<Box<dyn FnOnce()>>,
    /// The window this scope belongs to.
    group: u64,
}

struct Runtime {
    id: u64,
    nodes: SlotMap<NodeKey, Node>,
    scopes: SlotMap<ScopeKey, Scope>,
    root: ScopeKey,
    owner: ScopeKey,
    observer: Option<NodeKey>,
    pending: BTreeMap<u64, NodeKey>,
    order: u64,
    /// Values of signals disposed during the current operation, so a handler
    /// that removes its own widget can finish.
    graveyard: Vec<(NodeKey, Rc<RefCell<dyn Any>>)>,
    hold: u32,
}

impl Runtime {
    fn new() -> Self {
        let mut scopes = SlotMap::with_key();
        let root = scopes.insert(Scope::default());
        Self {
            id: NEXT_RUNTIME.fetch_add(1, Ordering::Relaxed),
            nodes: SlotMap::with_key(),
            scopes,
            root,
            owner: root,
            observer: None,
            pending: BTreeMap::new(),
            order: 0,
            graveyard: Vec::new(),
            hold: 0,
        }
    }

    fn insert(&mut self, kind: Kind, value: Option<Rc<RefCell<dyn Any>>>) -> NodeKey {
        self.order += 1;
        let scope = if self.scopes.contains_key(self.owner) {
            self.owner
        } else {
            self.root
        };
        let state = if matches!(kind, Kind::Signal) {
            State::Clean
        } else {
            State::Dirty
        };
        let key = self.nodes.insert(Node {
            value,
            kind,
            state,
            version: 0,
            order: self.order,
            scope,
            sources: Vec::new(),
            subscribers: Vec::new(),
        });
        self.scopes[scope].nodes.push(key);
        key
    }

    fn track(&mut self, source: NodeKey) {
        let Some(observer) = self.observer else {
            return;
        };
        if observer == source || !self.nodes.contains_key(observer) {
            return;
        }
        let version = self.nodes[source].version;
        let sources = &mut self.nodes[observer].sources;
        if let Some(entry) = sources.iter_mut().find(|(k, _)| *k == source) {
            entry.1 = version;
            return;
        }
        sources.push((source, version));
        self.nodes[source].subscribers.push(observer);
    }

    fn unsubscribe(&mut self, key: NodeKey) {
        let Some(node) = self.nodes.get_mut(key) else {
            return;
        };
        for (source, _) in std::mem::take(&mut node.sources) {
            if let Some(s) = self.nodes.get_mut(source) {
                s.subscribers.retain(|&k| k != key);
            }
        }
    }

    fn changed(&mut self, key: NodeKey) {
        let Some(node) = self.nodes.get_mut(key) else {
            return;
        };
        node.version += 1;
        let mut stack: Vec<(NodeKey, State)> = node
            .subscribers
            .iter()
            .map(|&k| (k, State::Dirty))
            .collect();
        while let Some((k, state)) = stack.pop() {
            let Some(node) = self.nodes.get_mut(k) else {
                continue;
            };
            if node.state >= state {
                continue;
            }
            let was_clean = node.state == State::Clean;
            node.state = state;
            if matches!(node.kind, Kind::Effect(_)) {
                self.pending.insert(node.order, k);
            }
            if was_clean {
                stack.extend(node.subscribers.iter().map(|&s| (s, State::Check)));
            }
        }
    }

    fn value(&self, key: NodeKey) -> Option<Rc<RefCell<dyn Any>>> {
        match self.nodes.get(key) {
            Some(node) => node.value.clone(),
            None => self
                .graveyard
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.clone()),
        }
    }
}

thread_local! {
    static RUNTIME: RefCell<Runtime> = RefCell::new(Runtime::new());
}

fn rt<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    RUNTIME.with(|r| f(&mut r.borrow_mut()))
}

fn try_rt<R>(f: impl FnOnce(&mut Runtime) -> R) -> Option<R> {
    RUNTIME
        .try_with(|r| r.try_borrow_mut().ok().map(|mut r| f(&mut r)))
        .ok()
        .flatten()
}

/// Restores the observer and owner even if user code unwinds.
struct Restore {
    observer: Option<NodeKey>,
    owner: ScopeKey,
}

impl Drop for Restore {
    fn drop(&mut self) {
        try_rt(|r| {
            r.observer = self.observer;
            r.owner = self.owner;
        });
    }
}

fn enter(observer: Option<NodeKey>, owner: Option<ScopeKey>) -> Restore {
    rt(|r| {
        let restore = Restore {
            observer: r.observer,
            owner: r.owner,
        };
        r.observer = observer;
        if let Some(owner) = owner {
            r.owner = owner;
        }
        restore
    })
}

/// Runs `f` without recording the signals it reads as dependencies.
pub fn untracked<R>(f: impl FnOnce() -> R) -> R {
    let _restore = enter(None, None);
    f()
}

/// Brings a memo or effect up to date.
fn refresh(key: NodeKey) {
    let Some((state, sources)) = rt(|r| {
        r.nodes
            .get(key)
            .filter(|n| n.state != State::Clean)
            .map(|n| (n.state, n.sources.clone()))
    }) else {
        return;
    };
    let mut dirty = state == State::Dirty;
    if !dirty {
        for (source, seen) in sources {
            refresh(source);
            let now = rt(|r| r.nodes.get(source).map(|n| n.version));
            if now.is_some_and(|v| v != seen) {
                dirty = true;
                break;
            }
        }
    }
    enum Work {
        Memo(Compute),
        Effect(Run),
    }
    let work = rt(|r| {
        let node = r.nodes.get_mut(key)?;
        node.state = State::Clean;
        if !dirty {
            return None;
        }
        let work = match &node.kind {
            Kind::Signal => return None,
            Kind::Memo(c) => Work::Memo(c.clone()),
            Kind::Effect(e) => Work::Effect(e.clone()),
        };
        let scope = node.scope;
        r.unsubscribe(key);
        Some((work, scope))
    });
    let Some((work, scope)) = work else {
        return;
    };
    match work {
        Work::Memo(compute) => {
            let changed = {
                let _restore = enter(Some(key), Some(scope));
                compute(key)
            };
            if changed {
                rt(|r| {
                    if let Some(n) = r.nodes.get_mut(key) {
                        n.version += 1;
                    }
                });
            }
        }
        Work::Effect(run) => {
            if let Ok(mut run) = run.try_borrow_mut() {
                let _restore = enter(Some(key), Some(scope));
                run();
            }
        }
    }
}

/// Keeps values of disposed signals readable until dropped.
pub(crate) struct Hold(());

pub(crate) fn hold() -> Hold {
    rt(|r| r.hold += 1);
    Hold(())
}

impl Drop for Hold {
    fn drop(&mut self) {
        let dead = try_rt(|r| {
            r.hold -= 1;
            if r.hold == 0 {
                std::mem::take(&mut r.graveyard)
            } else {
                Vec::new()
            }
        });
        drop(dead);
    }
}

pub(crate) fn has_pending() -> bool {
    rt(|r| !r.pending.is_empty())
}

/// Runs every effect whose dependencies changed, oldest first.
pub(crate) fn flush() {
    let _hold = hold();
    let mut runs = 0;
    while let Some((_, key)) = rt(|r| r.pending.pop_first()) {
        runs += 1;
        if runs > MAX_RUNS {
            tracing::error!("effects keep triggering each other; giving up for this frame");
            rt(|r| {
                for (_, k) in std::mem::take(&mut r.pending) {
                    if let Some(n) = r.nodes.get_mut(k) {
                        n.state = State::Clean;
                    }
                }
            });
            return;
        }
        refresh(key);
    }
}

/// Creates an effect owned by `scope` and runs it once now.
pub(crate) fn effect_in(scope: ScopeKey, f: impl FnMut() + 'static) {
    let key = {
        let _restore = enter(None, Some(scope));
        rt(|r| r.insert(Kind::Effect(Rc::new(RefCell::new(f))), None))
    };
    refresh(key);
}

/// An owned group of reactive values.
#[derive(Debug)]
pub(crate) struct OwnedScope(pub ScopeKey);

impl OwnedScope {
    pub fn root(group: u64) -> Self {
        Self(rt(|r| {
            r.scopes.insert(Scope {
                group,
                ..Scope::default()
            })
        }))
    }

    pub fn child(parent: ScopeKey) -> Self {
        Self(rt(|r| {
            let group = r.scopes.get(parent).map_or(0, |s| s.group);
            let key = r.scopes.insert(Scope {
                parent: Some(parent),
                group,
                ..Scope::default()
            });
            if let Some(p) = r.scopes.get_mut(parent) {
                p.children.push(key);
            }
            key
        }))
    }
}

impl Drop for OwnedScope {
    fn drop(&mut self) {
        dispose_scope(self.0);
    }
}

fn dispose_scope(key: ScopeKey) {
    let Some(scope) = try_rt(|r| {
        let scope = r.scopes.remove(key)?;
        if let Some(parent) = scope.parent.and_then(|p| r.scopes.get_mut(p)) {
            parent.children.retain(|&c| c != key);
        }
        Some(scope)
    })
    .flatten() else {
        return;
    };
    for child in scope.children {
        dispose_scope(child);
    }
    for cleanup in scope.cleanups.into_iter().rev() {
        untracked(cleanup);
    }
    let mut dead = Vec::with_capacity(scope.nodes.len());
    rt(|r| {
        for k in scope.nodes {
            r.unsubscribe(k);
            if let Some(mut node) = r.nodes.remove(k) {
                r.pending.remove(&node.order);
                for s in &node.subscribers {
                    if let Some(s) = r.nodes.get_mut(*s) {
                        s.sources.retain(|(src, _)| *src != k);
                    }
                }
                if r.hold > 0
                    && let Some(v) = node.value.take()
                {
                    r.graveyard.push((k, v));
                }
                dead.push(node);
            }
        }
    });
    drop(dead);
}

/// Runs `f` untracked, with new reactive values owned by `scope`.
pub(crate) fn in_scope<R>(scope: ScopeKey, f: impl FnOnce() -> R) -> R {
    let _restore = enter(None, Some(scope));
    f()
}

pub(crate) fn current_scope() -> (ScopeKey, u64) {
    rt(|r| {
        let scope = if r.scopes.contains_key(r.owner) {
            r.owner
        } else {
            r.root
        };
        (scope, r.scopes[scope].group)
    })
}

pub(crate) fn on_cleanup(scope: ScopeKey, f: impl FnOnce() + 'static) {
    let orphan = rt(|r| match r.scopes.get_mut(scope) {
        Some(s) => {
            s.cleanups.push(Box::new(f));
            None
        }
        None => Some(f),
    });
    if let Some(f) = orphan {
        f();
    }
}

#[cfg(test)]
pub(crate) fn live_nodes() -> usize {
    rt(|r| r.nodes.len())
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Id {
    runtime: u64,
    key: NodeKey,
}

impl Id {
    fn new(kind: Kind, value: Option<Rc<RefCell<dyn Any>>>) -> Self {
        rt(|r| Self {
            runtime: r.id,
            key: r.insert(kind, value),
        })
    }

    fn cell(self) -> Option<Rc<RefCell<dyn Any>>> {
        let live = rt(|r| {
            if r.id != self.runtime {
                return None;
            }
            Some(r.nodes.get(self.key).map(|n| n.state))
        })?;
        if let Some(state) = live {
            if state != State::Clean {
                refresh(self.key);
            }
            rt(|r| {
                if r.nodes.contains_key(self.key) {
                    r.track(self.key);
                }
            });
        }
        rt(|r| r.value(self.key))
    }

    fn read<T: 'static, R>(self, f: impl FnOnce(&T) -> R) -> Option<R> {
        let cell = self.cell()?;
        let value = cell.try_borrow().ok()?;
        Some(f(value.downcast_ref::<T>()?))
    }

    fn write<T: 'static, R>(self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        let cell = rt(|r| {
            if r.id != self.runtime {
                return None;
            }
            r.nodes.get(self.key)?.value.clone()
        });
        let Some(cell) = cell else {
            if cfg!(debug_assertions) {
                tracing::debug!("ignored a write to a disposed signal");
            }
            return None;
        };
        let Ok(mut value) = cell.try_borrow_mut() else {
            tracing::error!("ignored a write to a signal that is being read or written");
            return None;
        };
        let out = f(value.downcast_mut::<T>()?);
        drop(value);
        rt(|r| r.changed(self.key));
        Some(out)
    }

    fn is_alive(self) -> bool {
        rt(|r| r.id == self.runtime && r.nodes.contains_key(self.key))
    }
}

#[track_caller]
fn disposed() -> ! {
    panic!(
        "read a signal whose widget was removed, or read it inside its own `update`; \
         use `try_get` when the signal may be gone"
    )
}

/// A piece of reactive state.
///
/// Create one with [`Cx::signal`](crate::Cx::signal). Reading it inside a
/// binding, such as `text(move || count.get().to_string())`, subscribes that
/// binding to later changes. Writes are collected and applied together before
/// the next frame.
///
/// A `Signal` is a small `Copy` handle, so closures can capture it freely. It
/// lives as long as the widget whose builder created it.
///
/// ```
/// use vide_core::{Cx, Signal};
///
/// let cx = Cx::new();
/// let count: Signal<i32> = cx.signal(1);
/// count.update(|c| *c += 1);
/// assert_eq!(count.get(), 2);
/// count.set(10);
/// assert_eq!(count.with(|c| *c * 2), 20);
/// ```
pub struct Signal<T: 'static> {
    id: Id,
    _marker: PhantomData<*const T>,
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Signal<T> {}

impl<T: fmt::Debug> fmt::Debug for Signal<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match untracked(|| self.try_with(|v| format!("{v:?}"))) {
            Some(v) => write!(f, "Signal({v})"),
            None => f.write_str("Signal(<disposed>)"),
        }
    }
}

impl<T> Signal<T> {
    pub(crate) fn new(value: T) -> Self {
        Self {
            id: Id::new(Kind::Signal, Some(Rc::new(RefCell::new(value)))),
            _marker: PhantomData,
        }
    }

    /// Identity used to retarget a running animation on this signal.
    pub(crate) fn raw_key(self) -> u64 {
        use slotmap::Key as _;
        self.id.key.data().as_ffi() ^ self.id.runtime
    }

    /// Returns a copy of the value and subscribes the running binding.
    ///
    /// # Panics
    ///
    /// Panics if the signal's widget was removed in an earlier event, or if
    /// called from inside [`update`](Self::update) on the same signal.
    #[track_caller]
    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }

    /// Returns a copy of the value without subscribing.
    ///
    /// # Panics
    ///
    /// Panics in the same cases as [`get`](Self::get).
    #[track_caller]
    pub fn get_untracked(&self) -> T
    where
        T: Clone,
    {
        match untracked(|| self.try_get()) {
            Some(v) => v,
            None => disposed(),
        }
    }

    /// Like [`get`](Self::get), but returns `None` if the signal is gone.
    pub fn try_get(&self) -> Option<T>
    where
        T: Clone,
    {
        self.try_with(T::clone)
    }

    /// Lends the value to `f` and subscribes the running binding.
    ///
    /// # Panics
    ///
    /// Panics in the same cases as [`get`](Self::get).
    #[track_caller]
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        match self.id.read(f) {
            Some(r) => r,
            None => disposed(),
        }
    }

    /// Like [`with`](Self::with), but returns `None` if the signal is gone.
    pub fn try_with<R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        self.id.read(f)
    }

    /// Replaces the value and notifies subscribers.
    ///
    /// Writing to a signal whose widget was removed does nothing.
    pub fn set(&self, value: T) {
        let old = self.id.write(|v: &mut T| std::mem::replace(v, value));
        drop(old);
    }

    /// Replaces the value and notifies subscribers only if it differs.
    pub fn set_if_changed(&self, value: T)
    where
        T: PartialEq,
    {
        if untracked(|| self.try_with(|v| *v == value)) != Some(true) {
            self.set(value);
        }
    }

    /// Changes the value in place and notifies subscribers.
    ///
    /// Does nothing if the signal's widget was removed.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        self.id.write(f);
    }

    /// Like [`update`](Self::update), returning the result of `f`, or `None`
    /// if the signal's widget was removed.
    pub fn try_update<R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        self.id.write(f)
    }

    /// Returns `false` once the widget that owns this signal is removed.
    pub fn is_alive(&self) -> bool {
        self.id.is_alive()
    }
}

impl Signal<bool> {
    /// Flips the value.
    pub fn toggle(&self) {
        self.update(|v| *v = !*v);
    }
}

/// A cached value derived from other signals.
///
/// Create one with [`Cx::memo`](crate::Cx::memo). It recomputes only when a
/// signal it read has changed, and notifies its own subscribers only when the
/// result differs.
///
/// ```
/// use vide_core::Cx;
///
/// let cx = Cx::new();
/// let items = cx.signal(vec![1, 2, 3]);
/// let total = cx.memo(move || items.with(|i| i.iter().sum::<i32>()));
/// assert_eq!(total.get(), 6);
/// items.update(|i| i.push(4));
/// assert_eq!(total.get(), 10);
/// ```
pub struct Memo<T: 'static> {
    id: Id,
    _marker: PhantomData<*const T>,
}

impl<T> Clone for Memo<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Memo<T> {}

impl<T: fmt::Debug> fmt::Debug for Memo<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match untracked(|| self.try_with(|v| format!("{v:?}"))) {
            Some(v) => write!(f, "Memo({v})"),
            None => f.write_str("Memo(<disposed>)"),
        }
    }
}

impl<T: PartialEq> Memo<T> {
    pub(crate) fn new(f: impl Fn() -> T + 'static) -> Self {
        let cell: Rc<RefCell<Option<T>>> = Rc::new(RefCell::new(None));
        let store = cell.clone();
        let compute: Compute = Rc::new(move |_| {
            let next = f();
            let mut slot = store.borrow_mut();
            if slot.as_ref() == Some(&next) {
                return false;
            }
            let old = slot.replace(next);
            drop(slot);
            drop(old);
            true
        });
        let id = Id::new(Kind::Memo(compute), Some(cell));
        // Compute eagerly so that a value exists even if the memo is
        // disposed before its first read.
        refresh(id.key);
        Self {
            id,
            _marker: PhantomData,
        }
    }
}

impl<T> Memo<T> {
    /// Returns a copy of the value and subscribes the running binding.
    ///
    /// # Panics
    ///
    /// Panics if the memo's widget was removed in an earlier event.
    #[track_caller]
    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }

    /// Returns a copy of the value without subscribing.
    ///
    /// # Panics
    ///
    /// Panics in the same cases as [`get`](Self::get).
    #[track_caller]
    pub fn get_untracked(&self) -> T
    where
        T: Clone,
    {
        match untracked(|| self.try_get()) {
            Some(v) => v,
            None => disposed(),
        }
    }

    /// Like [`get`](Self::get), but returns `None` if the memo is gone.
    pub fn try_get(&self) -> Option<T>
    where
        T: Clone,
    {
        self.try_with(T::clone)
    }

    /// Lends the value to `f` and subscribes the running binding.
    ///
    /// # Panics
    ///
    /// Panics in the same cases as [`get`](Self::get).
    #[track_caller]
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        match self.try_with(f) {
            Some(r) => r,
            None => disposed(),
        }
    }

    /// Like [`with`](Self::with), but returns `None` if the memo is gone.
    pub fn try_with<R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        self.id.read(|v: &Option<T>| v.as_ref().map(f)).flatten()
    }

    /// Returns `false` once the widget that owns this memo is removed.
    pub fn is_alive(&self) -> bool {
        self.id.is_alive()
    }
}

/// A flag shared between a scope and the work it owns.
pub(crate) fn cancel_flag(scope: ScopeKey) -> Rc<Cell<bool>> {
    let flag = Rc::new(Cell::new(false));
    let f = flag.clone();
    on_cleanup(scope, move || f.set(true));
    flag
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_root<R>(f: impl FnOnce(ScopeKey) -> R) -> R {
        let scope = OwnedScope::root(1);
        in_scope(scope.0, || f(scope.0))
    }

    #[test]
    fn effects_are_batched() {
        in_root(|scope| {
            let a = Signal::new(0);
            let seen = Rc::new(RefCell::new(Vec::new()));
            let log = seen.clone();
            effect_in(scope, move || log.borrow_mut().push(a.get()));
            a.set(1);
            a.set(2);
            assert_eq!(*seen.borrow(), [0]);
            flush();
            assert_eq!(*seen.borrow(), [0, 2]);
        });
    }

    #[test]
    fn diamond_runs_once_and_equal_memos_stop() {
        in_root(|scope| {
            let a = Signal::new(1);
            let b = Memo::new(move || a.get() * 2);
            let c = Memo::new(move || a.get() * 3);
            let d = Memo::new(move || b.get() + c.get());
            let positive = Memo::new(move || d.get() > 0);
            let runs = Rc::new(Cell::new(0));
            let r = runs.clone();
            effect_in(scope, move || {
                d.get();
                r.set(r.get() + 1);
            });
            let flips = Rc::new(Cell::new(0));
            let r = flips.clone();
            effect_in(scope, move || {
                positive.get();
                r.set(r.get() + 1);
            });
            a.set(2);
            flush();
            assert_eq!((runs.get(), flips.get(), d.get()), (2, 1, 10));
            a.set(-1);
            flush();
            assert_eq!((runs.get(), flips.get()), (3, 2));
        });
    }

    #[test]
    fn dependencies_follow_branches() {
        in_root(|scope| {
            let pick = Signal::new(true);
            let (a, b) = (Signal::new(1), Signal::new(2));
            let runs = Rc::new(Cell::new(0));
            let r = runs.clone();
            effect_in(scope, move || {
                r.set(r.get() + 1);
                if pick.get() {
                    a.get()
                } else {
                    b.get()
                };
            });
            pick.set(false);
            flush();
            a.set(5);
            flush();
            assert_eq!(runs.get(), 2);
            b.set(5);
            flush();
            assert_eq!(runs.get(), 3);
        });
    }

    #[test]
    fn scopes_free_their_signals() {
        let before = live_nodes();
        let cleaned = Rc::new(Cell::new(false));
        let c = cleaned.clone();
        let s = in_root(|scope| {
            let child = OwnedScope::child(scope);
            on_cleanup(child.0, move || c.set(true));
            let s = in_scope(child.0, || Signal::new(1));
            effect_in(child.0, move || {
                s.get();
            });
            // The parent frees children even if a handle outlives it.
            std::mem::forget(child);
            s
        });
        assert_eq!(live_nodes(), before);
        assert!(cleaned.get());
        assert!(!s.is_alive());
        s.set(3);
        assert_eq!(s.try_get(), None);
    }

    #[test]
    fn held_values_survive_disposal_briefly() {
        let guard = hold();
        let s = in_root(|_| Signal::new(7));
        assert_eq!(s.get(), 7);
        drop(guard);
        assert_eq!(s.try_get(), None);
    }

    #[test]
    fn cycles_are_cut_off() {
        in_root(|scope| {
            let a = Signal::new(0u64);
            effect_in(scope, move || a.set(a.get() + 1));
            flush();
            assert!(!has_pending());
        });
    }
}
