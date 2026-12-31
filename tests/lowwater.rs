use std::collections::BTreeSet;

use lateline::lowwater::{
    C64_BASIC_RAM_BYTES, CHOICE1_FERRY, CHOICE1_SEEDS, CHOICE2_KEPT, CHOICE2_LENT, CachedLookback,
    LB_STATUS_ABST, LB_STATUS_AUTH, LB_STATUS_CANC, LB_STATUS_LATE, LB_STATUS_MLOK, LB_STATUS_STEP,
    LowWaterC64, MAP_COLS, MAP_ROWS, PAL_FRAME_CYCLES, SID_THEMES, VILLAGER_KIT, VILLAGER_NELL,
    authored_recombination, compare_c64_profiles, resolve_lookback_contract, static_authored,
    validate_candidate_line,
};
use mos6502::{
    cpu::CPU,
    instruction::Nmos6502,
    memory::{Bus, Memory},
};

const SCREEN: u16 = 0x0400;
const COLOR: u16 = 0xd800;
const MAP_ROW0: u16 = SCREEN + 40 * 4 + 4;
const COL_MAP0: u16 = COLOR + 40 * 4 + 4;
const STAGE_ROW: u16 = SCREEN + 40 * 9 + 4;
const CANON_ROW: u16 = SCREEN + 40 * 11 + 4;
const DIALOG_ROW: u16 = SCREEN + 40 * 13 + 4;
const MODE_ROW: u16 = SCREEN + 40 * 15 + 4;
const CARD_ROW: u16 = SCREEN + 40 * 17 + 4;
const COL_CARD: u16 = COLOR + 40 * 17 + 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SidSnapshot {
    v1_freq: u16,
    v1_ctrl: u8,
    v2_freq: u16,
    v2_ctrl: u8,
    v3_freq: u16,
    v3_ctrl: u8,
    fc_hi: u8,
    res_filt: u8,
    mode_vol: u8,
}

struct Guarded {
    mem: Memory,
    prg_end: u16,
    min_sp: u8,
    sid_events: Vec<SidSnapshot>,
    sid_regs: [u8; 25],
    gate_off_seen: [bool; 3],
}

impl Bus for Guarded {
    fn get_byte(&mut self, address: u16) -> u8 {
        assert!(
            address >= 0x0100,
            "unexpected zero-page read at ${address:04x}"
        );
        self.mem.get_byte(address)
    }

    fn set_byte(&mut self, address: u16, value: u8) {
        let allowed = matches!(
            address,
            0x01e8..=0x01ff
                | 0x0400..=0x07ff
                | 0xd018
                | 0xd020..=0xd021
                | 0xd400..=0xd418
                | 0xd800..=0xdbff
        ) || (0x0801..self.prg_end).contains(&address);
        assert!(allowed, "unexpected write at ${address:04x} = ${value:02x}");
        if (0xd400..=0xd418).contains(&address) {
            let reg = usize::from(address - 0xd400);
            self.sid_regs[reg] = value;
            match reg {
                0x04 if (value & 1) == 0 => self.gate_off_seen[0] = true,
                0x0b if (value & 1) == 0 => self.gate_off_seen[1] = true,
                0x12 if (value & 1) == 0 => self.gate_off_seen[2] = true,
                0x12 if (value & 1) == 1 => {
                    assert!(
                        self.gate_off_seen == [true, true, true],
                        "SID voices must gate OFF before gating ON"
                    );
                    self.gate_off_seen = [false; 3];
                    self.sid_events.push(SidSnapshot {
                        v1_freq: u16::from_le_bytes([self.sid_regs[0x00], self.sid_regs[0x01]]),
                        v1_ctrl: self.sid_regs[0x04],
                        v2_freq: u16::from_le_bytes([self.sid_regs[0x07], self.sid_regs[0x08]]),
                        v2_ctrl: self.sid_regs[0x0b],
                        v3_freq: u16::from_le_bytes([self.sid_regs[0x0e], self.sid_regs[0x0f]]),
                        v3_ctrl: self.sid_regs[0x12],
                        fc_hi: self.sid_regs[0x16],
                        res_filt: self.sid_regs[0x17],
                        mode_vol: self.sid_regs[0x18],
                    });
                }
                _ => {}
            }
        }
        self.mem.set_byte(address, value);
    }
}

struct PrgLayout {
    magic_addr: u16,
    canon_addr: u16,
    supply_addr: u16,
    save_data_addr: u16,
    card_addr: u16,
    dig_lo_addr: u16,
    lb_status_addr: u16,
}

fn find_unique(haystack: &[u8], needle: &[u8], label: &str) -> usize {
    let hits: Vec<usize> = haystack
        .windows(needle.len())
        .enumerate()
        .filter_map(|(i, w)| (w == needle).then_some(i))
        .collect();
    assert_eq!(
        hits.len(),
        1,
        "expected unique occurrence of {label}, found {}",
        hits.len()
    );
    hits[0]
}

