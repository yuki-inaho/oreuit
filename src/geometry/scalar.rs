//! Checked scalar decoding shared by PLY and PCD. No file-declared allocation.

use super::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scalar {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Value {
    Signed(i64),
    Unsigned(u64),
    Float(f64),
}

impl Value {
    pub(super) fn number(self) -> f64 {
        match self {
            Self::Signed(value) => value as f64,
            Self::Unsigned(value) => value as f64,
            Self::Float(value) => value,
        }
    }

    pub(super) fn index(self) -> Result<usize> {
        match self {
            Self::Signed(value) => usize::try_from(value),
            Self::Unsigned(value) => usize::try_from(value),
            Self::Float(_) => return Err(Error::invalid("an integer count or index is required")),
        }
        .map_err(|_| Error::invalid("negative or overflowing count or index"))
    }
}

impl Scalar {
    pub(super) fn from_ply(name: &str) -> Result<Self> {
        match name {
            "char" | "int8" => Ok(Self::I8),
            "uchar" | "uint8" => Ok(Self::U8),
            "short" | "int16" => Ok(Self::I16),
            "ushort" | "uint16" => Ok(Self::U16),
            "int" | "int32" => Ok(Self::I32),
            "uint" | "uint32" => Ok(Self::U32),
            "float" | "float32" => Ok(Self::F32),
            "double" | "float64" => Ok(Self::F64),
            _ => Err(Error::unsupported("unsupported PLY scalar type")),
        }
    }

    pub(super) fn from_pcd(kind: &str, size: usize) -> Result<Self> {
        match (kind, size) {
            ("I", 1) => Ok(Self::I8),
            ("U", 1) => Ok(Self::U8),
            ("I", 2) => Ok(Self::I16),
            ("U", 2) => Ok(Self::U16),
            ("I", 4) => Ok(Self::I32),
            ("U", 4) => Ok(Self::U32),
            ("I", 8) => Ok(Self::I64),
            ("U", 8) => Ok(Self::U64),
            ("F", 4) => Ok(Self::F32),
            ("F", 8) => Ok(Self::F64),
            _ => Err(Error::unsupported("unsupported PCD TYPE/SIZE pair")),
        }
    }

    pub(super) fn size(self) -> usize {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::I64 | Self::U64 | Self::F64 => 8,
        }
    }

    pub(super) fn is_integer(self) -> bool {
        !matches!(self, Self::F32 | Self::F64)
    }

    pub(super) fn parse(self, token: &str) -> Result<Value> {
        macro_rules! signed {
            ($ty:ty) => {
                token
                    .parse::<$ty>()
                    .map(|value| Value::Signed(i64::from(value)))
                    .map_err(|_| Error::invalid("invalid or out-of-range integer"))
            };
        }
        macro_rules! unsigned {
            ($ty:ty) => {
                token
                    .parse::<$ty>()
                    .map(|value| Value::Unsigned(u64::from(value)))
                    .map_err(|_| Error::invalid("invalid or out-of-range unsigned integer"))
            };
        }
        match self {
            Self::I8 => signed!(i8),
            Self::U8 => unsigned!(u8),
            Self::I16 => signed!(i16),
            Self::U16 => unsigned!(u16),
            Self::I32 => signed!(i32),
            Self::U32 => unsigned!(u32),
            Self::I64 => signed!(i64),
            Self::U64 => unsigned!(u64),
            Self::F32 => token
                .parse::<f32>()
                .map(|value| Value::Float(f64::from(value)))
                .map_err(|_| Error::invalid("invalid floating-point value")),
            Self::F64 => token
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|_| Error::invalid("invalid floating-point value")),
        }
    }

    pub(super) fn read(self, cursor: &mut BinaryCursor<'_>, little: bool) -> Result<Value> {
        let bytes = cursor.take(self.size())?;
        macro_rules! value {
            ($ty:ty, $variant:ident, $convert:expr) => {{
                let array = bytes
                    .try_into()
                    .map_err(|_| Error::invalid("invalid scalar width"))?;
                let value = if little {
                    <$ty>::from_le_bytes(array)
                } else {
                    <$ty>::from_be_bytes(array)
                };
                Ok(Value::$variant($convert(value)))
            }};
        }
        match self {
            Self::I8 => Ok(Value::Signed(i64::from(bytes[0] as i8))),
            Self::U8 => Ok(Value::Unsigned(u64::from(bytes[0]))),
            Self::I16 => value!(i16, Signed, i64::from),
            Self::U16 => value!(u16, Unsigned, u64::from),
            Self::I32 => value!(i32, Signed, i64::from),
            Self::U32 => value!(u32, Unsigned, u64::from),
            Self::I64 => value!(i64, Signed, i64::from),
            Self::U64 => value!(u64, Unsigned, u64::from),
            Self::F32 => value!(f32, Float, f64::from),
            Self::F64 => value!(f64, Float, f64::from),
        }
    }
}

pub(super) struct BinaryCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> BinaryCursor<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    pub(super) fn remaining(&self) -> usize {
        self.bytes.len() - self.offset
    }

    pub(super) fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let end = self
            .offset
            .checked_add(count)
            .ok_or_else(|| Error::invalid("binary offset overflow"))?;
        let bytes = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(|| Error::invalid("truncated binary data"))?;
        self.offset = end;
        Ok(bytes)
    }
}
