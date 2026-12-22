//! Token estimate. Deliberately a pure function of the byte count: no tokenizer download,
//! no model dependency, and additive, so the budget can be guaranteed. Three bytes per
//! token is on the high side for source code, which makes the estimate conservative.

pub const BYTES_PER_TOKEN: usize = 3;

pub fn estimate(bytes: usize) -> u32 {
    bytes.div_ceil(BYTES_PER_TOKEN) as u32
}
