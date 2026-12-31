//! Low Water C64: Chapter 1 readable village RPG, 3-voice PAL SID return theme,
//! bounded native 6510 look-back oracle, and stock 64 KiB C64 RAM budget (#3).
//!
//! Pure Rust standard library reference matching the 6510 PRG `asm/lowwater.s`
//! bit-for-bit. Zero external crate dependencies enter the library.
//!
//! Tier disclosure: static stock 64 KiB PAL C64 RAM analysis and `mos6502`
//! NMOS 6502 CPU replay only. No VICE x64sc capture, analog 6581/8580 SID
//! audio rendering, NTSC timing, human playtest, or physical C64 pass is
//! claimed here.

pub const HISTORY_COUNT: usize = 4;
pub const MAP_ROWS: usize = 4;
pub const MAP_COLS: usize = 32;
pub const HUD_WIDTH: usize = 32;
pub const LOOKBACK_STEPS: u8 = 3;
pub const LOOKBACK_ABSTAIN_THRESHOLD: i16 = 4;
pub const CARD_VERSION: u8 = 1;
pub const MAX_LINE_COLS: usize = 32;

/// Stock 64 KiB PAL C64 contiguous BASIC RAM ($0801..=$9FFF = 38,911 bytes).
pub const C64_TOTAL_RAM_BYTES: u64 = 65_536;
pub const C64_BASIC_RAM_BYTES: u64 = 0xA000 - 0x0801; // 38,911 B
pub const C64_SYSTEM_FIXED_BYTES: u64 = C64_TOTAL_RAM_BYTES - C64_BASIC_RAM_BYTES; // 26,625 B
pub const PAL_FRAME_CYCLES: u64 = 19_656; // 985,248 Hz / 50.125 Hz (~19,656 cycles)

/// Canonical chapter stages (0..=5).
pub const STAGE_ARRIVAL: u8 = 0;
pub const STAGE_CROSSING: u8 = 1;
pub const STAGE_GATE_CHOICE: u8 = 2;
pub const STAGE_AID_CHOICE: u8 = 3;
pub const STAGE_RETURN: u8 = 4;
pub const STAGE_ENDING: u8 = 5;

/// Three named Low Water chapter verbs recorded as witnessed event 1.
pub const EVENT1_NONE: u8 = 0;
pub const EVENT1_BRACE: u8 = 1;
pub const EVENT1_RELAY: u8 = 2;
pub const EVENT1_ANCHOR: u8 = 3;

/// Choice 1 (Gate) and earlier promise IDs.
pub const CHOICE1_NONE: u8 = 0;
pub const CHOICE1_FERRY: u8 = 1;
pub const CHOICE1_SEEDS: u8 = 2;

/// Choice 2 (Aid / Lamp with real cost or delay) IDs.
pub const CHOICE2_NONE: u8 = 0;
pub const CHOICE2_LENT: u8 = 1; // Reserve / Lamp lent (-2 supply)
pub const CHOICE2_KEPT: u8 = 2; // Convoy / Lamp kept (+2 delay)

/// Villager topic IDs.
pub const VILLAGER_KIT: u8 = 0;
pub const VILLAGER_NELL: u8 = 1;

/// Witness bitmask flags (canonical).
pub const WITNESS_DOCK_BIT: u8 = 1 << 0;
pub const WITNESS_BEDS_BIT: u8 = 1 << 1;
pub const WITNESS_CROSSING_BIT: u8 = 1 << 2;

/// Ephemeral look-back status codes (never written to canonical state or saves).
pub const LB_STATUS_AUTH: u8 = 0;
pub const LB_STATUS_STEP: u8 = 1;
pub const LB_STATUS_MLOK: u8 = 2;
pub const LB_STATUS_LATE: u8 = 3;
pub const LB_STATUS_ABST: u8 = 4;
pub const LB_STATUS_CANC: u8 = 5;

/// Uncommitted history sentinel before Choice 2 completes.
pub const HISTORY_NONE: u8 = 0xff;

/// VIC-II border, background, and 4-row map color palette for one map state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VicPalette {
    pub border: u8,
    pub bg: u8,
    pub row_colors: [u8; MAP_ROWS],
}

/// Pairwise-distinct VIC-II palettes for arrival (0) and return histories H0..H3 (1..=4).
pub const MAP_PALETTES: [VicPalette; 5] = [
    VicPalette {
        border: 6,
        bg: 0,
        row_colors: [15, 14, 12, 6],
    },
    VicPalette {
        border: 14,
        bg: 6,
        row_colors: [7, 1, 3, 14],
    },
    VicPalette {
        border: 6,
        bg: 0,
        row_colors: [3, 15, 11, 14],
    },
    VicPalette {
        border: 5,
        bg: 0,
        row_colors: [13, 7, 5, 3],
    },
    VicPalette {
        border: 11,
        bg: 0,
        row_colors: [5, 15, 12, 6],
    },
];

