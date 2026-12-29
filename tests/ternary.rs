use lateline::{
    TERNARY_LUT_SIZE, TERNARY_MAX_GROUPS, TERNARY_MAX_ROWS, dot, pack_ternary_group,
    pack_ternary_tile, ternary_tile, unpack_ternary_group,
};
use mos6502::{
    cpu::CPU,
    instruction::Nmos6502,
    memory::{Bus, Memory},
    registers::Status,
};

// Only free user zero page ($FB-$FC), four call-stack bytes, scratch,
// LUT pages, and declared output rows may change. Reads outside the
// declared activation or packed weight slices fail immediately.
struct Checked(Memory);

impl Bus for Checked {
    fn get_byte(&mut self, address: u16) -> u8 {
        let rows = usize::from(self.0.get_byte(0x2300));
        let groups = usize::from(self.0.get_byte(0x2301));
        if address < 0x0100 {
            assert!(
                matches!(address, 0x00fb..=0x00fc),
                "bad zero-page read {address:04x}"
            );
        } else if (0x2200..0x2300).contains(&address) {
            let offset = usize::from(address - 0x2200);
            assert!(
                rows > 0
                    && rows <= TERNARY_MAX_ROWS
                    && groups > 0
                    && groups <= TERNARY_MAX_GROUPS
                    && offset < groups * 4,
                "bad activation read {address:04x} (rows={rows}, groups={groups})"
            );
        } else if (0x3000..0x3c00).contains(&address) {
            let offset = usize::from(address - 0x3000);
            assert!(
                rows > 0
                    && rows <= TERNARY_MAX_ROWS
                    && groups > 0
                    && groups <= TERNARY_MAX_GROUPS
                    && offset < rows * groups,
                "bad weight read {address:04x} (rows={rows}, groups={groups})"
            );
        }
        self.0.get_byte(address)
    }

    fn set_byte(&mut self, address: u16, value: u8) {
        let rows = usize::from(self.0.get_byte(0x2300));
        let groups = usize::from(self.0.get_byte(0x2301));
        let valid_dims = rows <= TERNARY_MAX_ROWS && groups <= TERNARY_MAX_GROUPS;
        let allowed = match address {
            0x00fb..=0x00fc
            | 0x01fc..=0x01ff
            | 0x2302..=0x2308
            | 0x2400..=0x2450
            | 0x2500..=0x2550 => true,
            0x2600..=0x267f => !valid_dims || usize::from(address & 0x3f) < rows,
            _ => false,
        };
        assert!(
            allowed,
            "bad write {address:04x} (rows={rows}, groups={groups})"
        );
        self.0.set_byte(address, value);
    }
}

fn ternary_bench() -> (CPU<Checked, Nmos6502>, usize) {
    let mut mem = Memory::new();
    let code = std::fs::read("target/ternary.bin").expect("assemble asm/ternary.s first");
    assert!(
        code.len() <= 256,
        "ternary.bin exceeds one page: {} bytes",
        code.len()
    );
    mem.set_bytes(0x2000, &code);
    mem.set_bytes(0x1000, &[0x20, 0x00, 0x20]); // JSR $2000
    (CPU::new(Checked(mem), Nmos6502), code.len())
}

fn run_ternary(
    cpu: &mut CPU<Checked, Nmos6502>,
    rows: u8,
    groups: u8,
    activations: &[i8],
    packed_weights: &[u8],
) -> (Vec<i16>, bool, u64) {
    let mem = &mut cpu.memory.0;
    mem.set_byte(0x2300, rows);
    mem.set_byte(0x2301, groups);
    mem.set_bytes(0x2302, &[0xa5; 7]);
    mem.set_bytes(0x2600, &[0xa5; 128]);
    for (i, &a) in activations.iter().enumerate() {
        mem.set_byte(0x2200 + i as u16, a as u8);
    }
    for (i, &w) in packed_weights.iter().enumerate() {
        mem.set_byte(0x3000 + i as u16, w);
    }
    cpu.registers
        .status
        .insert(Status::PS_DECIMAL_MODE | Status::PS_CARRY);
    cpu.registers.program_counter = 0x1000;
    cpu.registers.stack_pointer.0 = 0xff;
    let start = cpu.cycles;
    for _ in 0..400_000 {
        assert!(cpu.single_step());
        if cpu.registers.program_counter == 0x1003 {
            assert_eq!(cpu.registers.stack_pointer.0, 0xff);
            let out_len = usize::from(rows).min(TERNARY_MAX_ROWS);
            let mut out = Vec::with_capacity(out_len);
            for r in 0..out_len {
                let lo = cpu.memory.0.get_byte(0x2600 + r as u16);
                let hi = cpu.memory.0.get_byte(0x2640 + r as u16);
                out.push(i16::from_le_bytes([lo, hi]));
            }
            return (
                out,
                cpu.registers.status.contains(Status::PS_CARRY),
                cpu.cycles - start,
            );
        }
    }
    panic!("ternary kernel timeout");
}

