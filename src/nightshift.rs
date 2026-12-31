//! Pure-Rust stdlib reference, PAL SID register trace verifier, and stock 64 KiB
//! C64 RAM/timing budget model for Night Shift SID (#2).
//!
//! Zero external crate dependencies: matches `asm/nightshift.s` bit-for-bit across
//! VIC-II 40x25 warm-phosphor HUD rendering, 3-voice SID register writes (`$D400..$D418`)
//! with 6581 vs 8580 filter calibration, and the bounded 6510 producer contract
//! (`AUTHORED`, `RULES`, and bounded 4-slice `NATIVE` integer MAC scoring).

use crate::diorama::sha256_hex;

pub const HUD_WIDTH: usize = 32;
pub const STEPS_PER_BAR: usize = 16;
pub const BARS_PER_TAKE: usize = 16;
pub const TICKS_PER_TAKE: usize = STEPS_PER_BAR * BARS_PER_TAKE;
pub const MAX_ATTEMPTS: u8 = 16;

pub const PAL_CPU_HZ: u64 = 985_248;
pub const PAL_FRAME_CYCLES: u64 = 19_656;
pub const PAL_BADLINE_CYCLES_WORST: u64 = 1_075;
pub const PAL_USABLE_FRAME_CYCLES: u64 = PAL_FRAME_CYCLES - PAL_BADLINE_CYCLES_WORST;
pub const PAL_FRAMES_PER_16TH_125BPM: u64 = 6;
pub const C64_BASIC_RAM_BYTES: u64 = 38_911;

pub const STYLE_ACID: u8 = 0;
pub const STYLE_ELECTRO: u8 = 1;

pub const BRIEF_SLOW_TENSION: u8 = 0;
pub const BRIEF_DROP_REBUILD: u8 = 1;

pub const SID_6581: u8 = 0;
pub const SID_8580: u8 = 1;

pub const ENGINE_AUTHORED: u8 = 0;
pub const ENGINE_RULES: u8 = 1;
pub const ENGINE_NATIVE: u8 = 2;

pub const CAND_NONE: u8 = 0;
pub const CAND_COMP: u8 = 1;
pub const CAND_READY: u8 = 2;

pub const PROD_IDLE: u8 = 0;
pub const PROD_STEP: u8 = 1;
pub const PROD_COMM: u8 = 2;
pub const PROD_LATE: u8 = 3;
pub const PROD_STAL: u8 = 4;
pub const PROD_REJ: u8 = 5;
pub const PROD_UNDO: u8 = 6;
pub const PROD_KEEP: u8 = 7;
pub const PROD_STOP: u8 = 8;
pub const PROD_DONE: u8 = 9;

pub const OP_HOLD: u8 = 0;
pub const OP_FILTER_LIFT: u8 = 1;
pub const OP_ACCENT_BITE: u8 = 2;
pub const OP_ADD_LEAD_STAB: u8 = 3;
pub const OP_SPACE_STRIP: u8 = 4;
pub const OP_REBUILD_SURGE: u8 = 5;
pub const OP_FILTER_TUCK: u8 = 6;
pub const OP_BASS_OCTAVE_MUT: u8 = 7;

pub const PERC_REST: u8 = 0;
pub const PERC_KICK: u8 = 1;
pub const PERC_SNARE: u8 = 2;
pub const PERC_HAT: u8 = 3;
pub const PERC_OPEN_HAT: u8 = 4;

/// Accurate PAL C64 SID frequency words (`round(f_hz * 2^24 / 985248)`).
pub const PAL_NOTE_FREQ: [u16; 16] = [
    0x03a9, // 0: A1  (55.00 Hz)
    0x03e0, // 1: Bb1 (58.27 Hz)
    0x045a, // 2: C2  (65.41 Hz)
    0x04e2, // 3: D2  (73.42 Hz)
    0x057b, // 4: E2  (82.41 Hz)
    0x05cf, // 5: F2  (87.31 Hz)
    0x0685, // 6: G2  (98.00 Hz)
    0x0751, // 7: A2  (110.00 Hz)
    0x08b4, // 8: C3  (130.81 Hz)
    0x09c4, // 9: D3  (146.83 Hz)
    0x0af7, // 10: E3 (164.81 Hz)
    0x0d0a, // 11: G3 (196.00 Hz)
    0x0ea2, // 12: A3 (220.00 Hz)
    0x1167, // 13: C4 (261.63 Hz)
    0x15ed, // 14: E4 (329.63 Hz)
    0x1a13, // 15: G4 (392.00 Hz)
];

/// Four 16-step bass motif families: M0/M1 dev, M2/M3 held-out.
/// Bit 7 = rest, Bit 6 = planned accent, Bits 3..0 = PAL note index.
pub const BASS_MOTIFS: [[u8; STEPS_PER_BAR]; 4] = [
    // M0 (Dev A - Phrygian Acid)
    [
        0x40, 0x80, 0x00, 0x07, 0x41, 0x80, 0x00, 0x02, 0x40, 0x07, 0x80, 0x04, 0x41, 0x80, 0x07,
        0x00,
    ],
    // M1 (Dev B - Dorian Electro)
    [
        0x40, 0x80, 0x80, 0x02, 0x03, 0x80, 0x44, 0x80, 0x00, 0x80, 0x06, 0x80, 0x47, 0x06, 0x04,
        0x80,
    ],
    // M2 (Held-out A - Aeolian Hypnotic)
    [
        0x42, 0x02, 0x80, 0x06, 0x45, 0x80, 0x04, 0x02, 0x40, 0x80, 0x07, 0x06, 0x45, 0x04, 0x80,
        0x02,
    ],
    // M3 (Held-out B - Fifths Industrial)
    [
        0x40, 0x80, 0x04, 0x80, 0x47, 0x04, 0x80, 0x00, 0x44, 0x80, 0x07, 0x80, 0x46, 0x80, 0x04,
        0x00,
    ],
];

