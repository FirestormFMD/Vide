//! Properties that accept either a fixed value or a reactive binding.

use std::fmt;
use std::rc::Rc;

use crate::reactive::{Memo, Signal};

/// The value of a widget property: fixed, or computed from signals.
///
/// Builder methods accept anything that converts into a `Prop<T>`:
///
/// - a plain value, such as `12`, `"Save"` or `Color::WHITE`;
/// - a [`Signal`] or [`Memo`];
/// - a closure such as `move || format!("{} items", count.get())`.
///
/// Closures run again whenever a signal they read changes.
pub enum Prop<T> {
    /// A value that never changes by itself.
    Fixed(T),
    /// A function that computes the value from signals.
    Bound(Rc<dyn Fn() -> T>),
}

impl<T> Clone for Prop<T>
where
    T: Clone,
{
    fn clone(&self) -> Self {
        match self {
            Self::Fixed(v) => Self::Fixed(v.clone()),
            Self::Bound(f) => Self::Bound(f.clone()),
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for Prop<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fixed(v) => f.debug_tuple("Fixed").field(v).finish(),
            Self::Bound(_) => f.write_str("Bound(..)"),
        }
    }
}

impl<T: Clone + 'static> Prop<T> {
    /// Creates a binding of any type, for use with
    /// [`Element::bind`](crate::Element::bind).
    pub fn bound(f: impl Fn() -> T + 'static) -> Self {
        Self::Bound(Rc::new(f))
    }

    /// Returns the current value, subscribing the running binding if any.
    pub fn get(&self) -> T {
        match self {
            Self::Fixed(v) => v.clone(),
            Self::Bound(f) => f(),
        }
    }

    /// Transforms the value, keeping a binding reactive.
    pub fn map<U: 'static>(self, f: impl Fn(T) -> U + 'static) -> Prop<U> {
        match self {
            Self::Fixed(v) => Prop::Fixed(f(v)),
            Self::Bound(g) => Prop::Bound(Rc::new(move || f(g()))),
        }
    }
}

/// Converts a plain value into the type a property stores.
///
/// This is separate from [`From`] so that properties can accept integer
/// literals for lengths and `&str` for text.
pub trait IntoValue<T> {
    /// Performs the conversion.
    fn into_value(self) -> T;
}

/// Marker types that let [`IntoProp`] accept values, signals and closures.
#[doc(hidden)]
pub mod marker {
    use std::marker::PhantomData;
    pub struct Value<V>(PhantomData<V>);
    pub struct Closure<V>(PhantomData<V>);
    pub struct Reactive<V>(PhantomData<V>);
    pub struct Wrapped;
}
use marker::{Closure, Reactive, Value, Wrapped};

/// Anything a widget property of type `T` accepts. See [`Prop`].
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used for a property of type `{T}`",
    note = "pass a value, a Signal, a Memo, or a closure such as `move || state.get()`"
)]
pub trait IntoProp<T, Marker = Wrapped> {
    /// Converts into a [`Prop`].
    fn into_prop(self) -> Prop<T>;
}

impl<T> IntoProp<T, Wrapped> for Prop<T> {
    fn into_prop(self) -> Prop<T> {
        self
    }
}

impl<T, V: IntoValue<T>> IntoProp<T, Value<V>> for V {
    fn into_prop(self) -> Prop<T> {
        Prop::Fixed(self.into_value())
    }
}

impl<T: 'static, V: IntoValue<T>, F: Fn() -> V + 'static> IntoProp<T, Closure<V>> for F {
    fn into_prop(self) -> Prop<T> {
        Prop::Bound(Rc::new(move || self().into_value()))
    }
}

impl<T: 'static, V: IntoValue<T> + Clone> IntoProp<T, Reactive<V>> for Signal<V> {
    fn into_prop(self) -> Prop<T> {
        Prop::Bound(Rc::new(move || self.get().into_value()))
    }
}

impl<T: 'static, V: IntoValue<T> + Clone> IntoProp<T, Reactive<V>> for Memo<V> {
    fn into_prop(self) -> Prop<T> {
        Prop::Bound(Rc::new(move || self.get().into_value()))
    }
}

/// Implements identity conversion for property types.
#[macro_export]
#[doc(hidden)]
macro_rules! value_types {
    ($($t:ty),* $(,)?) => {
        $(impl $crate::IntoValue<$t> for $t {
            fn into_value(self) -> $t { self }
        })*
    };
}

value_types!(
    bool,
    f32,
    u16,
    usize,
    String,
    vide_scene::Color,
    vide_scene::Brush,
    vide_scene::Corners,
    vide_scene::Point,
    vide_scene::Shadow,
    vide_text::FontFamily,
    vide_text::TextAlign,
    vide_text::RichText,
    vide_text::TextStyle,
);

macro_rules! convert {
    ($($from:ty => $to:ty, |$v:ident| $e:expr;)*) => {
        $(impl IntoValue<$to> for $from {
            fn into_value(self) -> $to { let $v = self; $e }
        })*
    };
}

convert! {
    i32 => f32, |v| v as f32;
    f64 => f32, |v| v as f32;
    i32 => u16, |v| v.clamp(0, i32::from(u16::MAX)) as u16;
    i32 => usize, |v| v.max(0) as usize;
    &str => String, |v| v.to_owned();
    &String => String, |v| v.clone();
    std::borrow::Cow<'_, str> => String, |v| v.into_owned();
    char => String, |v| v.to_string();
    i32 => String, |v| v.to_string();
    i64 => String, |v| v.to_string();
    u32 => String, |v| v.to_string();
    u64 => String, |v| v.to_string();
    usize => String, |v| v.to_string();
    f32 => String, |v| v.to_string();
    f64 => String, |v| v.to_string();
    vide_scene::Color => vide_scene::Brush, |v| v.into();
    vide_scene::Gradient => vide_scene::Brush, |v| v.into();
    f32 => vide_scene::Corners, |v| v.into();
    i32 => vide_scene::Corners, |v| (v as f32).into();
    (f32, f32) => vide_scene::Point, |v| v.into();
    (i32, i32) => vide_scene::Point, |v| vide_scene::Point::new(v.0 as f32, v.1 as f32);
}

/// Converts a list for [`for_each`](crate::for_each).
impl<T> IntoValue<Vec<T>> for Vec<T> {
    fn into_value(self) -> Vec<T> {
        self
    }
}
