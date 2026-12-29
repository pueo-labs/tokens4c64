use lateline::{
    Desk, FACE_CHARSET_BANK_BYTES, FACE_FRAMES, FACE_FULL_SCREEN_BYTES, FACE_TABLE_BYTES, RadioFace,
};
use mos6502::{
    cpu::CPU,
    instruction::Nmos6502,
    memory::{Bus, Memory},
};

const SCREEN: u16 = 0x0400;
const COLOR: u16 = 0xd800;
const LAMP_OFF: u16 = 40 * 2 + 35;
const DIAL_OFF: u16 = 40 * 4 + 4;
const RAIN1_OFF: u16 = 40 * 4 + 28;
const RAIN2_OFF: u16 = 40 * 5 + 28;

// Reject any zero-page access or out-of-bounds RAM write during the face replay.
struct Guarded {
    mem: Memory,
    prg_end: u16,
}

impl Bus for Guarded {
    fn get_byte(&mut self, address: u16) -> u8 {
        assert!(address >= 0x0100, "unexpected zero-page read {address:04x}");
        self.mem.get_byte(address)
    }

    fn set_byte(&mut self, address: u16, value: u8) {
        let allowed = matches!(
            address,
            0x01fc..=0x01ff | 0x0400..=0x07ff | 0xd020..=0xd021 | 0xd800..=0xdbff
        ) || (0x0801..self.prg_end).contains(&address);
        assert!(allowed, "unexpected write {address:04x}");
        self.mem.set_byte(address, value);
    }
}

fn load_face_prg(mutate: Option<(usize, u8)>) -> (CPU<Guarded, Nmos6502>, usize) {
    let mut prg = std::fs::read("target/face.prg").expect("assemble asm/face.s first");
    assert_eq!(&prg[..14], b"\x01\x08\x0b\x08\x0a\x00\x9e2061\x00\x00\x00");
    assert!(prg.len() <= 0x9801);
    if let Some((offset, xor_mask)) = mutate {
        prg[offset] ^= xor_mask;
    }
    let mut mem = Memory::new();
    mem.set_bytes(0x0801, &prg[2..]);
    mem.set_byte(0xffe4, 0x60); // synthetic GETIN returns with RTS
    let prg_end = 0x0801 + (prg.len() - 2) as u16;
    let mut cpu = CPU::new(Guarded { mem, prg_end }, Nmos6502);
    cpu.registers.program_counter = 2061;
    cpu.registers.stack_pointer.0 = 0xff;
    (cpu, prg.len())
}

fn assert_face(mem: &mut Memory, face: &RadioFace, step: usize) {
    assert_eq!(
        mem.get_byte(SCREEN + LAMP_OFF),
        42,
        "step {step} lamp glyph"
    );
    assert_eq!(
        mem.get_byte(COLOR + LAMP_OFF),
        face.lamp_color(),
        "step {step} lamp color"
    );
    let (dial_s, dial_c) = face.dial();
    for i in 0..8u16 {
        assert_eq!(
            mem.get_byte(SCREEN + DIAL_OFF + i),
            dial_s[usize::from(i)],
            "step {step} dial screen col {i}"
        );
        assert_eq!(
            mem.get_byte(COLOR + DIAL_OFF + i),
            dial_c[usize::from(i)],
            "step {step} dial color col {i}"
        );
    }
    let [(t_s, t_c), (b_s, b_c)] = face.rain();
    for i in 0..8u16 {
        assert_eq!(
            mem.get_byte(SCREEN + RAIN1_OFF + i),
            t_s[usize::from(i)],
            "step {step} rain top screen col {i}"
        );
        assert_eq!(
            mem.get_byte(COLOR + RAIN1_OFF + i),
            t_c[usize::from(i)],
            "step {step} rain top color col {i}"
        );
        assert_eq!(
            mem.get_byte(SCREEN + RAIN2_OFF + i),
            b_s[usize::from(i)],
            "step {step} rain bot screen col {i}"
        );
        assert_eq!(
            mem.get_byte(COLOR + RAIN2_OFF + i),
            b_c[usize::from(i)],
            "step {step} rain bot color col {i}"
        );
    }
}

fn assert_desk(mem: &mut Memory, desk: &Desk, step: usize) {
    for (row, expected) in [7u16, 12, 17].into_iter().zip(desk.rows()) {
        let addr = SCREEN + 40 * row + 4;
        for x in 0..32u16 {
            assert_eq!(
                mem.get_byte(addr + x),
                expected.get(usize::from(x)).copied().unwrap_or(32),
                "step {step} row {row} col {x}"
            );
        }
        for gap in [addr - 1, addr + 32] {
            assert_eq!(mem.get_byte(gap), 32, "step {step} row {row} boundary");
        }
    }
}

fn replay_face(input: &[u8]) -> (Desk, RadioFace, Vec<u64>) {
    let (mut cpu, _) = load_face_prg(None);
    let mut desk = Desk::default();
    let mut face = RadioFace::default();
    let mut poll_cycles = Vec::new();
    let mut prev_cycles = None;

    for (i, &key) in std::iter::once(&0).chain(input).chain([&0]).enumerate() {
        for _ in 0..10_000 {
            assert!(cpu.single_step());
            if cpu.registers.program_counter == 0xffe4 {
                break;
            }
        }
        assert_eq!(cpu.registers.program_counter, 0xffe4, "poll timeout at {i}");
        if let Some(prev) = prev_cycles {
            poll_cycles.push(cpu.cycles - prev);
        }
        prev_cycles = Some(cpu.cycles);

        assert_desk(&mut cpu.memory.mem, &desk, i);
        assert_face(&mut cpu.memory.mem, &face, i);

        desk.key(key);
        face.step();
        cpu.registers.accumulator = key;
        cpu.registers.index_x = 0xff;
        cpu.registers.index_y = 0xff;
    }
    (desk, face, poll_cycles)
}