/// Four 16-step Voice 2 lead/stab patterns matching M0..M3.
pub const LEAD_MOTIFS: [[u8; STEPS_PER_BAR]; 4] = [
    [
        0x80, 0x80, 0x0c, 0x80, 0x80, 0x80, 0x0d, 0x80, 0x80, 0x80, 0x4e, 0x80, 0x80, 0x80, 0x0c,
        0x0b,
    ],
    [
        0x80, 0x0c, 0x80, 0x80, 0x4d, 0x80, 0x80, 0x0e, 0x80, 0x80, 0x0f, 0x80, 0x80, 0x0e, 0x80,
        0x0c,
    ],
    [
        0x0d, 0x80, 0x80, 0x0f, 0x80, 0x80, 0x4e, 0x80, 0x0c, 0x80, 0x80, 0x0e, 0x80, 0x4d, 0x80,
        0x0b,
    ],
    [
        0x80, 0x80, 0x4e, 0x80, 0x80, 0x0c, 0x80, 0x80, 0x80, 0x80, 0x4f, 0x80, 0x80, 0x0e, 0x80,
        0x0c,
    ],
];

/// Two 16-step Voice 3 percussion patterns: ACID (4-on-floor) and ELECTRO (syncopated).
pub const PERC_PATTERNS: [[u8; STEPS_PER_BAR]; 2] = [
    [1, 0, 3, 0, 1, 0, 3, 3, 1, 0, 3, 0, 2, 0, 4, 3],
    [1, 0, 3, 1, 2, 0, 3, 0, 0, 3, 1, 0, 2, 0, 4, 3],
];

/// Section shape parameters indexed by `brief * 4 + section`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionShape {
    pub voice_mask: u8,
    pub v1_mode: u8,
    pub v2_mode: u8,
    pub v3_mode: u8,
    pub cutoff_ofs: u8,
    pub accent_lvl: u8,
}

pub const SECTION_SHAPES: [SectionShape; 8] = [
    // Brief 0: SLOW TENSION (monotonic 4-section build, peak density in bars 8..11)
    SectionShape {
        voice_mask: 5,
        v1_mode: 1,
        v2_mode: 0,
        v3_mode: 1,
        cutoff_ofs: 8,
        accent_lvl: 1,
    },
    SectionShape {
        voice_mask: 7,
        v1_mode: 2,
        v2_mode: 1,
        v3_mode: 2,
        cutoff_ofs: 20,
        accent_lvl: 2,
    },
    SectionShape {
        voice_mask: 7,
        v1_mode: 2,
        v2_mode: 2,
        v3_mode: 3,
        cutoff_ofs: 36,
        accent_lvl: 3,
    },
    SectionShape {
        voice_mask: 7,
        v1_mode: 2,
        v2_mode: 2,
        v3_mode: 2,
        cutoff_ofs: 28,
        accent_lvl: 2,
    },
    // Brief 1: DROP REBUILD (energetic intro/lift, true breakdown drop at bars 8..11, surge reprise)
    SectionShape {
        voice_mask: 5,
        v1_mode: 2,
        v2_mode: 0,
        v3_mode: 2,
        cutoff_ofs: 18,
        accent_lvl: 2,
    },
    SectionShape {
        voice_mask: 7,
        v1_mode: 2,
        v2_mode: 2,
        v3_mode: 3,
        cutoff_ofs: 34,
        accent_lvl: 2,
    },
    SectionShape {
        voice_mask: 3,
        v1_mode: 0,
        v2_mode: 1,
        v3_mode: 0,
        cutoff_ofs: 44,
        accent_lvl: 1,
    },
    SectionShape {
        voice_mask: 7,
        v1_mode: 2,
        v2_mode: 2,
        v3_mode: 3,
        cutoff_ofs: 48,
        accent_lvl: 3,
    },
];

/// Declared SID chip calibration (6581 vs 8580 are never treated as interchangeable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidFilterCalibration {
    pub name: &'static str,
    pub base_fc_hi: u8,
    pub accent_fc_jump: u8,
    pub res_base: u8,
    pub res_cap: u8,
    pub fc_cap: u8,
    pub accent_res_bump: u8,
}

pub const SID_CALIBRATIONS: [SidFilterCalibration; 2] = [
    SidFilterCalibration {
        name: "MOS 6581 (warm non-linear LP)",
        base_fc_hi: 0x38,
        accent_fc_jump: 0x24,
        res_base: 4,
        res_cap: 9,
        fc_cap: 0xf8,
        accent_res_bump: 1,
    },
    SidFilterCalibration {
        name: "MOS 8580 (linear bright LP/LP+BP)",
        base_fc_hi: 0x14,
        accent_fc_jump: 0x1a,
        res_base: 6,
        res_cap: 13,
        fc_cap: 0xe8,
        accent_res_bump: 2,
    },
];

const SEC_PHASE_FEAT: [i8; 4] = [-2, 0, 2, 3];
const MOTIF_FEAT: [i8; 4] = [-2, -1, 1, 2];
const CUTOFF_HEADROOM_FEAT: [i8; 6] = [3, 2, 1, 0, -2, -3];
const VOICE_DENS_FEAT: [i8; 4] = [-2, -1, 1, 2];

/// 8x8 signed producer weights for bounded 4-slice 6510 integer MAC scoring.
pub const PROD_WEIGHTS: [[i8; 8]; 8] = [
    [-1, 0, 0, 0, -2, -2, 1, 0],   // 0: OP_HOLD
    [-2, -2, -1, -1, 1, 4, -1, 0], // 1: OP_FILTER_LIFT
    [2, -4, -2, 1, 2, 1, 2, 0],    // 2: OP_ACCENT_BITE
    [0, -1, 2, 2, -1, 2, -3, 0],   // 3: OP_ADD_LEAD_STAB
    [2, 3, 0, -1, 1, -3, 3, 0],    // 4: OP_SPACE_STRIP
    [4, 4, 1, 1, 2, 2, 1, 0],      // 5: OP_REBUILD_SURGE
    [3, -3, 1, -2, -2, -4, 2, 0],  // 6: OP_FILTER_TUCK
    [3, 1, 3, 2, 1, 0, 0, 6],      // 7: OP_BASS_OCTAVE_MUT
];

pub const PROD_BIAS: [i8; 8] = [4, 8, 6, 7, 4, 2, 3, -6];

/// One `$D400..$D418` register write recorded with its tick timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidWrite {
    pub tick: u32,
    pub reg: u8,
    pub value: u8,
}

/// Hash a sequence of SID register writes deterministically with SHA-256.
pub fn sid_trace_sha256(writes: &[SidWrite]) -> String {
    let mut bytes = Vec::with_capacity(writes.len() * 6);
    for w in writes {
        bytes.extend_from_slice(&w.tick.to_le_bytes());
        bytes.push(w.reg);
        bytes.push(w.value);
    }
    sha256_hex(&bytes)
}