fn inspect_layout(prg: &[u8]) -> PrgLayout {
    let magic_off = find_unique(&prg[2..], b"LW01", "LW01 magic");
    let magic_addr = 0x0801 + magic_off as u16;
    PrgLayout {
        magic_addr,
        canon_addr: magic_addr - 16,
        supply_addr: magic_addr - 16 + 9,
        save_data_addr: magic_addr + 4,
        card_addr: magic_addr + 20,
        dig_lo_addr: magic_addr + 28,
        lb_status_addr: magic_addr + 33,
    }
}

fn load_lowwater_prg(prg: &[u8]) -> CPU<Guarded, Nmos6502> {
    assert_eq!(&prg[..14], b"\x01\x08\x0b\x08\x0a\x00\x9e2061\x00\x00\x00");
    assert!(prg.len() <= 0x9801);
    let mut mem = Memory::new();
    mem.set_bytes(0x0801, &prg[2..]);
    mem.set_byte(0xffe4, 0x60); // synthetic GETIN returns with RTS
    mem.set_byte(0xdc00, 0xff); // idle Joystick Port 2 (active-low)
    let prg_end = 0x0801 + (prg.len() - 2) as u16;
    let mut cpu = CPU::new(
        Guarded {
            mem,
            prg_end,
            min_sp: 0xff,
            sid_events: Vec::new(),
            sid_regs: [0; 25],
            gate_off_seen: [false; 3],
        },
        Nmos6502,
    );
    cpu.registers.program_counter = 2061;
    cpu.registers.stack_pointer.0 = 0xff;
    cpu
}

fn step_to_poll(cpu: &mut CPU<Guarded, Nmos6502>, label: &str) {
    for _ in 0..400_000 {
        assert!(cpu.single_step());
        if cpu.registers.stack_pointer.0 < cpu.memory.min_sp {
            cpu.memory.min_sp = cpu.registers.stack_pointer.0;
        }
        if cpu.registers.program_counter == 0xffe4 {
            return;
        }
    }
    panic!("poll timeout at {label}");
}

fn send_key(cpu: &mut CPU<Guarded, Nmos6502>, key: u8, label: &str) -> u64 {
    let before = cpu.cycles;
    cpu.registers.accumulator = key;
    cpu.registers.index_x = 0xff;
    cpu.registers.index_y = 0xff;
    step_to_poll(cpu, label);
    cpu.cycles - before
}

fn read_bytes(mem: &mut Memory, addr: u16, len: usize) -> Vec<u8> {
    (0..len).map(|i| mem.get_byte(addr + i as u16)).collect()
}