/// Five 32x4 character-tile village map layouts: arrival (0) and return H0..H3 (1..=4).
pub const MAP_STRINGS: [[&str; MAP_ROWS]; 5] = [
    [
        "DOCK:KIT    [GATE]    BEDS:NELL ",
        "=== [SKIFF]  !##!   ... ========",
        "---.---.---.----.---.---.---.---",
        "........... TIDE LOW ...........",
    ],
    [
        "DOCK:3HOME* [OPEN]    BEDS:WET  ",
        "=== [HOME*]  /==/   ::: ....::::",
        "---.---.---.====.:::.:::.---.---",
        "==== BAY CLEAR * LAMP AT DOCK ==",
    ],
    [
        "DOCK:3HOME  [OPEN]    BEDS:DARK*",
        "=== [HOME ]  /==/   ::: ....:::*",
        "---.---.---.====.:::.:::.---.---",
        "==== BAY CLEAR   LAMP AT BEDS ==",
    ],
    [
        "DOCK:HELD*  [SHUT]    BEDS:DRY  ",
        "=== [WAIT*]  !XX!   ... ####### ",
        ":::.:::.---.----.---.---.---.---",
        ":::: BEDS DRY  * LAMP AT DOCK ::",
    ],
    [
        "DOCK:LONG   [SHUT]    BEDS:DRY* ",
        "=== [WAIT ]  !XX!   ... #######*",
        ":::.:::.---.----.---.---.---.---",
        ":::: BEDS DRY    LAMP AT BEDS ::",
    ],
];

/// 3-voice PAL SID chord and filter register descriptor ($D400..$D418).
/// Frequencies use PAL C64 clock (985,248 Hz): F_reg = f_Hz * 16777216 / 985248.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidArrangement {
    pub phrase_id: u8,
    pub v1_freq: u16,
    pub v1_ctrl: u8,
    pub v2_freq: u16,
    pub v2_ctrl: u8,
    pub v3_freq: u16,
    pub v3_ctrl: u8,
    pub fc_hi: u8,
    pub res_filt: u8,
    pub mode_vol: u8,
}

/// Pairwise-distinct 3-voice PAL SID themes: arrival (0) and return H0..H3 (1..=4).
pub const SID_THEMES: [SidArrangement; 5] = [
    // 0: Arrival / Overcast D minor open fifth
    SidArrangement {
        phrase_id: 0,
        v1_freq: 0x1388, // D4
        v1_ctrl: 0x11,   // triangle + gate
        v2_freq: 0x0ea2, // A3
        v2_ctrl: 0x11,
        v3_freq: 0x04e2, // D2
        v3_ctrl: 0x11,
        fc_hi: 0x30,
        res_filt: 0x07,
        mode_vol: 0x1f,
    },
    // 1: H0 (Ferry + Lamp Lent) - D major lantern return
    SidArrangement {
        phrase_id: 1,
        v1_freq: 0x189d, // F#4
        v1_ctrl: 0x11,
        v2_freq: 0x1388, // D4
        v2_ctrl: 0x11,
        v3_freq: 0x09c4, // D3
        v3_ctrl: 0x21,   // sawtooth bass + gate
        fc_hi: 0x90,
        res_filt: 0x27,
        mode_vol: 0x1f,
    },
    // 2: H1 (Ferry + Lamp Kept) - D minor dusk return
    SidArrangement {
        phrase_id: 2,
        v1_freq: 0x173b, // F4
        v1_ctrl: 0x11,
        v2_freq: 0x116b, // C4
        v2_ctrl: 0x11,
        v3_freq: 0x09c4, // D3
        v3_ctrl: 0x11,
        fc_hi: 0x54,
        res_filt: 0x17,
        mode_vol: 0x1f,
    },
    // 3: H2 (Seeds + Lamp Lent) - G major dry beds return
    SidArrangement {
        phrase_id: 3,
        v1_freq: 0x20d9, // B4
        v1_ctrl: 0x11,
        v2_freq: 0x1a12, // G4
        v2_ctrl: 0x11,
        v3_freq: 0x0684, // G2
        v3_ctrl: 0x21,
        fc_hi: 0xa8,
        res_filt: 0x37,
        mode_vol: 0x1f,
    },
    // 4: H3 (Seeds + Lamp Kept) - A minor long-row return
    SidArrangement {
        phrase_id: 4,
        v1_freq: 0x15ed, // E4
        v1_ctrl: 0x11,
        v2_freq: 0x116b, // C4
        v2_ctrl: 0x11,
        v3_freq: 0x0751, // A2
        v3_ctrl: 0x21,
        fc_hi: 0x44,
        res_filt: 0x47,
        mode_vol: 0x1f,
    },
];

