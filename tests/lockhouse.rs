use lateline::{
    LOCKHOUSE_BAKED_VIEWS_BYTES, LOCKHOUSE_FOUR_FULL_SCREENS_BYTES, LOCKHOUSE_FOUR_HIRES_BYTES,
    LOCKHOUSE_MOTIF_HI, LOCKHOUSE_MOTIF_LO, LOCKHOUSE_TILE_COLOR, LOCKHOUSE_TILE_DICT_BYTES,
    Lockhouse,
};
use mos6502::{
    cpu::CPU,
    instruction::Nmos6502,
    memory::{Bus, Memory},
};

const SCREEN: u16 = 0x0400;
const CHARSET: u16 = 0x2200;
const COLOR: u16 = 0xd800;
const VIEW_ROW0: u16 = SCREEN + 40 * 4 + 12;
const COL_ROW0: u16 = COLOR + 40 * 4 + 12;
const BANNER_ROW: u16 = SCREEN + 40 * 13 + 4;
const MARKS_ROW: u16 = SCREEN + 40 * 15 + 4;
const STATUS_ROW: u16 = SCREEN + 40 * 17 + 4;

struct Guarded {
    mem: Memory,
    prg_end: u16,
    sid_turns: Vec<(u8, u8, u8)>,
    last_lo: u8,
    last_hi: u8,
}

impl Bus for Guarded {
    fn get_byte(&mut self, address: u16) -> u8 {
        assert!(address >= 0x0100, "unexpected zero-page read {address:04x}");
        self.mem.get_byte(address)
    }

    fn set_byte(&mut self, address: u16, value: u8) {
        let allowed = matches!(
            address,
            0x01f8..=0x01ff
                | 0x0400..=0x07ff
                | 0x2200..=0x227f
                | 0xd018
                | 0xd020..=0xd021
                | 0xd400..=0xd418
                | 0xd800..=0xdbff
        ) || (0x0801..self.prg_end).contains(&address);
        assert!(allowed, "unexpected write {address:04x}");
        if address == 0xd400 {
            self.last_lo = value;
        } else if address == 0xd401 {
            self.last_hi = value;
        } else if address == 0xd404 && value == 0x11 {
            self.sid_turns.push((self.last_lo, self.last_hi, value));
        }
        self.mem.set_byte(address, value);
    }
}

fn load_lockhouse_prg(mutate: Option<(usize, u8)>) -> (CPU<Guarded, Nmos6502>, usize) {
    let mut prg = std::fs::read("target/lockhouse.prg").expect("assemble asm/lockhouse.s first");
    assert_eq!(&prg[..14], b"\x01\x08\x0b\x08\x0a\x00\x9e2061\x00\x00\x00");
    assert!(prg.len() <= 0x9801);
    if let Some((offset, xor_mask)) = mutate {
        prg[offset] ^= xor_mask;
    }
    let mut mem = Memory::new();
    mem.set_bytes(0x0801, &prg[2..]);
    mem.set_byte(0xffe4, 0x60); // synthetic GETIN returns with RTS
    mem.set_byte(0xdc00, 0xff); // idle joystick port 2 (active-low)
    let prg_end = 0x0801 + (prg.len() - 2) as u16;
    let mut cpu = CPU::new(
        Guarded {
            mem,
            prg_end,
            sid_turns: Vec::new(),
            last_lo: 0,
            last_hi: 0,
        },
        Nmos6502,
    );
    cpu.registers.program_counter = 2061;
    cpu.registers.stack_pointer.0 = 0xff;
    (cpu, prg.len())
}

fn step_to_poll(cpu: &mut CPU<Guarded, Nmos6502>, label: &str) {
    for _ in 0..200_000 {
        assert!(cpu.single_step());
        if cpu.registers.program_counter == 0xffe4 {
            return;
        }
    }
    panic!("poll timeout at {label}");
}