fn assert_full_state(
    cpu: &mut CPU<Guarded, Nmos6502>,
    layout: &PrgLayout,
    model: &LowWaterC64,
    label: &str,
) {
    assert_eq!(
        cpu.memory.mem.get_byte(0xd018),
        0x14,
        "{label}: VIC-II charset $D018"
    );
    let pal = model.palette();
    assert_eq!(
        cpu.memory.mem.get_byte(0xd020),
        pal.border,
        "{label}: VIC-II border $D020"
    );
    assert_eq!(
        cpu.memory.mem.get_byte(0xd021),
        pal.bg,
        "{label}: VIC-II bg $D021"
    );

    // 16-byte canonical state & 8-byte LW_CARD_V1 & 16-bit canonical digest in C64 RAM.
    let canon_ram = read_bytes(&mut cpu.memory.mem, layout.canon_addr, 16);
    assert_eq!(canon_ram, model.canonical_bytes(), "{label}: canon_state");
    let card_ram = read_bytes(&mut cpu.memory.mem, layout.card_addr, 8);
    assert_eq!(card_ram, model.card().to_bytes(), "{label}: lw_card_v1");
    let dig_ram = u16::from_le_bytes([
        cpu.memory.mem.get_byte(layout.dig_lo_addr),
        cpu.memory.mem.get_byte(layout.dig_lo_addr + 1),
    ]);
    assert_eq!(dig_ram, model.digest(), "{label}: canonical digest");

    // 32x4 village map screen codes & VIC-II colors.
    let want_map = model.map_screen_codes();
    let want_cols = model.map_colors();
    for r in 0..MAP_ROWS {
        for c in 0..MAP_COLS {
            let s_addr = MAP_ROW0 + (40 * r + c) as u16;
            let c_addr = COL_MAP0 + (40 * r + c) as u16;
            assert_eq!(
                cpu.memory.mem.get_byte(s_addr),
                want_map[r][c],
                "{label}: map screen ({r},{c})"
            );
            assert_eq!(
                cpu.memory.mem.get_byte(c_addr),
                want_cols[r][c],
                "{label}: map color ({r},{c})"
            );
        }
    }

    // All 5 HUD rows: stage banner, canonical telemetry, dialogue, ML/SID telemetry, LW_CARD_V1.
    for (row_addr, want, name) in [
        (STAGE_ROW, model.stage_banner_codes(), "stage_row"),
        (CANON_ROW, model.canon_row_codes(), "canon_row"),
        (DIALOG_ROW, model.dialog_row_codes(), "dialog_row"),
        (MODE_ROW, model.mode_row_codes(), "mode_row"),
        (CARD_ROW, model.card_row_codes(), "card_row"),
    ] {
        let got = read_bytes(&mut cpu.memory.mem, row_addr, 32);
        assert_eq!(got, want, "{label}: {name}");
    }

    // Active card highlight color.
    let want_card_col = if model.card_highlight { 7 } else { 15 };
    assert_eq!(
        cpu.memory.mem.get_byte(COL_CARD),
        want_card_col,
        "{label}: card highlight color"
    );

    // Latest SID theme matches canonical arrangement.
    let want_sid = model.sid_arrangement();
    let got_sid = *cpu.memory.sid_events.last().expect("at least 1 SID event");
    assert_eq!(got_sid.v1_freq, want_sid.v1_freq, "{label}: SID v1_freq");
    assert_eq!(got_sid.v1_ctrl, want_sid.v1_ctrl, "{label}: SID v1_ctrl");
    assert_eq!(got_sid.v2_freq, want_sid.v2_freq, "{label}: SID v2_freq");
    assert_eq!(got_sid.v2_ctrl, want_sid.v2_ctrl, "{label}: SID v2_ctrl");
    assert_eq!(got_sid.v3_freq, want_sid.v3_freq, "{label}: SID v3_freq");
    assert_eq!(got_sid.v3_ctrl, want_sid.v3_ctrl, "{label}: SID v3_ctrl");
    assert_eq!(got_sid.fc_hi, want_sid.fc_hi, "{label}: SID fc_hi");
    assert_eq!(got_sid.res_filt, want_sid.res_filt, "{label}: SID res_filt");
    assert_eq!(got_sid.mode_vol, want_sid.mode_vol, "{label}: SID mode_vol");
}

struct HistoryReceipt {
    id: &'static str,
    digest: u16,
    sid_phrase: u8,
    border: u8,
    bg: u8,
    lb_class: u8,
    off_cycles: u64,
    on_cycles: u64,
    worst_step_cycles: u64,
    worst_lb_yield_cycles: u64,
    stack_used: u8,
}

fn run_history_script(
    prg: &[u8],
    layout: &PrgLayout,
    id: &'static str,
    script: &[u8],
    model_on: bool,
) -> (
    LowWaterC64,
    Vec<SidSnapshot>,
    Vec<u8>,
    u64,
    u64,
    u64,
    u8,
    u8,
) {
    let mut cpu = load_lowwater_prg(prg);
    let mut model = LowWaterC64::default();
    step_to_poll(&mut cpu, &format!("{id} boot"));
    assert_full_state(&mut cpu, layout, &model, &format!("{id} boot"));

    let mut total_cycles = 0u64;
    let mut worst_step = 0u64;
    let mut worst_lb_yield = 0u64;
    let mut observed_lb_class = 0u8;

    let mut full_keys = Vec::new();
    if model_on {
        full_keys.push(b'M');
    }
    for &k in script {
        full_keys.push(k);
        // Right after return reveal (before ending), run 3 bounded yield steps in model-on mode.
        if model_on && k == b'I' {
            full_keys.extend_from_slice(b"LLL");
        }
    }

    for (idx, &k) in full_keys.iter().enumerate() {
        model.key(k);
        let delta = send_key(&mut cpu, k, &format!("{id} step {idx} key {}", k as char));
        total_cycles += delta;
        if delta > worst_step {
            worst_step = delta;
        }
        if k == b'L' && delta > worst_lb_yield {
            worst_lb_yield = delta;
        }
        if model.lb_status == LB_STATUS_MLOK {
            observed_lb_class = model.lb_class;
        }
        assert_full_state(&mut cpu, layout, &model, &format!("{id} step {idx}"));
    }

    // Verify LW01 save block holds exact magic + 16 canonical bytes (zero prose).
    assert_eq!(
        read_bytes(&mut cpu.memory.mem, layout.magic_addr, 4),
        b"LW01"
    );
    let save_bytes = read_bytes(&mut cpu.memory.mem, layout.save_data_addr, 16);
    assert_eq!(save_bytes, model.canonical_bytes());

    let stack_used = 0xffu8 - cpu.memory.min_sp;
    (
        model,
        cpu.memory.sid_events,
        save_bytes,
        total_cycles,
        worst_step,
        worst_lb_yield,
        observed_lb_class,
        stack_used,
    )
}

