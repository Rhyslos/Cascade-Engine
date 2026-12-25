//! Keeping a pack's files from being opened with ordinary tools: their bytes
//! mixed with numbers that follow from a key kept in the pack itself. It
//! slows the curious, and stops nobody determined.

/// The numbers mixed in for the eight bytes numbered `n`.
fn numbers(key: u64, n: u64) -> u64 {
    let mut x = key ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Mixes `bytes`, `at` bytes from the pack's start, with `key`'s numbers: once
/// to lock them, and once more to unlock them.
pub(crate) fn mix(key: u64, at: u64, bytes: &mut [u8]) {
    let lead = ((8 - at % 8) % 8).min(bytes.len() as u64) as usize;
    let (first, rest) = bytes.split_at_mut(lead);
    let first_numbers = numbers(key, at / 8).to_le_bytes();
    for (byte, number) in first.iter_mut().zip(&first_numbers[(at % 8) as usize..]) {
        *byte ^= number;
    }
    let mut n = (at + lead as u64) / 8;
    let mut whole = rest.chunks_exact_mut(8);
    for eight in &mut whole {
        for (byte, number) in eight.iter_mut().zip(numbers(key, n).to_le_bytes()) {
            *byte ^= number;
        }
        n += 1;
    }
    let last = numbers(key, n).to_le_bytes();
    for (byte, number) in whole.into_remainder().iter_mut().zip(last) {
        *byte ^= number;
    }
}
