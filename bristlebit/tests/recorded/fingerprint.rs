// tests/recorded/fingerprint.rs — a number for a whole game.
//
// The game is handed over the way it would be saved, but to a `Serializer` that
// writes nothing and only counts what it is given into a number (FNV-1a). That
// is fast enough to do after every tick.
//
// A value that is added to `SimState` later changes the number of every game.
// When it does not change how the recorded games play, name it in
// `ADDED_SINCE`: the recordings themselves are never made again.

use bristlebit_sim::state::SimState;
use serde::ser::{self, Serialize};

/// Fields that did not exist when the recordings were made, by struct and name.
const ADDED_SINCE: &[(&str, &str)] = &[];

/// `folder` is where the game's files are. It is left out of every path.
pub fn fingerprint(state: &SimState, folder: &str) -> u32 {
    let mut print = Print { sum: 0xcbf2_9ce4_8422_2325, folder: folder.to_string() };
    state.serialize(&mut print).expect("a game can be written down");
    (print.sum ^ (print.sum >> 32)) as u32
}

struct Print {
    sum: u64,
    folder: String,
}

impl Print {
    fn bytes(&mut self, bytes: &[u8]) -> Result<(), Never> {
        for b in bytes {
            self.sum = (self.sum ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
        Ok(())
    }
    /// What kind of thing comes next, so that `[1, 2]` and `[[1], 2]` differ.
    fn mark(&mut self, mark: u8) -> Result<(), Never> {
        self.bytes(&[0xff, mark])
    }
}

/// Counting cannot go wrong, but `Serializer` wants an error type.
#[derive(Debug)]
struct Never(String);
impl std::fmt::Display for Never {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Never {}
impl ser::Error for Never {
    fn custom<T: std::fmt::Display>(msg: T) -> Self {
        Never(msg.to_string())
    }
}

macro_rules! numbers {
    ($($name:ident: $t:ty),*) => {$(
        fn $name(self, v: $t) -> Result<(), Never> {
            self.bytes(&v.to_le_bytes())
        }
    )*};
}

impl<'a> ser::Serializer for &'a mut Print {
    type Ok = ();
    type Error = Never;
    type SerializeSeq = Parts<'a>;
    type SerializeTuple = Parts<'a>;
    type SerializeTupleStruct = Parts<'a>;
    type SerializeTupleVariant = Parts<'a>;
    type SerializeMap = Parts<'a>;
    type SerializeStruct = Parts<'a>;
    type SerializeStructVariant = Parts<'a>;

    numbers!(serialize_i8: i8, serialize_i16: i16, serialize_i32: i32, serialize_i64: i64,
        serialize_u8: u8, serialize_u16: u16, serialize_u32: u32, serialize_u64: u64,
        serialize_i128: i128, serialize_u128: u128, serialize_f32: f32, serialize_f64: f64);

    fn serialize_bool(self, v: bool) -> Result<(), Never> {
        self.bytes(&[u8::from(v)])
    }
    fn serialize_char(self, v: char) -> Result<(), Never> {
        self.serialize_u32(v as u32)
    }
    fn serialize_str(self, v: &str) -> Result<(), Never> {
        self.mark(1)?;
        if v.contains(['/', '\\']) {
            let plain = v.replace('\\', "/").replace(&self.folder, "");
            return self.bytes(plain.as_bytes());
        }
        self.bytes(v.as_bytes())
    }
    fn serialize_bytes(self, v: &[u8]) -> Result<(), Never> {
        self.mark(2)?;
        self.bytes(v)
    }
    fn serialize_none(self) -> Result<(), Never> {
        self.mark(3)
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Result<(), Never> {
        self.mark(4)?;
        v.serialize(self)
    }
    fn serialize_unit(self) -> Result<(), Never> {
        self.mark(5)
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<(), Never> {
        self.mark(5)
    }
    fn serialize_unit_variant(self, _: &str, _: u32, name: &'static str) -> Result<(), Never> {
        self.mark(6)?;
        self.bytes(name.as_bytes())
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        v: &T,
    ) -> Result<(), Never> {
        v.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        v: &T,
    ) -> Result<(), Never> {
        self.mark(6)?;
        self.bytes(name.as_bytes())?;
        v.serialize(self)
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Parts<'a>, Never> {
        Parts::of(self, "")
    }
    fn serialize_tuple(self, _: usize) -> Result<Parts<'a>, Never> {
        Parts::of(self, "")
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Parts<'a>, Never> {
        Parts::of(self, "")
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        _: usize,
    ) -> Result<Parts<'a>, Never> {
        self.bytes(name.as_bytes())?;
        Parts::of(self, "")
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Parts<'a>, Never> {
        Parts::of(self, "")
    }
    fn serialize_struct(self, name: &'static str, _: usize) -> Result<Parts<'a>, Never> {
        Parts::of(self, name)
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        _: usize,
    ) -> Result<Parts<'a>, Never> {
        self.bytes(name.as_bytes())?;
        Parts::of(self, name)
    }
}

/// The parts of a list, a map or a struct, one after the other.
struct Parts<'a> {
    print: &'a mut Print,
    of: &'static str,
}

impl<'a> Parts<'a> {
    fn of(print: &'a mut Print, of: &'static str) -> Result<Self, Never> {
        print.mark(7)?;
        Ok(Parts { print, of })
    }
    fn part<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), Never> {
        v.serialize(&mut *self.print)
    }
    fn named<T: Serialize + ?Sized>(&mut self, name: &'static str, v: &T) -> Result<(), Never> {
        if ADDED_SINCE.contains(&(self.of, name)) {
            return Ok(());
        }
        self.print.bytes(name.as_bytes())?;
        self.part(v)
    }
    fn done(self) -> Result<(), Never> {
        self.print.mark(8)
    }
}

macro_rules! lists {
    ($($trait:ident: $part:ident),*) => {$(
        impl ser::$trait for Parts<'_> {
            type Ok = ();
            type Error = Never;
            fn $part<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), Never> {
                self.part(v)
            }
            fn end(self) -> Result<(), Never> {
                self.done()
            }
        }
    )*};
}
lists!(SerializeSeq: serialize_element, SerializeTuple: serialize_element,
    SerializeTupleStruct: serialize_field, SerializeTupleVariant: serialize_field);

impl ser::SerializeMap for Parts<'_> {
    type Ok = ();
    type Error = Never;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Never> {
        self.part(key)
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), Never> {
        self.part(v)
    }
    fn end(self) -> Result<(), Never> {
        self.done()
    }
}

macro_rules! structs {
    ($($trait:ident),*) => {$(
        impl ser::$trait for Parts<'_> {
            type Ok = ();
            type Error = Never;
            fn serialize_field<T: Serialize + ?Sized>(
                &mut self,
                name: &'static str,
                v: &T,
            ) -> Result<(), Never> {
                self.named(name, v)
            }
            fn end(self) -> Result<(), Never> {
                self.done()
            }
        }
    )*};
}
structs!(SerializeStruct, SerializeStructVariant);
