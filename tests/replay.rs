use lateline::Desk;
use mos6502::{
    cpu::CPU,
    instruction::Nmos6502,
    memory::{Bus, Memory},
};

fn replay(input: &[u8]) -> Desk {
    let prg = std::fs::read("target/show.prg").expect("assemble the PRG first");
    assert_eq!(&prg[..14], b"\x01\x08\x0b\x08\x0a\x00\x9e2061\x00\x00\x00");
    assert!(prg.len() <= 0x9801);
    let mut mem = Memory::new();
    mem.set_bytes(0x0801, &prg[2..]);
    mem.set_byte(0xffe4, 0x60); // synthetic GETIN returns with RTS
    let mut cpu = CPU::new(mem, Nmos6502);
    cpu.registers.program_counter = 2061;
    let mut desk = Desk::default();
    for (i, key) in std::iter::once(&0).chain(input).chain([&0]).enumerate() {
        for _ in 0..10000 {
            assert!(cpu.single_step());
            if cpu.registers.program_counter == 0xffe4 {
                break;
            }
        }
        assert_eq!(cpu.registers.program_counter, 0xffe4, "poll timeout");
        for (row, expected) in [7, 12, 17].into_iter().zip(desk.rows()) {
            let addr = 0x0400 + 40 * row + 4;
            for x in 0..32 {
                assert_eq!(
                    cpu.memory.get_byte(addr + x),
                    expected.get(x as usize).copied().unwrap_or(32),
                    "key {i} row {row} col {x}"
                );
            }
            for gap in [addr - 1, addr + 32] {
                assert_eq!(cpu.memory.get_byte(gap), 32);
            }
        }
        desk.key(*key);
        cpu.registers.accumulator = *key;
        // GETIN may clobber X and Y.
        cpu.registers.index_x = 0xff;
        cpu.registers.index_y = 0xff;
    }
    desk
}

#[test]
fn edit_and_cancel_discard_old_preview() {
    let desk = replay(b"HELLO\r\x85RAIN\r!\x85\x14\r\x86\x85\0");
    assert_eq!(desk.rows()[2], [8, 5, 12, 12, 15]);
    assert!(desk.rows()[0].is_empty() && desk.rows()[1].is_empty());
}
#[test]
fn full_input_stays_in_its_row() {
    let desk = replay(b"01234567890123456789012345678901EXTRA\rX\x85\0");
    assert_eq!(desk.rows()[2], b"01234567890123456789012345678901");
}
#[test]
fn all_petscii_bytes_and_empty_delete() {
    let keys: Vec<_> = [20, 13, 0x85]
        .into_iter()
        .chain(0..=255)
        .chain([0])
        .collect();
    replay(&keys);
}

#[path = "letters/typing.rs"]
mod typing;