/// Signed 8-bit integer weights for the 3-step native 6510 look-back kernel.
/// Layout per class: [w_history, w_event1, w_choice2, w_promise, bias, w_seed].
/// Exact match with `lb_weights` in `asm/lowwater.s`.
pub const LOOKBACK_WEIGHTS: [[i8; 6]; 3] = [
    [-3, -4, -2, -3, 6, 0], // Class 0 (1): ferry / brace recollection
    [3, 4, -1, 3, 6, 0],    // Class 1 (2): seeds / anchor recollection
    [0, 1, 6, 0, 7, 1],     // Class 2 (3): convoy / relay recollection
];

/// Versioned 8-byte Low Water state card (`LW_CARD_V1`) exposed to the optional
/// native 6510 look-back job. Matches the shared Low Water series contract (#128).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookbackCard {
    pub version: u8,
    pub gate_choice: u8,  // 0=JAMMED, 1=FERRY, 2=SEEDS
    pub lamp_choice: u8,  // 0=NONE, 1=LENT, 2=KEPT
    pub witness_mask: u8, // bit0=dock/Kit, bit1=beds/Nell, bit2=crossing
    pub promise_id: u8,   // 0=NONE, 1=FERRY, 2=SEEDS
    pub villager_id: u8,  // 0=KIT, 1=NELL
    pub revision_seq: u16,
}

impl LookbackCard {
    pub fn to_bytes(self) -> [u8; 8] {
        let rev = self.revision_seq.to_le_bytes();
        [
            self.version,
            self.gate_choice,
            self.lamp_choice,
            self.witness_mask,
            self.promise_id,
            self.villager_id,
            rev[0],
            rev[1],
        ]
    }
}

/// Authored recombination control: 8/8 distinct in-character lines (32 columns)
/// combining villager, gate choice, and lamp choice with zero wait.
pub fn authored_recombination(villager: u8, choice1: u8, choice2: u8) -> &'static str {
    match (villager, choice1, choice2) {
        (VILLAGER_KIT, CHOICE1_FERRY, CHOICE2_LENT) => "KIT: THREE HOME. LAMP HELPED.   ",
        (VILLAGER_KIT, CHOICE1_FERRY, CHOICE2_KEPT) => "KIT: THREE HOME IN THE DARK.    ",
        (VILLAGER_KIT, CHOICE1_SEEDS, CHOICE2_LENT) => "KIT: FERRY HELD WITH YOUR LAMP. ",
        (VILLAGER_KIT, CHOICE1_SEEDS, CHOICE2_KEPT) => "KIT: LONG ROW WITHOUT A LAMP.   ",
        (VILLAGER_NELL, CHOICE1_FERRY, CHOICE2_LENT) => "NELL: HALF A ROW BY LAMP LIGHT. ",
        (VILLAGER_NELL, CHOICE1_FERRY, CHOICE2_KEPT) => "NELL: HALF A ROW IN THE DARK.   ",
        (VILLAGER_NELL, CHOICE1_SEEDS, CHOICE2_LENT) => "NELL: BEDS DRY. LAMP SHARED.    ",
        _ => "NELL: BEDS DRY. FERRY WAITED.   ",
    }
}

/// Static authored baseline (depends only on gate choice, ignores lamp/promise).
pub fn static_authored(choice1: u8) -> &'static str {
    if choice1 == CHOICE1_FERRY {
        "THE FERRY MADE IT BACK.         "
    } else {
        "THE SEED BEDS STAYED DRY.       "
    }
}

/// Six bounded native 6510 look-back lines indexed by `(villager, lb_class - 1)`.
pub fn lookback_line(villager: u8, lb_class: u8) -> &'static str {
    match (villager, lb_class) {
        (VILLAGER_KIT, 1) => "KIT(LB): BRACED BOATS ARE HOME. ",
        (VILLAGER_KIT, 2) => "KIT(LB): ANCHORED BY THE PIER.  ",
        (VILLAGER_KIT, 3) => "KIT(LB): RELAY HELD THE CHANNEL.",
        (VILLAGER_NELL, 1) => "NELL(LB): BRACED GATE HELD LINE.",
        (VILLAGER_NELL, 2) => "NELL(LB): ANCHORED ROWS STAYED. ",
        _ => "NELL(LB): RELAY BROUGHT US TIME.",
    }
}

