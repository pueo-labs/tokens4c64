use std::collections::BTreeSet;

use lateline::nightshift::{
    BARS_PER_TAKE, BRIEF_DROP_REBUILD, BRIEF_SLOW_TENSION, C64_BASIC_RAM_BYTES, CAND_NONE,
    CAND_READY, ENGINE_AUTHORED, ENGINE_NATIVE, ENGINE_RULES, HUD_WIDTH, MAX_ATTEMPTS,
    NightShiftSid, PAL_USABLE_FRAME_CYCLES, PROD_DONE, PROD_KEEP, PROD_LATE, PROD_REJ, PROD_STAL,
    PROD_STOP, PROD_UNDO, SID_6581, SID_8580, STYLE_ACID, STYLE_ELECTRO, SidWrite, TICKS_PER_TAKE,
    compare_synth_profiles, run_reference_take, sid_trace_sha256,
};
use mos6502::{
    cpu::CPU,
    instruction::Nmos6502,
    memory::{Bus, Memory},
};

const SCREEN: u16 = 0x0400;
const MODE_ROW: u16 = SCREEN + 40 * 3 + 4;
const CLOCK_ROW: u16 = SCREEN + 40 * 4 + 4;
const FILTER_ROW: u16 = SCREEN + 40 * 5 + 4;
const LANE1_ROW: u16 = SCREEN + 40 * 7 + 4;
const LANE2_ROW: u16 = SCREEN + 40 * 8 + 4;
const LANE3_ROW: u16 = SCREEN + 40 * 9 + 4;
const PROD_ROW: u16 = SCREEN + 40 * 11 + 4;
const ARC_ROW: u16 = SCREEN + 40 * 12 + 4;

struct Guarded {
    mem: Memory,
    prg_end: u16,
    min_sp: u8,
    tick_counter: u32,
    sid_trace: Vec<SidWrite>,
    gate_off_seen: [bool; 3],
    gate_on: [bool; 3],
    master_vol: u8,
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
            let reg = (address - 0xd400) as u8;
            self.sid_trace.push(SidWrite {
                tick: self.tick_counter,
                reg,
                value,
            });
            match reg {
                0x04 => {
                    if (value & 1) == 0 {
                        self.gate_off_seen[0] = true;
                        self.gate_on[0] = false;
                    } else {
                        assert!(
                            self.gate_off_seen[0],
                            "SID V1 must gate OFF before gating ON"
                        );
                        self.gate_off_seen[0] = false;
                        self.gate_on[0] = true;
                    }
                }
                0x0b => {
                    if (value & 1) == 0 {
                        self.gate_off_seen[1] = true;
                        self.gate_on[1] = false;
                    } else {
                        assert!(
                            self.gate_off_seen[1],
                            "SID V2 must gate OFF before gating ON"
                        );
                        self.gate_off_seen[1] = false;
                        self.gate_on[1] = true;
                    }
                }
                0x12 => {
                    if (value & 1) == 0 {
                        self.gate_off_seen[2] = true;
                        self.gate_on[2] = false;
                    } else {
                        assert!(
                            self.gate_off_seen[2],
                            "SID V3 must gate OFF before gating ON"
                        );
                        self.gate_off_seen[2] = false;
                        self.gate_on[2] = true;
                    }
                }
                0x18 => {
                    self.master_vol = value & 0x0f;
                }
                _ => {}
            }
        }
        self.mem.set_byte(address, value);
    }
}

struct PrgLayout {
    state_addr: u16,
    session_id_addr: u16,
    bass_locked_addr: u16,
    undo_valid_addr: u16,
    prod_status_addr: u16,
    auto_active_addr: u16,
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
    let magic_off = find_unique(&prg[2..], b"NS01", "NS01 magic");
    let state_addr = 0x0801 + magic_off as u16 + 4;
    PrgLayout {
        state_addr,
        bass_locked_addr: state_addr + 8,
        auto_active_addr: state_addr + 10,
        session_id_addr: state_addr + 12,
        undo_valid_addr: state_addr + 20,
        prod_status_addr: state_addr + 22,
    }
}

