# Tokens4C64

6510 assembly language model and agent experiments for Commodore 64, with a Rust host toolkit.

**Status: native keyboard prototype.** The letter desk runs in a CPU replay. No model, SID, VICE timing or hardware pass is claimed. This is independent homebrew, not affiliated with or endorsed by the hardware makers. Platform names describe compatibility.

## Try the Late Line letter desk

Use ca65 and ld65 from cc65, plus Rust with rustfmt and Clippy. From the checkout in a POSIX shell run

~~~sh
cargo fetch --locked
# Offline from here
mkdir -p target
ca65 -o target/show.o asm/show.s
ld65 -C asm/show.cfg -o target/show.prg -m target/show.map target/show.o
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

Next for [issue 1](https://github.com/pueo-labs/tokens4c64/issues/1) are a normal-speed PAL disk replay, keyboard and raster measurements under SID load, then integer kernel comparisons. This first desk previews the typed text itself. It has no generated reply or callback retrieval. Keep PRGs and ROMs out of releases.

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