fn assert_scene(mem: &mut Memory, model: &Lockhouse, step: usize) {
    assert_eq!(mem.get_byte(0xd018), 0x18, "VIC-II custom charset bank");
    let tiles = model.tiles();
    for r in 0..8u16 {
        for c in 0..16u16 {
            let idx = usize::from(r * 16 + c);
            let want_tile = tiles[idx];
            let want_color = LOCKHOUSE_TILE_COLOR[usize::from(want_tile - 64)];
            assert_eq!(
                mem.get_byte(VIEW_ROW0 + 40 * r + c),
                want_tile,
                "step {step} view {} tile ({r},{c})",
                model.view
            );
            assert_eq!(
                mem.get_byte(COL_ROW0 + 40 * r + c),
                want_color,
                "step {step} view {} color ({r},{c})",
                model.view
            );
        }
    }
    for (row, expected, name) in [
        (BANNER_ROW, model.banner_screen_codes(), "banner"),
        (MARKS_ROW, model.marks_screen_codes(), "marks"),
        (STATUS_ROW, model.status_screen_codes(), "status"),
    ] {
        for (i, &want) in expected.iter().enumerate() {
            assert_eq!(
                mem.get_byte(row + i as u16),
                want,
                "step {step} {name} col {i}"
            );
        }
    }
}

#[test]
fn ordinary_controller_replay_aligns_marks_gates_action_and_reopens_cleanly() {
    let (mut cpu, prg_len) = load_lockhouse_prg(None);
    let mut model = Lockhouse::default();

    // Ordinary replay:
    // 1) Inspect north (empty)
    // 2) Turn right -> East, inspect twice (no duplicate!)
    // 3) Turn right -> South, try acting early (refused: need both marks!)
    // 4) Turn right -> West, inspect twice (no duplicate! now aligned!)
    // 5) Turn left -> South, try wrong gate 1 (refused!), then gate 2 (solved!)
    // 6) Leave (Q), confirm scene keys ignored while left, reopen (R) with marks intact!
    let keys = b" D  D 2D  A12QA R";
    let mut turn_cycles = Vec::new();
    let mut idle_cycles = Vec::new();

    step_to_poll(&mut cpu, "boot");
    // Confirm custom 8x8 tile dictionary populated at $2200..$227F.
    assert_eq!(cpu.memory.mem.get_byte(CHARSET + 8), 0xff); // brick row 0
    assert_eq!(cpu.memory.mem.get_byte(CHARSET + 6 * 8 + 1), 0xff); // flood mark row 1
    assert_scene(&mut cpu.memory.mem, &model, 0);

    for (i, &key) in keys.iter().chain([&0u8]).enumerate() {
        let before = cpu.cycles;
        model.key(key);
        cpu.registers.accumulator = key;
        cpu.registers.index_x = 0xff;
        cpu.registers.index_y = 0xff;
        step_to_poll(&mut cpu, &format!("key {i}"));
        let delta = cpu.cycles - before;
        if matches!(key, b'A' | b'D') && !model.left_scene {
            turn_cycles.push(delta);
        } else if key == 0 {
            idle_cycles.push(delta);
        }
        assert_scene(&mut cpu.memory.mem, &model, i + 1);
    }

    assert_eq!(model.clues, 3);
    assert!(model.solved);
    assert!(!model.left_scene);
    assert_eq!(model.status_id, 10);

    // Every turn triggered the exact same neutral 3-note cycling SID motif (never leaks answer).
    assert_eq!(cpu.memory.sid_turns.len(), 4);
    for (idx, &(lo, hi, ctrl)) in cpu.memory.sid_turns.iter().enumerate() {
        assert_eq!(lo, LOCKHOUSE_MOTIF_LO[idx % 3]);
        assert_eq!(hi, LOCKHOUSE_MOTIF_HI[idx % 3]);
        assert_eq!(ctrl, 0x11);
    }

    let worst_turn = *turn_cycles.iter().max().unwrap();
    let idle = idle_cycles[0];
    println!(
        "lockhouse.prg={} B (128 B tile dict + 512 B 4 baked views) vs {} B (4 hires bitmaps) and {} B (4 full screens); worst turn={} cycles, idle={} cycles",
        prg_len, LOCKHOUSE_FOUR_HIRES_BYTES, LOCKHOUSE_FOUR_FULL_SCREENS_BYTES, worst_turn, idle,
    );
    assert_eq!(LOCKHOUSE_TILE_DICT_BYTES, 128);
    assert_eq!(LOCKHOUSE_BAKED_VIEWS_BYTES, 512);
    assert!(
        prg_len * 10 < LOCKHOUSE_FOUR_HIRES_BYTES,
        "tile-baked PRG must be far smaller than 4 hires bitmaps"
    );
    assert!(
        worst_turn < 19_656,
        "view turn ({worst_turn} cycles) must fit cleanly inside one 50 Hz PAL frame (19,656 cycles)"
    );
}

