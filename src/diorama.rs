//! Host-only PAL C64 CRT diorama around an unchanged 384x272 bordered frame (#4).
//!
//! Pure Rust standard library. Native 6510 PRGs, active display assets, and
//! gameplay stay untouched. Nothing here claims VICE timing, NTSC support, or
//! physical C64 hardware verification; all outputs are labeled "host showcase".

use std::collections::BTreeMap;
use std::fmt::Write;

/// Standard PAL VIC-II active 40x25 character display (320x200).
pub const PAL_ACTIVE_WIDTH: usize = 320;
pub const PAL_ACTIVE_HEIGHT: usize = 200;
/// Full uncropped PAL visible border around the 320x200 active area.
pub const PAL_BORDER_X: usize = 32;
pub const PAL_BORDER_Y: usize = 36;
/// Full PAL visible frame preserving all intentional border / raster content.
pub const PAL_WIDTH: usize = PAL_ACTIVE_WIDTH + 2 * PAL_BORDER_X; // 384
pub const PAL_HEIGHT: usize = PAL_ACTIVE_HEIGHT + 2 * PAL_BORDER_Y; // 272

/// Host CRT monitor surround canvas (512x368) with fixed screen aperture at (64, 48).
pub const DIORAMA_WIDTH: usize = 512;
pub const DIORAMA_HEIGHT: usize = 368;
pub const SCREEN_ORIGIN_X: usize = 64;
pub const SCREEN_ORIGIN_Y: usize = 48;

/// Standard 16-color PAL C64 RGB palette (Pepto/Colodore inspired).
pub const PEPTO_PAL_RGB: [[u8; 3]; 16] = [
    [0x00, 0x00, 0x00], // 0 black
    [0xff, 0xff, 0xff], // 1 white
    [0x81, 0x33, 0x38], // 2 red
    [0x75, 0xce, 0xc8], // 3 cyan
    [0x8e, 0x3c, 0x97], // 4 purple
    [0x56, 0xac, 0x4d], // 5 green
    [0x2e, 0x2c, 0x9b], // 6 blue
    [0xed, 0xf1, 0x71], // 7 yellow
    [0x8e, 0x50, 0x29], // 8 orange
    [0x55, 0x38, 0x00], // 9 brown
    [0xc4, 0x6c, 0x71], // 10 light red
    [0x4a, 0x4a, 0x4a], // 11 dark grey
    [0x7b, 0x7b, 0x7b], // 12 grey
    [0xa9, 0xff, 0x9f], // 13 light green
    [0x70, 0x6d, 0xeb], // 14 light blue
    [0xb2, 0xb2, 0xb2], // 15 light grey
];

/// Canonical PAL C64 screen snapshot captured from CPU replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PalFrame {
    /// Per-scanline `$D020` border color index (`0..=15`) across all 272 PAL lines.
    pub border_per_line: [u8; PAL_HEIGHT],
    /// `$D021` background color index (`0..=15`).
    pub bg_color: u8,
    /// `$0400..$07E7` 40x25 VIC screen codes.
    pub screen_ram: [u8; 1000],
    /// `$D800..$DBE7` 40x25 VIC color RAM nibbles.
    pub color_ram: [u8; 1000],
}

impl PalFrame {
    pub fn with_uniform_border(
        border: u8,
        bg_color: u8,
        screen_ram: [u8; 1000],
        color_ram: [u8; 1000],
    ) -> Self {
        Self {
            border_per_line: [border & 0x0f; PAL_HEIGHT],
            bg_color: bg_color & 0x0f,
            screen_ram,
            color_ram,
        }
    }

    /// Render the full uncropped `384 x 272` PAL RGB frame using an original
    /// host 8x8 uppercase bitmap font (no proprietary Commodore Chargen ROM).
    pub fn render_rgb(&self) -> Vec<[u8; 3]> {
        let mut pixels = vec![[0u8; 3]; PAL_WIDTH * PAL_HEIGHT];
        let bg = PEPTO_PAL_RGB[usize::from(self.bg_color & 0x0f)];

        for (y, line_border) in self.border_per_line.iter().enumerate() {
            let border_rgb = PEPTO_PAL_RGB[usize::from(line_border & 0x0f)];
            let row_start = y * PAL_WIDTH;
            for x in 0..PAL_WIDTH {
                pixels[row_start + x] = border_rgb;
            }
        }

        for cell_row in 0..25usize {
            for cell_col in 0..40usize {
                let cell_idx = cell_row * 40 + cell_col;
                let code = self.screen_ram[cell_idx] & 0x3f;
                let fg = PEPTO_PAL_RGB[usize::from(self.color_ram[cell_idx] & 0x0f)];
                let glyph = original_glyph_8x8(code);
                let py0 = PAL_BORDER_Y + cell_row * 8;
                let px0 = PAL_BORDER_X + cell_col * 8;
                for (gy, &bits) in glyph.iter().enumerate() {
                    let dst_row = (py0 + gy) * PAL_WIDTH + px0;
                    for gx in 0..8usize {
                        let on = ((bits >> (7 - gx)) & 1) != 0;
                        pixels[dst_row + gx] = if on { fg } else { bg };
                    }
                }
            }
        }

        pixels
    }
}