/// Stock 64 KiB PAL C64 vs separate REU vs negative digi-sample RAM budget profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SynthRamBudget {
    pub name: &'static str,
    pub hardware_tier: &'static str,
    pub prg_loaded_bytes: u64,
    pub digi_sample_bytes: u64,
    pub sid_irq_and_io_reserve: u64,
    pub ml_tile_workspace_bytes: u64,
    pub external_expansion_bytes: u64,
}

impl SynthRamBudget {
    pub fn total_basic_ram_used(&self) -> u64 {
        self.prg_loaded_bytes
            + self.digi_sample_bytes
            + self.sid_irq_and_io_reserve
            + self.ml_tile_workspace_bytes
    }

    pub fn basic_ram_headroom(&self) -> Result<u64, &'static str> {
        let used = self.total_basic_ram_used();
        if used > C64_BASIC_RAM_BYTES {
            Err("exceeds stock 64 KiB C64 contiguous BASIC RAM ($0801..=$9FFF = 38,911 B)")
        } else {
            Ok(C64_BASIC_RAM_BYTES - used)
        }
    }
}

pub fn compare_synth_profiles(prg_loaded_bytes: u64) -> [SynthRamBudget; 4] {
    [
        SynthRamBudget {
            name: "STOCK_PAL_AUTHORED",
            hardware_tier: "Stock 64 KiB PAL C64",
            prg_loaded_bytes,
            digi_sample_bytes: 0,
            sid_irq_and_io_reserve: 2_560,
            ml_tile_workspace_bytes: 0,
            external_expansion_bytes: 0,
        },
        SynthRamBudget {
            name: "STOCK_PAL_NATIVE_PRODUCER",
            hardware_tier: "Stock 64 KiB PAL C64",
            prg_loaded_bytes,
            digi_sample_bytes: 0,
            sid_irq_and_io_reserve: 2_560,
            ml_tile_workspace_bytes: 3_818,
            external_expansion_bytes: 0,
        },
        SynthRamBudget {
            name: "REU_1750_OPTIN",
            hardware_tier: "Separate C64 + 1750 REU",
            prg_loaded_bytes,
            digi_sample_bytes: 0,
            sid_irq_and_io_reserve: 2_560,
            ml_tile_workspace_bytes: 3_818,
            external_expansion_bytes: 524_288,
        },
        SynthRamBudget {
            name: "OVERSIZED_DIGI_SAMPLE_BANK",
            hardware_tier: "Negative comparator (out-of-scope 4-bit PCM bank)",
            prg_loaded_bytes,
            digi_sample_bytes: 40_960,
            sid_irq_and_io_reserve: 2_560,
            ml_tile_workspace_bytes: 0,
            external_expansion_bytes: 0,
        },
    ]
}

pub fn to_screen_codes_32(text: &str) -> [u8; HUD_WIDTH] {
    let mut out = [32u8; HUD_WIDTH];
    for (slot, b) in out.iter_mut().zip(text.bytes()) {
        *slot = b & 0x3f;
    }
    out
}

/// Complete host reference for Night Shift SID (`asm/nightshift.s`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NightShiftSid {
    pub cur_bar: u8,
    pub cur_step: u8,
    pub style: u8,
    pub brief: u8,
    pub sid_model: u8,
    pub engine: u8,
    pub motif: u8,
    pub seed: u8,
    pub bass_locked: u8,
    pub voice_mutes: u8,
    pub auto_active: u8,
    pub finished: u8,
    pub session_id: u8,
    pub score_rev: u8,
    pub attempts_used: u8,
    pub accepted_edits: u8,
    pub meaningful_edits: u8,
    pub rej_stale: u8,
    pub rej_late: u8,
    pub rej_lock: u8,
    pub undo_valid: u8,
    pub kept_count: u8,
    pub prod_status: u8,
    pub last_commit_op: u8,
    pub arr: [u8; 6],
    pub last_accent_flag: u8,
    pub last_active_mask: u8,
    pub undo_buf: [u8; 6],
    pub cand_state: u8,
    pub cand_slice: u8,
    pub cand_session: u8,
    pub cand_rev: u8,
    pub cand_target_bar: u8,
    pub cand_op: u8,
    pub cand_best_score: i16,
    pub last_fc_hi: u8,
    pub last_res_filt: u8,
    pub feat_buf: [i8; 8],
    pub tick_counter: u32,
    pub sid_trace: Vec<SidWrite>,
    // Per-bar telemetry for contrasting-brief and accent verification.
    pub bar_v1_hits: [u8; BARS_PER_TAKE],
    pub bar_v2_hits: [u8; BARS_PER_TAKE],
    pub bar_v3_hits: [u8; BARS_PER_TAKE],
    pub bar_accent_hits: [u8; BARS_PER_TAKE],
    pub accented_fc_samples: Vec<u8>,
    pub unaccented_fc_samples: Vec<u8>,
}

impl Default for NightShiftSid {
    fn default() -> Self {
        let mut s = Self {
            cur_bar: 0,
            cur_step: 0,
            style: STYLE_ACID,
            brief: BRIEF_SLOW_TENSION,
            sid_model: SID_6581,
            engine: ENGINE_NATIVE,
            motif: 0,
            seed: 0,
            bass_locked: 1,
            voice_mutes: 0,
            auto_active: 0,
            finished: 0,
            session_id: 1,
            score_rev: 0,
            attempts_used: 0,
            accepted_edits: 0,
            meaningful_edits: 0,
            rej_stale: 0,
            rej_late: 0,
            rej_lock: 0,
            undo_valid: 0,
            kept_count: 0,
            prod_status: PROD_IDLE,
            last_commit_op: 0,
            arr: [0; 6],
            last_accent_flag: 0,
            last_active_mask: 0,
            undo_buf: [0; 6],
            cand_state: CAND_NONE,
            cand_slice: 0,
            cand_session: 0,
            cand_rev: 0,
            cand_target_bar: 0,
            cand_op: 0,
            cand_best_score: 0,
            last_fc_hi: 0,
            last_res_filt: 0,
            feat_buf: [0; 8],
            tick_counter: 0,
            sid_trace: Vec::new(),
            bar_v1_hits: [0; BARS_PER_TAKE],
            bar_v2_hits: [0; BARS_PER_TAKE],
            bar_v3_hits: [0; BARS_PER_TAKE],
            bar_accent_hits: [0; BARS_PER_TAKE],
            accented_fc_samples: Vec::new(),
            unaccented_fc_samples: Vec::new(),
        };
        s.sid_silence_all();
        s
    }
}