fn dot_bench() -> (CPU<Memory, Nmos6502>, usize) {
    let mut mem = Memory::new();
    let code = std::fs::read("target/dot.bin").expect("assemble asm/dot.s first");
    assert!(code.len() <= 256);
    mem.set_bytes(0x2000, &code);
    mem.set_bytes(0x1000, &[0x20, 0x00, 0x20]); // JSR $2000
    (CPU::new(mem, Nmos6502), code.len())
}

fn run_dot(cpu: &mut CPU<Memory, Nmos6502>, left: &[i8], right: &[i8]) -> (i32, u64) {
    assert_eq!(left.len(), right.len());
    cpu.memory.set_byte(0x2300, left.len().try_into().unwrap());
    for (i, (&x, &y)) in left.iter().zip(right).enumerate() {
        cpu.memory.set_byte(0x2100 + i as u16, x as u8);
        cpu.memory.set_byte(0x2200 + i as u16, y as u8);
    }
    cpu.registers
        .status
        .insert(Status::PS_DECIMAL_MODE | Status::PS_CARRY);
    cpu.registers.program_counter = 0x1000;
    cpu.registers.stack_pointer.0 = 0xff;
    let start = cpu.cycles;
    for _ in 0..40_000 {
        assert!(cpu.single_step());
        if cpu.registers.program_counter == 0x1003 {
            assert!(!cpu.registers.status.contains(Status::PS_CARRY));
            assert_eq!(cpu.registers.stack_pointer.0, 0xff);
            let [lo, mid, hi] = [0x2301, 0x2302, 0x2303].map(|i| cpu.memory.get_byte(i));
            let value = i32::from_le_bytes([lo, mid, hi, if hi >= 128 { 255 } else { 0 }]);
            return (value, cpu.cycles - start);
        }
    }
    panic!("dot kernel timeout");
}

#[test]
fn all_81_ternary_codes_and_extremes() {
    for code in 0u8..=255 {
        let unpacked = unpack_ternary_group(code);
        if usize::from(code) < TERNARY_LUT_SIZE {
            let weights = unpacked.expect("valid code");
            assert_eq!(pack_ternary_group(weights), Some(code));
        } else {
            assert_eq!(unpacked, None);
        }
    }
    assert_eq!(pack_ternary_group([2, 0, 0, 0]), None);
    assert_eq!(pack_ternary_group([0, -2, 0, 0]), None);

    let (mut cpu, _) = ternary_bench();
    let activation_cases: [[i8; 4]; 6] = [
        [-128, -128, -128, -128],
        [127, 127, 127, 127],
        [-128, 127, -1, 1],
        [0, -128, 127, -64],
        [-1, -1, -1, -1],
        [37, -91, 113, -128],
    ];
    let first_batch: Vec<u8> = (0..64).collect();
    let second_batch: Vec<u8> = (64..81).collect();
    for act in activation_cases {
        for batch in [&first_batch, &second_batch] {
            let rows = batch.len();
            let expected = ternary_tile(&act, batch, rows).expect("reference");
            let (actual, invalid, _) = run_ternary(&mut cpu, rows as u8, 1, &act, batch);
            assert!(!invalid);
            assert_eq!(actual, expected, "act={act:?} rows={rows}");
        }
    }
}

