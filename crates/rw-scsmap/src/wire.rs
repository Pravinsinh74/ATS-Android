//! Little-endian reader and writer plus the [`Wire`] trait that every map
//! structure implements. Both directions of a struct are generated from one
//! field list (see [`wire_struct!`]) so they cannot drift apart.

/// Parse failure at a byte offset of the file being read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("at offset {offset}: {message}")]
pub struct WireError {
    pub offset: usize,
    pub message: String,
}

pub type WireResult<T> = Result<T, WireError>;

pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    /// Map format version from the file header; selects versioned layouts.
    pub version: u32,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            version: 0,
        }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    pub fn error(&self, message: impl Into<String>) -> WireError {
        WireError {
            offset: self.pos,
            message: message.into(),
        }
    }

    pub fn bytes(&mut self, len: usize) -> WireResult<&'a [u8]> {
        if len > self.remaining() {
            return Err(self.error(format!(
                "need {len} bytes but only {} remain",
                self.remaining()
            )));
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }

    pub fn array<const N: usize>(&mut self) -> WireResult<[u8; N]> {
        let slice = self.bytes(N)?;
        Ok(slice.try_into().expect("length checked"))
    }

    pub fn read<T: Wire>(&mut self) -> WireResult<T> {
        T::read(self)
    }

    /// Element count of a list. Every element takes at least one byte, which
    /// bounds allocations when the parser has lost alignment.
    pub fn count(&mut self, count: u64) -> WireResult<usize> {
        if count > self.remaining() as u64 {
            return Err(self.error(format!(
                "implausible element count {count} with {} bytes left (v={})",
                self.remaining(),
                self.version
            )));
        }
        Ok(count as usize)
    }

    pub fn list<T: Wire>(&mut self, count: usize) -> WireResult<Vec<T>> {
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push(T::read(self)?);
        }
        Ok(out)
    }

    pub fn expect_end(&self) -> WireResult<()> {
        if self.remaining() != 0 {
            return Err(self.error(format!("{} unread bytes at end of file", self.remaining())));
        }
        Ok(())
    }

    pub(crate) fn set_pos(&mut self, pos: usize) {
        self.pos = pos.min(self.data.len());
    }

    pub(crate) fn data(&self) -> &'a [u8] {
        self.data
    }

    /// True if `at` looks like the start of a valid map `Item` (`type_id` + `uid` + 10 finite ordered `kdop` floats).
    pub(crate) fn looks_like_item_at(&self, at: usize) -> bool {
        if at + 57 > self.data.len() {
            return false;
        }
        let b = &self.data[at..at + 57];
        let type_id = u32::from_le_bytes(b[0..4].try_into().unwrap());
        if crate::items::type_name(type_id).is_none() {
            return false;
        }
        let uid = u64::from_le_bytes(b[4..12].try_into().unwrap());
        if uid == 0 {
            return false;
        }
        for k in 0..5 {
            let mn = f32::from_le_bytes(b[12 + k * 4..16 + k * 4].try_into().unwrap());
            let mx = f32::from_le_bytes(b[32 + k * 4..36 + k * 4].try_into().unwrap());
            if !mn.is_finite() || !mx.is_finite() || mn.abs() > 1.0e7 || mx.abs() > 1.0e7 || mn > mx + 0.05 {
                return false;
            }
        }
        true
    }

    /// True if `at` looks like the start of the sector node list (last item ended cleanly).
    pub(crate) fn looks_like_nodes_at(&self, at: usize) -> bool {
        if at + 4 > self.data.len() {
            return false;
        }
        let n = u32::from_le_bytes(self.data[at..at + 4].try_into().unwrap()) as usize;
        // Each Node is 56 bytes in v855..907 (8 uid + 12 pos + 16 rot + 8 bwd + 8 fwd + 4 flags).
        n > 0 && at + 4 + n.saturating_mul(56) == self.data.len()
    }

    pub(crate) fn looks_like_boundary_at(&self, at: usize) -> bool {
        self.looks_like_item_at(at) || self.looks_like_nodes_at(at)
    }
}

pub struct Writer {
    out: Vec<u8>,
    pub version: u32,
}

impl Writer {
    pub fn new(version: u32) -> Self {
        Self {
            out: Vec::new(),
            version,
        }
    }

    pub fn bytes(&mut self, data: &[u8]) {
        self.out.extend_from_slice(data);
    }