/// Bounded host showcase camera view (`-1..=+1`), driven by fixed views or
/// discrete keyboard steps (never webcam tracking or external frameworks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DioramaView {
    Native,
    Left,
    Fixed,
    Right,
}

impl DioramaView {
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Native => "native.svg",
            Self::Left => "left.svg",
            Self::Fixed => "fixed.svg",
            Self::Right => "right.svg",
        }
    }

    pub fn parallax_offset(self) -> Option<i32> {
        match self {
            Self::Native => None,
            Self::Left => Some(-1),
            Self::Fixed => Some(0),
            Self::Right => Some(1),
        }
    }
}

/// Bounded keyboard controller for stepping left/center/right without drift.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DioramaCamera {
    offset: i32,
}

impl DioramaCamera {
    pub fn step_left(&mut self) {
        self.offset = (self.offset - 1).clamp(-1, 1);
    }

    pub fn step_right(&mut self) {
        self.offset = (self.offset + 1).clamp(-1, 1);
    }

    pub fn center(&mut self) {
        self.offset = 0;
    }

    pub fn view(self) -> DioramaView {
        match self.offset {
            -1 => DioramaView::Left,
            1 => DioramaView::Right,
            _ => DioramaView::Fixed,
        }
    }
}

fn pack_rgb(px: [u8; 3]) -> u32 {
    (u32::from(px[0]) << 16) | (u32::from(px[1]) << 8) | u32::from(px[2])
}

/// Encode each PAL scanline as integer crisp-edge pixel runs.
/// All four views share this literal block, painted last outside every surround layer.
pub fn encode_screen_block(pixels: &[[u8; 3]]) -> String {
    assert_eq!(pixels.len(), PAL_WIDTH * PAL_HEIGHT);
    let mut paths = BTreeMap::<u32, String>::new();
    for (y, row) in pixels.as_chunks::<PAL_WIDTH>().0.iter().enumerate() {
        let mut x = 0usize;
        let mut i = 0usize;
        while i < row.len() {
            let color = row[i];
            let mut j = i + 1;
            while j < row.len() && row[j] == color {
                j += 1;
            }
            let n = j - i;
            write!(
                paths.entry(pack_rgb(color)).or_default(),
                "M{x} {y}h{n}v1H{x}Z"
            )
            .unwrap();
            x += n;
            i = j;
        }
    }
    let mut text = String::from("<g shape-rendering=\"crispEdges\">\n");
    for (color, path) in paths {
        writeln!(text, "<path fill=\"#{color:06x}\" d=\"{path}\"/>").unwrap();
    }
    text.push_str("</g>");
    text
}