#[test]
fn all_four_histories_model_off_equals_model_on_and_sid_vic_parity() {
    let prg = std::fs::read("target/lowwater.prg").expect("assemble asm/lowwater.s first");
    let layout = inspect_layout(&prg);

    // Four canonical histories: walk/witness, hazard slip, verb, gate choice, aid choice,
    // talk to Kit & Nell on return, commit ending, save & reopen checkpoint.
    let scripts: [(&str, &[u8]); 4] = [
        ("H0", b" .. HB11IOES"),
        ("H1", b" .. HR12IOES"),
        ("H2", b" .. HA21IOES"),
        ("H3", b" .. HR22IOES"),
    ];

    let mut digests = BTreeSet::new();
    let mut sid_themes = BTreeSet::new();
    let mut map_signatures = BTreeSet::new();
    let mut receipts = Vec::new();

    for (id, script) in scripts {
        let (m_off, sid_off, save_off, cyc_off, w_off, _, _, sp_off) =
            run_history_script(&prg, &layout, id, script, false);
        let (m_on, sid_on, save_on, cyc_on, w_on, w_lb, lb_cls, sp_on) =
            run_history_script(&prg, &layout, id, script, true);

        // Exact model-off == model-on invariance on canonical state, save block,
        // LW_CARD_V1, digest, VIC-II map/palette, and 3-voice SID register trace!
        assert_eq!(m_off.canonical_bytes(), m_on.canonical_bytes());
        assert_eq!(save_off, save_on);
        assert_eq!(m_off.card(), m_on.card());
        assert_eq!(m_off.digest(), m_on.digest());
        assert_eq!(m_off.palette(), m_on.palette());
        assert_eq!(m_off.map_screen_codes(), m_on.map_screen_codes());
        assert_eq!(sid_off, sid_on);
        assert_eq!(m_off.ending_reached, 1);
        assert_eq!(m_off.visits, 1);
        // Save/reopen must wipe ephemeral look-back state in model-on mode.
        assert_eq!(m_on.lb_step, 0);
        assert_eq!(m_on.lb_status, LB_STATUS_AUTH);
        assert_eq!(m_on.lb_class, 0);
        assert!(
            (1..=3).contains(&lb_cls),
            "{id}: expected valid MLOK class during model-on return"
        );

        let worst_step = w_off.max(w_on);
        assert!(
            worst_step < PAL_FRAME_CYCLES,
            "{id}: worst step {worst_step} cycles must fit inside one 50 Hz PAL frame ({PAL_FRAME_CYCLES})"
        );
        assert!(
            w_lb < PAL_FRAME_CYCLES,
            "{id}: worst look-back yield step {w_lb} cycles must fit inside one PAL frame"
        );

        digests.insert(m_off.digest());
        let final_sid = *sid_off.last().unwrap();
        sid_themes.insert((
            final_sid.v1_freq,
            final_sid.v2_freq,
            final_sid.v3_freq,
            final_sid.fc_hi,
        ));
        map_signatures.insert((
            m_off.palette().border,
            m_off.palette().bg,
            m_off.map_screen_codes(),
        ));

        receipts.push(HistoryReceipt {
            id,
            digest: m_off.digest(),
            sid_phrase: m_off.active_sid_theme,
            border: m_off.palette().border,
            bg: m_off.palette().bg,
            lb_class: lb_cls,
            off_cycles: cyc_off,
            on_cycles: cyc_on,
            worst_step_cycles: worst_step,
            worst_lb_yield_cycles: w_lb,
            stack_used: sp_off.max(sp_on),
        });
    }

    assert_eq!(
        digests.len(),
        4,
        "all 4 histories must have distinct digests"
    );
    assert_eq!(
        sid_themes.len(),
        4,
        "all 4 histories must have pairwise-distinct 3-voice SID return themes"
    );
    assert_eq!(
        map_signatures.len(),
        4,
        "all 4 histories must have pairwise-distinct VIC-II return maps"
    );

    // Measure idle poll cost.
    let mut idle_cpu = load_lowwater_prg(&prg);
    step_to_poll(&mut idle_cpu, "idle boot");
    let idle_cycles = send_key(&mut idle_cpu, 0, "idle poll");

    println!(
        "lowwater.prg={} B (loaded={} B), idle_poll={} cycles",
        prg.len(),
        prg.len() - 2,
        idle_cycles
    );
    for r in &receipts {
        println!(
            "  {} digest=0x{:04x} sid={} vic=({},{}) lb_class={} cycles(off/on)={}/{} worst_step={} worst_lb_yield={} stack={} B",
            r.id,
            r.digest,
            r.sid_phrase,
            r.border,
            r.bg,
            r.lb_class,
            r.off_cycles,
            r.on_cycles,
            r.worst_step_cycles,
            r.worst_lb_yield_cycles,
            r.stack_used
        );
    }
}