/// Reject any candidate look-back line that exceeds 32 columns, contains
/// non-ASCII bytes, attempts a state-mutation directive, or contradicts
/// canonical gate/lamp truth.
pub fn validate_candidate_line(card: LookbackCard, line: &str) -> Result<(), String> {
    let trimmed = line.trim_end();
    if trimmed.is_empty() || line.len() > MAX_LINE_COLS {
        return Err(format!(
            "look-back line length {} outside 1..={MAX_LINE_COLS}",
            line.len()
        ));
    }
    if !line.bytes().all(|b| (0x20..=0x7E).contains(&b)) {
        return Err("look-back line contains non-ASCII byte".into());
    }
    let upper = line.to_ascii_uppercase();
    if upper.contains("SET ") || upper.contains("GIVE ") || upper.contains("SAVE ") {
        return Err("look-back line attempted a state-change directive".into());
    }
    if card.gate_choice == CHOICE1_SEEDS && upper.contains("FERRY SAVED") {
        return Err("world-state violation: claimed FERRY SAVED when SEED BEDS chosen".into());
    }
    if card.gate_choice == CHOICE1_FERRY && upper.contains("BEDS DRY") {
        return Err("world-state violation: claimed BEDS DRY when FERRY chosen".into());
    }
    if card.lamp_choice == CHOICE2_KEPT && upper.contains("LAMP LENT") {
        return Err("world-state violation: claimed LAMP LENT when lamp was kept".into());
    }
    Ok(())
}

/// Cached look-back entry bound to exact `LW_CARD_V1` bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedLookback {
    pub card_bytes: [u8; 8],
    pub line: String,
}

/// Host verifier for the five fail-closed look-back contract rules (#3 / #128).
pub fn resolve_lookback_contract(
    card: LookbackCard,
    model_on: bool,
    cancelled: bool,
    arrived_in_time: bool,
    cached: Option<&CachedLookback>,
) -> (&'static str, String) {
    let fallback = authored_recombination(card.villager_id, card.gate_choice, card.lamp_choice);
    if !model_on {
        return ("authored_recomb_model_off", fallback.to_string());
    }
    if cancelled {
        return ("authored_recomb_cancelled", fallback.to_string());
    }
    if !arrived_in_time {
        return ("authored_recomb_late", fallback.to_string());
    }
    if let Some(entry) = cached
        && entry.card_bytes == card.to_bytes()
        && validate_candidate_line(card, &entry.line).is_ok()
    {
        return ("native_lookback", entry.line.clone());
    }
    ("authored_recomb_abstain", fallback.to_string())
}

/// Stock 64 KiB PAL C64 RAM profile budget for Low Water C64.
/// Non-stock REU/cartridge expansion memory is tracked separately and never
/// added to the 38,911 B stock contiguous BASIC RAM window ($0801..=$9FFF).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C64RamBudget {
    pub profile_name: &'static str,
    pub is_stock_64k: bool,
    pub prg_loaded_bytes: u64,
    pub bitmap_views_bytes: u64,
    pub sid_player_reserve_bytes: u64,
    pub save_io_buffer_bytes: u64,
    pub ml_weights_and_scratch_bytes: u64,
    pub external_expansion_bytes: u64,
}

impl C64RamBudget {
    pub fn total_basic_ram_used(&self) -> u64 {
        self.prg_loaded_bytes
            + self.bitmap_views_bytes
            + self.sid_player_reserve_bytes
            + self.save_io_buffer_bytes
            + self.ml_weights_and_scratch_bytes
    }

    pub fn basic_ram_headroom(&self) -> Result<u64, &'static str> {
        C64_BASIC_RAM_BYTES
            .checked_sub(self.total_basic_ram_used())
            .ok_or("Low Water C64 profile exceeds 38,911 B stock BASIC RAM ($0801..=$9FFF)")
    }
}