fn crt_surround(view: i32) -> String {
    let rear = 6 * view;
    let chassis = -3 * view;
    let glass_shine = 10 * view;
    // Every surround and glass highlight stays outside the fixed 384x272 PAL
    // aperture at (64, 48)..(448, 320), and the screen group is painted LAST.
    format!(
        r##"<defs>
<linearGradient id="wall" x2="0" y2="1"><stop stop-color="#171923"/><stop offset="1" stop-color="#262936"/></linearGradient>
<linearGradient id="desk" x2="0" y2="1"><stop stop-color="#3a2d24"/><stop offset="1" stop-color="#251c16"/></linearGradient>
<linearGradient id="bezel" x2="0" y2="1"><stop stop-color="#c9c2b2"/><stop offset=".15" stop-color="#b5ae9d"/><stop offset="1" stop-color="#8b8475"/></linearGradient>
<linearGradient id="well" x2="0" y2="1"><stop stop-color="#33363f"/><stop offset="1" stop-color="#1d1f26"/></linearGradient>
</defs>
<rect width="512" height="368" fill="url(#wall)"/>
<rect y="334" width="512" height="34" fill="url(#desk)"/>
<g transform="translate({rear} 0)" fill="none" stroke="#75cec8" stroke-opacity=".18">
<path d="M-16 42H528M-16 322H528"/>
<path d="M26 24v296M486 24v296" stroke-width="1.5"/>
</g>
<g transform="translate({chassis} 0)">
<rect x="24" y="18" width="464" height="332" rx="14" fill="#101218"/>
<rect x="24" y="12" width="464" height="330" rx="14" fill="url(#bezel)" stroke="#ded8c9" stroke-width="1.5"/>
<rect x="40" y="26" width="432" height="304" rx="10" fill="url(#well)" stroke="#23252c" stroke-width="2"/>
<rect x="58" y="42" width="396" height="284" rx="4" fill="#121419" stroke="#090a0d" stroke-width="2"/>
<rect x="44" y="332" width="44" height="6" rx="2" fill="#4c473e"/>
<circle cx="452" cy="335" r="3.5" fill="#2d1212"/>
<circle cx="452" cy="335" r="2.0" fill="#e0463a"/>
<rect x="196" y="333" width="120" height="4" rx="1.5" fill="#706a5d"/>
</g>
<g transform="translate({glass_shine} 0)" opacity=".24" fill="#e8eef7">
<path d="M72 30h48l-8 8H64ZM392 324h44l-6 5h-44Z"/>
</g>
"##
    )
}

/// Render either the unadorned canonical PAL capture (`Native`) or one of the
/// three framed CRT diorama views (`Left`, `Fixed`, `Right`).
pub fn render_svg(pixels: &[[u8; 3]], view: DioramaView, prg_sha256: &str) -> String {
    let screen = encode_screen_block(pixels);
    let (w, h, x, y, title, frame) = match view.parallax_offset() {
        Some(dir) => {
            let tag = match dir {
                -1 => "left",
                1 => "right",
                _ => "fixed",
            };
            (
                DIORAMA_WIDTH,
                DIORAMA_HEIGHT,
                SCREEN_ORIGIN_X,
                SCREEN_ORIGIN_Y,
                format!("Late Line 64, PAL CRT diorama ({tag}, host showcase)"),
                crt_surround(dir),
            )
        }
        None => (
            PAL_WIDTH,
            PAL_HEIGHT,
            0,
            0,
            "Late Line 64, PAL host CPU replay (host showcase)".to_string(),
            String::new(),
        ),
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {w} {h}" data-profile="pal-vic2-uncropped" data-tier="host-showcase" data-prg-sha256="{prg_sha256}">
<title>{title}</title>
{frame}<g transform="translate({x} {y})">
{screen}
</g>
</svg>
"#,
        w * 2,
        h * 2
    )
}

/// Independently decode every crisp-edge run from an SVG and verify:
/// - exact `data-prg-sha256` binding and `"host showcase"` labeling,
/// - exact screen aperture lock (`(0, 0)` native or `(64, 48)` diorama),
/// - screen block painted LAST (no surround/glass layer can draw on top),
/// - every single one of the `384 * 272` pixels (active + all 4 PAL borders)
///   covered exactly once with zero gaps, zero overlaps, and exact RGB parity.
pub fn verify_svg_readback(
    svg: &str,
    expected_pixels: &[[u8; 3]],
    view: DioramaView,
    expected_prg_sha256: &str,
) -> Result<(), String> {
    if expected_pixels.len() != PAL_WIDTH * PAL_HEIGHT {
        return Err("expected pixel buffer is not 384x272".into());
    }
    let sha_attr = format!("data-prg-sha256=\"{expected_prg_sha256}\"");
    if !svg.contains(&sha_attr) {
        return Err(format!(
            "SVG missing expected PRG digest binding {sha_attr}"
        ));
    }
    if !svg.contains("data-tier=\"host-showcase\"") || !svg.contains("host showcase)</title>") {
        return Err("SVG missing explicit host showcase labeling".into());
    }
    let (ox, oy) = match view.parallax_offset() {
        Some(_) => (SCREEN_ORIGIN_X, SCREEN_ORIGIN_Y),
        None => (0, 0),
    };
    let marker = format!("<g transform=\"translate({ox} {oy})\">\n");
    let parts: Vec<&str> = svg.split(&marker).collect();
    if parts.len() != 2 {
        return Err(format!(
            "expected exactly one screen aperture at ({ox}, {oy}), found {}",
            parts.len().saturating_sub(1)
        ));
    }
    let tail = parts[1];
    let screen = tail
        .strip_suffix("\n</g>\n</svg>\n")
        .ok_or("screen payload is not painted last before </svg> (occluded by trailing layer)")?;
    if !screen.starts_with("<g shape-rendering=\"crispEdges\">\n") || !screen.ends_with("</g>") {
        return Err("malformed crispEdges screen block".into());
    }

    let decoded = decode_screen_block(screen)?;
    if decoded != expected_pixels {
        for (idx, (got, want)) in decoded.iter().zip(expected_pixels.iter()).enumerate() {
            if got != want {
                let x = idx % PAL_WIDTH;
                let y = idx / PAL_WIDTH;
                return Err(format!(
                    "SVG pixel mismatch at ({x},{y}): got {got:02x?} want {want:02x?}"
                ));
            }
        }
    }
    Ok(())
}

