//! Tokens, fixed-point numbers and strings.

use std::fmt;
use std::str::FromStr;

use crate::wire::{Reader, Wire, WireResult, Writer};

/// Characters of a token; index 0 terminates the name.
const TOKEN_CHARS: &[u8; 38] = b"\x000123456789abcdefghijklmnopqrstuvwxyz_";
const TOKEN_MAX_LEN: usize = 12;

/// An up to 12 character name packed into a `u64` in base 38, first character in
/// the lowest digit. The raw value is kept so any bit pattern round-trips.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Token(pub u64);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum TokenError {
    #[error("token {0:?} is longer than 12 characters")]
    TooLong(String),
    #[error("token {0:?} has a character outside 0-9, a-z and _")]
    BadCharacter(String),
}

impl FromStr for Token {
    type Err = TokenError;

    fn from_str(s: &str) -> Result<Self, TokenError> {
        if s.len() > TOKEN_MAX_LEN {
            return Err(TokenError::TooLong(s.to_string()));
        }
        let mut value = 0u64;
        for &byte in s.as_bytes().iter().rev() {
            let digit = TOKEN_CHARS
                .iter()
                .position(|&c| c == byte)
                .filter(|&d| d != 0)
                .ok_or_else(|| TokenError::BadCharacter(s.to_string()))?;
            value = value * 38 + digit as u64;
        }
        Ok(Self(value))
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut value = self.0;
        while value != 0 {
            let digit = (value % 38) as usize;
            value /= 38;
            if digit == 0 {
                break;
            }
            write!(f, "{}", char::from(TOKEN_CHARS[digit]))?;
        }
        Ok(())
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Token({:?})", self.to_string())
    }
}

impl Wire for Token {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        Ok(Self(r.read()?))
    }
    fn write(&self, w: &mut Writer) {
        w.put(&crate::wire::map_token(self.0));
    }
}

/// A fixed-point number stored as an integer `raw = value * FACTOR`. The raw
/// integer is what is kept, so reading and writing never rounds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Fixed<T, const FACTOR: u32>(pub T);

impl<T, const FACTOR: u32> Fixed<T, FACTOR>
where
    T: Copy + Into<f64> + TryFrom<i64>,
{
    pub fn to_f64(self) -> f64 {
        self.0.into() / f64::from(FACTOR)
    }

    /// Nearest representable value, or `None` if out of range or not finite.
    pub fn from_f64(value: f64) -> Option<Self> {
        let scaled = (value * f64::from(FACTOR)).round();
        if !scaled.is_finite() {
            return None;
        }
        T::try_from(scaled as i64).ok().map(Self)
    }
}

impl<T: Wire, const FACTOR: u32> Wire for Fixed<T, FACTOR> {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        Ok(Self(r.read()?))
    }
    fn write(&self, w: &mut Writer) {
        w.put(&self.0);
    }
}

/// Node coordinate: 1/256 m.
pub type Coord = Fixed<i32, 256>;
pub type U16Tenths = Fixed<u16, 10>;
pub type U8Tenths = Fixed<u8, 10>;
pub type S16Hundredths = Fixed<i16, 100>;
pub type S32Hundredths = Fixed<i32, 100>;
pub type S8Of127 = Fixed<i8, 127>;

/// A `u64` byte length followed by the bytes. Kept as bytes so that content
/// which is not valid UTF-8 round-trips.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ScsString(pub Vec<u8>);

impl ScsString {
    pub fn to_string_lossy(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.0)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<&str> for ScsString {
    fn from(s: &str) -> Self {
        Self(s.as_bytes().to_vec())
    }
}

impl fmt::Debug for ScsString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.to_string_lossy())
    }
}

impl Wire for ScsString {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let len: u64 = r.read()?;
        let len = r.count(len)?;
        Ok(Self(r.bytes(len)?.to_vec()))
    }
    fn write(&self, w: &mut Writer) {
        w.put(&(self.0.len() as u64));
        w.bytes(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip<T: Wire + PartialEq + fmt::Debug>(value: T) -> Vec<u8> {
        let mut w = Writer::new(907);
        w.put(&value);
        let bytes = w.into_bytes();
        let mut r = Reader::new(&bytes);
        assert_eq!(r.read::<T>().unwrap(), value);
        r.expect_end().unwrap();
        bytes
    }

    #[test]
    fn token_encodes_known_values() {
        // "euro2" is the game id in every map header.
        let token: Token = "euro2".parse().unwrap();
        assert_eq!(token.0, 0x0075_0461);
        assert_eq!(token.to_string(), "euro2");
        assert_eq!("".parse::<Token>().unwrap(), Token(0));
        assert_eq!("0".parse::<Token>().unwrap(), Token(1));
        assert_eq!("a".parse::<Token>().unwrap(), Token(11));
        assert_eq!("_".parse::<Token>().unwrap(), Token(37));
    }

    #[test]
    fn token_decodes_what_it_encodes() {
        for name in ["usa", "road_look_1", "zzzzzzzzzzzz", "____________", "a0_9z"] {
            assert_eq!(name.parse::<Token>().unwrap().to_string(), name);
        }
    }

    #[test]
    fn token_rejects_bad_input() {
        assert!(matches!(
            "abcdefghijklm".parse::<Token>(),
            Err(TokenError::TooLong(_))
        ));
        assert!(matches!(
            "Upper".parse::<Token>(),
            Err(TokenError::BadCharacter(_))
        ));
    }

    #[test]
    fn fixed_point_converts_and_keeps_raw_bytes() {
        let coord = Coord::from_f64(-75.25).unwrap();
        assert_eq!(coord.0, -19264);
        assert_eq!(coord.to_f64(), -75.25);
        assert_eq!(round_trip(coord), (-19264i32).to_le_bytes());
        assert_eq!(U16Tenths::from_f64(6500.0).unwrap().0, 65000);
        assert_eq!(U16Tenths::from_f64(-1.0), None);
        assert_eq!(S16Hundredths::from_f64(-3.27).unwrap().0, -327);
        assert_eq!(S8Of127::from_f64(1.0).unwrap().0, 127);
        assert_eq!(Coord::from_f64(f64::NAN), None);
    }

    #[test]
    fn string_has_u64_length_prefix() {
        let bytes = round_trip(ScsString::from("sign_templ.it_51"));
        assert_eq!(&bytes[..8], 16u64.to_le_bytes().as_slice());
        assert_eq!(&bytes[8..], b"sign_templ.it_51");
        assert_eq!(round_trip(ScsString::default()), [0; 8]);
    }

    #[test]
    fn string_longer_than_file_is_an_error() {
        let bytes = u64::MAX.to_le_bytes();
        assert!(Reader::new(&bytes).read::<ScsString>().is_err());
    }

    #[test]
    fn float_nan_payload_survives() {
        let bytes = 0x7fc0_1234u32.to_le_bytes();
        let value: f32 = Reader::new(&bytes).read().unwrap();
        let mut w = Writer::new(907);
        w.put(&value);
        assert_eq!(w.into_bytes(), bytes);
    }
}
