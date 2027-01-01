# Prior art on the C64

Checked 2027-01-01 by opening the linked pages. Performance figures are the projects' own claims. None was reproduced here. No code, weights, data or art from these projects is used.

## Language models

| Project | What it is | Claimed speed and evidence | Lesson |
| --- | --- | --- | --- |
| [ytmytm/llama2.c64](https://github.com/ytmytm/llama2.c64) (MIT) | `llama2.c` in C through oscar64, `stories260K` in float32, needs a 2 MB or larger REU | About one token every 8 minutes, the author's estimate. Same greedy text as `llama2.c` for the shown prompt | Almost all time is in the matrix multiply. Int8 and a smaller REU were left open |
| [OnurGumus/zero-csharp C64Llm](https://github.com/OnurGumus/zero-csharp/tree/master/samples/C64Llm) | `stories260K` at int8 in F# with a 6502 dot product, 512 KB REU | About 60 s per token early in a story, 100 cycles per product, in VICE. Says not yet tried on real hardware | A 512 KB REU is enough. Power-of-two row scales cost almost nothing in agreement with the float model |
| [gizmo64k/soulplayer-c64](https://github.com/gizmo64k/soulplayer-c64) (GPL-3.0) | 25K-parameter int8 transformer in assembly, stock machine, 20-token context | About 60 s per token | A 25 KB model fits beside its own code. Check quality through the real integer softmax |
| [ediril/c64-llm](https://github.com/ediril/c64-llm) (MIT) | 16 ternary one-layer transformers of about 17 KB, loaded from a 1541, plus small routers, stock machine | About 2 to 4 s per answer. Reports 142 of 173 blind paraphrases right and 640 of 640 exact training targets | Routing plus small specialists is fast. The answers are 640 trained texts, so the router carries the understanding. Word order is not modeled, by its own account |
| [ReadyOS C64 LLM](https://readyos-c64.github.io/UltimateExperiments/tiny21/) | Three int8 character models, for a C64 Ultimate at 64 MHz with a REU, and a REU edition | 30.7 and 32.4 s for two standard prompts at 64 MHz, [measured on hardware](https://github.com/ReadyOS-C64/UltimateExperiments/blob/main/Tiny21/docs/TECHNICAL.md) | Turbo and expansion change the question. Keep those results out of stock tables |
| [sttts/claw64](https://github.com/sttts/claw64) (GPL-3.0) | Agent loop on the C64 with the model elsewhere | Not local inference | The loop, tools and screen are feasible. The model is the hard part |

### The recollection that a `llama2.c` port needs a REU is correct

The float port needs at least 2 MB because the weights stay float32. At int8 the same checkpoint fits 512 KB, as the F# port shows. On a stock machine it can only be read in slices from disk. We did not find anyone who has published an exact `stories260K` token from an unexpanded C64. That is an absence in a limited search, not a claim to be first.

## Related 6502 work

- [Scottcjn/elya-nes](https://github.com/Scottcjn/elya-nes) (Apache-2.0): ternary character transformer, 1,134,432 cycles per token in an emulator, with swapped experts that read the same number of weights per token.
- [MattBeton/BitNet6502](https://github.com/MattBeton/BitNet6502): ternary state-space model in 32 KB, with the inference engine in C.
- [Seance](https://www.bxfoundry.com/seance_nes/faq.html): released NES game with a 405,000-parameter word-level GRU. It reads each word as the player types it and scores 64 word classes before words. Both ideas suit a keyboard machine.
- [TobyLobster/multiply_test](https://github.com/TobyLobster/multiply_test): measured comparison of 6502 multiply routines.

## Sound

- [SID music dataset](https://huggingface.co/datasets/M64/sid-music) and a linked 25M-parameter model train on raw 50 Hz register dumps derived from HVSC. The card itself says the original files remain under their composers' copyright. We will not use it. It also shows the cost of the raw format: 25 registers x 50 frames = 1,250 bytes per second of music. A symbolic pattern of notes, accents and filter moves is far smaller and is what Night Shift already uses.
- [Software Automatic Mouth](https://github.com/s-macke/SAM) is the well-known C64 speech program. The repository states no open license, so it is a reference for listening only.

## Games and tools made with coding assistants

- [needlestack/lest-c64](https://github.com/needlestack/lest-c64): a first-person game for the unmodified machine, described in a [December 2026 article](https://emergent.sh/news/llm-writes-3d-first-person-c64-game-assembly) as assembly written by a language model. Its notes credit character mode, precalculation, caching and hardware sprites. Those are the same choices this repository should make: change few cells, precompute, and keep the bitmap out.
- [A walkthrough of a C64 demo](https://dev.to/mihai_leanzero/claude-code-for-the-commodore-64-write-and-test-a-c64-demo-4eno) built with VICE screenshots as the check. It reports two useful traps: a broken frame can look right in a still picture, and VICE returns an error status when it reaches `-limitcycles`.
- Several projects connect VICE to coding assistants, for example [barryw/vice-mcp](https://github.com/barryw/vice-mcp). Useful for private debugging. Our receipts must run from plain commands.

## Legal boot options

- [Open ROMs](https://github.com/MEGA65/open-roms) is a clean-room KERNAL, BASIC and character set under LGPL version 3 with some MIT parts. Its [status page](https://github.com/MEGA65/open-roms/blob/master/STATUS.md) lists `LOAD` and `SCNKEY` as done and `GETIN` as partial, with no screen device support. Our programs read the keyboard, so they may work. That needs a test.
- An [EasyFlash image](https://skoe.de/easyflash/files/devdocs/EasyFlash-ProgRef.pdf) starts in Ultimax mode, where the CPU takes its reset vector from the cartridge. The program can run with no Commodore ROM at all. VICE [emulates the cartridge](https://vice-emu.sourceforge.io/vice_7.html) and accepts replacement ROM files by name.

## What is still open

1. An exact published checkpoint on an unexpanded machine.
2. A model that writes from the player's own words while SID music and the keyboard keep their timing, with the worst delay published.
3. A model that is measured against a good authored control in a finished game.
4. A reproducible kit: source, Rust tools, legal boot path and receipts from a clean checkout.