#[test]
fn every_dimension_bound_and_invalid_code() {
    let (mut cpu, _) = ternary_bench();
    let act: Vec<i8> = (0..192).map(|i| (i * 73 + 19) as i8).collect();
    let mut full_weights = Vec::with_capacity(TERNARY_MAX_ROWS * TERNARY_MAX_GROUPS);
    for g in 0..TERNARY_MAX_GROUPS {
        for r in 0..TERNARY_MAX_ROWS {
            full_weights.push(((g * 29 + r * 17 + 5) % TERNARY_LUT_SIZE) as u8);
        }
    }

    for rows in (0u8..=66).chain([255]) {
        let groups = 2u8;
        let expected = if usize::from(rows) <= TERNARY_MAX_ROWS {
            let slice = &full_weights[..usize::from(rows) * usize::from(groups)];
            ternary_tile(&act[..usize::from(groups) * 4], slice, usize::from(rows))
        } else {
            None
        };
        let slice_len = usize::from(rows).min(TERNARY_MAX_ROWS) * usize::from(groups);
        let (actual, invalid, _) = run_ternary(
            &mut cpu,
            rows,
            groups,
            &act[..usize::from(groups) * 4],
            &full_weights[..slice_len],
        );
        assert_eq!(invalid, expected.is_none(), "rows={rows}");
        if let Some(exp) = expected {
            assert_eq!(actual, exp, "rows={rows}");
        } else {
            assert!(
                actual.iter().all(|&v| v == 0),
                "stale outputs on rows={rows}"
            );
        }
    }

    for groups in (0u8..=50).chain([255]) {
        let rows = 3u8;
        let expected = if usize::from(groups) <= TERNARY_MAX_GROUPS {
            let slice = &full_weights[..usize::from(rows) * usize::from(groups)];
            ternary_tile(&act[..usize::from(groups) * 4], slice, usize::from(rows))
        } else {
            None
        };
        let g_clamped = usize::from(groups).min(TERNARY_MAX_GROUPS);
        let (actual, invalid, _) = run_ternary(
            &mut cpu,
            rows,
            groups,
            &act[..g_clamped * 4],
            &full_weights[..usize::from(rows) * g_clamped],
        );
        assert_eq!(invalid, expected.is_none(), "groups={groups}");
        if let Some(exp) = expected {
            assert_eq!(actual, exp, "groups={groups}");
        } else {
            for r in 0..TERNARY_MAX_ROWS {
                assert_eq!(cpu.memory.0.get_byte(0x2600 + r as u16), 0);
                assert_eq!(cpu.memory.0.get_byte(0x2640 + r as u16), 0);
            }
        }
    }

    // Every invalid packed byte 81..=255 must abort with carry set and zeroed outputs.
    let small_act = [12, -34, 56, -78, 90, -11, 22, -33];
    for bad in 81u8..=255 {
        let packed = [1, 40, 80, 13, 2, bad, 7, 19]; // 4 rows x 2 groups, bad byte in group 1 row 1
        assert_eq!(ternary_tile(&small_act, &packed, 4), None);
        let (actual, invalid, _) = run_ternary(&mut cpu, 4, 2, &small_act, &packed);
        assert!(invalid, "byte {bad} must fail");
        assert_eq!(actual, vec![0, 0, 0, 0], "byte {bad} leaked partial sum");
    }

    // Extreme 16-bit accumulator bounds at full 192 inputs x 64 rows (+/- 24,576).
    let all_neg = pack_ternary_group([-1, -1, -1, -1]).unwrap(); // 80
    let all_pos = pack_ternary_group([1, 1, 1, 1]).unwrap(); // 40
    let all_zero = pack_ternary_group([0, 0, 0, 0]).unwrap(); // 0
    let alt_pm = pack_ternary_group([1, -1, 1, -1]).unwrap();
    let mut extreme_weights = Vec::with_capacity(TERNARY_MAX_GROUPS * TERNARY_MAX_ROWS);
    for _ in 0..TERNARY_MAX_GROUPS {
        for r in 0..TERNARY_MAX_ROWS {
            let code = match r % 4 {
                0 => all_neg,
                1 => all_pos,
                2 => all_zero,
                _ => alt_pm,
            };
            extreme_weights.push(code);
        }
    }
    let extreme_act = [-128i8; 192];
    let expected = ternary_tile(&extreme_act, &extreme_weights, TERNARY_MAX_ROWS).unwrap();
    let (actual, invalid, _) = run_ternary(
        &mut cpu,
        TERNARY_MAX_ROWS as u8,
        TERNARY_MAX_GROUPS as u8,
        &extreme_act,
        &extreme_weights,
    );
    assert!(!invalid);
    assert_eq!(actual, expected);
    assert_eq!(actual[0], 24_576);
    assert_eq!(actual[1], -24_576);
    assert_eq!(actual[2], 0);
    assert_eq!(actual[3], 0);

    // Invalid weight byte at the final address ($3BFF) of a full 64x48 tile must fail closed.
    let mut bad_tail = extreme_weights;
    bad_tail[TERNARY_MAX_GROUPS * TERNARY_MAX_ROWS - 1] = 81;
    let (tail_out, tail_invalid, _) = run_ternary(
        &mut cpu,
        TERNARY_MAX_ROWS as u8,
        TERNARY_MAX_GROUPS as u8,
        &extreme_act,
        &bad_tail,
    );
    assert!(tail_invalid);
    assert!(tail_out.iter().all(|&v| v == 0));
}

#[test]
fn corrupted_weight_fails_reference_match() {
    let (mut cpu, _) = ternary_bench();
    let act = [19, -43, 7, -128, 64, 15, -29, 81];
    let row_major: Vec<i8> = vec![
        1, -1, 0, 1, -1, 1, 1, 0, // row 0
        0, 1, -1, -1, 1, 0, -1, 1, // row 1
    ];
    let original = pack_ternary_tile(2, 2, &row_major).unwrap();
    let mut corrupted = original.clone();
    corrupted[3] = (corrupted[3] + 1) % (TERNARY_LUT_SIZE as u8);
    let (actual, invalid, _) = run_ternary(&mut cpu, 2, 2, &act, &corrupted);
    assert!(!invalid);
    assert_ne!(Some(actual.clone()), ternary_tile(&act, &original, 2));
    assert_eq!(Some(actual), ternary_tile(&act, &corrupted, 2));
}