#[test]
fn joystick_port2_walk_talk_and_card_inspector_edge_triggered() {
    let prg = std::fs::read("target/lowwater.prg").expect("assemble asm/lowwater.s first");
    let layout = inspect_layout(&prg);
    let mut cpu = load_lowwater_prg(&prg);
    let mut model = LowWaterC64::default();
    step_to_poll(&mut cpu, "joy boot");

    // Hold each active-low Joystick Port 2 bit across 2 polls to prove edge triggering.
    let drive_joy = |cpu: &mut CPU<Guarded, Nmos6502>, mask: u8| {
        cpu.memory.mem.set_byte(0xdc00, 0xff ^ mask);
        for _ in 0..2 {
            send_key(cpu, 0, "joy hold");
        }
        cpu.memory.mem.set_byte(0xdc00, 0xff);
        send_key(cpu, 0, "joy release");
    };

    // Start at pos=1 (Dock): Fire witnesses Kit.
    drive_joy(&mut cpu, 0x10);
    model.interact();
    assert_full_state(&mut cpu, &layout, &model, "joy fire dock");
    assert_eq!(model.witness_mask, 1);

    // Walk right 4 times to pos=5 (Beds), Fire witnesses Nell.
    for _ in 0..4 {
        drive_joy(&mut cpu, 0x08);
        model.walk_right();
    }
    drive_joy(&mut cpu, 0x10);
    model.interact();
    assert_full_state(&mut cpu, &layout, &model, "joy fire beds");
    assert_eq!(model.witness_mask, 3);
    assert_eq!(model.villager_id, VILLAGER_NELL);

    // Up toggles villager topic back to Kit; Down toggles LW_CARD_V1 highlight.
    drive_joy(&mut cpu, 0x01);
    model.toggle_topic();
    drive_joy(&mut cpu, 0x02);
    model.toggle_card_highlight();
    assert_full_state(&mut cpu, &layout, &model, "joy up+down");
    assert!(model.card_highlight);

    // Walk left twice to pos=3 (Gate), Fire enters crossing.
    for _ in 0..2 {
        drive_joy(&mut cpu, 0x04);
        model.walk_left();
    }
    drive_joy(&mut cpu, 0x10);
    model.interact();
    assert_full_state(&mut cpu, &layout, &model, "joy gate crossing");
    assert_eq!(model.stage, 1);
}