#[test]
fn animated_face_preserves_edit_cancel_saturation_and_all_80_letters() {
    // 1. Core edit, invalidate, cancel, and air sequence under live animation.
    let (desk, _, _) = replay_face(b"HELLO\r\x85RAIN\r!\x85\x14\r\x86\x85\0\0\0\0\0\0\0\0");
    assert_eq!(desk.rows()[2], [8, 5, 12, 12, 15]);
    assert!(desk.rows()[0].is_empty() && desk.rows()[1].is_empty());

    // 2. Saturated 32-column burst + overflow rejection.
    let (desk, _, _) = replay_face(b"01234567890123456789012345678901EXTRA\rX\x85\0");
    assert_eq!(desk.rows()[2], b"01234567890123456789012345678901");

    // 3. All 80 original letters (40 development + 40 held-out) aired cleanly while animating.
    let letters = format!(
        "{}\n{}",
        include_str!("letters/development.txt"),
        include_str!("letters/held-out.txt")
    );
    let mut trace = Vec::new();
    let mut count = 0usize;
    for line in letters.lines().filter(|l| !l.trim().is_empty()) {
        for b in line.bytes() {
            trace.push(if b == b'~' { 20 } else { b });
        }
        trace.push(13);
        trace.push(0x85);
        count += 1;
    }
    assert_eq!(count, 80);
    let (desk, _, _) = replay_face(&trace);
    assert!(!desk.rows()[2].is_empty());
}

#[test]
fn compares_size_and_idle_poll_cycles_against_static_desk_and_full_frames() {
    let show_prg = std::fs::read("target/show.prg").expect("assemble asm/show.s first");
    let face_prg = std::fs::read("target/face.prg").expect("assemble asm/face.s first");
    let extra_prg_bytes = face_prg.len() - show_prg.len();
    let full_frames_bytes = FACE_FRAMES * FACE_FULL_SCREEN_BYTES;
    let charset_banks_bytes = FACE_FRAMES * FACE_CHARSET_BANK_BYTES;

    // Measure idle poll cycles on static show.prg vs animated face.prg across 16 idle polls.
    let idle_keys = [0u8; 16];
    let (_, _, face_cycles) = replay_face(&idle_keys);

    let mut mem = Memory::new();
    mem.set_bytes(0x0801, &show_prg[2..]);
    mem.set_byte(0xffe4, 0x60);
    let mut show_cpu = CPU::new(mem, Nmos6502);
    show_cpu.registers.program_counter = 2061;
    let mut show_cycles = Vec::new();
    let mut prev = None;
    for _ in 0..17 {
        for _ in 0..10_000 {
            assert!(show_cpu.single_step());
            if show_cpu.registers.program_counter == 0xffe4 {
                break;
            }
        }
        if let Some(p) = prev {
            show_cycles.push(show_cpu.cycles - p);
        }
        prev = Some(show_cpu.cycles);
        show_cpu.registers.accumulator = 0;
    }

    let face_min = *face_cycles.iter().min().unwrap();
    let face_max = *face_cycles.iter().max().unwrap();
    let show_idle = show_cycles[0];
    let anim_delta_max = face_max - show_idle;

    println!(
        "PRG bytes: show.prg={} B, face.prg={} B (+{} B code+32 B tables) vs {} B (8 full screens) and {} B (8 charsets)",
        show_prg.len(),
        face_prg.len(),
        extra_prg_bytes,
        full_frames_bytes,
        charset_banks_bytes,
    );
    println!(
        "idle poll cycles: show.prg={show_idle}, face.prg={face_min}..{face_max} (+{anim_delta_max} cycles/tick max)"
    );
    assert!(
        extra_prg_bytes * 50 < full_frames_bytes,
        "changing-region animation must stay far below 8 full screens"
    );
    assert!(FACE_TABLE_BYTES == 32 && anim_delta_max < 250);
}

#[test]
fn mutated_animation_table_is_caught_by_reference_check() {
    let prg = std::fs::read("target/face.prg").expect("assemble asm/face.s first");
    // Locate the 8-byte lamp_colors table [8, 7, 1, 7, 8, 10, 8, 7] inside face.prg.
    let table_offset = prg
        .windows(8)
        .position(|w| w == [8, 7, 1, 7, 8, 10, 8, 7])
        .expect("lamp_colors table in face.prg");
    let (mut cpu, _) = load_face_prg(Some((table_offset + 2, 1)));
    for _ in 0..10_000 {
        assert!(cpu.single_step());
        if cpu.registers.program_counter == 0xffe4 {
            break;
        }
    }
    let mut face = RadioFace::default();
    let mut mismatch = false;
    for _ in 0..4 {
        if cpu.memory.mem.get_byte(COLOR + LAMP_OFF) != face.lamp_color() {
            mismatch = true;
            break;
        }
        face.step();
        cpu.registers.accumulator = 0;
        for _ in 0..10_000 {
            assert!(cpu.single_step());
            if cpu.registers.program_counter == 0xffe4 {
                break;
            }
        }
    }
    assert!(mismatch, "planted lamp_colors corruption went undetected");
}
