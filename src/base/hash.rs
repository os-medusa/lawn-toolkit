// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Incremental file/cache checksums. Digest algorithms use RustCrypto.
use sha1::Digest;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    Sha1,
    Sha256,
}
enum State {
    Sha1(sha1::Sha1),
    Sha256(sha2::Sha256),
}
pub struct CryptographicHash(State);
impl CryptographicHash {
    pub fn new(algorithm: Algorithm) -> Self {
        Self(match algorithm {
            Algorithm::Sha1 => State::Sha1(Default::default()),
            Algorithm::Sha256 => State::Sha256(Default::default()),
        })
    }
    pub fn reset(&mut self) {
        match &mut self.0 {
            State::Sha1(h) => Digest::reset(h),
            State::Sha256(h) => Digest::reset(h),
        }
    }
    pub fn add_data(&mut self, bytes: impl AsRef<[u8]>) {
        let bytes = bytes.as_ref();
        match &mut self.0 {
            State::Sha1(h) => h.update(bytes),
            State::Sha256(h) => h.update(bytes),
        }
    }
    /// Finalization consumes this stream: data cannot follow the digest.
    pub fn result(self) -> Vec<u8> {
        match self.0 {
            State::Sha1(h) => h.finalize().to_vec(),
            State::Sha256(h) => h.finalize().to_vec(),
        }
    }
    pub fn hash(bytes: impl AsRef<[u8]>, algorithm: Algorithm) -> Vec<u8> {
        let mut h = Self::new(algorithm);
        h.add_data(bytes);
        h.result()
    }
    pub fn hash_hex(bytes: impl AsRef<[u8]>, algorithm: Algorithm) -> String {
        super::strings::to_hex(&Self::hash(bytes, algorithm))
    }
}
