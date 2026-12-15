use crate::models::SurfaceBlockState;

/// Compact run-length encoding for surface sector states: `[count_hi, count_lo, state_byte]`.
pub fn encode_block_states(states: &[SurfaceBlockState]) -> Vec<u8> {
    if states.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(states.len() / 8 + 8);
    let mut current = states[0] as u8;
    let mut count: u16 = 0;

    for &state in states {
        let byte = state as u8;
        if byte == current && count < u16::MAX {
            count += 1;
        } else {
            out.extend_from_slice(&count.to_be_bytes());
            out.push(current);
            current = byte;
            count = 1;
        }
    }

    if count > 0 {
        out.extend_from_slice(&count.to_be_bytes());
        out.push(current);
    }

    out
}

pub fn decode_block_states(encoded: &[u8]) -> Vec<SurfaceBlockState> {
    let mut out = Vec::new();
    for chunk in encoded.chunks_exact(3) {
        let count = u16::from_be_bytes([chunk[0], chunk[1]]) as usize;
        let state = match chunk[2] {
            1 => SurfaceBlockState::Good,
            2 => SurfaceBlockState::Slow,
            3 => SurfaceBlockState::Weak,
            4 => SurfaceBlockState::Bad,
            _ => SurfaceBlockState::Untested,
        };
        out.resize(out.len() + count, state);
    }
    out
}