#[test]
fn compare_int8_and_ternary_tiles() {
    let (mut t_cpu, ternary_code_bytes) = ternary_bench();
    let (mut d_cpu, dot_code_bytes) = dot_bench();
    let groups = TERNARY_MAX_GROUPS; // 48 groups = 192 inputs
    let cols = groups * 4;
    let act: Vec<i8> = (0..cols)
        .map(|i| (((i * 53 + 17) % 256) as i16 - 128) as i8)
        .collect();

    // Deterministic balanced ternary rows (roughly 1/3 each of -1, 0, +1).
    let mut all_rows_ternary = vec![0i8; TERNARY_MAX_ROWS * cols];
    for r in 0..TERNARY_MAX_ROWS {
        for c in 0..cols {
            all_rows_ternary[r * cols + c] = match (r * 31 + c * 17 + 3) % 3 {
                0 => 0,
                1 => 1,
                _ => -1,
            };
        }
    }
    // Dense int8 rows for an additional non-ternary dot.s reference point.
    let mut all_rows_int8 = vec![0i8; TERNARY_MAX_ROWS * cols];
    for r in 0..TERNARY_MAX_ROWS {
        for c in 0..cols {
            all_rows_int8[r * cols + c] = (((r * 67 + c * 41 + 11) % 256) as i16 - 128) as i8;
        }
    }

    println!(
        "code bytes: dot.bin={dot_code_bytes}, ternary.bin={ternary_code_bytes} (+162 B LUT, +128 B acc, +7 B scratch, +2 B free ZP)"
    );
    let mut cycles_32 = 0u64;
    let mut cycles_64 = 0u64;
    for rows in [1usize, 4, 8, 16, 32, 64] {
        let raw_ternary = &all_rows_ternary[..rows * cols];
        let packed = pack_ternary_tile(rows, groups, raw_ternary).unwrap();
        assert_eq!(packed.len(), rows * groups);

        let expected = ternary_tile(&act, &packed, rows).unwrap();
        let (actual_t, invalid, t_cycles) =
            run_ternary(&mut t_cpu, rows as u8, groups as u8, &act, &packed);
        assert!(!invalid);
        assert_eq!(actual_t, expected);

        let mut dot_ternary_cycles = 0u64;
        let mut dot_dense_cycles = 0u64;
        for r in 0..rows {
            let row_t = &raw_ternary[r * cols..(r + 1) * cols];
            let (d_val, d_cyc) = run_dot(&mut d_cpu, &act, row_t);
            assert_eq!(Some(d_val), dot(&act, row_t));
            assert_eq!(d_val, i32::from(actual_t[r]), "row {r} mismatch");
            dot_ternary_cycles += d_cyc;

            let row_i8 = &all_rows_int8[r * cols..(r + 1) * cols];
            let (i8_val, i8_cyc) = run_dot(&mut d_cpu, &act, row_i8);
            assert_eq!(Some(i8_val), dot(&act, row_i8));
            dot_dense_cycles += i8_cyc;
        }

        if rows == 32 {
            cycles_32 = t_cycles;
        } else if rows == 64 {
            cycles_64 = t_cycles;
        }
        if rows >= 4 {
            assert!(
                t_cycles < dot_ternary_cycles,
                "expected ternary tile faster at rows={rows}: {t_cycles} vs {dot_ternary_cycles}"
            );
        }
        let ratio_t = dot_ternary_cycles as f64 / t_cycles as f64;
        let ratio_i8 = dot_dense_cycles as f64 / t_cycles as f64;
        let cyc_per_weight = t_cycles as f64 / (rows * cols) as f64;
        println!(
            "tile {rows:>2}x{cols}: weights {:>4} B vs {:>5} B | ternary {:>7} cyc ({cyc_per_weight:>5.1}/w) | dot(ternary) {:>7} cyc ({ratio_t:>5.2}x) | dot(int8) {:>7} cyc ({ratio_i8:>5.2}x)",
            packed.len(),
            rows * cols,
            t_cycles,
            dot_ternary_cycles,
            dot_dense_cycles,
        );
    }

    let marginal_per_row = (cycles_64 - cycles_32) / 32;
    let setup_cycles = cycles_64 - 64 * marginal_per_row;
    println!(
        "192-input breakdown: ~{setup_cycles} setup/LUT cycles (48 groups), ~{marginal_per_row} cycles/row accumulate"
    );
    assert!(
        cycles_64 * 10 < 64 * 53_417,
        "expected >10x speedup over best-case dot.s at 64x192"
    );
}