fn load_nightshift_prg(prg: &[u8]) -> CPU<Guarded, Nmos6502> {
    assert_eq!(&prg[..14], b"\x01\x08\x0b\x08\x0a\x00\x9e2061\x00\x00\x00");
    assert!(prg.len() <= 0x9801);
    let mut mem = Memory::new();
    mem.set_bytes(0x0801, &prg[2..]);
    mem.set_byte(0xffe4, 0x60); // synthetic GETIN returns via RTS
    mem.set_byte(0xdc00, 0xff); // idle Joystick Port 2 (active-low)
    let prg_end = 0x0801 + (prg.len() - 2) as u16;
    let mut cpu = CPU::new(
        Guarded {
            mem,
            prg_end,
            min_sp: 0xff,
            tick_counter: 0,
            sid_trace: Vec::new(),
            gate_off_seen: [false; 3],
            gate_on: [false; 3],
            master_vol: 0,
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

fn send_key(
    cpu: &mut CPU<Guarded, Nmos6502>,
    model: &mut NightShiftSid,
    key: u8,
    label: &str,
) -> u64 {
    if key == b'W' && model.auto_active != 0 && model.finished == 0 {
        cpu.memory.tick_counter += 1;
    }
    model.key(key);
    let before = cpu.cycles;
    cpu.registers.accumulator = key;
    cpu.registers.index_x = 0xff;
    cpu.registers.index_y = 0xff;
    step_to_poll(cpu, label);
    cpu.cycles - before
}

fn send_joy(
    cpu: &mut CPU<Guarded, Nmos6502>,
    model: &mut NightShiftSid,
    joy_byte: u8,
    edge_mask: u8,
    label: &str,
) -> u64 {
    if edge_mask != 0 {
        model.joy_edge(edge_mask);
    }
    cpu.memory.mem.set_byte(0xdc00, joy_byte);
    let before = cpu.cycles;
    cpu.registers.accumulator = 0;
    cpu.registers.index_x = 0xff;
    cpu.registers.index_y = 0xff;
    step_to_poll(cpu, label);
    cpu.cycles - before
}

fn read_bytes(mem: &mut Memory, addr: u16, len: usize) -> Vec<u8> {
    (0..len).map(|i| mem.get_byte(addr + i as u16)).collect()
}

fn assert_full_parity(
    cpu: &mut CPU<Guarded, Nmos6502>,
    layout: &PrgLayout,
    model: &NightShiftSid,
    label: &str,
) {
    assert_eq!(
        cpu.memory.mem.get_byte(0xd018),
        0x14,
        "{label}: VIC-II charset $D018"
    );
    assert_eq!(
        cpu.memory.mem.get_byte(0xd020),
        0x00,
        "{label}: VIC-II border $D020"
    );
    assert_eq!(
        cpu.memory.mem.get_byte(0xd021),
        0x00,
        "{label}: VIC-II bg $D021"
    );

    let ram_state = read_bytes(&mut cpu.memory.mem, layout.state_addr, 48);
    assert_eq!(
        ram_state,
        model.state_bytes(),
        "{label}: 48-byte NS01 RAM state mismatch"
    );

    for (addr, want, name) in [
        (MODE_ROW, model.mode_row_codes(), "mode_row"),
        (CLOCK_ROW, model.clock_row_codes(), "clock_row"),
        (FILTER_ROW, model.filter_row_codes(), "filter_row"),
        (LANE1_ROW, model.lane_v1_codes(), "lane1_row"),
        (LANE2_ROW, model.lane_v2_codes(), "lane2_row"),
        (LANE3_ROW, model.lane_v3_codes(), "lane3_row"),
        (PROD_ROW, model.prod_row_codes(), "prod_row"),
        (ARC_ROW, model.arc_row_codes(), "arc_row"),
    ] {
        let got = read_bytes(&mut cpu.memory.mem, addr, HUD_WIDTH);
        assert_eq!(got, want, "{label}: HUD {name} mismatch");
    }

    assert_eq!(
        cpu.memory.sid_trace, model.sid_trace,
        "{label}: SID register trace mismatch"
    );
}

#[derive(Clone, Copy)]
struct TakeConfig {
    engine: u8,
    motif: u8,
    brief: u8,
    style: u8,
    sid_model: u8,
    seed: u8,
}

fn configure_on_6510(cpu: &mut CPU<Guarded, Nmos6502>, model: &mut NightShiftSid, cfg: TakeConfig) {
    while model.engine != cfg.engine {
        send_key(cpu, model, b'E', "set engine");
    }
    while model.motif != cfg.motif {
        send_key(cpu, model, b'T', "set motif");
    }
    if model.brief != cfg.brief {
        send_key(cpu, model, b'P', "set brief");
    }
    if model.style != cfg.style {
        send_key(cpu, model, b'G', "set style");
    }
    if model.sid_model != cfg.sid_model {
        send_key(cpu, model, b'F', "set sid_model");
    }
    while model.seed != cfg.seed {
        send_key(cpu, model, b'S', "set seed");
    }
}

fn replay_full_take_on_6510(
    prg: &[u8],
    layout: &PrgLayout,
    cfg: TakeConfig,
) -> (NightShiftSid, u64, u64, u8, String) {
    let mut cpu = load_nightshift_prg(prg);
    let mut model = NightShiftSid::default();
    step_to_poll(&mut cpu, "boot");
    assert_full_parity(&mut cpu, layout, &model, "boot");
    assert_eq!(
        cpu.memory.gate_on, [false; 3],
        "boot must have zero stuck notes"
    );
    assert_eq!(cpu.memory.master_vol, 0, "boot must silence master vol");

    let idle_cycles = send_key(&mut cpu, &mut model, 0, "idle poll");

    configure_on_6510(&mut cpu, &mut model, cfg);
    assert_full_parity(&mut cpu, layout, &model, "configured");

    // Press Auto once and run hands-off through all 16 bars (256 16th-note ticks).
    send_key(&mut cpu, &mut model, b'A', "start auto");
    let mut worst_tick = 0u64;
    for t in 0..TICKS_PER_TAKE {
        let c = send_key(&mut cpu, &mut model, b'W', &format!("tick {t}"));
        if c > worst_tick {
            worst_tick = c;
        }
        if t % 16 == 0 || t == TICKS_PER_TAKE - 1 {
            assert_full_parity(&mut cpu, layout, &model, &format!("tick {t}"));
        }
    }

    assert_eq!(model.finished, 1, "take must finish at bar 16");
    assert_eq!(model.auto_active, 0, "auto must stop on completion");
    assert_eq!(model.prod_status, PROD_DONE);
    assert!(model.attempts_used <= MAX_ATTEMPTS);
    assert_eq!(
        cpu.memory.gate_on, [false; 3],
        "zero stuck notes after bar 16 completion"
    );
    assert_eq!(
        cpu.memory.master_vol, 0,
        "master volume must be 0 after bar 16 completion"
    );

    let sha = sid_trace_sha256(&cpu.memory.sid_trace);
    let peak_stack = 0xffu8.wrapping_sub(cpu.memory.min_sp);
    (model, idle_cycles, worst_tick, peak_stack, sha)
}

#[test]
fn full_hands_off_three_way_parity_and_held_out_motifs() {
    let prg = std::fs::read("target/nightshift.prg").expect("assemble target/nightshift.prg");
    let layout = inspect_layout(&prg);

    println!(
        "\nNight Shift SID PRG: {} B total ({} B loaded at $0801..${:04X})",
        prg.len(),
        prg.len() - 2,
        0x0801 + prg.len() - 3
    );

    let mut global_worst_tick = 0u64;
    let mut global_idle = 0u64;
    let mut global_stack = 0u8;
    let mut trace_hashes = BTreeSet::new();

    // Three-way comparison (AUTHORED vs RULES vs NATIVE) across all 4 motif families
    // (M0, M1 dev + M2, M3 held-out) and both briefs (SLOW TENSION vs DROP REBUILD).
    for motif in 0..4u8 {
        for brief in [BRIEF_SLOW_TENSION, BRIEF_DROP_REBUILD] {
            let mut engine_hashes = Vec::new();
            for engine in [ENGINE_AUTHORED, ENGINE_RULES, ENGINE_NATIVE] {
                let cfg = TakeConfig {
                    engine,
                    motif,
                    brief,
                    style: STYLE_ACID,
                    sid_model: SID_6581,
                    seed: motif,
                };
                let (m, idle, worst, stack, sha) = replay_full_take_on_6510(&prg, &layout, cfg);
                let ref_sum = run_reference_take(engine, motif, brief, STYLE_ACID, SID_6581, motif);
                assert_eq!(sha, ref_sum.sid_sha256);
                assert!(ref_sum.finished);
                global_idle = idle;
                global_worst_tick = global_worst_tick.max(worst);
                global_stack = global_stack.max(stack);
                engine_hashes.push(sha.clone());
                trace_hashes.insert(sha.clone());

                if engine == ENGINE_AUTHORED {
                    assert_eq!(m.meaningful_edits, 0);
                } else {
                    assert!(
                        m.meaningful_edits >= 3,
                        "engine={engine} motif={motif} brief={brief} should make meaningful edits"
                    );
                }

                println!(
                    "  M{motif} brief={} eng={} edits={:2} att={:2}/16 writes={:4} worst={:5}cy sha={}..",
                    brief,
                    engine,
                    m.meaningful_edits,
                    m.attempts_used,
                    m.sid_trace.len(),
                    worst,
                    &sha[..12]
                );
            }
            // RULES and NATIVE must each diverge cleanly from AUTHORED baseline on the same motif/brief.
            assert_ne!(engine_hashes[0], engine_hashes[1]);
            assert_ne!(engine_hashes[0], engine_hashes[2]);
        }
    }

    // Also verify Electro + 8580 full hands-off replay + clean second take after DONE.
    let mut cpu = load_nightshift_prg(&prg);
    let mut model = NightShiftSid::default();
    step_to_poll(&mut cpu, "boot electro");
    configure_on_6510(
        &mut cpu,
        &mut model,
        TakeConfig {
            engine: ENGINE_NATIVE,
            motif: 2,
            brief: BRIEF_DROP_REBUILD,
            style: STYLE_ELECTRO,
            sid_model: SID_8580,
            seed: 5,
        },
    );
    send_key(&mut cpu, &mut model, b' ', "start take 1 via SPACE");
    for _ in 0..TICKS_PER_TAKE {
        let c = send_key(&mut cpu, &mut model, b'W', "take 1 tick");
        global_worst_tick = global_worst_tick.max(c);
    }
    assert_eq!(model.finished, 1);
    assert_full_parity(&mut cpu, &layout, &model, "electro 8580 take 1 done");

    // Pressing SPACE/A after DONE launches a clean second 16-bar take automatically.
    send_key(&mut cpu, &mut model, 13, "start take 2 via RETURN");
    assert_eq!(model.cur_bar, 0);
    assert_eq!(model.finished, 0);
    assert_eq!(model.auto_active, 1);
    for _ in 0..TICKS_PER_TAKE {
        let c = send_key(&mut cpu, &mut model, b'W', "take 2 tick");
        global_worst_tick = global_worst_tick.max(c);
    }
    assert_eq!(model.finished, 1);
    assert_eq!(cpu.memory.gate_on, [false; 3]);
    assert_full_parity(&mut cpu, &layout, &model, "electro 8580 take 2 done");

    assert!(
        global_worst_tick < PAL_USABLE_FRAME_CYCLES,
        "worst tick {} cycles must stay below one usable PAL frame ({} cycles)",
        global_worst_tick,
        PAL_USABLE_FRAME_CYCLES
    );
    assert!(
        global_worst_tick < 10_000,
        "worst tick {} cycles exceeded 10,000-cycle target",
        global_worst_tick
    );
    assert_eq!(
        trace_hashes.len(),
        24,
        "all 24 M0..M3 x brief x engine takes must have distinct SID traces"
    );

    println!(
        "  Summary: idle={} cy, worst_tick={} cy (< {:.1}% usable PAL frame), peak_stack={} B, unique_traces={}",
        global_idle,
        global_worst_tick,
        (global_worst_tick as f64) * 100.0 / (PAL_USABLE_FRAME_CYCLES as f64),
        global_stack,
        trace_hashes.len()
    );
}

#[test]
fn contrasting_briefs_change_section_shape_and_sid_profiles_differ() {
    let prg = std::fs::read("target/nightshift.prg").expect("assemble target/nightshift.prg");
    let layout = inspect_layout(&prg);

    // 1. Same notes/motif/style/seed/SID, contrasting brief: SLOW TENSION vs DROP REBUILD.
    for motif in 0..4u8 {
        let (slow, _, _, _, slow_sha) = replay_full_take_on_6510(
            &prg,
            &layout,
            TakeConfig {
                engine: ENGINE_NATIVE,
                motif,
                brief: BRIEF_SLOW_TENSION,
                style: STYLE_ACID,
                sid_model: SID_6581,
                seed: 1,
            },
        );
        let (drop, _, _, _, drop_sha) = replay_full_take_on_6510(
            &prg,
            &layout,
            TakeConfig {
                engine: ENGINE_NATIVE,
                motif,
                brief: BRIEF_DROP_REBUILD,
                style: STYLE_ACID,
                sid_model: SID_6581,
                seed: 1,
            },
        );
        assert_ne!(slow_sha, drop_sha);

        // Verify structural section-shape contrast (NOT only cutoff!):
        // In bars 8..11: SLOW TENSION runs full 3-voice tension (V3 active, full bass),
        // while DROP REBUILD drops percussion completely (V3 = 0) and thins bass to half-time.
        let slow_b8_11_v3: u32 = slow.bar_v3_hits[8..12].iter().map(|&x| u32::from(x)).sum();
        let drop_b8_11_v3: u32 = drop.bar_v3_hits[8..12].iter().map(|&x| u32::from(x)).sum();
        let slow_b8_11_v1: u32 = slow.bar_v1_hits[8..12].iter().map(|&x| u32::from(x)).sum();
        let drop_b8_11_v1: u32 = drop.bar_v1_hits[8..12].iter().map(|&x| u32::from(x)).sum();
        assert!(
            slow_b8_11_v3 >= 24,
            "SLOW TENSION bars 8..11 must have active percussion, got {slow_b8_11_v3}"
        );
        assert_eq!(
            drop_b8_11_v3, 0,
            "DROP REBUILD bars 8..11 must drop percussion to 0"
        );
        assert!(
            drop_b8_11_v1 < slow_b8_11_v1 / 2,
            "DROP REBUILD bars 8..11 must thin bass structurally ({drop_b8_11_v1} vs {slow_b8_11_v1})"
        );
        // And bars 12..15 rebuild percussion back to full drive!
        let drop_b12_15_v3: u32 = drop.bar_v3_hits[12..16].iter().map(|&x| u32::from(x)).sum();
        assert!(
            drop_b12_15_v3 >= 24,
            "DROP REBUILD bars 12..15 must rebuild percussion, got {drop_b12_15_v3}"
        );
    }

    // 2. Declared SID model differentiation (6581 vs 8580) + planned accents read on BOTH chips.
    for sid_model in [SID_6581, SID_8580] {
        let sum = run_reference_take(
            ENGINE_NATIVE,
            0,
            BRIEF_SLOW_TENSION,
            STYLE_ELECTRO,
            sid_model,
            2,
        );
        assert!(
            sum.mean_accent_fc >= sum.mean_normal_fc + 25,
            "planned accents must produce a clear cutoff jump on SID model {sid_model}: acc={} norm={}",
            sum.mean_accent_fc,
            sum.mean_normal_fc
        );
    }
    let (_, _, _, _, sha_6581) = replay_full_take_on_6510(
        &prg,
        &layout,
        TakeConfig {
            engine: ENGINE_NATIVE,
            motif: 0,
            brief: BRIEF_SLOW_TENSION,
            style: STYLE_ELECTRO,
            sid_model: SID_6581,
            seed: 2,
        },
    );
    let (_, _, _, _, sha_8580) = replay_full_take_on_6510(
        &prg,
        &layout,
        TakeConfig {
            engine: ENGINE_NATIVE,
            motif: 0,
            brief: BRIEF_SLOW_TENSION,
            style: STYLE_ELECTRO,
            sid_model: SID_8580,
            seed: 2,
        },
    );
    assert_ne!(
        sha_6581, sha_8580,
        "6581 and 8580 profiles must never collapse onto identical filter registers"
    );
}

#[test]
fn autopilot_contract_stop_stale_late_undo_keep_bass_lock_and_mutes() {
    let prg = std::fs::read("target/nightshift.prg").expect("assemble target/nightshift.prg");
    let layout = inspect_layout(&prg);

    let mut cpu = load_nightshift_prg(&prg);
    let mut model = NightShiftSid::default();
    step_to_poll(&mut cpu, "boot");

    // 1. Edge-triggered Joystick Port 2: Up=style, Down=brief, Right/Left=motif, Fire=master mute.
    send_joy(&mut cpu, &mut model, 0xfe, 0x01, "joy up -> ELECTRO");
    assert_eq!(model.style, STYLE_ELECTRO);
    send_joy(&mut cpu, &mut model, 0xfe, 0x00, "joy up held (ignored)");
    assert_eq!(model.style, STYLE_ELECTRO);
    send_joy(&mut cpu, &mut model, 0xff, 0x00, "joy release");
    send_joy(&mut cpu, &mut model, 0xfd, 0x02, "joy down -> DROP");
    assert_eq!(model.brief, BRIEF_DROP_REBUILD);
    send_joy(&mut cpu, &mut model, 0xff, 0x00, "joy release");
    send_joy(&mut cpu, &mut model, 0xf7, 0x08, "joy right -> M1");
    assert_eq!(model.motif, 1);
    send_joy(&mut cpu, &mut model, 0xff, 0x00, "joy release");
    send_joy(&mut cpu, &mut model, 0xfb, 0x04, "joy left -> M0");
    assert_eq!(model.motif, 0);
    send_joy(&mut cpu, &mut model, 0xff, 0x00, "joy release");
    send_joy(
        &mut cpu,
        &mut model,
        0xef,
        0x10,
        "joy fire -> master mute ON",
    );
    assert_eq!(model.voice_mutes & 8, 8);
    assert_eq!(cpu.memory.gate_on, [false; 3]);
    send_joy(&mut cpu, &mut model, 0xff, 0x00, "joy release");
    send_joy(
        &mut cpu,
        &mut model,
        0xef,
        0x10,
        "joy fire -> master mute OFF",
    );
    assert_eq!(model.voice_mutes & 8, 0);
    send_joy(&mut cpu, &mut model, 0xff, 0x00, "joy release");
    assert_full_parity(&mut cpu, &layout, &model, "after joystick controls");

    // 2. Per-voice immediate mutes (1/2/3) silence target voice without stopping clock.
    send_key(&mut cpu, &mut model, b'G', "back to ACID");
    send_key(&mut cpu, &mut model, b'P', "back to SLOW");
    send_key(&mut cpu, &mut model, b'A', "start auto");
    send_key(&mut cpu, &mut model, b'W', "bar 0 step 0 (V1+V3 active)");
    assert!(cpu.memory.gate_on[0], "V1 should be gated ON");
    send_key(&mut cpu, &mut model, b'1', "mute V1 immediately");
    assert!(
        !cpu.memory.gate_on[0],
        "V1 mute must gate OFF V1 immediately"
    );
    send_key(&mut cpu, &mut model, b'1', "unmute V1");
    assert_full_parity(&mut cpu, &layout, &model, "after voice mute");

    // 3. Complete 8 slices so NATIVE producer reaches CAND_READY, then test Stop (X) + stale edit!
    for _ in 0..8 {
        send_key(&mut cpu, &mut model, b'W', "advance producer slices");
    }
    assert_eq!(
        model.cand_state, CAND_READY,
        "candidate must be READY by step 9"
    );
    let pre_stop_session = model.session_id;
    let pre_stop_arr = model.arr;
    send_key(&mut cpu, &mut model, b'X', "STOP while candidate READY");
    assert_eq!(model.auto_active, 0);
    assert_eq!(model.prod_status, PROD_STOP);
    assert_eq!(model.session_id, pre_stop_session.wrapping_add(1));
    assert_eq!(
        cpu.memory.gate_on, [false; 3],
        "Stop must leave zero stuck notes"
    );
    assert_eq!(cpu.memory.master_vol, 0, "Stop must mute volume");

    // Resume Auto and tick to bar 1 downbeat: pre-Stop candidate MUST be rejected as STALE!
    send_key(&mut cpu, &mut model, b'A', "resume after Stop");
    while model.cur_bar == 0 {
        send_key(&mut cpu, &mut model, b'W', "finish bar 0");
    }
    send_key(
        &mut cpu,
        &mut model,
        b'W',
        "bar 1 downbeat checks stale candidate",
    );
    assert_eq!(
        model.rej_stale, 1,
        "stale post-Stop candidate must be rejected"
    );
    assert_eq!(model.prod_status, PROD_STAL);
    assert_eq!(
        model.arr, pre_stop_arr,
        "stale candidate must not alter arrangement"
    );
    assert_full_parity(&mut cpu, &layout, &model, "after stale rejection");

    // 4. Advance bar 1 -> bar 2 downbeat so a fresh NATIVE candidate commits atomically, then Undo (U)!
    while model.cur_bar == 1 {
        send_key(&mut cpu, &mut model, b'W', "finish bar 1");
    }
    let before_commit_arr = model.arr;
    send_key(
        &mut cpu,
        &mut model,
        b'W',
        "bar 2 downbeat commits fresh edit",
    );
    assert_eq!(model.undo_valid, 1);
    assert_ne!(
        model.arr, before_commit_arr,
        "accepted edit must change arrangement"
    );
    let rev_after_commit = model.score_rev;

    send_key(&mut cpu, &mut model, b'U', "Undo accepted section");
    assert_eq!(
        model.arr, before_commit_arr,
        "Undo must restore exact pre-edit arrangement"
    );
    assert_eq!(model.undo_valid, 0);
    assert_eq!(model.prod_status, PROD_UNDO);
    assert_eq!(model.score_rev, rev_after_commit.wrapping_add(1));
    assert_full_parity(&mut cpu, &layout, &model, "after Undo");

    // 5. Advance bar 2 -> bar 3 downbeat commit, then Keep (K).
    while model.cur_bar == 2 {
        send_key(&mut cpu, &mut model, b'W', "finish bar 2");
    }
    send_key(&mut cpu, &mut model, b'W', "bar 3 downbeat commit");
    assert_eq!(model.undo_valid, 1);
    send_key(&mut cpu, &mut model, b'K', "Keep accepted section");
    assert_eq!(model.undo_valid, 0);
    assert_eq!(model.kept_count, 1);
    assert_eq!(model.prod_status, PROD_KEEP);
    assert_full_parity(&mut cpu, &layout, &model, "after Keep");

    // 6. Late proposal probe (Q): misses bar 4 deadline -> rejected as LATE, groove intact!
    send_key(
        &mut cpu,
        &mut model,
        b'Q',
        "queue late candidate for current bar",
    );
    let arr_before_late = model.arr;
    while model.cur_bar == 3 {
        send_key(&mut cpu, &mut model, b'W', "finish bar 3");
    }
    send_key(
        &mut cpu,
        &mut model,
        b'W',
        "bar 4 downbeat rejects late candidate",
    );
    assert_eq!(model.rej_late, 1);
    assert_eq!(model.prod_status, PROD_LATE);
    assert_eq!(model.arr, arr_before_late);
    assert_full_parity(&mut cpu, &layout, &model, "after late rejection");

    // 7. Bass Lock probe (V): rejected while bass_locked == 1, accepted after unlocking (L)!
    assert_eq!(model.bass_locked, 1);
    send_key(
        &mut cpu,
        &mut model,
        b'V',
        "queue illegal bass mutation while locked",
    );
    while model.cur_bar == 4 {
        send_key(&mut cpu, &mut model, b'W', "finish bar 4");
    }
    send_key(
        &mut cpu,
        &mut model,
        b'W',
        "bar 5 downbeat rejects locked bass mutation",
    );
    assert_eq!(model.rej_lock, 1);
    assert_eq!(model.prod_status, PROD_REJ);
    assert_eq!(model.arr[5], 0, "bass shift must remain 0 while locked");

    send_key(&mut cpu, &mut model, b'L', "unlock bass");
    assert_eq!(model.bass_locked, 0);
    send_key(
        &mut cpu,
        &mut model,
        b'V',
        "queue bass mutation while unlocked",
    );
    while model.cur_bar == 5 {
        send_key(&mut cpu, &mut model, b'W', "finish bar 5");
    }
    send_key(
        &mut cpu,
        &mut model,
        b'W',
        "bar 6 downbeat accepts unlocked bass mutation",
    );
    assert_eq!(
        model.arr[5], 1,
        "unlocked bass mutation should apply cleanly"
    );
    assert_eq!(model.cand_state, CAND_NONE);
    assert_full_parity(&mut cpu, &layout, &model, "after unlocked bass edit");
}

#[test]
fn stock_64k_c64_ram_budget_and_oversized_digi_rejection() {
    let prg = std::fs::read("target/nightshift.prg").expect("assemble target/nightshift.prg");
    let loaded = (prg.len() - 2) as u64;
    let profiles = compare_synth_profiles(loaded);

    assert_eq!(profiles[0].name, "STOCK_PAL_AUTHORED");
    let auth_headroom = profiles[0]
        .basic_ram_headroom()
        .expect("stock authored fits");
    assert!(auth_headroom > 30_000);
    assert_eq!(profiles[0].external_expansion_bytes, 0);

    assert_eq!(profiles[1].name, "STOCK_PAL_NATIVE_PRODUCER");
    let nat_headroom = profiles[1].basic_ram_headroom().expect("stock native fits");
    assert!(nat_headroom > 25_000);
    assert_eq!(profiles[1].external_expansion_bytes, 0);

    assert_eq!(profiles[2].name, "REU_1750_OPTIN");
    assert_eq!(profiles[2].external_expansion_bytes, 524_288);
    assert_eq!(
        profiles[2].basic_ram_headroom().unwrap(),
        nat_headroom,
        "REU expansion must never inflate stock 64 KiB BASIC RAM headroom"
    );

    assert_eq!(profiles[3].name, "OVERSIZED_DIGI_SAMPLE_BANK");
    assert!(
        profiles[3].basic_ram_headroom().is_err(),
        "out-of-scope digi PCM bank must fail closed over {C64_BASIC_RAM_BYTES} B stock BASIC RAM"
    );

    println!("\nNight Shift SID stock 64 KiB PAL C64 RAM profiles:");
    for p in profiles {
        println!(
            "  {:<28} used={:6} B  ext={:6} B  status={:?}",
            p.name,
            p.total_basic_ram_used(),
            p.external_expansion_bytes,
            p.basic_ram_headroom()
        );
    }
}

#[test]
fn six_planted_6510_bytecode_negative_controls_fail_closed() {
    let prg = std::fs::read("target/nightshift.prg").expect("assemble target/nightshift.prg");
    let layout = inspect_layout(&prg);

    // Locate key code/table addresses inside prg[2..].
    let auto_lo = layout.auto_active_addr as u8;
    let auto_hi = (layout.auto_active_addr >> 8) as u8;
    let sess_lo = layout.session_id_addr as u8;
    let sess_hi = (layout.session_id_addr >> 8) as u8;
    let prod_lo = layout.prod_status_addr as u8;
    let prod_hi = (layout.prod_status_addr >> 8) as u8;
    let lock_lo = layout.bass_locked_addr as u8;
    let lock_hi = (layout.bass_locked_addr >> 8) as u8;
    let undo_lo = layout.undo_valid_addr as u8;
    let undo_hi = (layout.undo_valid_addr >> 8) as u8;

    // 1. Planted stuck-note bug on Stop (X): NOP out `jsr sid_silence_all` in cmd_stop.
    {
        let mut bad = prg.clone();
        // Match `lda #PROD_STOP; sta prod_status; jsr ...` ($A9 $08 $8D lo hi $20)
        let needle = [0xa9, PROD_STOP, 0x8d, prod_lo, prod_hi, 0x20];
        let off = find_unique(&bad[2..], &needle, "stop_silence_hook") + 2;
        bad[off + 5] = 0xea;
        bad[off + 6] = 0xea;
        bad[off + 7] = 0xea;

        let mut cpu = load_nightshift_prg(&bad);
        let mut model = NightShiftSid::default();
        step_to_poll(&mut cpu, "nc1 boot");
        send_key(&mut cpu, &mut model, b'A', "nc1 auto");
        send_key(&mut cpu, &mut model, b'W', "nc1 tick 0 gates V1+V3 ON");
        assert!(cpu.memory.gate_on[0]);
        send_key(&mut cpu, &mut model, b'X', "nc1 Stop");
        assert_ne!(
            cpu.memory.gate_on, [false; 3],
            "planted stuck-note bug must leave a voice gated ON and fail the zero-stuck-notes guard"
        );
    }

    // 2. Planted stale edit leak after Stop (X): NOP out `inc session_id` in cmd_stop.
    {
        let mut bad = prg.clone();
        // Match `lda #0; sta auto_active; inc session_id` ($A9 $00 $8D auto_lo auto_hi $EE sess_lo sess_hi)
        let needle = [0xa9, 0x00, 0x8d, auto_lo, auto_hi, 0xee, sess_lo, sess_hi];
        let off = find_unique(&bad[2..], &needle, "stop_session_hook") + 2;
        bad[off + 5] = 0xea;
        bad[off + 6] = 0xea;
        bad[off + 7] = 0xea;

        let mut cpu = load_nightshift_prg(&bad);
        let mut model = NightShiftSid::default();
        step_to_poll(&mut cpu, "nc2 boot");
        send_key(&mut cpu, &mut model, b'A', "nc2 auto");
        for _ in 0..9 {
            send_key(&mut cpu, &mut model, b'W', "nc2 reach READY");
        }
        send_key(&mut cpu, &mut model, b'X', "nc2 Stop (broken session bump)");
        send_key(&mut cpu, &mut model, b'A', "nc2 resume");
        while model.cur_bar == 0 {
            send_key(&mut cpu, &mut model, b'W', "nc2 finish bar 0");
        }
        send_key(&mut cpu, &mut model, b'W', "nc2 bar 1 downbeat");
        let got_state = read_bytes(&mut cpu.memory.mem, layout.state_addr, 48);
        assert_ne!(
            got_state,
            model.state_bytes(),
            "planted stale-edit leak must diverge from guarded reference"
        );
        assert_eq!(
            got_state[17], 0,
            "broken Stop failed to increment rej_stale (caught!)"
        );
    }

    // 3. Planted bass-lock bypass: replace `lda bass_locked` in validate_and_commit with `lda #0; nop`.
    {
        let mut bad = prg.clone();
        // Match `cmp #7; bne +5; lda bass_locked` ($C9 $07 $D0 xx $AD lock_lo lock_hi)
        let needle = [0xc9, 0x07, 0xd0];
        let hits: Vec<usize> = bad[2..]
            .windows(7)
            .enumerate()
            .filter_map(|(i, w)| {
                (w[0..3] == needle && w[4] == 0xad && w[5] == lock_lo && w[6] == lock_hi)
                    .then_some(i)
            })
            .collect();
        assert_eq!(hits.len(), 1, "expected unique bass_lock_hook");
        let off = hits[0] + 2 + 4;
        bad[off] = 0xa9;
        bad[off + 1] = 0x00;
        bad[off + 2] = 0xea;

        let mut cpu = load_nightshift_prg(&bad);
        let mut model = NightShiftSid::default();
        step_to_poll(&mut cpu, "nc3 boot");
        send_key(&mut cpu, &mut model, b'A', "nc3 auto");
        send_key(&mut cpu, &mut model, b'V', "nc3 queue bass mut");
        while model.cur_bar == 0 {
            send_key(&mut cpu, &mut model, b'W', "nc3 finish bar 0");
        }
        send_key(&mut cpu, &mut model, b'W', "nc3 bar 1 downbeat");
        let got_state = read_bytes(&mut cpu.memory.mem, layout.state_addr, 48);
        assert_eq!(got_state[29], 1, "planted bypass wrote arr_bass_shift=1");
        assert_ne!(
            got_state,
            model.state_bytes(),
            "bass-lock guard catches planted bypass"
        );
    }

    // 4. Planted broken Undo (U): NOP out `jsr restore_undo_buf` in cmd_undo.
    {
        let mut bad = prg.clone();
        // Match `lda undo_valid; beq +..; jsr restore_undo_buf` ($AD undo_lo undo_hi $F0 xx $20)
        let hits: Vec<usize> = bad[2..]
            .windows(6)
            .enumerate()
            .filter_map(|(i, w)| {
                (w[0] == 0xad && w[1] == undo_lo && w[2] == undo_hi && w[3] == 0xf0 && w[5] == 0x20)
                    .then_some(i)
            })
            .collect();
        assert_eq!(hits.len(), 1, "expected unique undo_restore_hook");
        let off = hits[0] + 2 + 5;
        bad[off] = 0xea;
        bad[off + 1] = 0xea;
        bad[off + 2] = 0xea;

        let mut cpu = load_nightshift_prg(&bad);
        let mut model = NightShiftSid::default();
        step_to_poll(&mut cpu, "nc4 boot");
        send_key(&mut cpu, &mut model, b'A', "nc4 auto");
        for _ in 0..17 {
            send_key(&mut cpu, &mut model, b'W', "nc4 commit bar 1");
        }
        assert_eq!(model.undo_valid, 1);
        send_key(&mut cpu, &mut model, b'U', "nc4 broken Undo");
        let got_state = read_bytes(&mut cpu.memory.mem, layout.state_addr, 48);
        assert_ne!(
            got_state[24..30],
            model.arr,
            "broken Undo fails to restore arrangement (caught!)"
        );
    }

    // 5. Planted 6581/8580 filter profile collapse: patch `sid_cal_8580[0]` $14 -> $38.
    {
        let mut bad = prg.clone();
        let needle = [0x14u8, 0x1a, 0x06, 0x0d, 0xe8, 0x02];
        let off = find_unique(&bad[2..], &needle, "sid_cal_8580") + 2;
        bad[off] = 0x38;

        let mut cpu = load_nightshift_prg(&bad);
        let mut model = NightShiftSid::default();
        step_to_poll(&mut cpu, "nc5 boot");
        send_key(&mut cpu, &mut model, b'F', "nc5 select 8580");
        send_key(&mut cpu, &mut model, b'A', "nc5 auto");
        send_key(&mut cpu, &mut model, b'W', "nc5 tick 0");
        assert_ne!(
            cpu.memory.sid_trace, model.sid_trace,
            "collapsed 8580 cutoff base must fail SID register trace parity"
        );
    }

    // 6. Planted contrasting-brief section-shape collapse: patch DROP REBUILD breakdown
    // `sec_voice_mask_tbl[6]` (3 -> 7) and `sec_v3_mode_tbl[6]` (0 -> 3) to match SLOW TENSION.
    {
        let mut bad = prg.clone();
        let mask_needle = [5u8, 7, 7, 7, 5, 7, 3, 7];
        let mask_off = find_unique(&bad[2..], &mask_needle, "sec_voice_mask_tbl") + 2;
        bad[mask_off + 6] = 7;
        let v3_needle = [1u8, 2, 3, 2, 2, 3, 0, 3];
        let v3_off = find_unique(&bad[2..], &v3_needle, "sec_v3_mode_tbl") + 2;
        bad[v3_off + 6] = 3;

        let mut cpu = load_nightshift_prg(&bad);
        let mut model = NightShiftSid::default();
        step_to_poll(&mut cpu, "nc6 boot");
        send_key(&mut cpu, &mut model, b'P', "nc6 select DROP REBUILD");
        send_key(&mut cpu, &mut model, b'A', "nc6 auto");
        for _ in 0..(BARS_PER_TAKE * 8 + 1) {
            send_key(&mut cpu, &mut model, b'W', "nc6 reach bar 8");
        }
        assert_ne!(
            cpu.memory.sid_trace, model.sid_trace,
            "collapsed DROP REBUILD breakdown section shape must fail SID trace parity"
        );
    }
}
