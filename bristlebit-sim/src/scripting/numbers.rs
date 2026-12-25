// scripting/numbers.rs — `Functions`: how a method of `ScriptCtx` becomes a function
// that scripts can call, whatever kind of number they write.
//
// Rhai has two kinds of numbers, `1` and `1.0`, and only finds a function whose kinds
// are exactly those of the call. So `start_timer("t", 1)` was "Function not found"
// where `1.0` worked, and with `random_int` it was the other way round (R239). Nobody
// who writes a script can know which one is meant, and nobody should have to.
//
// `add` is the only way to register a function. It looks at what the method takes and
// makes up to three entries:
//
//   1. exactly as the method is written,
//   2. the same with every decimal number as a whole one, which is how most calls are
//      written: `set_position(id, 5, 5)`,
//   3. one that takes any number in any place, mixed too, and turns each into what the
//      method wants. A whole number takes `2.0`, and says what is wrong with `2.5`.
//
// The first two are only there for speed: Rhai finds them at once.
//
// The list in `known` is for the tests, which call every function there is with every
// kind of number (numbers_tests.rs). A new function is in it by itself.

use std::any::TypeId;

use rhai::{Array, Dynamic, Engine, EvalAltResult, ImmutableString, Map};

use super::api::ScriptCtx;

/// What a function takes in one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A number that may have decimals.
    Number,
    /// An id, a count or a layer.
    Whole,
    Text,
    Flag,
    List,
    Map,
    /// The function looks itself.
    Any,
}

/// A type that a method can take from a script.
pub(super) trait Takes: Sized + 'static {
    const KIND: Kind;
    fn id() -> TypeId;
    /// `None` when `value` is something else.
    fn take(value: Dynamic) -> Option<Self>;
}

macro_rules! takes {
    ($type:ty, $kind:ident, $rhai:ty, $take:expr) => {
        impl Takes for $type {
            const KIND: Kind = Kind::$kind;
            fn id() -> TypeId {
                TypeId::of::<$rhai>()
            }
            fn take(value: Dynamic) -> Option<Self> {
                let take: fn(Dynamic) -> Option<$type> = $take;
                take(value)
            }
        }
    };
}
takes!(f64, Number, f64, |v| v.as_float().or_else(|_| v.as_int().map(|i| i as f64)).ok());
takes!(i64, Whole, i64, |v| whole(&v));
takes!(String, Text, ImmutableString, |v| v.into_string().ok());
takes!(bool, Flag, bool, |v| v.as_bool().ok());
takes!(Array, List, Array, |v| v.try_cast::<Array>());
takes!(Map, Map, Map, |v| v.try_cast::<Map>());
takes!(Dynamic, Any, Dynamic, Some);

/// A type that a method can give back to a script.
pub(super) trait Gives {
    fn give(self) -> Dynamic;
}
macro_rules! gives {
    ($($type:ty),*) => {
        $(impl Gives for $type {
            fn give(self) -> Dynamic {
                Dynamic::from(self)
            }
        })*
    };
}
gives!((), bool, i64, f64, String, Array, Map, Dynamic);

/// A whole number, also when it is written `2.0`.
pub(super) fn whole(value: &Dynamic) -> Option<i64> {
    /// Beyond this a decimal number has no units any more.
    const MOST: f64 = 9_007_199_254_740_992.0;
    let decimal = || value.as_float().ok().filter(|f| f.fract() == 0.0 && f.abs() <= MOST);
    value.as_int().ok().or_else(|| decimal().map(|f| f as i64))
}

/// What is wrong with the value in place `n`, counted from 1 as in the script.
fn wrong(name: &str, n: usize, kind: Kind, value: &Dynamic) -> Box<EvalAltResult> {
    let wanted = match kind {
        Kind::Whole => "a whole number",
        _ => "a number",
    };
    let is = if value.is_unit() {
        "nothing, ()".to_string()
    } else if value.is_int() || value.is_float() {
        format!("{value}")
    } else if value.is_string() {
        format!("the text \"{value}\"")
    } else {
        format!("{} ({})", value, value.type_name())
    };
    format!("{name}: value {n} has to be {wanted}, and it is {is}").into()
}