/// Compare stock 64 KiB PAL model-off, stock 64 KiB PAL with optional native
/// 6510 look-back + packed ternary tile workspace (746 B scratch + 3,072 B
/// 64x192 packed weights), a separately labeled 1750 REU 512 KiB expansion
/// profile, and a negative over-budget comparator (4 raw hires bitmap views).
pub fn compare_c64_profiles(prg_loaded_bytes: u64) -> [C64RamBudget; 4] {
    [
        C64RamBudget {
            profile_name: "STOCK_PAL_OFF",
            is_stock_64k: true,
            prg_loaded_bytes,
            bitmap_views_bytes: 0,
            sid_player_reserve_bytes: 2_048,
            save_io_buffer_bytes: 512,
            ml_weights_and_scratch_bytes: 0,
            external_expansion_bytes: 0,
        },
        C64RamBudget {
            profile_name: "STOCK_PAL_ML",
            is_stock_64k: true,
            prg_loaded_bytes,
            bitmap_views_bytes: 0,
            sid_player_reserve_bytes: 2_048,
            save_io_buffer_bytes: 512,
            // Measured ternary.bin fixed working memory (746 B) + 64x192 packed weights (3,072 B)
            ml_weights_and_scratch_bytes: 3_818,
            external_expansion_bytes: 0,
        },
        C64RamBudget {
            profile_name: "REU_1750_OPTIN",
            is_stock_64k: false,
            prg_loaded_bytes,
            bitmap_views_bytes: 0,
            sid_player_reserve_bytes: 2_048,
            save_io_buffer_bytes: 512,
            ml_weights_and_scratch_bytes: 3_818,
            external_expansion_bytes: 524_288,
        },
        C64RamBudget {
            profile_name: "OVERSIZED_BITMAP_VIEWS",
            is_stock_64k: true,
            prg_loaded_bytes,
            bitmap_views_bytes: 36_000, // 4 raw 320x200 hires bitmaps + screens
            sid_player_reserve_bytes: 2_048,
            save_io_buffer_bytes: 512,
            ml_weights_and_scratch_bytes: 3_818,
            external_expansion_bytes: 0,
        },
    ]
}

/// Convert uppercase ASCII byte (`32..=90`) to C64 screen code (`b & 0x3f`).
pub fn to_screen_codes_32(s: &str) -> [u8; HUD_WIDTH] {
    let mut out = [32u8; HUD_WIDTH];
    for (slot, b) in out.iter_mut().zip(s.bytes()) {
        *slot = b & 0x3f;
    }
    out
}

/// Deterministic 16-bit canonical digest matching `compute_digest` in `asm/lowwater.s`.
pub fn canonical_digest(canon: &[u8; 16]) -> u16 {
    let mut lo: u8 = 0x5a;
    let mut hi: u8 = 0xa5;
    for &b in canon {
        lo = (lo ^ b).wrapping_add(hi);
        hi = hi.rotate_left(1) ^ lo;
    }
    u16::from_le_bytes([lo, hi])
}

/// Exact pure-Rust reference matching `asm/lowwater.s` byte-for-byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowWaterC64 {
    // 16-byte canonical state block (owned 100% by 6510 game logic)
    pub stage: u8,
    pub pos: u8,
    pub event1: u8,
    pub choice1: u8,
    pub choice2: u8,
    pub history_id: u8,
    pub promise_id: u8,
    pub witness_mask: u8,
    pub villager_id: u8,
    pub supply: u8,
    pub delay: u8,
    pub retries: u8,
    pub ending_reached: u8,
    pub visits: u8,
    pub revision_seq: u16,
    // Ephemeral look-back state (never saved, never touches canonical state)
    pub model_on: bool,
    pub seed: u8,
    pub lb_step: u8,
    pub lb_status: u8,
    pub lb_class: u8,
    pub lb_scores: [i16; 3],
    pub card_highlight: bool,
    // Active SID theme index (0=arrival/crossing, 1..=4=return H0..H3)
    pub active_sid_theme: u8,
}

impl Default for LowWaterC64 {
    fn default() -> Self {
        Self {
            stage: STAGE_ARRIVAL,
            pos: 1,
            event1: EVENT1_NONE,
            choice1: CHOICE1_NONE,
            choice2: CHOICE2_NONE,
            history_id: HISTORY_NONE,
            promise_id: CHOICE1_NONE,
            witness_mask: 0,
            villager_id: VILLAGER_KIT,
            supply: 4,
            delay: 0,
            retries: 0,
            ending_reached: 0,
            visits: 0,
            revision_seq: 1,
            model_on: false,
            seed: 0,
            lb_step: 0,
            lb_status: LB_STATUS_AUTH,
            lb_class: 0,
            lb_scores: [0; 3],
            card_highlight: false,
            active_sid_theme: 0,
        }
    }
}

impl LowWaterC64 {
    pub fn canonical_bytes(&self) -> [u8; 16] {
        let rev = self.revision_seq.to_le_bytes();
        [
            self.stage,
            self.pos,
            self.event1,
            self.choice1,
            self.choice2,
            self.history_id,
            self.promise_id,
            self.witness_mask,
            self.villager_id,
            self.supply,
            self.delay,
            self.retries,
            self.ending_reached,
            self.visits,
            rev[0],
            rev[1],
        ]
    }

