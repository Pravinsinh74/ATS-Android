//! The Vorbis setup headers FSB5 samples name by CRC32.
//!
//! See `data/vorbis_setup/README.md`: the headers come from the open
//! libvorbis encoder (BSD-3-Clause), made by `tools/vorbis-setup`, and each is
//! checked by its CRC32.

/// (CRC32, setup header packet).
static HEADERS: [(u32, &[u8]); 8] = [
    (0x3552_95ca, include_bytes!("../data/vorbis_setup/355295ca.setup")),
    (0x56e8_ad09, include_bytes!("../data/vorbis_setup/56e8ad09.setup")),
    (0x571c_7954, include_bytes!("../data/vorbis_setup/571c7954.setup")),
    (0x69ef_6302, include_bytes!("../data/vorbis_setup/69ef6302.setup")),
    (0x6d39_bf3e, include_bytes!("../data/vorbis_setup/6d39bf3e.setup")),
    (0xb62a_d8df, include_bytes!("../data/vorbis_setup/b62ad8df.setup")),
    (0xbe82_e3b1, include_bytes!("../data/vorbis_setup/be82e3b1.setup")),
    (0xc4c3_0a29, include_bytes!("../data/vorbis_setup/c4c30a29.setup")),
];

/// The setup header with this CRC32, when we have it.
pub fn lookup(crc: u32) -> Option<&'static [u8]> {
    HEADERS.iter().find(|h| h.0 == crc).map(|h| h.1)
}

/// CRC-32 (the zlib and PNG one: polynomial 0xEDB88320, reflected).
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_header_is_the_one_its_name_says() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        for (crc, bytes) in HEADERS {
            assert_eq!(crc32(bytes), crc, "{crc:08x}");
            assert!(bytes.starts_with(b"\x05vorbis"));
            assert_eq!(lookup(crc), Some(bytes));
        }
        assert_eq!(lookup(0), None);
    }
}
