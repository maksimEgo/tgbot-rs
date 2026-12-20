//! Optional in-place decoding. Keep one decoder per worker and reuse its scratch memory.
use crate::types::Update;

/// A decoder for full owned updates. Parsing modifies the input, including escaped strings.
pub struct SimdDecoder {
    scratch: simd_json::Buffers,
}

impl SimdDecoder {
    /// The hint is an estimated input size, not a limit. Bound untrusted bodies before decoding.
    pub fn new(size_hint: usize) -> Self {
        Self {
            scratch: simd_json::Buffers::new(size_hint),
        }
    }

    /// Returns an owned Update. The mutable buffer may be reused immediately afterwards.
    pub fn decode(&mut self, json: &mut [u8]) -> simd_json::Result<Update> {
        simd_json::serde::from_slice_with_buffers(json, &mut self.scratch)
    }
}
