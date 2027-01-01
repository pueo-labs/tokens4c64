# Roadmap

The full scope is agreed in [#1](https://github.com/pueo-labs/tokens4c64/issues/1): a native model runtime, a prompt bench, finished games and tools, Rust host utilities with a model maker, and examples other people can change. This page puts that work in order and says what evidence closes each step. Planning detail is in the [hardware budget](docs/hardware-budget.md), the [model plan](docs/model-plan.md) and [prior art](docs/prior-art.md).

## Where the project stands

Seven assembled artifacts are checked by a CPU runner in CI. That proves instruction-level results against Rust references. It does not include the VIC-II, the SID, interrupts, a real keyboard scan, a disk drive or a KERNAL. There is no model inference.

| Artifact | What is proven | What is not |
| --- | --- | --- |
| `show.prg` | Letter editor, preview, cancel and air against a Rust reference | Boot, real keys, any generated reply |
| `face.prg` | Changing-region drawing and its CPU cost | Pacing. It advances one frame on every poll, so on a real machine it would run far too fast to see |
| `lockhouse.prg` | Scene logic and tile placement | A readable screen. It selects a character set at `$2000` but writes only tiles 64 to 79, so text and spaces use whatever RAM held at power-on |
| `lowwater.prg` | Four histories, save block, state card | A theme over time. Each theme is one held three-voice chord |
| `nightshift.prg` | 24 complete takes when the test sends a tick key for each step | Playing by itself. Auto sets a flag, and only the `W` key advances a step |
| `dot.bin`, `ternary.bin` | Exact integer results and CPU cycles | Time beside a display and music |

The gaps in the third column were found by reading the source on 2027-01-01. They are the first work below, because more features on top of them would be built on screens and sound nobody has checked. The same day, all five programs drew a first screen in a local VICE core, placed directly in RAM and with no input. That run showed the unreadable lockhouse text. The core contains Commodore ROMs, so it is not the milestone 1 evidence.

## Rules that hold throughout

- The stock PAL 64 KiB machine with one 1541 is the baseline. NTSC, REU, cartridge and turbo results are separate and labeled.
- Runtime and games are 6510 assembly. Host tools are Rust. Every game is complete with the model off.
- A speed figure appears beside its parity status and machine profile, or not at all. Parity uses the family's four tiers: T0 kernel, T1 layer, T2 token, each exact against the Rust integer reference, and T3, the fidelity of that integer reference to the float model.
- CPU runner, VICE, second emulator and physical machine are four different levels of evidence.
- No Commodore ROM, no weights and no disk or cartridge image enters the repository.

## Milestones

Work marked **no training** can start now. Custom model work is one separate open item, described by its limits and interface. Where a milestone mentions a trained model, its exit is reached with the best rules or authored version, and a model may take the slot later if it wins on held-out cases.

### 1. Boot in an emulator, legally (no training)

Two routes. An EasyFlash image starts from its own reset vector and needs no Commodore ROM. Open ROMs, fetched by hash and not stored here, run the ordinary PRG files. A developer's own ROMs remain a third, local route.

**Exit evidence:** CI boots the letter desk in `x64sc`, types a letter through the emulated keyboard matrix, and matches a reference picture and screen RAM. Night Shift plays 16 bars unattended and its note times are within one frame of the plan. Lockhouse text is legible from a randomized power-on RAM pattern. **Must fail:** a corrupted reset vector, a missing character glyph, and a player that advances once per poll.

### 2. Kernel bench on the real bus (no training)

Int8 and ternary row kernels designed for weights in RAM, timed with the display, a 50 Hz SID interrupt and the keyboard active.

**Exit evidence:** a table of cycles for the CPU runner, VICE with the display off, and VICE with everything on, for at least four shapes, all bit-exact with Rust. The [cost model](docs/hardware-budget.md#5-planning-cost-model) is refit and predicts a held-out shape within 10%. **Must fail:** one flipped weight, a poisoned `$01`, and an interrupt handler that clobbers a kernel pointer.

### 3. First exact token (no training)

One forward pass of unmodified `stories260K` on an unexpanded C64, reading weight slices from two disk sides.

**Exit evidence:** the greedy token and every layer checksum match an independent Rust integer reference for a one-token and a three-token prompt. The receipt states compute time and disk time apart. **Must fail:** one changed byte in a middle slice, swapped disk sides, and a wrong tokenizer.

### 4. Standalone prompt bench (no training for the parity lane)

A keyboard prompt, visible progress, raw output, cancel, and an inspector for model identity, memory and timing, on top of a resumable job runtime.

**Exit evidence:** a prompt typed at normal speed produces at least sixteen exact tokens in the labeled REU or cartridge profile, and the same screens run a stock-size synthetic model on 64 KiB. Cancel answers within a stated number of frames. **Must fail:** a stale result delivered after cancel, and a screen that reports a model that is not loaded.

### 5. First full game (no training)

Late Line 64. The host understands two letters that share their words and differ in intent, and picks a reply. Written rules do the reading first. Station facts stay in ordinary code.

**Exit evidence:** the game plays from boot to an ending. On letters nobody tuned against, the rules reader beats a keyword host by a margin fixed in advance. No lost key and no missed beat. A short playtest is recorded. **Must fail:** a reader that ignores word order, a reply that airs after the letter was withdrawn, and an invented station fact.

### 6. Model maker

Rust tools that reject an impossible shape, pack a model file, prove parity and score it on held-out letters. Training a model is the separate item.

**Exit evidence:** the fit calculator predicts packed bytes exactly for three synthetic models, and a packed file loads and matches Rust. **Must fail:** an oversized shape, a leaked held-out letter, and a file with one changed weight.

### 7. Music, graphics and speech

Night Shift playing whole sets by itself, a small sprite painter that draws from a letter's words, and three-voice formant speech. Each is optional.

**Exit evidence:** a blind, level-matched comparison of Night Shift's sources, an exact match between Rust and 6510 for the painter, and a listening test with a word list for speech. Recordings name the SID model. **Must fail:** a stuck note, a picture with one altered pixel, and a listening test with scrambled word order that still passes.

### 8. Second game

Low Water, chapter 1, with real themes and the tile scenery from the lockhouse study where it helps.

**Exit evidence:** four histories from boot to ending by keyboard and by joystick in VICE, with the look-back on and off, leaving identical saves. A first-time player finishes without help. **Must fail:** a recollection that contradicts the state card, and a save that carries generated text.

### 9. Maker kit

A small starter with one editable scene, the command-line tool, and a guide. Someone who did not write it changes a fact and a screen and proves the change.

**Exit evidence:** that person's log from a clean checkout with the network off after setup. **Must fail:** an edit that breaks the memory map or exceeds the text field.

### 10. Physical hardware

A stock PAL machine with a named board, VIC-II and SID revision, loading from a real or emulated drive that is named as such. Then NTSC, then expansions.

**Exit evidence:** video with audio of boot, the prompt bench and both games, and the on-screen checksums beside the emulator receipt. **Must fail:** the same check on a deliberately mismatched build.

## Order and parallel work

Milestone 1 comes first. After it, 2 and the job runtime in 4 can proceed side by side, and so can the Rust tools for 6. Milestone 3 needs 2. Nothing in 7 blocks 5.

## Ideas examined and set aside

- **Use the 1541's own 6502 as a second processor.** It has 2 KiB of RAM. About 4,096 ternary weights would fit in half of it. Our lookup kernel handles that many in about 45,000 cycles at 11 per weight, or 3% of an estimated 1.5M-cycle word. The drive cannot hold the lookup tables and the serial transfer costs time on both sides. Not worth it for arithmetic.
- **Read weights from disk for every token during play.** 67 s of loading per `stories260K` token even at 4.0 kB/s. Kept only for the first exact token.
- **Blank the screen while thinking.** It returns at most 5.5% of the CPU and takes away the game.
- **Train on SID register dumps.** The known public set is derived from composers' copyrighted work, and raw registers are a large, poor format for a 20 KB model.
- **Word completion on the desk.** Tried twice and closed in [#7](https://github.com/pueo-labs/tokens4c64/issues/7).