impl NightShiftSid {
    pub fn state_bytes(&self) -> [u8; 48] {
        let best_bytes = self.cand_best_score.to_le_bytes();
        [
            self.cur_bar,
            self.cur_step,
            self.style,
            self.brief,
            self.sid_model,
            self.engine,
            self.motif,
            self.seed,
            self.bass_locked,
            self.voice_mutes,
            self.auto_active,
            self.finished,
            self.session_id,
            self.score_rev,
            self.attempts_used,
            self.accepted_edits,
            self.meaningful_edits,
            self.rej_stale,
            self.rej_late,
            self.rej_lock,
            self.undo_valid,
            self.kept_count,
            self.prod_status,
            self.last_commit_op,
            self.arr[0],
            self.arr[1],
            self.arr[2],
            self.arr[3],
            self.arr[4],
            self.arr[5],
            self.last_accent_flag,
            self.last_active_mask,
            self.undo_buf[0],
            self.undo_buf[1],
            self.undo_buf[2],
            self.undo_buf[3],
            self.undo_buf[4],
            self.undo_buf[5],
            self.cand_state,
            self.cand_slice,
            self.cand_session,
            self.cand_rev,
            self.cand_target_bar,
            self.cand_op,
            best_bytes[0],
            best_bytes[1],
            self.last_fc_hi,
            self.last_res_filt,
        ]
    }

    fn emit_sid(&mut self, reg: u8, value: u8) {
        self.sid_trace.push(SidWrite {
            tick: self.tick_counter,
            reg,
            value,
        });
    }

    fn sid_silence_all(&mut self) {
        self.emit_sid(0x04, 0x20);
        self.emit_sid(0x0b, 0x40);
        self.emit_sid(0x12, 0x80);
        self.emit_sid(0x18, 0x10);
    }

    fn current_section_index(&self) -> usize {
        let sec = if self.cur_bar >= 16 {
            3
        } else {
            usize::from(self.cur_bar >> 2)
        };
        usize::from(self.brief) * 4 + sec
    }

    fn clear_take_state(&mut self) {
        self.cur_bar = 0;
        self.cur_step = 0;
        self.auto_active = 0;
        self.finished = 0;
        self.session_id = self.session_id.wrapping_add(1);
        self.score_rev = 0;
        self.attempts_used = 0;
        self.accepted_edits = 0;
        self.meaningful_edits = 0;
        self.rej_stale = 0;
        self.rej_late = 0;
        self.rej_lock = 0;
        self.undo_valid = 0;
        self.kept_count = 0;
        self.prod_status = PROD_IDLE;
        self.last_commit_op = 0;
        self.arr = [0; 6];
        self.last_accent_flag = 0;
        self.last_active_mask = 0;
        self.undo_buf = [0; 6];
        self.cand_state = CAND_NONE;
        self.cand_slice = 0;
        self.cand_session = 0;
        self.cand_rev = 0;
        self.cand_target_bar = 0;
        self.cand_op = 0;
        self.cand_best_score = 0;
        self.bar_v1_hits = [0; BARS_PER_TAKE];
        self.bar_v2_hits = [0; BARS_PER_TAKE];
        self.bar_v3_hits = [0; BARS_PER_TAKE];
        self.bar_accent_hits = [0; BARS_PER_TAKE];
        self.accented_fc_samples.clear();
        self.unaccented_fc_samples.clear();
        self.sid_silence_all();
    }

    pub fn key(&mut self, key: u8) {
        match key {
            b' ' | 13 | b'A' => {
                if self.finished != 0 {
                    self.clear_take_state();
                }
                self.auto_active = 1;
            }
            b'W' => {
                if self.auto_active != 0 && self.finished == 0 {
                    self.step_tick();
                }
            }
            b'X' => {
                self.auto_active = 0;
                self.session_id = self.session_id.wrapping_add(1);
                self.prod_status = PROD_STOP;
                self.sid_silence_all();
            }
            b'N' => {
                self.clear_take_state();
            }
            b'G' => {
                self.style ^= 1;
            }
            b'P' => {
                self.brief ^= 1;
            }
            b'F' => {
                self.sid_model ^= 1;
            }
            b'L' => {
                self.bass_locked ^= 1;
            }
            b'E' => {
                self.engine = if self.engine >= 2 { 0 } else { self.engine + 1 };
            }
            b'T' => {
                self.motif = (self.motif + 1) & 3;
            }
            b'S' => {
                self.seed = (self.seed + 1) & 7;
            }
            b'1' => {
                self.voice_mutes ^= 1;
                if (self.voice_mutes & 1) != 0 {
                    let w = if self.style == STYLE_ACID { 0x20 } else { 0x40 };
                    self.emit_sid(0x04, w);
                }
            }
            b'2' => {
                self.voice_mutes ^= 2;
                if (self.voice_mutes & 2) != 0 {
                    let w = if self.style == STYLE_ACID { 0x40 } else { 0x20 };
                    self.emit_sid(0x0b, w);
                }
            }
            b'3' => {
                self.voice_mutes ^= 4;
                if (self.voice_mutes & 4) != 0 {
                    self.emit_sid(0x12, 0x80);
                }
            }
            b'M' => {
                self.voice_mutes ^= 8;
                if (self.voice_mutes & 8) != 0 {
                    self.sid_silence_all();
                }
            }
            b'U' => {
                if self.undo_valid != 0 {
                    self.arr = self.undo_buf;
                    self.undo_valid = 0;
                    self.score_rev = self.score_rev.wrapping_add(1);
                    self.prod_status = PROD_UNDO;
                }
            }
            b'K' => {
                if self.undo_valid != 0 || self.accepted_edits > 0 {
                    self.undo_valid = 0;
                    self.kept_count = self.kept_count.wrapping_add(1);
                    self.prod_status = PROD_KEEP;
                }
            }
            b'Q' => {
                // Queue a late proposal targeting current bar (will be behind cur_bar at next downbeat).
                self.cand_state = CAND_READY;
                self.cand_slice = 8;
                self.cand_session = self.session_id;
                self.cand_rev = self.score_rev;
                self.cand_target_bar = self.cur_bar;
                self.cand_op = OP_FILTER_LIFT;
            }
            b'V' => {
                // Queue an on-time bass-mutating candidate to test bass_locked enforcement.
                self.cand_state = CAND_READY;
                self.cand_slice = 8;
                self.cand_session = self.session_id;
                self.cand_rev = self.score_rev;
                self.cand_target_bar = self.cur_bar.saturating_add(1);
                self.cand_op = OP_BASS_OCTAVE_MUT;
            }
            _ => {}
        }
    }