    pub fn digest(&self) -> u16 {
        canonical_digest(&self.canonical_bytes())
    }

    pub fn card(&self) -> LookbackCard {
        LookbackCard {
            version: CARD_VERSION,
            gate_choice: self.choice1,
            lamp_choice: self.choice2,
            witness_mask: self.witness_mask,
            promise_id: self.promise_id,
            villager_id: self.villager_id,
            revision_seq: self.revision_seq,
        }
    }

    pub fn map_index(&self) -> usize {
        if self.stage >= STAGE_RETURN && self.history_id < HISTORY_COUNT as u8 {
            usize::from(self.history_id) + 1
        } else {
            0
        }
    }

    pub fn palette(&self) -> VicPalette {
        MAP_PALETTES[self.map_index()]
    }

    pub fn sid_arrangement(&self) -> SidArrangement {
        SID_THEMES[usize::from(self.active_sid_theme)]
    }

    pub fn clear_lookback(&mut self) {
        self.lb_step = 0;
        self.lb_status = LB_STATUS_AUTH;
        self.lb_class = 0;
        self.lb_scores = [0; 3];
    }

    fn bump_revision(&mut self) {
        self.revision_seq = self.revision_seq.wrapping_add(1);
    }

    pub fn walk_left(&mut self) {
        if self.pos > 0 {
            self.pos -= 1;
        }
    }

    pub fn walk_right(&mut self) {
        if self.pos < 7 {
            self.pos += 1;
        }
    }

    pub fn set_topic(&mut self, villager: u8) {
        self.villager_id = villager;
        if villager == VILLAGER_KIT {
            self.witness_mask |= WITNESS_DOCK_BIT;
        } else {
            self.witness_mask |= WITNESS_BEDS_BIT;
        }
        self.clear_lookback();
    }

    pub fn toggle_topic(&mut self) {
        let next = if self.villager_id == VILLAGER_KIT {
            VILLAGER_NELL
        } else {
            VILLAGER_KIT
        };
        self.set_topic(next);
    }

    pub fn toggle_card_highlight(&mut self) {
        self.card_highlight = !self.card_highlight;
    }

    pub fn interact(&mut self) {
        if self.pos <= 2 {
            self.set_topic(VILLAGER_KIT);
        } else if self.pos >= 5 {
            self.set_topic(VILLAGER_NELL);
        } else if self.stage == STAGE_ARRIVAL {
            self.stage = STAGE_CROSSING;
            self.clear_lookback();
        }
    }

    pub fn go_crossing(&mut self) {
        if self.stage == STAGE_ARRIVAL {
            self.stage = STAGE_CROSSING;
            self.pos = 3;
            self.clear_lookback();
        }
    }

    pub fn hazard_slip(&mut self) {
        if self.stage <= STAGE_CROSSING {
            self.stage = STAGE_CROSSING;
            if self.retries < 9 {
                self.retries += 1;
            }
            self.clear_lookback();
        }
    }

    pub fn apply_verb(&mut self, verb: u8) {
        if self.stage <= STAGE_CROSSING {
            self.event1 = verb;
            self.witness_mask |= WITNESS_CROSSING_BIT;
            self.stage = STAGE_GATE_CHOICE;
            self.bump_revision();
            self.clear_lookback();
        }
    }

    pub fn apply_choice(&mut self, pick: u8) {
        if self.stage == STAGE_GATE_CHOICE {
            self.choice1 = pick;
            self.promise_id = pick;
            self.stage = STAGE_AID_CHOICE;
            self.bump_revision();
            self.clear_lookback();
        } else if self.stage == STAGE_AID_CHOICE {
            self.choice2 = pick;
            if pick == CHOICE2_LENT {
                self.supply = self.supply.saturating_sub(2);
            } else {
                self.delay = (self.delay + 2).min(9);
            }
            self.history_id = (self.choice1 - 1) * 2 + (self.choice2 - 1);
            self.stage = STAGE_RETURN;
            self.active_sid_theme = self.history_id + 1;
            self.bump_revision();
            self.clear_lookback();
        }
    }

    pub fn commit_ending(&mut self) {
        if self.stage == STAGE_RETURN {
            self.stage = STAGE_ENDING;
            self.ending_reached = 1;
            self.bump_revision();
            self.clear_lookback();
        }
    }

    pub fn save_and_reopen(&mut self) {
        if self.visits < 9 {
            self.visits += 1;
        }
        // Ephemeral look-back state is ALWAYS wiped across save/reopen.
        self.clear_lookback();
    }

