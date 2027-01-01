# Low Water C64: Chapter 1 Village RPG, 3-Voice SID Return Theme, and Bounded Look-Back Study

Companion implementation and verification study for [issue 3](https://github.com/pueo-labs/tokens4c64/issues/3), following the shared Low Water series contract ([Tokens4NES#128](https://github.com/pueo-labs/Tokens4NES/issues/128)). Existing binaries (`asm/show.s`, `asm/face.s`, `asm/lockhouse.s`, `asm/dot.s`, `asm/ternary.s`) and all host showcase SVGs (`docs/showcase/`) remain untouched byte-for-byte.

## Verification tier and honest limits

- **Verified locally now (6510 CPU replay + static 64 KiB C64 RAM tier):**
  - Pure Rust standard library Chapter 1 reference, 8/8 distinct authored recombination lines, 8-byte `LW_CARD_V1` contract verifier, 3-voice PAL SID arrangement tables, VIC-II return palettes, and stock 64 KiB PAL C64 vs REU vs oversized bitmap RAM profile comparison ([src/lowwater.rs](../src/lowwater.rs)).
  - Native 6510 PRG ([asm/lowwater.s](../asm/lowwater.s), [asm/lowwater.cfg](../asm/lowwater.cfg)) assembled with `ca65`/`ld65` (`4,454 B` total, `4,452 B` loaded at `$0801..$1964`, `10 SYS 2061` BASIC stub), using standard uppercase PETSCII (`$D018 = $14`), `0` zero-page bytes, and `6 B` peak stack (`$01FA..$01FF`).
  - Bit-for-bit `mos6502 0.10.1` NMOS 6502 guarded CPU replay ([tests/lowwater.rs](../tests/lowwater.rs)) across all four canonical histories (`H0..H3`) start-to-ending BOTH model-off and model-on, verifying identical canonical state, `LW01` save block, `LW_CARD_V1` state card, 16-bit canonical digest, VIC-II village map/colors/border/background, and 3-voice SID register writes (`$D400..$D418` with gate-off before gate-on ordering), plus edge-triggered Joystick Port 2 (`$DC00`) replay, 5 fail-closed look-back fixtures, 5 planted 6510 bytecode negative controls, and `OVERSIZED_BITMAP_VIEWS` RAM over-budget rejection.
- **Not claimed yet (open gates for issue 3):**
  - A theme that moves over time. Each return theme is one three-voice chord that stays gated on until the next one. No player or interrupt steps through notes yet.
  - No VICE `x64sc` stock PAL C64 display capture, VIC-II badline contention timing, or CIA/SID IRQ measurement with user-supplied system ROMs.
  - No rendered analog 6581 vs 8580 SID filter audio capture (CPU replay checks register writes and gate ordering only; 6581 and 8580 analog filters differ and must be measured separately in VICE or on hardware).
  - No NTSC timing receipt, human playtest, blind authored-recombination vs learned-look-back evaluation, or physical stock C64 hardware pass. No Commodore ROMs, borrowed art/audio, or public binary releases are included.

## Target profile and assembled PRG/BIN receipts

Baseline machine: stock PAL Commodore 64 (`6510` CPU at `985,248 Hz`, `50.125 Hz` frame ~`19,656` cycles, `65,536 B` RAM with `38,911 B` contiguous BASIC RAM at `$0801..=$9FFF`, VIC-II 40x25 character display at `$0400` + Color RAM `$D800` + `$D018 = $14`, 3-voice SID at `$D400..$D418`, Joystick Port 2 at `$DC00`, KERNAL `GETIN` at `$FFE4`).

| Artifact | Load range | File size | Loaded bytes | SHA-256 | Status |
| --- | --- | ---: | ---: | --- | --- |
| `target/show.prg` (unchanged) | `$0801..$09D4` | `470 B` | `468 B` | `3c9a49fdc5a4...` | Intact, green |
| `target/face.prg` (unchanged) | `$0801..$0A8A` | `652 B` | `650 B` | `9c2e66201ce4...` | Intact, green |
| `target/lockhouse.prg` (unchanged) | `$0801..$11CE` | `2,511 B` | `2,509 B` | `996e147b5d9a...` | Intact, green |
| `target/dot.bin` (unchanged) | `$2000..$2097` | `152 B` | `152 B` | `b81dbcb2b4b7...` | Intact, green |
| `target/ternary.bin` (unchanged) | `$2000..$20FC` | `253 B` | `253 B` | `ce15c0f20c94...` | Intact, green |
| `target/lowwater.prg` (new) | `$0801..$1964` | `4,454 B` | `4,452 B` | `8bd9589f5dcf...` | Guarded replay, green |

Build tools recorded on receipt: `ca65 V2.18 - Ubuntu 2.19-1`, `ld65 V2.18 - Ubuntu 2.19-1`, `rustc 1.100.0 (0ef1bc386 2026-11-09)`, `mos6502 0.10.1` (dev-dependency only; `lateline` library remains 100% Rust stdlib with zero external dependencies).

## Stock 64 KiB PAL C64 RAM vs separate expansion profiles

Under default BASIC/KERNAL banking (`$01 = $37`), `26,625 B` of the 64 KiB address space are occupied by zero page/stack/KERNAL vectors (`$0000..$03FF`), VIC-II screen RAM (`$0400..$07FF`), BASIC/KERNAL ROMs, upper `$C000` RAM, and I/O registers (`$D000..$DFFF`), leaving `38,911 B` of contiguous disk-loaded BASIC RAM (`$0801..=$9FFF`). External expansion (such as a 1750 REU) is tracked separately and never added to stock 64 KiB RAM headroom.

| Profile | Hardware tier | Loaded PRG | Bitmap views | SID + 1541 I/O reserve | ML tile scratch + weights | External expansion | Total BASIC RAM used | BASIC RAM headroom (`38,911 B` cap) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `STOCK_PAL_OFF` | Stock 64 KiB PAL C64 | `4,452 B` | `0 B` | `2,560 B` | `0 B` | `0 B` | `7,012 B` | `31,899 B` |
| `STOCK_PAL_ML` | Stock 64 KiB PAL C64 | `4,452 B` | `0 B` | `2,560 B` | `3,818 B` | `0 B` | `10,830 B` | `28,081 B` |
| `REU_1750_OPTIN` | Separate C64 + 1750 REU | `4,452 B` | `0 B` | `2,560 B` | `3,818 B` | `524,288 B` | `10,830 B` | `28,081 B` |
| `OVERSIZED_BITMAP_VIEWS` | Negative comparator (4 hires bitmaps) | `4,452 B` | `36,000 B` | `2,560 B` | `3,818 B` | `0 B` | `46,830 B` | **OVER BUDGET (`+7,919 B`)** |

The `3,818 B` optional ML workspace budget in `STOCK_PAL_ML` matches the exact measured footprint of `asm/ternary.s` (`746 B` fixed code/LUT/accumulators/activations + `3,072 B` for a `64 x 192` packed ternary weight tile).

## Four-history canonical parity and model-off vs model-on receipts (`mos6502 0.10.1`)

Every chapter history (`H0..H3`) walks the dock/beds (`..`), witnesses a crossing hazard slip (`H`), resolves via one of the three named verbs (`B` Brace, `R` Relay, `A` Anchor), records Choice 1 (`1` Ferry vs `2` Seed beds) and Choice 2 (`1` Lend lamp / Reserve `-2` supply vs `2` Keep lamp / Convoy `+2` delay), transitions to the return village with a pairwise-distinct 32x4 VIC-II village map/palette and pairwise-distinct 3-voice PAL SID return theme BEFORE NPC dialogue, talks to Kit (`I`) and Nell (`O`), commits the authored ending (`E`), and completes a `LW01` save/reopen cycle (`S`).

Model-on runs enable `M` and step the bounded 3-step native 6510 integer look-back (`L, L, L`) at return before ending and save/reopen. Note that `mos6502` cycle counts measure standalone NMOS 6502 CPU execution without VIC-II badline steals or CIA/SID interrupt jitter; real-time PAL frame budgets still require VICE `x64sc` measurement.

| History | Route | Canonical digest | SID phrase (`V1/V2/V3`, `FC_HI`) | VIC-II `(border, bg)` | ML class (`L,L,L`) | `off == on` canon + VIC-II + SID | CPU cycles (off / on) | Worst step / LB yield | Stack high-water |
| --- | --- | --- | --- | --- | ---: | --- | ---: | ---: | ---: |
| `H0` | Ferry + Lend lamp (` .. HB11IOES`) | `0x556c` | `1` (`$189D/$1388/$09C4`, `$90`) | `(14, 6)` | `1` | `true` | `96,957 / 135,108` | `10,127 / 10,127` | `6 B` |
| `H1` | Ferry + Keep lamp (` .. HR12IOES`) | `0xf042` | `2` (`$173B/$116B/$09C4`, `$54`) | `(6, 0)` | `3` | `true` | `97,076 / 135,245` | `10,105 / 10,105` | `6 B` |
| `H2` | Seeds + Lend lamp (` .. HA21IOES`) | `0xf813` | `3` (`$20D9/$1A12/$0684`, `$A8`) | `(5, 0)` | `2` | `true` | `97,223 / 135,382` | `10,101 / 10,101` | `6 B` |
| `H3` | Seeds + Keep lamp (` .. HR22IOES`) | `0x353c` | `4` (`$15ED/$116B/$0751`, `$44`) | `(11, 0)` | `2` | `true` | `97,292 / 135,514` | `10,094 / 10,094` | `6 B` |

Idle poll cost (no key / no joystick edge): `55` CPU cycles. Zero-page reads/writes: `0` (enforced on every CPU cycle by `Guarded` bus). Every single step including full screen/color redraw and 6510 signed 8x8 -> 16-bit MAC look-back yield completes in `<= 10,127` CPU cycles (< 52% of one 50 Hz PAL frame).

## Native 6510 controls and bounded look-back contract

`asm/lowwater.s` owns all canonical state (`canon_state`, 16 bytes), the `LW01` save block (`20 B`: `"LW01"` + canonical copy only, zero prose), and the versioned 8-byte `LW_CARD_V1` state card.

| Input | Action |
| --- | --- |
| Joystick Port 2 Left/Right or `,` / `.` | Walk along the 8-column village causeway (`0..=2` Dock/Kit, `3..=4` Sluice Gate, `5..=7` Seed Beds/Nell) |
| Joystick Port 2 Fire or `SPACE` / `RETURN` | Context action at current landmark (witness Kit at Dock, witness Nell at Beds, enter crossing at Gate) |
| `I` / `O` or Joystick Up | Keyboard topic shortcuts for Kit (Dock) and Nell (Beds), recording witness flags without a text parser |
| `C` or Joystick Down | Toggle `LW_CARD_V1` state card highlight on row 17 |
| `G` | Move directly to Sluice Gate crossing (`STAGE 0 -> 1`) |
| `H` | Crossing hazard slip (`STAGE -> 1`, increments `retries` without losing progress) |
| `B` / `R` / `A` | Compact 3-verb selection box: **Brace**, **Relay**, or **Anchor** (`STAGE 0..1 -> 2`, records `event1`) |
| `1` / `2` | Choice 1 (`1` Ferry / `2` Seed beds, sets `promise_id`) then Choice 2 (`1` Lend lamp `-2` supply / `2` Keep lamp `+2` delay, enters `STAGE 4`, switches VIC-II return map and 3-voice SID return theme) |
| `E` | Commit authored ending (`STAGE 4 -> 5`, sets `ending_reached = 1`) |
| `S` | Save and reopen `LW01` checkpoint (`visits += 1`, preserves all canonical state, wipes ephemeral look-back state) |
| `N` | Start a new run (increments `revision_seq`, resets canonical state and arrival SID theme, wipes ephemeral look-back) |
| `M` / `T` | Toggle optional native 6510 look-back (`0` OFF / `1` ON) or cycle seed (`0..=7`); clears pending look-back without altering canonical state |
| `L` / `F` | Advance one bounded 6510 look-back yield step (`0/3 -> 1/3 -> 2/3 -> 3/3`) or finish to `3/3` (`MLOK` or honest `ABST`; instant `AUTH` when model OFF) |
| `U` / `X` | Simulate late deadline (`LATE`) or one-key cancel (`CANC`): aborts look-back and returns immediately to authored recombination |

## Planted negative controls verified on `mos6502 0.10.1`

`tests/lowwater.rs` verifies five fail-closed look-back fixtures, world-state contradiction/directive rejection in `validate_candidate_line`, `OVERSIZED_BITMAP_VIEWS` RAM over-budget rejection, and five planted 6510 bytecode mutations on `target/lowwater.prg`:

1. **Planted canonical state corruption during look-back:** patches `lda #LB_STATUS_MLOK; sta lb_status; rts` so `sta` overwrites `supply` instead, runs `M, B, 1, 2, F` (`H1`, where `supply = 4`) on `mos6502`, and asserts both canonical RAM and the 16-bit canonical digest catch the mutation.
2. **Planted stale look-back leak after cancel (`X`):** patches `jsr clear_lookback` in `cmd_cancel` to `nop; nop; nop` (`$EA $EA $EA`), runs `M, B, 1, 1, F, X`, and asserts the telemetry row check catches the leaked look-back state.
3. **Planted ephemeral prose leak across save/reopen (`S`):** patches `jsr clear_lookback` in `cmd_save_reopen` to `nop; nop; nop`, runs `M, B, 1, 1, F, S`, and asserts the dialogue row check catches ephemeral look-back surviving into a reopened save.
4. **Planted stale-history leak across new run (`N`):** patches `jsr clear_lookback` in `cmd_new_run` to `nop; nop; nop`, runs `M, B, 1, 1, F, N`, and asserts the telemetry row check catches stale look-back leaking across branches.
5. **Planted SID return-theme collapse:** patches `sid_v1_hi_tbl` for `H1` (`$17 -> $18`) to duplicate `H0`, runs `R, 1, 2`, and asserts the SID register guard catches the collapsed return theme.

## Reproduce locally

~~~sh
cargo fetch --locked
mkdir -p target
ca65 -o target/lowwater.o asm/lowwater.s
ld65 -C asm/lowwater.cfg -o target/lowwater.prg -m target/lowwater.map target/lowwater.o
cargo fmt --check
cargo clippy --all-targets --frozen -- -D warnings
cargo test --frozen --test lowwater -- --nocapture
~~~
