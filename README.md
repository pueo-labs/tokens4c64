# Tokens4C64

6510 assembly language model and agent experiments for Commodore 64, with a Rust host toolkit.

**Status: native keyboard prototype and signed arithmetic bench.** The letter desk runs in a CPU replay. No model, SID, VICE timing or hardware pass is claimed. This is independent homebrew, not affiliated with or endorsed by the hardware makers. Platform names describe compatibility.

## Try the Late Line letter desk

Use ca65 and ld65 from cc65, plus Rust with rustfmt and Clippy. From the checkout in a POSIX shell run

~~~sh
cargo fetch --locked
# Offline from here
mkdir -p target
ca65 -o target/show.o asm/show.s
ld65 -C asm/show.cfg -o target/show.prg -m target/show.map target/show.o
ca65 -o target/dot.o asm/dot.s
ld65 -C asm/dot.cfg -o target/dot.bin target/dot.o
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

For this build, the NMOS CPU runner reports 319 to 520 cycles for one pair including JSR and RTS. A 192-pair zero row took 53,417 simulated cycles, and a row of -1 times -1 took 91,817. The runner counts CPU cycles without VIC-II bus contention or interrupts. They establish neither PAL timing nor an inference rate. Packed weights, scaling, a checkpoint token and a VICE replay are still open.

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