    /// Joystick Port 2 (`$DC00`) edge events matching `asm/nightshift.s`.
    pub fn joy_edge(&mut self, mask: u8) {
        if (mask & 0x01) != 0 {
            self.key(b'G');
        } else if (mask & 0x02) != 0 {
            self.key(b'P');
        } else if (mask & 0x04) != 0 {
            self.motif = self.motif.wrapping_sub(1) & 3;
        } else if (mask & 0x08) != 0 {
            self.motif = self.motif.wrapping_add(1) & 3;
        } else if (mask & 0x10) != 0 {
            self.key(b'M');
        }
    }

    fn validate_and_commit(&mut self) {
        if self.cand_state != CAND_READY {
            return;
        }
        self.cand_state = CAND_NONE;

        if self.cand_session != self.session_id || self.cand_rev != self.score_rev {
            self.rej_stale = self.rej_stale.wrapping_add(1);
            self.prod_status = PROD_STAL;
            return;
        }
        if self.cand_target_bar < self.cur_bar {
            self.rej_late = self.rej_late.wrapping_add(1);
            self.prod_status = PROD_LATE;
            return;
        }
        if self.cand_op > OP_BASS_OCTAVE_MUT {
            self.rej_lock = self.rej_lock.wrapping_add(1);
            self.prod_status = PROD_REJ;
            return;
        }
        if self.cand_op == OP_BASS_OCTAVE_MUT && self.bass_locked != 0 {
            self.rej_lock = self.rej_lock.wrapping_add(1);
            self.prod_status = PROD_REJ;
            return;
        }

        let prev = self.arr;
        let mut next = self.arr;
        match self.cand_op {
            OP_HOLD => {}
            OP_FILTER_LIFT => {
                next[0] = next[0].saturating_add(8).min(32);
                next[4] = 1;
            }
            OP_ACCENT_BITE => {
                next[1] = next[1].saturating_add(1).min(2);
            }
            OP_ADD_LEAD_STAB => {
                next[2] = 1;
                next[4] = 1;
            }
            OP_SPACE_STRIP => {
                next[3] = 1;
                next[0] = next[0].saturating_sub(6);
            }
            OP_REBUILD_SURGE => {
                next[3] = 0;
                next[2] = 1;
                next[1] = 2;
                next[0] = next[0].saturating_add(12).min(40);
            }
            OP_FILTER_TUCK => {
                next[0] = next[0].saturating_sub(8);
                next[1] = next[1].saturating_sub(1);
            }
            OP_BASS_OCTAVE_MUT => {
                next[5] = 1;
            }
            _ => unreachable!(),
        }

        self.undo_buf = prev;
        self.undo_valid = 1;
        self.arr = next;
        self.score_rev = self.score_rev.wrapping_add(1);
        self.last_commit_op = self.cand_op;
        if self.cand_op != OP_HOLD {
            self.accepted_edits = self.accepted_edits.wrapping_add(1);
        }
        if next != prev {
            self.meaningful_edits = self.meaningful_edits.wrapping_add(1);
        }
        self.prod_status = PROD_COMM;
    }

    fn rules_propose(&self) -> u8 {
        let next_bar = self.cur_bar + 1;
        let next_sec = next_bar >> 2;
        if self.brief == BRIEF_DROP_REBUILD {
            match next_sec {
                0 => {
                    if ((self.cur_bar ^ self.seed) & 1) == 0 {
                        OP_FILTER_LIFT
                    } else {
                        OP_HOLD
                    }
                }
                1 => {
                    if next_bar == 4 {
                        OP_ADD_LEAD_STAB
                    } else if ((self.cur_bar ^ self.seed) & 1) == 0 {
                        OP_ACCENT_BITE
                    } else {
                        OP_FILTER_LIFT
                    }
                }
                2 => OP_SPACE_STRIP,
                _ => {
                    if next_bar == 12 {
                        OP_REBUILD_SURGE
                    } else if ((self.cur_bar ^ self.seed) & 1) == 0 {
                        OP_ACCENT_BITE
                    } else {
                        OP_FILTER_LIFT
                    }
                }
            }
        } else {
            match next_sec {
                0 => {
                    if ((self.cur_bar ^ self.seed) & 1) == 0 {
                        OP_FILTER_LIFT
                    } else {
                        OP_HOLD
                    }
                }
                1 => {
                    if next_bar == 4 {
                        OP_ADD_LEAD_STAB
                    } else {
                        OP_FILTER_LIFT
                    }
                }
                2 => {
                    if ((self.cur_bar ^ self.seed) & 1) == 0 {
                        OP_ACCENT_BITE
                    } else {
                        OP_FILTER_LIFT
                    }
                }
                _ => {
                    if next_bar >= 14 {
                        OP_FILTER_TUCK
                    } else {
                        OP_HOLD
                    }
                }
            }
        }
    }

    fn extract_features(&mut self) {
        let next_bar = self.cur_bar.saturating_add(1).min(15);
        let next_sec = usize::from(next_bar >> 2);
        let cut_bin = usize::from((self.arr[0] >> 3).min(5));
        let pop = usize::from(
            (self.last_active_mask & 1)
                + ((self.last_active_mask >> 1) & 1)
                + ((self.last_active_mask >> 2) & 1),
        );
        self.feat_buf = [
            SEC_PHASE_FEAT[next_sec],
            if self.brief == 0 { -3 } else { 3 },
            if self.style == 0 { -2 } else { 2 },
            MOTIF_FEAT[usize::from(self.motif & 3)],
            (self.seed & 7) as i8 - 4,
            CUTOFF_HEADROOM_FEAT[cut_bin],
            VOICE_DENS_FEAT[pop],
            if self.bass_locked != 0 { -3 } else { 3 },
        ];
    }