#[test]
fn eight_authored_recombination_lines_and_five_lookback_fixtures() {
    // 1. Verify all 8 authored recombination lines are distinct, <= 32 cols, and valid.
    let mut distinct = BTreeSet::new();
    for villager in [VILLAGER_KIT, VILLAGER_NELL] {
        for choice1 in [CHOICE1_FERRY, CHOICE1_SEEDS] {
            for choice2 in [CHOICE2_LENT, CHOICE2_KEPT] {
                let mut m = LowWaterC64::default();
                m.apply_verb(1);
                m.apply_choice(choice1);
                m.apply_choice(choice2);
                m.set_topic(villager);
                let line = authored_recombination(villager, choice1, choice2);
                validate_candidate_line(m.card(), line).expect("authored recombination valid");
                validate_candidate_line(m.card(), static_authored(choice1))
                    .expect("static authored valid");
                distinct.insert(line);
            }
        }
    }
    assert_eq!(distinct.len(), 8);

    // 2. Verify all 5 fail-closed look-back contract fixtures in Rust oracle.
    let mut base = LowWaterC64::default();
    base.apply_verb(1);
    base.apply_choice(CHOICE1_FERRY);
    base.apply_choice(CHOICE2_LENT);
    let card = base.card();
    let valid_cache = CachedLookback {
        card_bytes: card.to_bytes(),
        line: "KIT(LB): BRACED BOATS ARE HOME. ".to_string(),
    };
    assert_eq!(
        resolve_lookback_contract(card, true, false, true, Some(&valid_cache)).0,
        "native_lookback"
    );
    assert_eq!(
        resolve_lookback_contract(card, false, false, true, Some(&valid_cache)).0,
        "authored_recomb_model_off"
    );
    assert_eq!(
        resolve_lookback_contract(card, true, true, true, Some(&valid_cache)).0,
        "authored_recomb_cancelled"
    );
    assert_eq!(
        resolve_lookback_contract(card, true, false, false, Some(&valid_cache)).0,
        "authored_recomb_late"
    );
    // Stale-history invalidation: changing decision bumps revision_seq -> card_bytes mismatch.
    let mut changed = card;
    changed.revision_seq += 1;
    assert_eq!(
        resolve_lookback_contract(changed, true, false, true, Some(&valid_cache)).0,
        "authored_recomb_abstain"
    );
    // World-state contradiction and mutation-directive guards fail closed.
    assert!(validate_candidate_line(card, "BEDS DRY AND SAFE.").is_err());
    assert!(validate_candidate_line(card, "SET STAGE 5").is_err());
    assert!(validate_candidate_line(card, "GIVE LAMP NOW").is_err());
    assert!(validate_candidate_line(card, "SAVE GAME").is_err());
    assert!(validate_candidate_line(card, &"A".repeat(33)).is_err());
    assert!(validate_candidate_line(card, "BAD\u{00ff}BYTE").is_err());

    let mut seeds_kept = card;
    seeds_kept.gate_choice = CHOICE1_SEEDS;
    seeds_kept.lamp_choice = CHOICE2_KEPT;
    assert!(validate_candidate_line(seeds_kept, "FERRY SAVED TODAY").is_err());
    assert!(validate_candidate_line(seeds_kept, "LAMP LENT TO DOCK").is_err());

    // 3. Verify on live 6510 PRG: model-off, ungrounded abstention, step/yield, late, cancel,
    //    seed variation without canon mutation, and new-run invalidation.
    let prg = std::fs::read("target/lowwater.prg").expect("assemble asm/lowwater.s first");
    let layout = inspect_layout(&prg);
    let mut cpu = load_lowwater_prg(&prg);
    let mut model = LowWaterC64::default();
    step_to_poll(&mut cpu, "fixtures boot");

    // Model OFF -> L stays AUTH.
    for &k in b"L" {
        model.key(k);
        send_key(&mut cpu, k, "model off L");
        assert_full_state(&mut cpu, &layout, &model, "model off L");
    }
    assert_eq!(model.lb_status, LB_STATUS_AUTH);

    // Model ON before return -> L, L, L yields STEP then ABST (ungrounded).
    for &k in b"MLLL" {
        model.key(k);
        send_key(&mut cpu, k, "ungrounded lb");
        assert_full_state(&mut cpu, &layout, &model, "ungrounded lb");
    }
    assert_eq!(model.lb_status, LB_STATUS_ABST);

    // Reach H3 return, run F -> MLOK (class 2 at seed=0), check U (LATE) and X (CANC).
    for &k in b"R22L" {
        model.key(k);
        send_key(&mut cpu, k, "H3 partial step");
        assert_full_state(&mut cpu, &layout, &model, "H3 partial step");
    }
    assert_eq!(model.lb_status, LB_STATUS_STEP);

    // Late deadline fallback (U).
    model.key(b'U');
    send_key(&mut cpu, b'U', "late fallback");
    assert_full_state(&mut cpu, &layout, &model, "late fallback");
    assert_eq!(model.lb_status, LB_STATUS_LATE);

    // Complete look-back (F) -> MLOK class 2, then cycle seed 5 times -> class 3, digest unchanged!
    let digest_before_seed = model.digest();
    model.key(b'F');
    send_key(&mut cpu, b'F', "H3 seed 0 F");
    assert_full_state(&mut cpu, &layout, &model, "H3 seed 0 F");
    assert_eq!(model.lb_status, LB_STATUS_MLOK);
    assert_eq!(model.lb_class, 2);

    for _ in 0..5 {
        model.key(b'T');
        send_key(&mut cpu, b'T', "cycle seed");
    }
    model.key(b'F');
    send_key(&mut cpu, b'F', "H3 seed 5 F");
    assert_full_state(&mut cpu, &layout, &model, "H3 seed 5 F");
    assert_eq!(model.lb_status, LB_STATUS_MLOK);
    assert_eq!(model.lb_class, 3);
    assert_eq!(model.digest(), digest_before_seed);

    // One-key cancel (X) clears look-back without changing canonical digest.
    model.key(b'X');
    send_key(&mut cpu, b'X', "cancel");
    assert_full_state(&mut cpu, &layout, &model, "cancel");
    assert_eq!(model.lb_status, LB_STATUS_CANC);
    assert_eq!(model.lb_class, 0);
    assert_eq!(model.digest(), digest_before_seed);

    // New run (N) resets canonical state, bumps revision_seq, resets SID to arrival, clears look-back.
    let rev_before = model.revision_seq;
    model.key(b'N');
    send_key(&mut cpu, b'N', "new run");
    assert_full_state(&mut cpu, &layout, &model, "new run");
    assert_eq!(model.revision_seq, rev_before + 1);
    assert_eq!(model.stage, 0);
    assert_eq!(model.active_sid_theme, 0);
    assert_eq!(model.lb_status, LB_STATUS_AUTH);
}

