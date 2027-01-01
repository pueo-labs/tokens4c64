# Night Shift SID: Three-Voice Autonomous Acid-House Instrument

Companion implementation and verification study for [issue 2](https://github.com/pueo-labs/tokens4c64/issues/2). All existing binaries (`asm/show.s`, `asm/face.s`, `asm/lockhouse.s`, `asm/lowwater.s`, `asm/dot.s`, `asm/ternary.s`) and host showcase SVGs (`docs/showcase/`) remain untouched byte-for-byte, with zero new Cargo dependencies.

## Verification tier and honest limits

- **Verified locally now (6510 CPU replay + static 64 KiB PAL C64 RAM tier):**
  - Pure Rust standard library 3-voice PAL SID sequencer, 6581 vs 8580 filter calibration model, SHA-256 SID register trace hasher, warm-phosphor VIC-II HUD reference, and stock 64 KiB PAL C64 vs REU vs oversized digi-sample RAM budget comparison ([src/nightshift.rs](../src/nightshift.rs)).
  - Native 6510 PRG ([asm/nightshift.s](../asm/nightshift.s), [asm/nightshift.cfg](../asm/nightshift.cfg)) assembled with `ca65`/`ld65` (`5,622 B` total, `5,620 B` loaded at `$0801..$1DF4`, `10 SYS 2061` BASIC stub), using standard uppercase PETSCII (`$D018 = $14`), black background/border with warm-phosphor amber/yellow/red color RAM, `0` zero-page bytes, and `8 B` peak stack (`$01F8..$01FF`).
  - Bit-for-bit `mos6502 0.10.1` NMOS 6502 guarded CPU replay ([tests/nightshift.rs](../tests/nightshift.rs)) across all 24 full 16-bar (256-step) hands-off takes (`4` motif families `M0..M3` including `M2..M3` held-out x `2` contrasting briefs `SLOW TENSION` vs `DROP REBUILD` x `3` producer engines `AUTHORED`, `RULES`, `NATIVE`), plus `ELECTRO` + `8580` double-take continuation, verifying identical 48-byte `NS01` RAM state, all 8 VIC-II HUD rows, strict SID gate-off-before-gate-on ordering, zero stuck notes on Stop/mute/completion, and exact `$D400..$D418` SID register trace SHA-256 hashes.
  - Autopilot contract verification: non-blocking 8-slice bounded native 6510 signed 8x8 -> 16-bit MAC producer (`<= 9,442` CPU cycles worst tick, `< 50.9%` of one usable non-badline 50 Hz PAL frame), atomic bar-boundary commits, `Stop` (`X`) + stale post-Stop edit rejection, `Late` (`Q`) deadline rejection, `Bass Lock` (`L`/`V`) enforcement, `Undo` (`U`), `Keep` (`K`), immediate per-voice/master mutes (`1`/`2`/`3`/`M`), edge-triggered Joystick Port 2 (`$DC00`), and 6 planted 6510 bytecode negative controls.
- **Not claimed yet (open gates for issue 2):**
  - Unattended playback. "Hands-off" above means no producer choices were made during the take. The replay sends the `W` tick key for every step. `SPACE` or `A` only sets the Auto flag, and no timer or interrupt advances the sequencer yet.
  - The `NATIVE` engine is a bounded deterministic 6510 integer symbolic producer kernel (8x8 signed MAC over compact motif/section/feedback features), NOT a neural LLM checkpoint; neural checkpoint inference receipts remain tracked separately on issue 1.
  - No VICE `x64sc` stock PAL C64 display/audio capture, real CIA/VIC-II raster IRQ jitter measurement, or rendered analog 6581 vs 8580 waveform/filter capture with user-supplied system ROMs (CPU replay verifies exact `$D400..$D418` register writes and gate ordering only; 6581 and 8580 analog filter distortion must be auditioned and measured separately in VICE or on hardware).
  - No NTSC timing receipt, blind level-matched human listening comparison (`AUTHORED` vs `RULES` vs `NATIVE`), or physical stock C64 hardware test. No Commodore ROMs, borrowed music/assets, digi samples, or public binary releases are included.

## Target profile and assembled PRG/BIN receipts

Baseline machine: stock PAL Commodore 64 (`6510` CPU at `985,248 Hz`, `50.125 Hz` frame = `19,656` cycles, ~`18,581` usable cycles after worst-case 25-row text-mode VIC-II badline steals, `6` PAL frames per 16th-note step at `125.3 BPM`, `38,911 B` contiguous BASIC RAM at `$0801..=$9FFF`, VIC-II `$0400`/`$D800`/`$D018 = $14`, 3-voice SID `$D400..$D418`, Joystick Port 2 `$DC00`, KERNAL `GETIN` `$FFE4`).

| Artifact | Load range | File size | Loaded bytes | SHA-256 | Status |
| --- | --- | ---: | ---: | --- | --- |
| `target/show.prg` (unchanged) | `$0801..$09D4` | `470 B` | `468 B` | `3c9a49fdc5a4...` | Intact, green |
| `target/face.prg` (unchanged) | `$0801..$0A8A` | `652 B` | `650 B` | `9c2e66201ce4...` | Intact, green |
| `target/lockhouse.prg` (unchanged) | `$0801..$11CE` | `2,511 B` | `2,509 B` | `996e147b5d9a...` | Intact, green |
| `target/lowwater.prg` (unchanged) | `$0801..$1964` | `4,454 B` | `4,452 B` | `8bd9589f5dcf...` | Intact, green |
| `target/dot.bin` (unchanged) | `$2000..$2097` | `152 B` | `152 B` | `b81dbcb2b4b7...` | Intact, green |
| `target/ternary.bin` (unchanged) | `$2000..$20FC` | `253 B` | `253 B` | `ce15c0f20c94...` | Intact, green |
| `target/nightshift.prg` (new) | `$0801..$1DF4` | `5,622 B` | `5,620 B` | `36575ce852db...` | Guarded replay, green |

Build tools recorded on receipt: `ca65 V2.18 - Ubuntu 2.19-1`, `ld65 V2.18 - Ubuntu 2.19-1`, `rustc 1.100.0 (0ef1bc386 2026-11-09)`, `mos6502 0.10.1` (dev-dependency only; `lateline` library remains 100% Rust stdlib with zero external dependencies).

## Stock 64 KiB PAL C64 RAM vs separate expansion profiles

Under default BASIC/KERNAL banking (`$01 = $37`), contiguous disk-loaded BASIC RAM (`$0801..=$9FFF`) is `38,911 B`. Out-of-scope digi/PCM sample banks are rejected by the negative comparator; external 1750 REU capacity is tracked strictly separately and never added to stock RAM headroom.

| Profile | Hardware tier | Loaded PRG | Digi PCM bank | SID IRQ + 1541 reserve | ML tile workspace | External expansion | Total BASIC RAM used | BASIC RAM headroom (`38,911 B` cap) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `STOCK_PAL_AUTHORED` | Stock 64 KiB PAL C64 | `5,620 B` | `0 B` | `2,560 B` | `0 B` | `0 B` | `8,180 B` | `30,731 B` |
| `STOCK_PAL_NATIVE_PRODUCER` | Stock 64 KiB PAL C64 | `5,620 B` | `0 B` | `2,560 B` | `3,818 B` | `0 B` | `11,998 B` | `26,913 B` |
| `REU_1750_OPTIN` | Separate C64 + 1750 REU | `5,620 B` | `0 B` | `2,560 B` | `3,818 B` | `524,288 B` | `11,998 B` | `26,913 B` |
| `OVERSIZED_DIGI_SAMPLE_BANK` | Negative comparator (4-bit PCM) | `5,620 B` | `40,960 B` | `2,560 B` | `0 B` | `0 B` | `49,140 B` | **OVER BUDGET (`+10,229 B`)** |

## Three-way producer replay receipts (`mos6502 0.10.1`, 6581 ACID, 16-bar hands-off takes)

All 24 takes (`M0`/`M1` dev + `M2`/`M3` held-out x `SLOW TENSION`/`DROP REBUILD` x `AUTHORED`/`RULES`/`NATIVE`) completed 256 steps cleanly (`finished = 1`, `attempts <= 16`, `0` stuck notes, `0` zero-page bytes accessed, `55` cycles idle poll, `8 B` peak stack) with bit-for-bit Rust-vs-6510 SID register trace SHA-256 parity.

| Motif | Brief | `AUTHORED` (edits / worst cy / SID SHA-256) | `RULES` (edits / worst cy / SID SHA-256) | `NATIVE` 6510 MAC (edits / worst cy / SID SHA-256) |
| --- | --- | --- | --- | --- |
| `M0` (dev) | `SLOW TENSION` | `0` / `6,750` / `e1042330dca3` | `9` / `7,192` / `cb6453cb7f98` | `15` / `9,325` / `6159926890f8` |
| `M0` (dev) | `DROP REBUILD` | `0` / `6,753` / `f9df48ba8cd2` | `12` / `7,219` / `9675dd60b49e` | `11` / `9,327` / `3d8f546badce` |
| `M1` (dev) | `SLOW TENSION` | `0` / `6,750` / `cc0b66cc298b` | `9` / `7,192` / `fc4138c56a30` | `12` / `9,421` / `88c37e3764e1` |
| `M1` (dev) | `DROP REBUILD` | `0` / `6,753` / `3273e2e87cf1` | `12` / `7,224` / `bfe7ef9fdf4a` | `11` / `9,400` / `ae6d964a6c4a` |
| `M2` (held-out) | `SLOW TENSION` | `0` / `6,836` / `3cf1d5d8517a` | `9` / `7,278` / `26644a177aab` | `6` / `9,416` / `98db837db123` |
| `M2` (held-out) | `DROP REBUILD` | `0` / `6,839` / `1f86c4343c04` | `12` / `7,305` / `61eacb6bfc3c` | `15` / `9,424` / `543955f35866` |
| `M3` (held-out) | `SLOW TENSION` | `0` / `6,751` / `15016ccbf814` | `9` / `7,193` / `a60cd1af8397` | `5` / `9,283` / `63a76d0e770c` |
| `M3` (held-out) | `DROP REBUILD` | `0` / `6,754` / `01b451a56c50` | `12` / `7,225` / `24b2d2a6b9e5` | `11` / `9,315` / `eb6e45999abc` |

Peak tick across all 24 takes plus the `ELECTRO` + `8580` double-take continuation was `9,442` standalone NMOS 6502 cycles (`< 50.9%` of one usable non-badline PAL frame `18,581` cycles), achieved by combining changing-region VIC-II tick updates (`redraw_tick_hud`) with an 8-slice producer (`1` candidate op scored per tick across steps `1..8`, leaving `8` full steps of slack before each bar downbeat).

## Contrasting briefs and 6581 vs 8580 SID calibration

- **Section shape contrast (`SLOW TENSION` vs `DROP REBUILD` on identical motif/seed/style/SID):**
  - `SLOW TENSION` builds monotonically across `INTRO -> LIFT -> TENS -> REPR`; during bars `8..11`, all three voices run at full density (`V3` percussion `>= 24` hits, full 16th-note bass drive).
  - `DROP REBUILD` opens energetically, drops into a structural breakdown during bars `8..11` (`V3` percussion `= 0` hits, `V1` bass thinned to half-time pulses `< 50%` of `SLOW TENSION` bass note-on count), then rebuilds at full 3-voice percussion/accent density on bar `12`.
- **Declared SID chip profiles (`MOS 6581` vs `MOS 8580`):**
  - `MOS 6581` uses higher cutoff floor (`$38`), wider accent cutoff jump (`+$24`), resonance cap `9`, and LP mode (`$1F`) to account for 6581 dark/non-linear saturation.
  - `MOS 8580` uses lower linear cutoff floor (`$14`), calibrated accent cutoff jump (`+$1A`), resonance cap `13`, and LP/LP+BP (`$1F`/`$3F`) on Electro lifts.
  - On both chip profiles, planned accented bass steps verify `mean_accent_fc >= mean_normal_fc + 25` alongside tightened pulse width (`$0280` vs `$0600`) and faster bite envelope (`AD=$06, SR=$52`).

## Native 6510 controls

| Input | Action |
| --- | --- |
| `SPACE` / `RETURN` / `A` | Start Auto hands-off 16-bar take (automatically starts a fresh take when at `DONE`) |
| `W` | Advance one 16th-note sequencer tick (SID step write + changing-region HUD + bounded producer slice) |
| `X` | Stop: halts Auto, increments `session_id` (invalidating pending candidates), silences all 3 SID voices |
| `N` | New take: resets bar/step/arrangement/counters, increments `session_id`, silences SID |
| `G` / Joystick Up | Toggle style (`ACID` vs `ELECTRO`) |
| `P` / Joystick Down | Toggle contrasting brief (`SLOW TENSION` vs `DROP REBUILD`) |
| `F` | Toggle declared SID profile (`6581` vs `8580`) |
| `L` | Toggle Bass Lock (`LK` locked default vs `OP` open) |
| `E` | Cycle producer engine (`AUTH`, `RULE`, `NATV`) |
| `T` / Joystick Left-Right | Select motif family (`M0..M3`: 2 dev + 2 held-out) |
| `S` | Cycle seed (`0..7`) |
| `1` / `2` / `3` / `M` / Joy Fire | Immediate Voice 1/2/3 mute or Master mute (gates off muted voice immediately) |
| `U` / `K` | Undo last accepted section edit (restores exact `undo_buf`) / Keep accepted section |
| `Q` / `V` | Queue late-deadline probe (`LATE`) / illegal bass-mutation probe (`REJ` while locked) |

## Six planted 6510 bytecode negative controls (`tests/nightshift.rs`)

All six controls patch assembled `target/nightshift.prg` bytes and execute on `mos6502 0.10.1`:

1. **Planted stuck-note bug on Stop (`X`):** NOPs out `jsr sid_silence_all` in `cmd_stop` -> caught by the zero-stuck-notes gate monitor.
2. **Planted stale edit leak after Stop (`X`):** NOPs out `inc session_id` in `cmd_stop` -> caught by the stale-session freshness check.
3. **Planted bass-lock bypass:** replaces `lda bass_locked` in `validate_and_commit` with `lda #0; nop` -> caught by the bass-lock invariant check.
4. **Planted broken Undo (`U`):** NOPs out `jsr restore_undo_buf` in `cmd_undo` -> caught by the arrangement restoration check.
5. **Planted 6581/8580 filter profile collapse:** patches `sid_cal_8580[0]` (`$14 -> $38`) -> caught by the SID register trace check.
6. **Planted contrasting-brief breakdown collapse:** patches `sec_voice_mask_tbl[6]` (`3 -> 7`) and `sec_v3_mode_tbl[6]` (`0 -> 3`) -> caught by the breakdown SID trace parity check.

## Reproduce locally

~~~sh
cargo fetch --locked
mkdir -p target
ca65 -o target/nightshift.o asm/nightshift.s
ld65 -C asm/nightshift.cfg -o target/nightshift.prg -m target/nightshift.map target/nightshift.o
cargo fmt --check
cargo clippy --all-targets --frozen -- -D warnings
cargo test --frozen --test nightshift -- --nocapture
~~~