    fn score_op(&self, op: usize) -> i16 {
        let mut acc = i16::from(PROD_BIAS[op]);
        for i in 0..8 {
            acc += i16::from(self.feat_buf[i]) * i16::from(PROD_WEIGHTS[op][i]);
        }
        acc
    }

    fn run_native_slice(&mut self) {
        let op = usize::from(self.cand_slice);
        let s = self.score_op(op);
        if s > self.cand_best_score {
            self.cand_best_score = s;
            self.cand_op = op as u8;
        }
        self.cand_slice += 1;
        self.prod_status = PROD_STEP;
        if self.cand_slice >= 8 {
            self.cand_state = CAND_READY;
            self.attempts_used = self.attempts_used.wrapping_add(1);
        }
    }

    fn step_tick(&mut self) {
        self.tick_counter += 1;

        // 1. Atomic bar-boundary candidate validation and commit.
        if self.cur_step == 0 && self.cur_bar > 0 {
            self.validate_and_commit();
        }

        // 2. Write 3-voice SID step + calibrated 6581/8580 filter.
        let bar = usize::from(self.cur_bar);
        let step = usize::from(self.cur_step);
        let sec = SECTION_SHAPES[self.current_section_index()];
        let master_muted = (self.voice_mutes & 8) != 0;

        let mut active_mask: u8 = 0;
        let mut bass_accent: u8 = 0;

        // Voice 1 (Bass)
        let v1_wave_off = if self.style == STYLE_ACID { 0x20 } else { 0x40 };
        self.emit_sid(0x04, v1_wave_off);
        let bass_raw = BASS_MOTIFS[usize::from(self.motif & 3)][step];
        let v1_step_ok = (bass_raw & 0x80) == 0
            && match sec.v1_mode {
                0 => (step & 3) == 0,
                1 => (step & 1) == 0 || (bass_raw & 0x40) != 0,
                _ => true,
            };
        if !master_muted && (self.voice_mutes & 1) == 0 && (sec.voice_mask & 1) != 0 && v1_step_ok {
            let mut note_idx = usize::from(bass_raw & 0x0f);
            if self.arr[5] != 0 && step == 14 {
                note_idx = (note_idx + 7).min(15);
            }
            let is_acc = (bass_raw & 0x40) != 0 || (self.arr[1] >= 2 && step == 12);
            if is_acc {
                bass_accent = 1;
                self.bar_accent_hits[bar] += 1;
            }
            let freq = PAL_NOTE_FREQ[note_idx];
            self.emit_sid(0x00, freq as u8);
            self.emit_sid(0x01, (freq >> 8) as u8);
            if is_acc {
                self.emit_sid(0x02, 0x80);
                self.emit_sid(0x03, 0x02);
                self.emit_sid(0x05, 0x06);
                self.emit_sid(0x06, 0x52);
            } else {
                self.emit_sid(0x02, 0x00);
                self.emit_sid(0x03, 0x06);
                self.emit_sid(0x05, 0x08);
                self.emit_sid(0x06, 0x31);
            }
            self.emit_sid(0x04, v1_wave_off | 1);
            active_mask |= 1;
            self.bar_v1_hits[bar] += 1;
        }

        // Voice 2 (Lead / Stab)
        let v2_wave_off = if self.style == STYLE_ACID { 0x40 } else { 0x20 };
        self.emit_sid(0x0b, v2_wave_off);
        let eff_v2_mode = if sec.v2_mode == 0 {
            if self.arr[2] != 0 && self.cur_bar >= 4 {
                1
            } else {
                0
            }
        } else if sec.v2_mode == 1
            && self.arr[2] != 0
            && !(self.brief == 1 && (self.cur_bar >> 2) == 2)
        {
            2
        } else {
            sec.v2_mode
        };
        let lead_raw = LEAD_MOTIFS[usize::from(self.motif & 3)][step];
        let v2_step_ok = (lead_raw & 0x80) == 0
            && match eff_v2_mode {
                0 => false,
                1 => step >= 8,
                _ => true,
            };
        if !master_muted && (self.voice_mutes & 2) == 0 && (sec.voice_mask & 2) != 0 && v2_step_ok {
            let note_idx = usize::from(lead_raw & 0x0f);
            let is_acc = (lead_raw & 0x40) != 0;
            let freq = PAL_NOTE_FREQ[note_idx];
            self.emit_sid(0x07, freq as u8);
            self.emit_sid(0x08, (freq >> 8) as u8);
            if is_acc {
                self.emit_sid(0x09, 0x80);
                self.emit_sid(0x0a, 0x03);
            } else {
                self.emit_sid(0x09, 0x80);
                self.emit_sid(0x0a, 0x05);
            }
            self.emit_sid(0x0c, 0x07);
            self.emit_sid(0x0d, 0x21);
            self.emit_sid(0x0b, v2_wave_off | 1);
            active_mask |= 2;
            self.bar_v2_hits[bar] += 1;
        }

        // Voice 3 (Percussion)
        let raw_perc = PERC_PATTERNS[usize::from(self.style & 1)][step];
        let eff_v3_mode = if sec.v3_mode == 0 {
            0
        } else if self.arr[3] != 0 && sec.v3_mode > 1 {
            sec.v3_mode - 1
        } else {
            sec.v3_mode
        };
        let perc_hit = match eff_v3_mode {
            0 => PERC_REST,
            1 => {
                if raw_perc >= PERC_HAT {
                    raw_perc
                } else {
                    PERC_REST
                }
            }
            2 => {
                if raw_perc == PERC_SNARE {
                    PERC_REST
                } else {
                    raw_perc
                }
            }
            _ => raw_perc,
        };
        let v3_wave_off = if perc_hit == PERC_KICK { 0x10 } else { 0x80 };
        self.emit_sid(0x12, v3_wave_off);
        if !master_muted
            && (self.voice_mutes & 4) == 0
            && (sec.voice_mask & 4) != 0
            && perc_hit != PERC_REST
        {
            let (f_lo, f_hi, ad) = match perc_hit {
                PERC_KICK => (0x20, 0x05, 0x04),
                PERC_SNARE => (0x00, 0x26, 0x06),
                PERC_HAT => (0x00, 0x68, 0x02),
                _ => (0x00, 0x5c, 0x08),
            };
            self.emit_sid(0x0e, f_lo);
            self.emit_sid(0x0f, f_hi);
            self.emit_sid(0x13, ad);
            self.emit_sid(0x14, 0x00);
            self.emit_sid(0x12, v3_wave_off | 1);
            active_mask |= 4;
            self.bar_v3_hits[bar] += 1;
        }

        // Shared Filter ($D415..$D418) calibrated explicitly for 6581 vs 8580.
        let cal = SID_CALIBRATIONS[usize::from(self.sid_model & 1)];
        let eff_acc_lvl = sec.accent_lvl.saturating_add(self.arr[1]).min(5);
        let bar_in_sec = self.cur_bar & 3;
        let ramp = if self.sid_model == SID_6581 {
            bar_in_sec << 2
        } else {
            (bar_in_sec << 1) + bar_in_sec
        };
        let mut fc: u16 = u16::from(cal.base_fc_hi)
            + u16::from(sec.cutoff_ofs)
            + u16::from(self.arr[0])
            + u16::from(ramp);
        if bass_accent != 0 {
            fc += u16::from(cal.accent_fc_jump) + u16::from(eff_acc_lvl << 2);
        }
        let fc_hi = fc.min(u16::from(cal.fc_cap)) as u8;
        let mut res = cal.res_base + eff_acc_lvl;
        if bass_accent != 0 {
            res += cal.accent_res_bump;
        }
        let res = res.min(cal.res_cap);
        let filt_route = 1
            | (if self.arr[4] != 0 || (self.cur_bar >> 2) >= 1 {
                2
            } else {
                0
            });
        let res_filt = (res << 4) | filt_route;
        let mode_vol = if master_muted {
            0x10
        } else if self.sid_model == SID_8580
            && self.style == STYLE_ELECTRO
            && (self.cur_bar >> 2) >= 1
        {
            0x3f
        } else {
            0x1f
        };
        self.emit_sid(0x15, self.cur_step & 7);
        self.emit_sid(0x16, fc_hi);
        self.emit_sid(0x17, res_filt);
        self.emit_sid(0x18, mode_vol);

        if (active_mask & 1) != 0 {
            if bass_accent != 0 {
                self.accented_fc_samples.push(fc_hi);
            } else {
                self.unaccented_fc_samples.push(fc_hi);
            }
        }

        self.last_accent_flag = bass_accent;
        self.last_active_mask = active_mask;
        self.last_fc_hi = fc_hi;
        self.last_res_filt = res_filt;

        // 3. Non-blocking bounded producer advancement.
        if self.cur_bar < 15 {
            match self.engine {
                ENGINE_RULES => {
                    if self.cur_step == 1
                        && self.cand_state == CAND_NONE
                        && self.attempts_used < MAX_ATTEMPTS
                    {
                        self.cand_op = self.rules_propose();
                        self.cand_state = CAND_READY;
                        self.cand_slice = 8;
                        self.cand_session = self.session_id;
                        self.cand_rev = self.score_rev;
                        self.cand_target_bar = self.cur_bar + 1;
                        self.attempts_used = self.attempts_used.wrapping_add(1);
                        self.prod_status = PROD_STEP;
                    }
                }
                ENGINE_NATIVE => {
                    if self.cur_step == 1
                        && self.cand_state == CAND_NONE
                        && self.attempts_used < MAX_ATTEMPTS
                    {
                        self.extract_features();
                        self.cand_state = CAND_COMP;
                        self.cand_slice = 0;
                        self.cand_session = self.session_id;
                        self.cand_rev = self.score_rev;
                        self.cand_target_bar = self.cur_bar + 1;
                        self.cand_op = 0;
                        self.cand_best_score = i16::MIN;
                    }
                    if self.cand_state == CAND_COMP {
                        self.run_native_slice();
                    }
                }
                _ => {}
            }
        }

        // 4. Advance step/bar clock; silence cleanly on bar 16 completion.
        self.cur_step += 1;
        if self.cur_step >= 16 {
            self.cur_step = 0;
            self.cur_bar += 1;
            if self.cur_bar >= 16 {
                self.finished = 1;
                self.auto_active = 0;
                self.prod_status = PROD_DONE;
                self.sid_silence_all();
            }
        }
    }

