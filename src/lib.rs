//! Host reference for the authored letter desk.
#[derive(Default)]
pub struct Desk {
    draft: Vec<u8>,
    preview: Vec<u8>,
    on_air: Vec<u8>,
}

impl Desk {
    pub fn key(&mut self, key: u8) {
        match key {
            13 => {
                self.preview.clone_from(&self.draft);
                return;
            }
            0x85 if !self.preview.is_empty() => {
                self.on_air.clone_from(&self.preview);
                self.draft.clear();
            }
            0x86 => self.draft.clear(),
            20 => {
                self.draft.pop();
            }
            32..=90 if self.draft.len() < 32 => self.draft.push(key % 64),
            _ => return,
        }
        self.preview.clear();
    }

    pub fn rows(&self) -> [&[u8]; 3] {
        [&self.draft, &self.preview, &self.on_air]
    }
}

/// Unscaled, signed reference for the standalone 6510 row bench.
pub fn dot(left: &[i8], right: &[i8]) -> Option<i32> {
    if left.len() != right.len() || left.len() > 192 {
        return None;
    }
    Some(
        left.iter()
            .zip(right)
            .map(|(&a, &b)| i32::from(a) * i32::from(b))
            .sum(),
    )
}

pub const TERNARY_MAX_ROWS: usize = 64;
pub const TERNARY_MAX_GROUPS: usize = 48;
pub const TERNARY_LUT_SIZE: usize = 81;

/// Pack four ternary weights in `{-1, 0, +1}` into one base-3 byte (`0..=80`).
/// Trit encoding matches `asm/ternary.s`: `0 -> 0`, `1 -> +1`, `2 -> -1`.
pub fn pack_ternary_group(weights: [i8; 4]) -> Option<u8> {
    let mut code = 0u8;
    let mut place = 1u8;
    for weight in weights {
        let trit = match weight {
            0 => 0,
            1 => 1,
            -1 => 2,
            _ => return None,
        };
        code += trit * place;
        place = place.saturating_mul(3);
    }
    Some(code)
}

/// Unpack one base-3 byte (`0..=80`) into four ternary weights in `{-1, 0, +1}`.
pub fn unpack_ternary_group(mut code: u8) -> Option<[i8; 4]> {
    if usize::from(code) >= TERNARY_LUT_SIZE {
        return None;
    }
    let mut out = [0i8; 4];
    for slot in &mut out {
        *slot = match code % 3 {
            0 => 0,
            1 => 1,
            2 => -1,
            _ => unreachable!(),
        };
        code /= 3;
    }
    Some(out)
}

/// Pack a row-major `rows x (4 * groups)` ternary weight tile into group-major
/// base-3 bytes (`groups * rows`) for the 6510 lookup tile kernel.
pub fn pack_ternary_tile(rows: usize, groups: usize, weights: &[i8]) -> Option<Vec<u8>> {
    if rows > TERNARY_MAX_ROWS || groups > TERNARY_MAX_GROUPS {
        return None;
    }
    let cols = groups * 4;
    if weights.len() != rows * cols {
        return None;
    }
    let mut packed = Vec::with_capacity(groups * rows);
    for group in 0..groups {
        let col = group * 4;
        for row in 0..rows {
            let base = row * cols + col;
            let quad = [
                weights[base],
                weights[base + 1],
                weights[base + 2],
                weights[base + 3],
            ];
            packed.push(pack_ternary_group(quad)?);
        }
    }
    Some(packed)
}

/// Unscaled, signed 16-bit integer reference for the 6510 packed ternary tile.
pub fn ternary_tile(activations: &[i8], packed_weights: &[u8], rows: usize) -> Option<Vec<i16>> {
    if rows > TERNARY_MAX_ROWS || !activations.len().is_multiple_of(4) {
        return None;
    }
    let groups = activations.len() / 4;
    if groups > TERNARY_MAX_GROUPS || packed_weights.len() != groups * rows {
        return None;
    }
    let mut out = vec![0i32; rows];
    for group in 0..groups {
        let act = &activations[group * 4..group * 4 + 4];
        let row_codes = &packed_weights[group * rows..(group + 1) * rows];
        for (acc, &code) in out.iter_mut().zip(row_codes) {
            let weights = unpack_ternary_group(code)?;
            for (&a, w) in act.iter().zip(weights) {
                *acc += i32::from(a) * i32::from(w);
            }
        }
    }
    out.into_iter().map(|v| i16::try_from(v).ok()).collect()
}

pub const FACE_FRAMES: usize = 8;
pub const FACE_TABLE_BYTES: usize = 32;
pub const FACE_FULL_SCREEN_BYTES: usize = 2000;
pub const FACE_CHARSET_BANK_BYTES: usize = 2048;

const LAMP_COLORS: [u8; FACE_FRAMES] = [8, 7, 1, 7, 8, 10, 8, 7];
const DIAL_POS: [usize; FACE_FRAMES] = [0, 1, 2, 3, 4, 3, 2, 1];
const RAIN1_POS: [usize; FACE_FRAMES] = [7, 6, 5, 4, 3, 2, 1, 0];
const RAIN2_POS: [usize; FACE_FRAMES] = [6, 5, 4, 3, 2, 1, 0, 7];

pub type FaceStrip = ([u8; 8], [u8; 8]);

/// Host reference for the compact 8-frame VIC-II radio face (`asm/face.s`).
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadioFace {
    frame: usize,
}

impl RadioFace {
    pub fn step(&mut self) {
        self.frame = (self.frame + 1) & 7;
    }

    pub fn lamp_color(&self) -> u8 {
        LAMP_COLORS[self.frame]
    }

    pub fn dial(&self) -> FaceStrip {
        let mut screen = [45u8; 8];
        let mut color = [11u8; 8];
        let pos = DIAL_POS[self.frame];
        screen[pos] = 42;
        color[pos] = 7;
        (screen, color)
    }

    pub fn rain(&self) -> [FaceStrip; 2] {
        let mut top_s = [32u8; 8];
        let mut top_c = [6u8; 8];
        let mut bot_s = [32u8; 8];
        let mut bot_c = [6u8; 8];
        let p1 = RAIN1_POS[self.frame];
        let p2 = RAIN2_POS[self.frame];
        top_s[p1] = 47;
        top_c[p1] = 14;
        bot_s[p2] = 47;
        bot_c[p2] = 14;
        [(top_s, top_c), (bot_s, bot_c)]
    }
}
