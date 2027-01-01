# Tokens4C64

**New work for the Commodore 64, made with everything we know now.**

A blinking cursor, sixteen strange colours and a sound chip with a voice of its own. People have been finding new things inside this computer for more than forty years, and they are not finished. Neither are we.

Modern tools can show every raster line, search for the best tile set overnight and replay a whole evening key by key. That leaves more of the machine for the part we love. We are building a station that reads your letter, characters who remember it, and music worth leaving on after you stop playing, all on the 6510 itself, from a disk.

We want you to say "wow, I had no idea it could do that", and then to leave it running because you love it.

Tokens4C64 is apps, games, music and the tools to make your own, for a stock PAL machine.

**Where it is today.** Early, and honest about it. Native prototypes and integer kernel benches run in a CPU replay. No model, SID, VICE timing or hardware pass is claimed yet. Plan and evidence gates: [ROADMAP.md](ROADMAP.md). Background: [design guide](docs/design-guide.md), [hardware budget](docs/hardware-budget.md), [model plan](docs/model-plan.md), [prior art](docs/prior-art.md).

This is independent homebrew, not affiliated with or endorsed by the hardware makers. Platform names describe compatibility.

The prototypes below have known gaps on a real display: the lockhouse text has no character shapes, and the radio face and Night Shift have no frame clock. See [where the project stands](ROADMAP.md#where-the-project-stands).

## Try the Late Line letter desk

Use ca65 and ld65 from cc65, plus Rust with rustfmt and Clippy. From the checkout in a POSIX shell run

~~~sh
cargo fetch --locked
# Offline from here
mkdir -p target
ca65 -o target/show.o asm/show.s
ld65 -C asm/show.cfg -o target/show.prg -m target/show.map target/show.o
ca65 -o target/face.o asm/face.s
ld65 -C asm/face.cfg -o target/face.prg -m target/face.map target/face.o
ca65 -o target/lockhouse.o asm/lockhouse.s
ld65 -C asm/lockhouse.cfg -o target/lockhouse.prg -m target/lockhouse.map target/lockhouse.o
ca65 -o target/lowwater.o asm/lowwater.s
ld65 -C asm/lowwater.cfg -o target/lowwater.prg -m target/lowwater.map target/lowwater.o
ca65 -o target/nightshift.o asm/nightshift.s
ld65 -C asm/nightshift.cfg -o target/nightshift.prg -m target/nightshift.map target/nightshift.o
ca65 -o target/dot.o asm/dot.s
ld65 -C asm/dot.cfg -o target/dot.bin target/dot.o
ca65 -o target/ternary.o asm/ternary.s
ld65 -C asm/ternary.cfg -o target/ternary.bin target/ternary.o
cargo fmt --check
cargo clippy --all-targets --frozen -- -D warnings
cargo test --frozen
~~~

For a manual check use a stock PAL C64 profile in VICE x64sc with your own system ROMs. Autostart target/show.prg with the default uppercase character set. The BASIC line runs SYS 2061. Use the emulated keyboard.

1. Type HELLO, press Return to preview, then F1 to air the letter. On air is a local screen row only.
2. Type RAIN, press Return, add a question mark and press F1. HELLO stays on air. Editing invalidates the preview.
3. Delete the question mark. Return previews RAIN again. Press F3 then F1. The draft and preview should be blank and HELLO should remain.
4. Try a 33rd character. The editor holds 32 [PETSCII](https://sta.c64.org/cbm64petkey.html) bytes in the range 32 through 90. Change the station banner in asm/show.s and rebuild to customize the desk.

### Machine and test scope

The PRG uses the normal BASIC/KERNAL mapping with the system keyboard IRQ and [GETIN at $FFE4](https://www.c64-wiki.com/wiki/GETIN). The KERNAL owns zero page, keyboard buffer and IRQ work. Leave $0100 through $01FF for the shared stack. The screen at $0400 through $07E7 holds the three rows, with color RAM at $D800. A direct screen write avoids executing control bytes. There is no filesystem, network, persistent history or model output path. No bank switching, cartridge, REU, custom IRQ or audio yet.

With ca65/ld65 V2.19 and Rust 1.99.1 the PRG was 470 bytes including the load address. The 468 loaded bytes start at $0801 and end at $09D4. Check target/show.map after edits. Remaining space is unmeasured for inference. The CPU replay loads the PRG, checks the BASIC stub and executes NMOS 6502 instructions with a synthetic GETIN return, comparing each screen row and its boundaries against the Rust reference. It does not exercise the real keyboard IRQ, disk loader, VIC-II or SID.

The Rust reference uses std. Tests add mos6502 0.10.1 (BSD-3-Clause, default features) with bitflags 2.13.2 and log 0.4.35 (MIT or Apache-2.0). This portable CPU runner checks assembled bytes where a std-only reference would miss machine-code regressions. Fetch locked crates once. No test dependencies enter the PRG.

Next for [issue 1](https://github.com/pueo-labs/tokens4c64/issues/1) are a normal-speed PAL disk replay, keyboard and raster measurements under SID load, then packed rows and a first checkpoint token. This first desk previews the typed text itself. It has no generated reply or callback retrieval. Keep PRGs and ROMs out of releases.

### Check one signed row

Run `cargo test --frozen --test dot -- --nocapture` after building. This is an isolated arithmetic check in the style of the [NES row bounds](https://github.com/pueo-labs/tokens4nes/blob/2ddbc02/docs/math.md) and the [SNES integer reference](https://github.com/pueo-labs/tokens4snes/blob/05fc717/docs/math.md). The [6510 routine](asm/dot.s) uses shifts and additions for the seven low bits, then subtracts the sign bit contribution. It uses no multiplier, zero page, tables or additional chips.

| Address | Purpose |
| --- | --- |
| $2000 | 152 bytes of code in one reserved page. The test calls it with JSR. |
| $2100 and $2200 | Two rows of up to 192 signed bytes each |
| $2300 | Unsigned count. Zero produces zero. Counts over 192 return zero with carry set. |
| $2301 through $2303 | Little-endian signed 24-bit sum. A valid row returns carry clear. |
| $2304 through $2308 | Five bytes of scratch |

The routine clobbers A, X, Y and flags, clears decimal mode and uses only the two return-address bytes on the stack. The input range includes -128. Each product fits a signed 16-bit word. Even 192 copies of -128 times -128 sum to 3,145,728, below the signed 24-bit limit of 8,388,607.

The Rust tests compare every one-byte pair (65,536 cases), all 256 count bytes, mixed rows and repeated extremes. The harness rejects reads past either row and writes outside the return address and eight output or scratch bytes. Changing one weight must disagree with the original reference. These are synthetic inputs. The separate raw bench image is never linked into the desk PRG.

For this build, the NMOS CPU runner reports 319 to 520 cycles for one pair including JSR and RTS. A 192-pair zero row took 53,417 simulated cycles, and a row of -1 times -1 took 91,817. The runner counts CPU cycles without VIC-II bus contention or interrupts. They establish neither PAL timing nor an inference rate. Scaling, a checkpoint token and a VICE replay are still open.

### Compare a packed ternary lookup tile

Run `cargo test --frozen --test ternary -- --nocapture` after building. The [packed ternary tile kernel](asm/ternary.s) stores four weights in `{-1, 0, +1}` per byte in base-3 (`0..=80` with `0 -> 0`, `1 -> +1`, `2 -> -1`, group-major order), expands an 81-entry signed 16-bit lookup table for each 4-activation group, and accumulates across up to 64 output rows and 48 groups (192 signed inputs). Every accumulator stays within signed 16-bit range (`192 * 128 = 24,576 <= 32,767`).

| Address | Purpose |
| --- | --- |
| $00FB through $00FC | Two free user zero-page pointer bytes for group-major weight reads |
| $2000 | 253 bytes of read-only 6510 code in one reserved page. Called with JSR. |
| $2200 through $22BF | Up to 192 signed activation bytes (`4 * groups`) |
| $2300 and $2301 | `rows` (`0..=64`) and `groups` (`0..=48`). Out-of-range counts clear outputs and return carry set. |
| $2302 through $2308 | Seven bytes of scratch |
| $2400 and $2500 | 81-byte low and 81-byte high pages for the current 4-activation group LUT |
| $2600 and $2640 | Up to 64 signed 16-bit output sums (low and high bytes, valid calls return carry clear) |
| $3000 through $3BFF | Up to 3,072 group-major packed weight bytes (`rows * groups`). Any byte above 80 clears outputs and returns carry set. |

The routine clobbers A, X, Y and flags, clears decimal mode, uses four bytes on the stack (`$01FC` through `$01FF`), and reads or writes no other zero-page byte. The Rust tests check all 81 valid codes, all 175 invalid weight bytes (`81..=255`), dimension bounds, signed +/-24,576 accumulator extremes, a corrupted-weight negative control, and bit-exact agreement with `dot.bin` and the Rust integer reference on identical deterministic rows. Fixed resident working memory for code, LUT, accumulators, activations, control, scratch and free zero page is 746 bytes before weights, leaving the bulk of stock BASIC RAM (`$0801` through `$9FFF`) alongside `show.prg` (468 loaded bytes).

| Tile (`rows x 192`) | Weight bytes (ternary vs int8) | `ternary.bin` cycles | `dot.bin` on same ternary rows | `dot.bin` on dense int8 rows |
| --- | ---: | ---: | ---: | ---: |
| `1 x 192` | 48 vs 192 | 157,545 (820.5/w) | 67,880 (0.43x) | 72,707 (0.46x) |
| `4 x 192` | 192 vs 768 | 163,926 (213.4/w) | 271,522 (1.66x) | 290,975 (1.78x) |
| `8 x 192` | 384 vs 1,536 | 172,438 (112.3/w) | 543,045 (3.15x) | 581,798 (3.37x) |
| `16 x 192` | 768 vs 3,072 | 189,462 (61.7/w) | 1,086,090 (5.73x) | 1,163,449 (6.14x) |
| `32 x 192` | 1,536 vs 6,144 | 223,506 (36.4/w) | 2,172,181 (9.72x) | 2,326,940 (10.41x) |
| `64 x 192` | 3,072 vs 12,288 | 291,594 (23.7/w) | 4,344,362 (14.90x) | 4,653,624 (15.96x) |

With `ca65/ld65` V2.19 and Rust 1.99.1, the 48-group LUT build takes roughly 155,466 simulated cycles and each additional output row adds roughly 2,127 cycles (11.1 cycles per weight including inline code validation). A single row loses to `dot.bin` because LUT setup dominates; the lookup tile overtakes `dot.bin` by four rows and reaches 14.90x (ternary) to 15.96x (dense int8) at `64 x 192` with 4x smaller weights. These counts come from the standalone NMOS CPU runner without VIC-II badlines, CIA/SID interrupts or disk loading, and do not establish PAL wall-clock timing or an inference rate. Measuring the tile alongside an active VIC-II/SID/keyboard scene in VICE remains open.

### Compact animated VIC-II radio face

Run `cargo test --frozen --test face -- --nocapture` after building. The separate prototype [asm/face.s](asm/face.s) keeps [asm/show.s](asm/show.s) unchanged while adding an 8-frame changing-region radio face above the editor rows (rows 2, 4 and 5 only: a pulsing tuning lamp in color RAM, a moving 8-column dial needle and an 8x2 diagonal rain window).

| Approach (8 frames) | Extra bytes over `show.prg` (470 B) | Idle poll cost (6502 CPU cycles) |
| --- | ---: | ---: |
| Static `show.prg` baseline | 0 B | 17 cycles |
| Changing-region `face.prg` (32 B tables + code) | +182 B (652 B total) | 165 cycles (+148 cycles/tick, constant) |
| 8 prepacked full screen + color copies | 16,000 B (data only) | unmeasured |
| 8 swappable 2 KiB character banks | 16,384 B (data only) | unmeasured |

The animated prototype uses zero zero-page bytes and leaves rows 6 through 22 untouched. The CPU replay checks edit, preview, cancel (`F3`), air (`F1`), 32-column saturation and all 80 original letters while advancing the radio face on every poll, plus a planted-fault check that mutates the lamp color table. These are standalone CPU-runner counts; VIC-II badline contention, SID audio, raster IRQ pacing and normal-speed PAL VICE captures remain open for [issue 6](https://github.com/pueo-labs/tokens4c64/issues/6).

### Character-tile lockhouse mystery (Low Water C64)

Run `cargo test --frozen --test lockhouse -- --nocapture` after building. The optional prototype [asm/lockhouse.s](asm/lockhouse.s) keeps the Late Line letter desk untouched while testing four baked cardinal views (`NORTH`, `EAST`, `SOUTH`, `WEST`) of an old lockhouse using a shared 16-tile custom VIC-II character dictionary at `$2200` (`$D018 = $18`), 16x8 viewport screen-code/color blits, a neutral 3-note SID voice-1 turn motif (signaling every turn, never the answer), keyboard (`A`/`D`, `SPACE`, `1`-`3`, `Q`/`R`) and Joystick Port 2 (`$DC00`, edge-triggered) input, and game-owned clue/gate/reopen state.

| Approach (4 cardinal views) | Data / PRG bytes | Worst turn update (6502 CPU cycles) |
| --- | ---: | ---: |
| `lockhouse.prg` (code + HUD + 128 B tile dict + 512 B 4 views) | 2,511 B total | 8,767 cycles (idle poll: 55 cycles) |
| 4 full 40x25 screen + color copies | 8,000 B (data only) | unmeasured |
| 4 full hires bitmap + screen views | 36,000 B (data only) | unmeasured |

The guarded CPU replay verifies zero zero-page access, aligning both East and West flood marks before the South gatehouse permits solving Gate 2, wrong-gate refusal, duplicate-clue suppression, leave/reopen state preservation (`Q`/`R`), neutral SID register writes across turns, Joystick Port 2 edge triggering, and a mutated-tile negative control. Normal-speed PAL VICE captures, SID audio continuity, NTSC checks, and physical hardware remain open for [issue 5](https://github.com/pueo-labs/tokens4c64/issues/5).

### Low Water C64: Chapter 1 village RPG and SID return theme

Run `cargo test --frozen --test lowwater -- --nocapture` after building. The companion PRG [asm/lowwater.s](asm/lowwater.s) (`4,454 B` total, `4,452 B` loaded at `$0801..$1964`, `0` zero-page bytes, `6 B` peak stack) implements Low Water Chapter 1 natively for a stock 64 KiB PAL C64: a joystick-first (`$DC00`) and keyboard-shortcut readable 32x4 VIC-II village map (`$D018 = $14`), compact 3-verb selection box (`Brace`, `Relay`, `Anchor`), four canonical histories (`H0..H3`) with pairwise-distinct VIC-II return palettes and 3-voice PAL SID return themes (`$D400..$D418`), `LW01` save/reopen checkpoints, an 8-byte `LW_CARD_V1` state card, 8/8 distinct authored recombination lines, and an optional bounded 3-step native 6510 integer look-back kernel (`<= 10,127` CPU cycles per yield step, idle poll `55` cycles).

The guarded `mos6502` replay verifies bit-for-bit model-off == model-on invariance across all four histories (`H0..H3`), stock 64 KiB PAL BASIC RAM headroom (`31,899 B` model-off, `28,081 B` with optional ML workspace, vs `OVERSIZED_BITMAP_VIEWS` failing closed over `38,911 B`), five fail-closed look-back fixtures, and five planted 6510 bytecode negative controls. See [docs/lowwater.md](docs/lowwater.md) and [issue 3](https://github.com/pueo-labs/tokens4c64/issues/3) (CPU replay + static RAM tier only; VICE `x64sc` display/SID audio capture, NTSC timing, blind playtesting, and physical hardware remain open).

### Night Shift SID: three-voice autonomous acid-house instrument

Run `cargo test --frozen --test nightshift -- --nocapture` after building. The companion PRG [asm/nightshift.s](asm/nightshift.s) (`5,622 B` total, `5,620 B` loaded at `$0801..$1DF4`, `0` zero-page bytes, `8 B` peak stack) implements a warm-phosphor 3-voice SID (`$D400..$D418`) acid/electro instrument for a stock 64 KiB PAL C64: three playable lanes (bass, lead/stab, noise/triangle percussion) with immediate per-voice/master mutes and Joystick Port 2 (`$DC00`), four motif families (`M0..M1` dev, `M2..M3` held-out), contrasting `SLOW TENSION` vs `DROP REBUILD` briefs that change structural section shape (not only cutoff), separate `MOS 6581` vs `MOS 8580` filter calibration curves, and a non-blocking 8-slice native 6510 integer MAC producer (`<= 9,442` CPU cycles worst tick, `< 50.9%` of one usable PAL frame; idle poll `55` cycles) with atomic bar-boundary commits, `Stop`/stale-session guards, `Late` deadline rejection, `Bass Lock`, `Undo`, and `Keep`.

The guarded `mos6502` replay verifies bit-for-bit Rust-vs-6510 SID register trace SHA-256 parity across all 24 full 16-bar hands-off takes (`AUTHORED`, `RULES`, and `NATIVE` across `M0..M3` x both briefs), strict gate-off-before-gate-on ordering with zero stuck notes, stock 64 KiB BASIC RAM headroom (`30,731 B` authored, `26,913 B` with ML tile workspace, vs `OVERSIZED_DIGI_SAMPLE_BANK` failing closed over `38,911 B`), and six planted 6510 bytecode negative controls. See [docs/nightshift.md](docs/nightshift.md) and [issue 2](https://github.com/pueo-labs/tokens4c64/issues/2) (CPU replay + static RAM tier only; VICE `x64sc` display/analog 6581 vs 8580 audio capture, NTSC timing, blind listening tests, neural checkpoints, and physical hardware remain open).

### Host showcase (CRT diorama)

The canonical unadorned PAL capture is [docs/showcase/native.svg](docs/showcase/native.svg) (384x272 full bordered PAL frame rendered from the `mos6502` replay of unchanged `target/show.prg` using an original 8x8 host font, with no Commodore Character ROM bytes). Three exploratory **host showcase** CRT diorama views ([Left](docs/showcase/left.svg) | [Fixed](docs/showcase/fixed.svg) | [Right](docs/showcase/right.svg)) shift a monitor surround and outer bezel glass at distinct depths while painting the exact uncropped 384x272 PAL frame last at fixed `(64, 48)`. Run `cargo test --frozen --test diorama -- --nocapture` to check pixel-by-pixel SVG readback, uncropped border preservation, `show.prg` SHA-256 binding, and five planted negative controls. See [docs/showcase.md](docs/showcase.md) and [issue 4](https://github.com/pueo-labs/tokens4c64/issues/4) (host showcase only; no VICE timing, NTSC support, or hardware pass claimed).

### Would one suggested ending help?

The [entry experiment](tests/letters/typing.rs) follows the [SNES Quill comparison](https://github.com/pueo-labs/tokens4snes/blob/05fc717/tools/tokens4snes-cli/src/quill.rs) with a physical keyboard and a 32-column limit. Run `cargo test --frozen compare_entry -- --nocapture` after the build. F5 is simulated on the host only. The current desk keeps ordinary typing.

The [two sets of 40 original letters](tests/letters) were frozen before selecting the vocabulary. All 58 distinct development words of five letters or more would take 430 bytes with one terminator each, excluding lookup code. Among the held-out letters, 31 use only words found in development, including short words that get no hint. Both policies start at two typed letters and refuse to truncate. Shortest chooses the shortest match, breaking ties alphabetically. Unique requires exactly one match and at least three letters left.

| Held-out group | Policy | Plain keys | Accept every useful offer | Ignore alternate offers |
| --- | --- | ---: | ---: | ---: |
| Known vocabulary | Shortest | 662 | 440 | 549 or 553 |
| Known vocabulary | Unique | 662 | 471 | 570 or 563 |
| All letters | Shortest | 859 | 626 | 742 or 743 |
| All letters | Unique | 859 | 660 | 761 or 758 |

The replay counts one key per character, Delete (written as ~ in fixtures), F5, Return and F1. It recognizes the earliest exact profitable ending once per word and ignores either every even or every odd opportunity across the group. It never accepts a wrong ending. In the 40-letter group, Shortest offers 75 useful completions but also 60 mismatched and eight one-key endings. Unique offers 61 useful completions, 24 mismatches and zero one-key endings. Both preserve the two scripted corrections. Every expanded simulation matches the original key sequence and the native replay separately checks all 80 ordinary letters through F1.

Even with perfect rejection, the best conservative result on known letters saved 17.1% of keys. That misses the [20% trial target](https://github.com/pueo-labs/tokens4c64/issues/7). Keep hints off the 6510 for now. The study measures key counts only. A new policy needs fresh letters before a timed, paired VICE trial.

### Follow-up with fresh letters and stale F5 probes

Keep ordinary entry. A [host-only trial](tests/letters/completion.rs) saved 36 of
407 physical keys (8.8%) on 20 unseen letters in the conservative replay.
That falls short of the [20% target](https://github.com/pueo-labs/tokens4c64/issues/7).
The 6510 program still ignores F5. No hint row, dictionary or new state is
included in the PRG.

After the assembly steps above, replay the experiment with

~~~sh
cargo test --frozen --test replay completion -- --nocapture --test-threads=1
~~~

This reuses the original offer function but changes the dictionary cutoff,
includes extra saturation controls and checks stale presses against the
host desk after edits. The two trials have different vocabulary criteria.
The [80 original inputs](tests/letters/replication.txt) were fixed before the dictionary.
The first 30 development lines supply every distinct alphabetic word of at
least four letters. The next ten are stress cases. Lines 41 to 70 are unseen
ordinary letters. A line is known if all words of four or more letters are
in the dictionary. The final ten test names, unfamiliar prefixes, punctuation
and the right edge. The 52 words require 323 bytes with a terminator per
word and one final terminator. This is a table estimate, not a working RAM
or cycle measurement.

| Held-out letters | No hint | Shortest best | Shortest alternate | Unique best | Unique alternate |
| --- | ---: | ---: | ---: | ---: | ---: |
| Known (20) | 407 | 327 | 371 | 353 | 382 |
| Other (10) | 222 | 188 | 205 | 195 | 209 |
| Stress (10) | 198 | 197 | 198 | 198 | 198 |

After two letters, shortest chooses the shortest match with alphabetical
ties. Unique requires one match and at least three remaining letters.
Acceptance costs one key. Best takes every exact suffix that saves keys.
Alternate ignores the first such word and every other one in each group,
including later offers for that word. A simulated user knows the intended
text. Neither policy can append a partial suffix. The totals include Return
and F1, plus a wrong X and Delete before character three every fifth line.

On the known set, shortest alternate used 344 typed keys including Return
and F1, 22 accepts and five Deletes for five planted corrections. It showed
24 one-letter suffixes that could save nothing. Unique alternate used 367
typed keys, ten accepts and the same five Deletes, with no one-letter hints.
The extra stale-key probes are assertions outside the totals. Ignoring hints
preserved all three desk rows after every original key on all 80 letters.

These counts assume perfect recognition and exclude attention and listening
costs. A different policy needs fresh letters before any native port. Measure
lookup and display separately, then compare timed entry with people in VICE
before making speed claims.

## Why this machine

Make a one-screen program you might actually load again just to hear what the station does tonight. Let SID and the character display do the work; one good line is worth more than a slow paragraph.

**First playable experiment:** Late Line 64. Turn a dial, pick a town or topic, and hear a very short improvised caption with an original SID station sting. The show plays an authored line if the model cannot finish; a long wait should never trap the player.

**Baseline:** Stock 64 KiB C64, 6510 assembly. Pick a PAL profile for the initial receipt and test NTSC separately. Model/demo budget must include screen, stack, IRQ/audio and memory mapping; start with a disk-loaded PRG, and keep cartridge banks and REU as distinct optional experiments.

## Same promises across the family

- Target code, game framework, math kernels, and in-game agent harness in native assembly. Host-side model inspection, packing, integer reference, build and eval tools in Rust. Standard assemblers/linkers and emulators are tools, not runtime dependencies. No required Python, cloud inference, or cross-repo toolkit.
- A small, documented open-weight model on the target itself. Host arithmetic is a reference, not a hidden inference path. Record checkpoint/tokenizer rights, identity and hashes, quantization and packed sizes. A hardcoded or authored fallback is useful but never labeled inference.
- One example people can play, inspect, and build from source. Include a repeatable starter recipe and exact steps for an emulator replay before advertising the kit as usable.
- The game owns state, saves, and allowed actions. The on-target harness gives the model only relevant state, validates output, applies a fixed budget, and supports cancel and a truthful fallback. Model output never directly edits game state.
- Keep builds reproducible offline after explicit asset/tool acquisition. Record tool versions on receipts; test newer supported versions before adopting them. No proprietary firmware, commercial games, or borrowed art/audio in the repository. Audit weights, boot/header requirements, branding and assets before any public binary release.
- Keep separate receipts for host math, target math, visible gameplay, and physical hardware. Show measured input latency, memory and inference timing beside the exact build used. A synthetic kernel fixture is not a completed model, and an emulator pass is not a hardware pass.

## Planned Rust tools

Rust makes and inspects PRG/disk payloads, packs model data, and replays keyboard/joystick input with VICE. Verify memory map and IRQ/raster behavior instead of treating all nominal RAM as available. Evaluate a current 6502-family assembler with 6510 support.

## Build order

1. Measure the platform’s real memory and timing envelope; boot a visible original screen and play one fully authored interaction, including cancel.
2. Match the Rust reference on the target assembly kernels, verify packed weights, and generate one exact token from a real small checkpoint. A corrupted-weight or wrong-output fixture must fail.
3. Add the scoped agent interaction. Cold launch a visible demo, then match one local checkpoint token against the Rust integer reference with actual 6510 instructions. Report memory, latency, worst-frame/input delay, then test whether the improv beats a good authored line. No REU claim from a stock run and no system ROMs in public artifacts.
4. Document a fresh checkout, first playable replay, and one modification from the starter. Publish a short capture, honest limits, and how to reproduce it. Real hardware and public ROM distribution are separate gates.

References: [Commodore 64 Programmer’s Reference Guide](https://www.commodore.ca/manuals/c64_programmers_reference/c64-programmers_reference_guide-05-basic_to_machine_language.pdf) and [VICE](https://vice-emu.sourceforge.io/).

## License and material scope

Copyright (c) 2027 Nick Seal (Pueo Labs project).

From this revision, the original assembly, Rust implementation, build/test source, and original written documentation owned by Nick Seal are available under the [Apache License 2.0](LICENSE). This grants no new rights in third-party material and does not withdraw any prior grant or change previous releases.

Generated or imported assets, model weights and checkpoints, tokenizers, fixture data, fonts, graphics and music (including material embedded in source) are outside this new grant unless their rights are separately established. Existing upstream rights, license terms, and attribution continue to apply. Cargo license metadata identifies the original package code; publication, asset redistribution and binary release remain separate review gates.

The generated SVG views in `docs/showcase/`, test text corpora in `tests/letters/*.txt`, and host font, art and sound data are not newly licensed as assets by this change. cc65, VICE, the `mos6502` test dependency and Commodore system and character ROMs remain separate.

Commodore 64 and related platform names describe compatibility only. The linked NES and SNES reference implementations retain their own terms and attribution. No endorsement or trademark permission is implied.