/// The value in one place of a call. Not `inline`: there are seven of these and more
/// than two hundred functions, and a copy in each made every game 0.4 MB larger.
#[inline(never)]
fn taken<A: Takes>(
    name: &str,
    value: Option<(usize, &mut &mut Dynamic)>,
) -> Result<A, Box<EvalAltResult>> {
    let (n, value) = value.ok_or("a value is missing")?;
    let value = value.take();
    // Only a number can be of another kind than is wanted: Rhai has looked at the rest.
    let is_number = matches!(A::KIND, Kind::Number | Kind::Whole);
    let shown = is_number.then(|| value.clone());
    A::take(value).ok_or_else(|| wrong(name, n + 1, A::KIND, &shown.unwrap_or_default()))
}

/// One function as scripts see it.
#[derive(Debug, Clone)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Signature {
    pub name: &'static str,
    pub takes: Vec<Kind>,
}

/// See this file's header.
pub(super) struct Functions<'a> {
    engine: &'a mut Engine,
    pub known: Vec<Signature>,
}

/// A method of `ScriptCtx` that takes `Args`.
pub(super) trait Method<Args> {
    fn add_to(self, name: &'static str, to: &mut Functions);
}

impl<'a> Functions<'a> {
    pub fn new(engine: &'a mut Engine) -> Self {
        engine.register_type_with_name::<ScriptCtx>("Ctx");
        Functions { engine, known: Vec::new() }
    }

    /// Makes `method` a function that scripts call `name`. Several with one name take
    /// different numbers of values.
    pub fn add<Args>(&mut self, name: &'static str, method: impl Method<Args>) {
        method.add_to(name, self);
    }
}

macro_rules! methods {
    ($($arg:ident),*) => {
        impl<F, R, $($arg: Takes),*> Method<($($arg,)*)> for F
        where
            F: Fn(&mut ScriptCtx, $($arg),*) -> R + Copy + 'static,
            R: Gives,
        {
            fn add_to(self, name: &'static str, to: &mut Functions) {
                let kinds: Vec<Kind> = vec![$(<$arg as Takes>::KIND),*];
                let exact: Vec<TypeId> = vec![$(<$arg as Takes>::id()),*];
                let of = |change: &dyn Fn(Kind, TypeId) -> TypeId| -> Vec<TypeId> {
                    let types = kinds.iter().zip(&exact).map(|(kind, id)| change(*kind, *id));
                    std::iter::once(TypeId::of::<ScriptCtx>()).chain(types).collect()
                };
                let mut ways = vec![of(&|_, id| id)];
                if kinds.contains(&Kind::Number) {
                    ways.push(of(&|kind, id| match kind {
                        Kind::Number => TypeId::of::<i64>(),
                        _ => id,
                    }));
                }
                if kinds.iter().any(|k| matches!(k, Kind::Number | Kind::Whole)) {
                    ways.push(of(&|kind, id| match kind {
                        Kind::Number | Kind::Whole => TypeId::of::<Dynamic>(),
                        _ => id,
                    }));
                }
                for types in ways {
                    to.engine.register_raw_fn(name, types, move |_, args| {
                        let (this, values) = args.split_first_mut().ok_or("no ctx")?;
                        #[allow(unused_mut, unused_variables)]
                        let mut values = values.iter_mut().enumerate();
                        // Taken apart in the order they are written.
                        #[allow(non_snake_case)]
                        let ($($arg,)*) = ($(taken::<$arg>(name, values.next())?,)*);
                        let mut this = this.write_lock::<ScriptCtx>().ok_or("no ctx")?;
                        Ok(self(&mut this, $($arg),*).give())
                    });
                }
                to.known.push(Signature { name, takes: kinds });
            }
        }
    };
}
methods!();
methods!(A);
methods!(A, B);
methods!(A, B, C);
methods!(A, B, C, D);
methods!(A, B, C, D, E);
methods!(A, B, C, D, E, G);
methods!(A, B, C, D, E, G, H);
methods!(A, B, C, D, E, G, H, I);
methods!(A, B, C, D, E, G, H, I, J);
methods!(A, B, C, D, E, G, H, I, J, K);
methods!(A, B, C, D, E, G, H, I, J, K, L);
