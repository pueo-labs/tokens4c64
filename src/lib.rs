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
