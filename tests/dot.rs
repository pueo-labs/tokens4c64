use lateline::dot;
use mos6502::{
    cpu::CPU,
    instruction::Nmos6502,
    memory::{Bus, Memory},
    registers::Status,
};

// Only the call stack and result/scratch bytes may change. Any input
// access outside the declared slices fails even if it would read zero.
struct Checked(Memory);
impl Bus for Checked {
    fn get_byte(&mut self, address: u16) -> u8 {
        if (0x2100..0x2300).contains(&address) {
            let len = self.0.get_byte(0x2300);
            assert!(
                len <= 192 && (address as u8) < len,
                "bad read {address:04x}"
            );
        }
        self.0.get_byte(address)
    }
    fn set_byte(&mut self, address: u16, value: u8) {
        assert!(
            matches!(address,0x01fe..=0x01ff|0x2301..=0x2308),
            "bad write {address:04x}"
        );
        self.0.set_byte(address, value)
    }
}

fn bench() -> CPU<Checked, Nmos6502> {
    let mut mem = Memory::new();
    let code = std::fs::read("target/dot.bin").expect("assemble asm/dot.s first");
    assert!(code.len() <= 256);
    mem.set_bytes(0x2000, &code);
    mem.set_bytes(0x1000, &[0x20, 0, 0x20]); // JSR $2000
    CPU::new(Checked(mem), Nmos6502)
}

fn run(cpu: &mut CPU<Checked, Nmos6502>, left: &[i8], right: &[i8]) -> (i32, bool, u64) {
    assert_eq!(left.len(), right.len());
    let mem = &mut cpu.memory.0;
    mem.set_byte(0x2300, left.len().try_into().unwrap());
    for (i, (&x, &y)) in left.iter().zip(right).enumerate() {
        mem.set_byte(0x2100 + i as u16, x as u8);
        mem.set_byte(0x2200 + i as u16, y as u8);
    }
    mem.set_bytes(0x2301, &[0xa5; 8]);
    cpu.registers
        .status
        .insert(Status::PS_DECIMAL_MODE | Status::PS_CARRY);
    cpu.registers.program_counter = 0x1000;
    cpu.registers.stack_pointer.0 = 0xff;
    let start = cpu.cycles;
    for _ in 0..40000 {
        assert!(cpu.single_step());
        if cpu.registers.program_counter == 0x1003 {
            assert_eq!(cpu.registers.stack_pointer.0, 0xff);
            let [lo, mid, hi] = [0x2301, 0x2302, 0x2303].map(|i| cpu.memory.get_byte(i));
            let value = i32::from_le_bytes([lo, mid, hi, if hi >= 128 { 255 } else { 0 }]);
            return (
                value,
                cpu.registers.status.contains(Status::PS_CARRY),
                cpu.cycles - start,
            );
        }
    }
    panic!("kernel timeout");
}

#[test]
fn all_signed_byte_products() {
    let mut cpu = bench();
    let mut min = u64::MAX;
    let mut max = 0;
    for a in i8::MIN..=i8::MAX {
        for b in i8::MIN..=i8::MAX {
            let (value, invalid, cycles) = run(&mut cpu, &[a], &[b]);
            assert!(!invalid);
            assert_eq!(Some(value), dot(&[a], &[b]), "{a} x {b}");
            min = min.min(cycles);
            max = max.max(cycles);
        }
    }
    println!("one pair including JSR and RTS, CPU runner cycles {min}..{max}");
}

#[test]
fn every_count_and_accumulator_bound() {
    let mut cpu = bench();
    assert_eq!(dot(&[1], &[]), None);
    let a: Vec<_> = (0..255).map(|i| (i * 71) as i8).collect();
    let b: Vec<_> = (0..255).map(|i| (i * 149 + 45) as i8).collect();
    for n in 0..=255 {
        let expected = dot(&a[..n], &b[..n]);
        let (value, invalid, _) = run(&mut cpu, &a[..n], &b[..n]);
        assert_eq!(invalid, expected.is_none(), "count {n}");
        assert_eq!(value, expected.unwrap_or_default(), "count {n}");
    }
    for (a, b) in [(-128, -128), (-128, 127), (-1, -1), (127, 127), (0, 0)] {
        let (result, invalid, cycles) = run(&mut cpu, &[a; 192], &[b; 192]);
        assert!(!invalid);
        assert_eq!(result, 192 * i32::from(a) * i32::from(b));
        println!("192 pairs of {a} x {b}, CPU runner cycles {cycles}");
    }
}

#[test]
fn stale_reference_detects_changed_weight() {
    let mut cpu = bench();
    let original = [127, -128, 3, 0];
    let mut changed = original;
    changed[1] ^= 1;
    let input = [3, 19, 5, -22];
    let (result, invalid, _) = run(&mut cpu, &changed, &input);
    assert!(!invalid);
    assert_ne!(Some(result), dot(&original, &input));
    assert_eq!(Some(result), dot(&changed, &input));
}
