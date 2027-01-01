use serde::{Deserialize, Serialize};

use crate::encode_binary::EncodeBinary;

#[derive(Default, Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NanoID(pub String);

impl NanoID {
    const NANOID_ALPHABET: [char; 36] = [
        'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r',
        's', 't', 'u', 'v', 'w', 'x', 'y', 'z', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9',
    ];
    const PREFIX_HASH_LEN: usize = 4;
    const NANOID_LENGTH: usize = 8;

    fn assert_valid_len(len: usize) {
        assert!(
            len == Self::NANOID_LENGTH || len == Self::PREFIX_HASH_LEN,
            "NanoID length must be either {} or {}",
            Self::NANOID_LENGTH,
            Self::PREFIX_HASH_LEN
        );
    }

    pub fn new_prefix() -> Self {
        Self::new(Self::PREFIX_HASH_LEN)
    }

    pub fn new_nanoid() -> Self {
        Self::new(Self::NANOID_LENGTH)
    }

    /// A pack hash that is always the same for the same `parts`.
    pub(crate) fn derived_prefix(parts: &[&str]) -> Self {
        Self::derived(parts, Self::PREFIX_HASH_LEN)
    }

    /// A scene or stage id that is always the same for the same `parts`.
    pub(crate) fn derived_nanoid(parts: &[&str]) -> Self {
        Self::derived(parts, Self::NANOID_LENGTH)
    }

    /// FNV-1a with a final mix, written out here because the result must never change between
    /// Rust or dependency versions (std's `DefaultHasher` may).
    fn derived(parts: &[&str], len: usize) -> Self {
        Self::assert_valid_len(len);
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for part in parts {
            // The 0 byte ends a part, so ["ab", "c"] and ["a", "bc"] differ.
            for byte in part.bytes().chain([0]) {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash = (hash ^ (hash >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        hash = (hash ^ (hash >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        hash ^= hash >> 33;

        let base = Self::NANOID_ALPHABET.len() as u64;
        let id = (0..len)
            .map(|_| {
                let c = Self::NANOID_ALPHABET[(hash % base) as usize];
                hash /= base;
                c
            })
            .collect();
        NanoID(id)
    }

    fn new(len: usize) -> Self {
        Self::assert_valid_len(len);
        NanoID(nanoid::nanoid!(len, &Self::NANOID_ALPHABET))
    }
}

impl EncodeBinary for NanoID {
    fn get_byte_size(&self) -> usize {
        Self::assert_valid_len(self.0.len());
        self.0.len()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(self.0.as_bytes());
    }
}