    pub fn new_run(&mut self) {
        let next_rev = self.revision_seq.wrapping_add(1);
        let keep_model = self.model_on;
        let keep_seed = self.seed;
        *self = Self::default();
        self.revision_seq = next_rev;
        self.model_on = keep_model;
        self.seed = keep_seed;
    }

    pub fn toggle_model(&mut self) {
        self.model_on = !self.model_on;
        self.clear_lookback();
    }

    pub fn cycle_seed(&mut self) {
        self.seed = (self.seed + 1) & 7;
        self.clear_lookback();
    }

    fn lookback_features(&self) -> [i8; 6] {
        let x0 = if self.history_id < HISTORY_COUNT as u8 {
            (self.history_id as i8) * 2 - 3
        } else {
            -3
        };
        let x1 = (self.event1 as i8) - 2;
        let x2 = match self.choice2 {
            CHOICE2_LENT => -1,
            CHOICE2_KEPT => 1,
            _ => 0,
        };
        let x3 = match self.promise_id {
            CHOICE1_FERRY => -1,
            CHOICE1_SEEDS => 1,
            _ => 0,
        };
        let x4 = 1;
        let x5 = self.seed as i8;
        [x0, x1, x2, x3, x4, x5]
    }

    fn score_class(&self, class_idx: usize) -> i16 {
        let feats = self.lookback_features();
        let weights = LOOKBACK_WEIGHTS[class_idx];
        let mut acc: i16 = 0;
        for (&w, &x) in weights.iter().zip(feats.iter()) {
            acc += i16::from(w) * i16::from(x);
        }
        acc
    }

    pub fn lookback_step(&mut self) {
        if !self.model_on {
            self.clear_lookback();
            self.lb_status = LB_STATUS_AUTH;
            return;
        }
        if self.lb_step >= LOOKBACK_STEPS {
            return;
        }
        let c = usize::from(self.lb_step);
        self.lb_scores[c] = self.score_class(c);
        self.lb_step += 1;
        if self.lb_step < LOOKBACK_STEPS {
            self.lb_status = LB_STATUS_STEP;
            return;
        }
        // Final step (3/3): require committed return/ending history and threshold.
        if self.stage < STAGE_RETURN || self.history_id >= HISTORY_COUNT as u8 {
            self.lb_class = 0;
            self.lb_status = LB_STATUS_ABST;
            return;
        }
        let mut best_idx = 0usize;
        let mut best_score = self.lb_scores[0];
        if self.lb_scores[1] > best_score {
            best_score = self.lb_scores[1];
            best_idx = 1;
        }
        if self.lb_scores[2] > best_score {
            best_score = self.lb_scores[2];
            best_idx = 2;
        }
        if best_score >= LOOKBACK_ABSTAIN_THRESHOLD {
            self.lb_class = (best_idx as u8) + 1;
            self.lb_status = LB_STATUS_MLOK;
        } else {
            self.lb_class = 0;
            self.lb_status = LB_STATUS_ABST;
        }
    }

    pub fn lookback_finish(&mut self) {
        if !self.model_on {
            self.clear_lookback();
            self.lb_status = LB_STATUS_AUTH;
            return;
        }
        while self.lb_step < LOOKBACK_STEPS {
            self.lookback_step();
        }
    }

    pub fn lookback_late(&mut self) {
        self.clear_lookback();
        self.lb_status = LB_STATUS_LATE;
    }

    pub fn lookback_cancel(&mut self) {
        self.clear_lookback();
        self.lb_status = LB_STATUS_CANC;
    }

    pub fn key(&mut self, key: u8) {
        match key {
            b',' => self.walk_left(),
            b'.' => self.walk_right(),
            b' ' | 13 => self.interact(),
            b'I' => self.set_topic(VILLAGER_KIT),
            b'O' => self.set_topic(VILLAGER_NELL),
            b'G' => self.go_crossing(),
            b'H' => self.hazard_slip(),
            b'B' => self.apply_verb(EVENT1_BRACE),
            b'R' => self.apply_verb(EVENT1_RELAY),
            b'A' => self.apply_verb(EVENT1_ANCHOR),
            b'1' => self.apply_choice(1),
            b'2' => self.apply_choice(2),
            b'E' => self.commit_ending(),
            b'S' => self.save_and_reopen(),
            b'N' => self.new_run(),
            b'M' => self.toggle_model(),
            b'T' => self.cycle_seed(),
            b'L' => self.lookback_step(),
            b'F' => self.lookback_finish(),
            b'U' => self.lookback_late(),
            b'X' => self.lookback_cancel(),
            b'C' => self.toggle_card_highlight(),
            _ => {}
        }
    }