    // --- Warm-phosphor VIC-II 40x25 HUD row generators (exact parity with asm/nightshift.s) ---

    pub fn mode_row_codes(&self) -> [u8; HUD_WIDTH] {
        let style_s = if self.style == 0 { "ACID " } else { "ELEC " };
        let brief_s = if self.brief == 0 { "SLOW " } else { "DROP " };
        let sid_s = if self.sid_model == 0 {
            "6581 "
        } else {
            "8580 "
        };
        let eng_s = match self.engine {
            0 => "AUTH ",
            1 => "RULE ",
            _ => "NATV ",
        };
        let lock_s = if self.bass_locked != 0 { "LK" } else { "OP" };
        let line = format!(
            "{style_s}{brief_s}{sid_s}{eng_s}S{} M{} {lock_s}   ",
            self.seed & 7,
            self.motif & 3
        );
        to_screen_codes_32(&line)
    }

    pub fn clock_row_codes(&self) -> [u8; HUD_WIDTH] {
        let bar_disp = if self.cur_bar >= 16 {
            16
        } else {
            self.cur_bar + 1
        };
        let step_disp = self.cur_step + 1;
        let sec_s = if self.finished != 0 {
            "DONE "
        } else {
            match (self.brief, self.cur_bar >> 2) {
                (_, 0) => "INTRO",
                (_, 1) => "LIFT ",
                (0, 2) => "TENS ",
                (_, 2) => "BREAK",
                _ => "REPR ",
            }
        };
        let run_s = if self.finished != 0 {
            "DONE"
        } else if self.auto_active != 0 {
            "AUTO"
        } else if self.prod_status == PROD_STOP {
            "STOP"
        } else {
            "IDLE"
        };
        let line = format!(
            "BAR {:02}/16 ST {:02} {sec_s} {run_s} R{:02}",
            bar_disp,
            step_disp,
            self.score_rev % 100
        );
        to_screen_codes_32(&line)
    }

    pub fn filter_row_codes(&self) -> [u8; HUD_WIDTH] {
        let chip = if self.sid_model == 0 { "6581" } else { "8580" };
        let mode = if self.sid_model == SID_8580
            && self.style == STYLE_ELECTRO
            && (self.cur_bar >> 2) >= 1
        {
            "LB"
        } else {
            "LP"
        };
        let acc = if self.last_accent_flag != 0 {
            "ACC!"
        } else {
            "    "
        };
        let line = format!(
            "FLT {chip} {mode} CUT {:02X} RES {:02X} {acc}    ",
            self.last_fc_hi, self.last_res_filt
        );
        to_screen_codes_32(&line)
    }