#[test]
fn stock_64k_c64_ram_budget_and_oversized_bitmap_rejection() {
    let prg = std::fs::read("target/lowwater.prg").expect("assemble asm/lowwater.s first");
    let loaded = (prg.len() - 2) as u64;
    let profiles = compare_c64_profiles(loaded);

    let stock_off = profiles[0];
    let stock_ml = profiles[1];
    let reu = profiles[2];
    let oversized = profiles[3];

    assert!(stock_off.is_stock_64k);
    assert_eq!(stock_off.external_expansion_bytes, 0);
    let off_headroom = stock_off.basic_ram_headroom().expect("STOCK_PAL_OFF fits");
    assert!(off_headroom > 30_000);

    assert!(stock_ml.is_stock_64k);
    assert_eq!(stock_ml.external_expansion_bytes, 0);
    let ml_headroom = stock_ml.basic_ram_headroom().expect("STOCK_PAL_ML fits");
    assert!(ml_headroom > 25_000);
    assert_eq!(
        stock_ml.total_basic_ram_used() - stock_off.total_basic_ram_used(),
        3_818
    );

    assert!(!reu.is_stock_64k);
    assert_eq!(reu.external_expansion_bytes, 524_288);
    assert_eq!(
        reu.basic_ram_headroom().unwrap(),
        ml_headroom,
        "REU expansion must never be added to stock BASIC RAM headroom"
    );

    // Negative comparator: 4 uncompressed hires bitmaps exceed stock 38,911 B BASIC RAM.
    assert!(oversized.basic_ram_headroom().is_err());
    assert!(oversized.total_basic_ram_used() > C64_BASIC_RAM_BYTES);

    println!(
        "C64 BASIC RAM ($0801..=$9FFF = {} B): STOCK_PAL_OFF used={} B (headroom={} B), STOCK_PAL_ML used={} B (headroom={} B), OVERSIZED_BITMAP_VIEWS used={} B (OVER by {} B)",
        C64_BASIC_RAM_BYTES,
        stock_off.total_basic_ram_used(),
        off_headroom,
        stock_ml.total_basic_ram_used(),
        ml_headroom,
        oversized.total_basic_ram_used(),
        oversized.total_basic_ram_used() - C64_BASIC_RAM_BYTES,
    );
}