fn decode_screen_block(screen: &str) -> Result<Vec<[u8; 3]>, String> {
    let mut pixels: Vec<Option<[u8; 3]>> = vec![None; PAL_WIDTH * PAL_HEIGHT];
    for path in screen.lines().filter(|s| s.starts_with("<path ")) {
        let (fill, data) = path
            .strip_prefix("<path fill=\"#")
            .and_then(|s| s.split_once("\" d=\""))
            .ok_or("malformed path element in screen block")?;
        let color = u32::from_str_radix(fill, 16).map_err(|e| e.to_string())?;
        let rgb = [
            ((color >> 16) & 0xff) as u8,
            ((color >> 8) & 0xff) as u8,
            (color & 0xff) as u8,
        ];
        let body = data
            .strip_suffix("\"/>")
            .ok_or("path missing closing attribute")?;
        for rect in body.split_terminator('Z') {
            let (x_str, rest) = rect
                .strip_prefix('M')
                .and_then(|s| s.split_once(' '))
                .ok_or("malformed M command")?;
            let (y_str, rest) = rest.split_once('h').ok_or("malformed h command")?;
            let (n_str, back) = rest.split_once("v1H").ok_or("malformed v1H command")?;
            let x: usize = x_str.parse().map_err(|_| "bad x")?;
            let y: usize = y_str.parse().map_err(|_| "bad y")?;
            let n: usize = n_str.parse().map_err(|_| "bad width")?;
            let back_x: usize = back.parse().map_err(|_| "bad return H")?;
            if back_x != x || y >= PAL_HEIGHT || x + n > PAL_WIDTH || n == 0 {
                return Err(format!("out-of-bounds run M{x} {y}h{n}v1H{back_x}Z"));
            }
            for col in x..x + n {
                let slot = &mut pixels[y * PAL_WIDTH + col];
                if slot.replace(rgb).is_some() {
                    return Err(format!("overlapping pixel run at ({col},{y})"));
                }
            }
        }
    }
    let mut out = Vec::with_capacity(PAL_WIDTH * PAL_HEIGHT);
    for (idx, px) in pixels.into_iter().enumerate() {
        match px {
            Some(rgb) => out.push(rgb),
            None => {
                return Err(format!(
                    "uncovered pixel gap at ({},{})",
                    idx % PAL_WIDTH,
                    idx / PAL_WIDTH
                ));
            }
        }
    }
    Ok(out)
}

/// Pure-Rust stdlib SHA-256 (FIPS 180-4) for binding showcase captures to exact PRG bytes.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for block in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (dst, add) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *dst = dst.wrapping_add(add);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        write!(out, "{word:08x}").unwrap();
    }
    out
}

