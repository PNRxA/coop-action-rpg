//! Judges every float of a message at once, by writing the message with a [`Serializer`] that
//! writes nothing and stops at the first number that can't be right. So a message or a field that
//! is new is judged like the others, without anybody having to think of it here.

use std::fmt::{self, Display};

use serde::ser::{self, Serialize, Serializer};

/// Largest `f64`: those carry clocks (seconds, milliseconds), not places.
const MAX_F64: f64 = 1e12;

/// Whether every float in `x` is a number, and none of the `f32`s beyond `most` either way.
pub fn sane<T: Serialize + ?Sized>(x: &T, most: f32) -> bool {
    x.serialize(Judge { most }).is_ok()
}

#[derive(Clone, Copy)]
struct Judge {
    most: f32,
}

/// Something in it can't be right (or can't be written: then it can't have come either).
#[derive(Debug)]
struct Absurd;

impl Display for Absurd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a number, or beyond all measure")
    }
}

impl std::error::Error for Absurd {}

impl ser::Error for Absurd {
    fn custom<T: Display>(_: T) -> Self {
        Absurd
    }
}

type Done = Result<(), Absurd>;

macro_rules! nothing_to_judge {
    ($($name:ident($t:ty))*) => {
        $(fn $name(self, _: $t) -> Done {
            Ok(())
        })*
    };
}

impl Serializer for Judge {
    type Ok = ();
    type Error = Absurd;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;

    fn serialize_f32(self, v: f32) -> Done {
        // (NaN is not within anything.)
        if v.abs() <= self.most {
            Ok(())
        } else {
            Err(Absurd)
        }
    }

    fn serialize_f64(self, v: f64) -> Done {
        if v.abs() <= MAX_F64 {
            Ok(())
        } else {
            Err(Absurd)
        }
    }

    nothing_to_judge! {
        serialize_bool(bool)
        serialize_i8(i8)
        serialize_i16(i16)
        serialize_i32(i32)
        serialize_i64(i64)
        serialize_u8(u8)
        serialize_u16(u16)
        serialize_u32(u32)
        serialize_u64(u64)
        serialize_char(char)
        serialize_str(&str)
        serialize_bytes(&[u8])
        serialize_unit_struct(&'static str)
    }

    fn serialize_none(self) -> Done {
        Ok(())
    }
    fn serialize_unit(self) -> Done {
        Ok(())
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Done {
        v.serialize(self)
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Done {
        Ok(())
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _: &'static str, v: &T) -> Done {
        v.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        v: &T,
    ) -> Done {
        v.serialize(self)
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self, Absurd> {
        Ok(self)
    }
    fn serialize_tuple(self, _: usize) -> Result<Self, Absurd> {
        Ok(self)
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Self, Absurd> {
        Ok(self)
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self, Absurd> {
        Ok(self)
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self, Absurd> {
        Ok(self)
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self, Absurd> {
        Ok(self)
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self, Absurd> {
        Ok(self)
    }
    fn is_human_readable(&self) -> bool {
        // (Like the wire: keys as bytes, not spelled out.)
        false
    }
}

macro_rules! each {
    ($($which:ident :: $one:ident)*) => {
        $(impl ser::$which for Judge {
            type Ok = ();
            type Error = Absurd;
            fn $one<T: Serialize + ?Sized>(&mut self, v: &T) -> Done {
                v.serialize(*self)
            }
            fn end(self) -> Done {
                Ok(())
            }
        })*
    };
}

each! {
    SerializeSeq::serialize_element
    SerializeTuple::serialize_element
    SerializeTupleStruct::serialize_field
    SerializeTupleVariant::serialize_field
}

macro_rules! each_named {
    ($($which:ident)*) => {
        $(impl ser::$which for Judge {
            type Ok = ();
            type Error = Absurd;
            fn serialize_field<T: Serialize + ?Sized>(&mut self, _: &'static str, v: &T) -> Done {
                v.serialize(*self)
            }
            fn end(self) -> Done {
                Ok(())
            }
        })*
    };
}

each_named! { SerializeStruct SerializeStructVariant }

impl ser::SerializeMap for Judge {
    type Ok = ();
    type Error = Absurd;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, k: &T) -> Done {
        k.serialize(*self)
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, v: &T) -> Done {
        v.serialize(*self)
    }
    fn end(self) -> Done {
        Ok(())
    }
}