    pub fn lane_v1_codes(&self) -> [u8; HUD_WIDTH] {
        let mut s = String::from("V1 BASS :[");
        let pat = BASS_MOTIFS[usize::from(self.motif & 3)];
        for &b in &pat {
            let ch = if (b & 0x80) != 0 {
                '.'
            } else if (b & 0x40) != 0 {
                'X'
            } else {
                'O'
            };
            s.push(ch);
        }
        let m = if (self.voice_mutes & 9) != 0 {
            "MT"
        } else {
            "ON"
        };
        s.push_str("] ");
        s.push_str(m);
        s.push_str("  ");
        to_screen_codes_32(&s)
    }

    pub fn lane_v2_codes(&self) -> [u8; HUD_WIDTH] {
        let mut s = String::from("V2 LEAD :[");
        let pat = LEAD_MOTIFS[usize::from(self.motif & 3)];
        for &b in &pat {
            let ch = if (b & 0x80) != 0 {
                '.'
            } else if (b & 0x40) != 0 {
                'X'
            } else {
                'O'
            };
            s.push(ch);
        }
        let m = if (self.voice_mutes & 10) != 0 {
            "MT"
        } else {
            "ON"
        };
        s.push_str("] ");
        s.push_str(m);
        s.push_str("  ");
        to_screen_codes_32(&s)
    }

    pub fn lane_v3_codes(&self) -> [u8; HUD_WIDTH] {
        let mut s = String::from("V3 PERC :[");
        let pat = PERC_PATTERNS[usize::from(self.style & 1)];
        for &p in &pat {
            let ch = match p {
                PERC_KICK => 'K',
                PERC_SNARE => 'S',
                PERC_HAT => 'H',
                PERC_OPEN_HAT => 'O',
                _ => '.',
            };
            s.push(ch);
        }
        let m = if (self.voice_mutes & 12) != 0 {
            "MT"
        } else {
            "ON"
        };
        s.push_str("] ");
        s.push_str(m);
        s.push_str("  ");
        to_screen_codes_32(&s)
    }

    pub fn prod_row_codes(&self) -> [u8; HUD_WIDTH] {
        let st = match self.prod_status {
            PROD_IDLE => "IDLE",
            PROD_STEP => "STEP",
            PROD_COMM => "COMM",
            PROD_LATE => "LATE",
            PROD_STAL => "STAL",
            PROD_REJ => "REJ ",
            PROD_UNDO => "UNDO",
            PROD_KEEP => "KEEP",
            PROD_STOP => "STOP",
            _ => "DONE",
        };
        let line = format!(
            "PROD:{st} OP:{} ED:{:02} ATT:{:02}/16  ",
            self.last_commit_op & 7,
            self.meaningful_edits % 100,
            self.attempts_used % 100
        );
        to_screen_codes_32(&line)
    }

    pub fn arc_row_codes(&self) -> [u8; HUD_WIDTH] {
        let arc = if self.brief == BRIEF_SLOW_TENSION {
            "ARC:[IIIILLLLTTTTRRRR] "
        } else {
            "ARC:[IIIILLLLBBBBRRRR] "
        };
        let line = format!(
            "{arc}S{} L{} K{} ",
            self.rej_stale.min(9),
            self.rej_late.min(9),
            self.rej_lock.min(9)
        );
        to_screen_codes_32(&line)
    }
}

/// Summary metrics for three-way producer comparison (AUTHORED vs RULES vs NATIVE).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeSummary {
    pub engine: u8,
    pub motif: u8,
    pub brief: u8,
    pub style: u8,
    pub sid_model: u8,
    pub seed: u8,
    pub finished: bool,
    pub attempts_used: u8,
    pub accepted_edits: u8,
    pub meaningful_edits: u8,
    pub rej_stale: u8,
    pub rej_late: u8,
    pub rej_lock: u8,
    pub total_sid_writes: usize,
    pub sid_sha256: String,
    pub bar_v1_hits: [u8; BARS_PER_TAKE],
    pub bar_v2_hits: [u8; BARS_PER_TAKE],
    pub bar_v3_hits: [u8; BARS_PER_TAKE],
    pub mean_accent_fc: u32,
    pub mean_normal_fc: u32,
}

/// Run a complete 16-bar hands-off take in the pure-Rust reference oracle.
pub fn run_reference_take(
    engine: u8,
    motif: u8,
    brief: u8,
    style: u8,
    sid_model: u8,
    seed: u8,
) -> TakeSummary {
    let mut s = NightShiftSid {
        engine,
        motif: motif & 3,
        brief: brief & 1,
        style: style & 1,
        sid_model: sid_model & 1,
        seed: seed & 7,
        ..Default::default()
    };
    s.key(b'A');
    for _ in 0..TICKS_PER_TAKE {
        s.key(b'W');
    }
    let mean_acc = if s.accented_fc_samples.is_empty() {
        0
    } else {
        s.accented_fc_samples
            .iter()
            .map(|&v| u32::from(v))
            .sum::<u32>()
            / s.accented_fc_samples.len() as u32
    };
    let mean_norm = if s.unaccented_fc_samples.is_empty() {
        0
    } else {
        s.unaccented_fc_samples
            .iter()
            .map(|&v| u32::from(v))
            .sum::<u32>()
            / s.unaccented_fc_samples.len() as u32
    };
    TakeSummary {
        engine,
        motif: s.motif,
        brief: s.brief,
        style: s.style,
        sid_model: s.sid_model,
        seed: s.seed,
        finished: s.finished == 1,
        attempts_used: s.attempts_used,
        accepted_edits: s.accepted_edits,
        meaningful_edits: s.meaningful_edits,
        rej_stale: s.rej_stale,
        rej_late: s.rej_late,
        rej_lock: s.rej_lock,
        total_sid_writes: s.sid_trace.len(),
        sid_sha256: sid_trace_sha256(&s.sid_trace),
        bar_v1_hits: s.bar_v1_hits,
        bar_v2_hits: s.bar_v2_hits,
        bar_v3_hits: s.bar_v3_hits,
        mean_accent_fc: mean_acc,
        mean_normal_fc: mean_norm,
    }
}