    pub fn put<T: Wire>(&mut self, value: &T) {
        value.write(self);
    }

    /// A `u32` element count.
    pub fn count(&mut self, len: usize) {
        let len = u32::try_from(len).expect("list longer than u32::MAX");
        self.put(&len);
    }

    pub fn list<T: Wire>(&mut self, items: &[T]) {
        for item in items {
            item.write(self);
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.out
    }
}

pub trait Wire: Sized {
    fn read(r: &mut Reader<'_>) -> WireResult<Self>;
    fn write(&self, w: &mut Writer);
}

macro_rules! wire_number {
    ($($t:ty),*) => {$(
        impl Wire for $t {
            fn read(r: &mut Reader<'_>) -> WireResult<Self> {
                Ok(<$t>::from_le_bytes(r.array()?))
            }
            fn write(&self, w: &mut Writer) {
                w.bytes(&self.to_le_bytes());
            }
        }
    )*};
}
wire_number!(u8, i8, u16, i16, u32, i32, u64, f32);

impl<T: Wire, const N: usize> Wire for [T; N] {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let items = r.list::<T>(N)?;
        Ok(items.try_into().unwrap_or_else(|_| unreachable!()))
    }
    fn write(&self, w: &mut Writer) {
        w.list(self);
    }
}

/// A `u32` count followed by that many elements.
impl<T: Wire> Wire for Vec<T> {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let count = u32::read(r)?;
        let count = r.count(u64::from(count))?;
        r.list(count)
    }
    fn write(&self, w: &mut Writer) {
        w.count(self.len());
        w.list(self);
    }
}

/// A field that only exists from map version `V` on. `None` below that version;
/// writing `None` at or above it writes the default value.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Since<const V: u32, T>(pub Option<T>);

impl<const V: u32, T: Wire + Default> Wire for Since<V, T> {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        if r.version >= V {
            Ok(Self(Some(T::read(r)?)))
        } else {
            Ok(Self(None))
        }
    }
    fn write(&self, w: &mut Writer) {
        if w.version >= V {
            match &self.0 {
                Some(value) => value.write(w),
                None => T::default().write(w),
            }
        }
    }
}

/// Declares a struct whose binary layout is its fields in order.
macro_rules! wire_struct {
    ($(
        $(#[$meta:meta])*
        pub struct $name:ident {
            $($(#[$field_meta:meta])* pub $field:ident : $type:ty,)*
        }
    )*) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone, Default, PartialEq)]
        pub struct $name {
            $($(#[$field_meta])* pub $field: $type,)*
        }

        impl $crate::wire::Wire for $name {
            fn read(r: &mut $crate::wire::Reader<'_>) -> $crate::wire::WireResult<Self> {
                Ok(Self { $($field: r.read()?,)* })
            }
            fn write(&self, w: &mut $crate::wire::Writer) {
                $($crate::wire::set_field(stringify!($field)); w.put(&self.$field);)*
            }
        }
    )*};
}
pub(crate) use wire_struct;

thread_local! {
    /// Name of the struct field being written (set by `wire_struct!` and the
    /// hand-written item layouts); read only by a token map.
    static FIELD: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
    static TOKEN_MAP: std::cell::RefCell<Option<Box<dyn FnMut(&'static str, u64) -> u64>>> =
        const { std::cell::RefCell::new(None) };
}

/// Marks the field written next (for a token map).
#[inline]
pub fn set_field(name: &'static str) {
    FIELD.with(|f| f.set(name));
}

/// Runs `body` with every token written on this thread passed through
/// `map(field, token)` first. Without a map tokens are written unchanged.
pub fn with_token_map<R>(map: impl FnMut(&'static str, u64) -> u64 + 'static, body: impl FnOnce() -> R) -> R {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            TOKEN_MAP.with(|m| *m.borrow_mut() = None);
        }
    }
    TOKEN_MAP.with(|m| *m.borrow_mut() = Some(Box::new(map)));
    let _reset = Reset;
    body()
}

#[inline]
pub(crate) fn map_token(value: u64) -> u64 {
    TOKEN_MAP.with(|m| match m.try_borrow_mut() {
        Ok(mut map) => match map.as_mut() {
            Some(f) => f(FIELD.with(|x| x.get()), value),
            None => value,
        },
        Err(_) => value,
    })
}