#[test]
fn joystick_port2_turns_and_inspects_with_edge_triggering() {
    let (mut cpu, _) = load_lockhouse_prg(None);
    let mut model = Lockhouse::default();
    step_to_poll(&mut cpu, "joy boot");

    // Helper: hold a joystick bit (active-low in $DC00) across 2 polls to prove edge triggering.
    let drive_joy = |cpu: &mut CPU<Guarded, Nmos6502>, mask: u8| {
        cpu.memory.mem.set_byte(0xdc00, 0xff ^ mask);
        for _ in 0..2 {
            cpu.registers.accumulator = 0;
            step_to_poll(cpu, "joy hold");
        }
        cpu.memory.mem.set_byte(0xdc00, 0xff);
        cpu.registers.accumulator = 0;
        step_to_poll(cpu, "joy release");
    };

    // Right (bit 3 = $08) -> East, Fire (bit 4 = $10) -> log East mark.
    drive_joy(&mut cpu, 0x08);
    model.turn_right();
    assert_scene(&mut cpu.memory.mem, &model, 1);

    drive_joy(&mut cpu, 0x10);
    model.inspect();
    assert_scene(&mut cpu.memory.mem, &model, 2);

    // Left twice (bit 2 = $04) -> North -> West, Fire -> log West mark.
    drive_joy(&mut cpu, 0x04);
    model.turn_left();
    drive_joy(&mut cpu, 0x04);
    model.turn_left();
    drive_joy(&mut cpu, 0x10);
    model.inspect();
    assert_scene(&mut cpu.memory.mem, &model, 3);

    // Left once -> South, Fire -> aligned gate 2 solved!
    drive_joy(&mut cpu, 0x04);
    model.turn_left();
    drive_joy(&mut cpu, 0x10);
    model.inspect();
    assert_scene(&mut cpu.memory.mem, &model, 4);
    assert!(model.solved);
    assert_eq!(cpu.memory.sid_turns.len(), 4);
}

#[test]
fn mutated_baked_view_tile_is_caught_by_reference_check() {
    let prg = std::fs::read("target/lockhouse.prg").expect("assemble asm/lockhouse.s first");
    // Locate the East high-flood-mark sequence [70, 70, 74, 70, 70] in lockhouse.prg.
    let needle = [70u8, 70, 74, 70, 70];
    let offset = prg
        .windows(needle.len())
        .position(|w| w == needle)
        .expect("East flood mark tiles in lockhouse.prg");
    let (mut cpu, _) = load_lockhouse_prg(Some((offset, 1)));
    step_to_poll(&mut cpu, "mutated boot");
    cpu.registers.accumulator = b'D';
    step_to_poll(&mut cpu, "mutated turn east");
    // Tile at row 2, col 4 of East view should be 70, now mutated to 71.
    assert_ne!(cpu.memory.mem.get_byte(VIEW_ROW0 + 40 * 2 + 4), 70);
}