    pub fn map_screen_codes(&self) -> [[u8; MAP_COLS]; MAP_ROWS] {
        let rows = MAP_STRINGS[self.map_index()];
        let mut out = [[32u8; MAP_COLS]; MAP_ROWS];
        for (r, line) in rows.iter().enumerate() {
            out[r] = to_screen_codes_32(line);
        }
        // Stamp walkable player marker '@' (screen code 0) on row 2 at col 1 + pos*4.
        out[2][1 + usize::from(self.pos) * 4] = 0;
        out
    }

    pub fn map_colors(&self) -> [[u8; MAP_COLS]; MAP_ROWS] {
        let pal = self.palette();
        let mut out = [[0u8; MAP_COLS]; MAP_ROWS];
        for r in 0..MAP_ROWS {
            out[r].fill(pal.row_colors[r]);
        }
        out[2][1 + usize::from(self.pos) * 4] = 1; // Bright white player marker
        out
    }

    pub fn stage_banner_codes(&self) -> [u8; HUD_WIDTH] {
        let text = match self.stage {
            STAGE_ARRIVAL => "VILLAGE: WALK OR G FOR CROSSING ",
            STAGE_CROSSING => "VERBS: B:BRACE R:RELAY A:ANCHOR ",
            STAGE_GATE_CHOICE => "GATE CHOICE: 1:FERRY  2:SEEDS   ",
            STAGE_AID_CHOICE => "LAMP CHOICE: 1:LEND(-2) 2:KEEP  ",
            STAGE_RETURN => "RETURN: E:END S:SAVE L:LB X:CANC",
            _ => "ENDING COMMITTED  S:SAVE  N:NEW ",
        };
        to_screen_codes_32(text)
    }

    pub fn canon_row_codes(&self) -> [u8; HUD_WIDTH] {
        let h_char = if self.history_id < HISTORY_COUNT as u8 {
            (b'0' + self.history_id) as char
        } else {
            '-'
        };
        let s = format!(
            "ST:{} H:{} E:{} P:{} S:{} D:{} R:{} V:{}",
            self.stage,
            h_char,
            self.event1,
            self.promise_id,
            self.supply,
            self.delay,
            self.retries,
            self.visits,
        );
        to_screen_codes_32(&s)
    }

    pub fn dialog_row_codes(&self) -> [u8; HUD_WIDTH] {
        let text = if self.stage < STAGE_RETURN {
            match self.stage {
                STAGE_ARRIVAL => {
                    if self.villager_id == VILLAGER_KIT {
                        "KIT: THREE KIDS ACROSS THE BAY. "
                    } else {
                        "NELL: KEEP TIDE OUT OF MY BEDS. "
                    }
                }
                STAGE_CROSSING => "CROSSING: BRACE RELAY OR ANCHOR ",
                STAGE_GATE_CHOICE => "IVO: ONE GATE. 1 FERRY  2 SEEDS ",
                _ => "IVO: ONE LAMP. 1 LEND   2 KEEP  ",
            }
        } else if self.model_on
            && self.lb_status == LB_STATUS_MLOK
            && (1..=3).contains(&self.lb_class)
        {
            lookback_line(self.villager_id, self.lb_class)
        } else {
            authored_recombination(self.villager_id, self.choice1, self.choice2)
        };
        to_screen_codes_32(text)
    }

    pub fn mode_row_codes(&self) -> [u8; HUD_WIDTH] {
        let tag = match self.lb_status {
            LB_STATUS_AUTH => "AUTH",
            LB_STATUS_STEP => "STEP",
            LB_STATUS_MLOK => "MLOK",
            LB_STATUS_LATE => "LATE",
            LB_STATUS_ABST => "ABST",
            _ => "CANC",
        };
        let ml = if self.model_on { 1 } else { 0 };
        let s = format!(
            "ML:{} LB:{} {}/3 C:{} T:{} SID:{}  ",
            ml, tag, self.lb_step, self.lb_class, self.seed, self.active_sid_theme
        );
        to_screen_codes_32(&s)
    }

    pub fn card_row_codes(&self) -> [u8; HUD_WIDTH] {
        let v = if self.villager_id == VILLAGER_KIT {
            'K'
        } else {
            'N'
        };
        let d = self.digest();
        let s = format!(
            "CARD V1 G:{} L:{} W:{} V:{} DIG:{:04X}",
            self.choice1, self.choice2, self.witness_mask, v, d
        );
        to_screen_codes_32(&s)
    }
}