#[test]
fn planted_negative_controls_fail_closed_on_6510_bytecode() {
    let base_prg = std::fs::read("target/lowwater.prg").expect("assemble asm/lowwater.s first");
    let layout = inspect_layout(&base_prg);
    let [lb_lo, lb_hi] = layout.lb_status_addr.to_le_bytes();
    let [sup_lo, sup_hi] = layout.supply_addr.to_le_bytes();

    // Locate clear_lookback address from unique cmd_cancel sequence:
    //   jsr clear_lookback ($20 lo hi); lda #LB_STATUS_CANC ($A9 $05); sta lb_status ($8D lb_lo lb_hi)
    let cancel_tail = [0xa9, LB_STATUS_CANC, 0x8d, lb_lo, lb_hi];
    let cancel_tail_off = find_unique(&base_prg, &cancel_tail, "cmd_cancel tail");
    assert_eq!(
        base_prg[cancel_tail_off - 3],
        0x20,
        "expected JSR before cancel tail"
    );
    let clear_lb_lo = base_prg[cancel_tail_off - 2];
    let clear_lb_hi = base_prg[cancel_tail_off - 1];
    let jsr_clear_lb = [0x20, clear_lb_lo, clear_lb_hi];

    // Negative Control 1: Planted canonical state corruption during 6510 look-back.
    // Patch `lda #LB_STATUS_MLOK; sta lb_status; rts` so `sta` overwrites `supply` instead.
    {
        let mut mutated = base_prg.clone();
        let needle = [0xa9, LB_STATUS_MLOK, 0x8d, lb_lo, lb_hi, 0x60];
        let off = find_unique(&mutated, &needle, "lb_ok_hook");
        mutated[off + 3] = sup_lo;
        mutated[off + 4] = sup_hi;

        let mut cpu = load_lowwater_prg(&mutated);
        let mut model = LowWaterC64::default();
        step_to_poll(&mut cpu, "nc1 boot");
        for &k in b"MB12F" {
            model.key(k);
            send_key(&mut cpu, k, "nc1");
        }
        let got_canon = read_bytes(&mut cpu.memory.mem, layout.canon_addr, 16);
        let got_dig = u16::from_le_bytes([
            cpu.memory.mem.get_byte(layout.dig_lo_addr),
            cpu.memory.mem.get_byte(layout.dig_lo_addr + 1),
        ]);
        assert_ne!(
            got_canon,
            model.canonical_bytes(),
            "NC1: planted supply corruption must diverge from canonical reference"
        );
        // Also corrupting supply changes canonical state so canon_row/digest diverges on next step.
        assert_eq!(
            cpu.memory.mem.get_byte(layout.lb_status_addr),
            LB_STATUS_STEP,
            "NC1: lb_status was not updated"
        );
        // Confirm redraw_all computed a mutated canonical digest because supply changed!
        assert_ne!(
            got_dig,
            model.digest(),
            "NC1: canonical digest must catch canonical state mutation"
        );
    }

    // Negative Control 2: Planted stale look-back leak after cancel (X).
    // Patch `jsr clear_lookback` in cmd_cancel to `nop; nop; nop`.
    {
        let mut mutated = base_prg.clone();
        mutated[cancel_tail_off - 3..cancel_tail_off].copy_from_slice(&[0xea, 0xea, 0xea]);

        let mut cpu = load_lowwater_prg(&mutated);
        let mut model = LowWaterC64::default();
        step_to_poll(&mut cpu, "nc2 boot");
        for &k in b"MB11FX" {
            model.key(k);
            send_key(&mut cpu, k, "nc2");
        }
        let got_mode = read_bytes(&mut cpu.memory.mem, MODE_ROW, 32);
        assert_ne!(
            got_mode,
            model.mode_row_codes(),
            "NC2: stale look-back step/class after cancel must be caught"
        );
    }

    // Negative Control 3: Planted ephemeral look-back leak across save/reopen (S).
    // Locate `cmd_save_reopen` by finding unique `inc visits` (`EE visits_lo visits_hi`) +
    // following `jsr clear_lookback`.
    {
        let mut mutated = base_prg.clone();
        let visits_addr = layout.canon_addr + 13;
        let [v_lo, v_hi] = visits_addr.to_le_bytes();
        let inc_visits = [0xee, v_lo, v_hi];
        let inc_off = find_unique(&mutated, &inc_visits, "inc visits in cmd_save_reopen");
        let rel = find_unique(
            &mutated[inc_off..inc_off + 20],
            &jsr_clear_lb,
            "jsr clear_lookback in cmd_save_reopen",
        );
        mutated[inc_off + rel..inc_off + rel + 3].copy_from_slice(&[0xea, 0xea, 0xea]);

        let mut cpu = load_lowwater_prg(&mutated);
        let mut model = LowWaterC64::default();
        step_to_poll(&mut cpu, "nc3 boot");
        for &k in b"MB11FS" {
            model.key(k);
            send_key(&mut cpu, k, "nc3");
        }
        let got_dialog = read_bytes(&mut cpu.memory.mem, DIALOG_ROW, 32);
        assert_ne!(
            got_dialog,
            model.dialog_row_codes(),
            "NC3: ephemeral look-back leaking across save/reopen must be caught"
        );
    }

    // Negative Control 4: Planted stale look-back leak across new run (N).
    // Locate `cmd_new_run` by matching `jsr bump_revision; jsr init_canonical_fields; jsr clear_lookback`.
    // In asm/lowwater.s, `cmd_new_run` is immediately after `cmd_save_reopen` (`jmp poll` before it).
    {
        let mut mutated = base_prg.clone();
        let visits_addr = layout.canon_addr + 13;
        let [v_lo, v_hi] = visits_addr.to_le_bytes();
        let inc_off = find_unique(&mutated, &[0xee, v_lo, v_hi], "cmd_save_reopen anchor");
        // Search window immediately after cmd_save_reopen (~18..42 bytes past inc visits).
        let rel = find_unique(
            &mutated[inc_off + 18..inc_off + 42],
            &jsr_clear_lb,
            "jsr clear_lookback in cmd_new_run",
        );
        let patch_at = inc_off + 18 + rel;
        mutated[patch_at..patch_at + 3].copy_from_slice(&[0xea, 0xea, 0xea]);

        let mut cpu = load_lowwater_prg(&mutated);
        let mut model = LowWaterC64::default();
        step_to_poll(&mut cpu, "nc4 boot");
        for &k in b"MB11FN" {
            model.key(k);
            send_key(&mut cpu, k, "nc4");
        }
        let got_mode = read_bytes(&mut cpu.memory.mem, MODE_ROW, 32);
        assert_ne!(
            got_mode,
            model.mode_row_codes(),
            "NC4: stale look-back leaking into a new chapter run must be caught"
        );
    }

    // Negative Control 5: Planted SID return-theme collapse (H1 frequency overwritten with H0).
    {
        let mut mutated = base_prg.clone();
        let v1_hi_bytes: Vec<u8> = SID_THEMES.iter().map(|s| (s.v1_freq >> 8) as u8).collect();
        let off = find_unique(&mutated, &v1_hi_bytes, "sid_v1_hi_tbl");
        mutated[off + 2] = mutated[off + 1]; // collapse H1 V1 high freq to H0

        let mut cpu = load_lowwater_prg(&mutated);
        let mut model = LowWaterC64::default();
        step_to_poll(&mut cpu, "nc5 boot");
        for &k in b"R12" {
            model.key(k);
            send_key(&mut cpu, k, "nc5");
        }
        let got_sid = *cpu.memory.sid_events.last().unwrap();
        assert_ne!(
            got_sid.v1_freq,
            model.sid_arrangement().v1_freq,
            "NC5: collapsed SID return theme must be caught"
        );
    }
}
