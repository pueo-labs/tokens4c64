# Tokens4C64

6510 assembly language model and agent experiments for Commodore 64, with a Rust host toolkit.

**Status: design seed.** No executable, model, benchmark, or physical hardware pass is claimed. This is independent homebrew, not affiliated with or endorsed by the hardware makers. Platform names describe compatibility.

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

## This platform’s Rust tools

Rust makes and inspects PRG/disk payloads, packs model data, and replays keyboard/joystick input with VICE. Verify memory map and IRQ/raster behavior instead of treating all nominal RAM as available. Evaluate a current 6502-family assembler with 6510 support.

## Build order

1. Measure the platform’s real memory and timing envelope; boot a visible original screen and play one fully authored interaction, including cancel.
2. Match the Rust reference on the target assembly kernels, verify packed weights, and generate one exact token from a real small checkpoint. A corrupted-weight or wrong-output fixture must fail.
3. Add the scoped agent interaction. Cold launch a visible demo, then match one local checkpoint token against the Rust integer reference with actual 6510 instructions. Report memory, latency, worst-frame/input delay, then test whether the improv beats a good authored line. No REU claim from a stock run and no system ROMs in public artifacts.
4. Document a fresh checkout, first playable replay, and one modification from the starter. Publish a short capture, honest limits, and how to reproduce it. Real hardware and public ROM distribution are separate gates.

References: [Commodore 64 Programmer’s Reference Guide](https://www.commodore.ca/manuals/c64_programmers_reference/c64-programmers_reference_guide-05-basic_to_machine_language.pdf) and [VICE](https://vice-emu.sourceforge.io/).