/// 100% original 8x8 uppercase host bitmap font for VIC-II screen codes `0..=63`
/// (zero bytes from proprietary Commodore Character ROM).
fn original_glyph_8x8(code: u8) -> [u8; 8] {
    match code & 0x3f {
        0 => [0x3c, 0x66, 0x6e, 0x6e, 0x60, 0x62, 0x3c, 0x00], // @
        1 => [0x18, 0x3c, 0x66, 0x7e, 0x66, 0x66, 0x66, 0x00], // A
        2 => [0x7c, 0x66, 0x66, 0x7c, 0x66, 0x66, 0x7c, 0x00], // B
        3 => [0x3c, 0x66, 0x60, 0x60, 0x60, 0x66, 0x3c, 0x00], // C
        4 => [0x78, 0x6c, 0x66, 0x66, 0x66, 0x6c, 0x78, 0x00], // D
        5 => [0x7e, 0x60, 0x60, 0x78, 0x60, 0x60, 0x7e, 0x00], // E
        6 => [0x7e, 0x60, 0x60, 0x78, 0x60, 0x60, 0x60, 0x00], // F
        7 => [0x3c, 0x66, 0x60, 0x6e, 0x66, 0x66, 0x3e, 0x00], // G
        8 => [0x66, 0x66, 0x66, 0x7e, 0x66, 0x66, 0x66, 0x00], // H
        9 => [0x3c, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3c, 0x00], // I
        10 => [0x1e, 0x0c, 0x0c, 0x0c, 0x6c, 0x6c, 0x38, 0x00], // J
        11 => [0x66, 0x6c, 0x78, 0x70, 0x78, 0x6c, 0x66, 0x00], // K
        12 => [0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x7e, 0x00], // L
        13 => [0x63, 0x77, 0x7f, 0x6b, 0x63, 0x63, 0x63, 0x00], // M
        14 => [0x66, 0x76, 0x7e, 0x7e, 0x6e, 0x66, 0x66, 0x00], // N
        15 => [0x3c, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3c, 0x00], // O
        16 => [0x7c, 0x66, 0x66, 0x7c, 0x60, 0x60, 0x60, 0x00], // P
        17 => [0x3c, 0x66, 0x66, 0x66, 0x6a, 0x6c, 0x36, 0x00], // Q
        18 => [0x7c, 0x66, 0x66, 0x7c, 0x6c, 0x66, 0x66, 0x00], // R
        19 => [0x3c, 0x66, 0x60, 0x3c, 0x06, 0x66, 0x3c, 0x00], // S
        20 => [0x7e, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00], // T
        21 => [0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3c, 0x00], // U
        22 => [0x66, 0x66, 0x66, 0x66, 0x66, 0x3c, 0x18, 0x00], // V
        23 => [0x63, 0x63, 0x63, 0x6b, 0x7f, 0x77, 0x63, 0x00], // W
        24 => [0x66, 0x66, 0x3c, 0x18, 0x3c, 0x66, 0x66, 0x00], // X
        25 => [0x66, 0x66, 0x66, 0x3c, 0x18, 0x18, 0x18, 0x00], // Y
        26 => [0x7e, 0x06, 0x0c, 0x18, 0x30, 0x60, 0x7e, 0x00], // Z
        32 => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // space
        33 => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00], // !
        45 => [0x00, 0x00, 0x00, 0x7e, 0x00, 0x00, 0x00, 0x00], // -
        46 => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00], // .
        47 => [0x06, 0x0c, 0x18, 0x30, 0x60, 0xc0, 0x00, 0x00], // /
        48 => [0x3c, 0x66, 0x6e, 0x76, 0x66, 0x66, 0x3c, 0x00], // 0
        49 => [0x18, 0x38, 0x18, 0x18, 0x18, 0x18, 0x7e, 0x00], // 1
        50 => [0x3c, 0x66, 0x06, 0x1c, 0x30, 0x60, 0x7e, 0x00], // 2
        51 => [0x3c, 0x66, 0x06, 0x1c, 0x06, 0x66, 0x3c, 0x00], // 3
        52 => [0x0c, 0x1c, 0x3c, 0x6c, 0x7e, 0x0c, 0x0c, 0x00], // 4
        53 => [0x7e, 0x60, 0x7c, 0x06, 0x06, 0x66, 0x3c, 0x00], // 5
        54 => [0x3c, 0x60, 0x7c, 0x66, 0x66, 0x66, 0x3c, 0x00], // 6
        55 => [0x7e, 0x06, 0x0c, 0x18, 0x30, 0x30, 0x30, 0x00], // 7
        56 => [0x3c, 0x66, 0x66, 0x3c, 0x66, 0x66, 0x3c, 0x00], // 8
        57 => [0x3c, 0x66, 0x66, 0x3e, 0x06, 0x0c, 0x38, 0x00], // 9
        58 => [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00, 0x00], // :
        61 => [0x00, 0x00, 0x7e, 0x00, 0x7e, 0x00, 0x00, 0x00], // =
        63 => [0x3c, 0x66, 0x06, 0x1c, 0x18, 0x00, 0x18, 0x00], // ?
        _ => [0x00, 0x3c, 0x24, 0x24, 0x24, 0x3c, 0x00, 0x00], // fallback box
    }
}
