# C64 hardware budget for native inference

This page sets the limits every model and game in this repository has to fit. It is a planning document. Nothing here is a VICE or physical-hardware result.

Tags used below:

- **[measured here]** counted by this repository's `mos6502` CPU runner. No display, interrupt or disk time is included.
- **[sourced]** read from a linked page.
- **[sister]** measured in an emulator by [Tokens4NES](https://github.com/pueo-labs/Tokens4NES), same instruction set, different machine.
- **[estimate]** arithmetic on the figures above, shown so it can be checked.
- **[assumption]** a planning number that must be replaced by a measurement.

## 1. CPU time

| Item | Value | Tag |
| --- | ---: | --- |
| PAL CPU clock | 985,248 Hz | already used in [nightshift.md](nightshift.md), consistent with the 0.985 MHz in [Bauer's VIC-II article](https://www.zimmers.net/cbmpics/cbm/c64/vic-ii.txt) [sourced] |
| Cycles per PAL frame | 312 lines x 63 = 19,656 | arithmetic |
| Cost of one bad line | 40 bus cycles, plus up to 3 while the VIC-II takes the bus | [sourced](https://www.zimmers.net/cbmpics/cbm/c64/vic-ii.txt) |
| Text display cost per frame, worst case | 25 x 43 = 1,075 cycles | [estimate] |
| Cycles left per frame, display on, no sprites, no interrupts | 18,581 | [estimate] |
| Cycles left per second | 985,248 x 18,581 / 19,656 = 931,364 | [estimate] |
| Each visible sprite | 2 more cycles on each of its lines, plus up to 3 for the takeover | [sourced](https://www.zimmers.net/cbmpics/cbm/c64/vic-ii.txt) |
| Share left for a model while SID, keyboard and UI run | 70% | [assumption] |

Clearing the display enable bit normally prevents bad lines and shows only the border ([Bauer, section 3.10](https://www.zimmers.net/cbmpics/cbm/c64/vic-ii.txt)). That recovers at most 5.5%. It is not worth a blank screen during play.

Every time below is given twice: at the full 931,364 cycles per second, and at 70% of it (651,955). The second is the planning number.

## 2. Memory

With BASIC ROM banked out, KERNAL and I/O left in, `$0801` through `$CFFF` is 51,199 bytes of ordinary RAM. The 8 KiB under the KERNAL is real RAM too, and reading it needs the KERNAL banked out ([C64-Wiki, bank switching](https://www.c64-wiki.com/wiki/Bank_Switching)).

| Resident item (proposed reservation) | Bytes |
| --- | ---: |
| Runtime, kernels, tokenizer code | 8,192 |
| Game or bench code, text and maps | 8,192 |
| SID player and one song | 3,072 |
| Custom character set | 2,048 |
| Quarter-square tables (2,048) and nonlinearity tables (1,024) | 3,072 |
| Activations, accumulators, lookup group, model state | 2,048 |
| Editor, job state, word history | 1,024 |
| 256-word output vocabulary at about 6 bytes each | 1,536 |
| **Reserved** | **29,184** |
| **Left for weights, KERNAL visible** (51,199 - 29,184) | **22,015** |
| **Left for weights, also using RAM under KERNAL** (+ 8,192) | **30,207** |

These reservations are [assumption] until a linker map proves them. The largest current PRG, `nightshift.prg`, loads 5,620 bytes [measured here], so the code rows have room.

Two traps:

- The RAM under KERNAL holds the CPU vectors when the KERNAL is banked out. The program needs its own IRQ and NMI handlers and vectors there first, and must restore `$01` on every exit.
- Zero page is not free by default. `ternary.s` uses only `$FB` and `$FC` to stay polite to BASIC and KERNAL. Owning more zero page speeds the inner loops but needs a documented save or takeover.

## 3. Storage

| Medium | Capacity | Rate | Role |
| --- | ---: | --- | --- |
| 1541 disk side | 664 blocks, 168,656 bytes of sequential file | about 300 bytes/s with the stock loader, up to about 10 kB/s with a fast loader, per [C64-Wiki](https://www.c64-wiki.com/wiki/Commodore_1541) | Baseline |
| Interrupt-safe loader, one published example | | 4.0 kB/s maximum uncompressed on a 1541, per the [listing for Krill's Loader v146](https://plus4world.powweb.com/tools/Krills_Loader) | Evidence that loading under music is possible. Our loader must be our own |
| EasyFlash cartridge | 1 MiB flash, 64 banks of two 8 KiB windows ([programmer's guide](https://skoe.de/easyflash/files/devdocs/EasyFlash-ProgRef.pdf)) | Read in place | Optional track, labeled |
| 1764 / 1750 REU | 256 KiB / 512 KiB, one byte per cycle plus setup ([C64-Wiki](https://www.c64-wiki.com/wiki/REU)) | 985 kB/s at best | Optional track, labeled |

Swapping a 21,120-byte model takes 21,120 / 300 = 70 s with the stock loader and 21,120 / 4,000 = 5.3 s at 4.0 kB/s [estimate]. One specialist per scene is reasonable. One per token is not.

## 4. Cost of a multiply

The 6510 has no multiply instruction. Options, cheapest evidence first:

| Method | Cost | Tag |
| --- | ---: | --- |
| `asm/dot.s`, shift and add, int8 x int8 | 53,417 to 91,817 cycles for 192 pairs, 278 to 478 per pair | [measured here] |
| Best signed 8x8 routine in a public comparison | 51.49 cycles average for the product alone, 1,841 bytes | [sourced](https://github.com/TobyLobster/multiply_test) |
| Column-major quarter squares with a 24-bit accumulate | 64.45 cycles per multiply-accumulate, all in | [sister], [math.md](https://github.com/pueo-labs/Tokens4NES/blob/main/docs/math.md) section 3.4 |
| `asm/ternary.s`, four weights per byte | 3,239 cycles of table build per four inputs, then 44.3 per packed byte (11.1 per weight) | [measured here] |
| Unrolled group-major lookup without per-byte validation | 236,154 / 8,192 = 28.8 cycles per packed byte | [sister], [math.md](https://github.com/pueo-labs/Tokens4NES/blob/main/docs/math.md), ternary lookup benchmark |

Ternary is not free. At 32 rows the table build alone costs 3,239 / (32 x 4) = 25.3 cycles per weight, so the total is 36.4, and the advantage over int8 is under 2x. At 64 rows it is 23.7. At 288 rows it is 13.9. **Stack every matrix that shares an input into one tall tile.** That single layout rule matters more than any inner-loop trick.

## 5. Planning cost model

For a layer with `r` outputs and `c` inputs:

    int8 with rescale     I(r,c) = 64.3 rc + 577 r + 129 c      [sister fit, dense input]
    int8, raw argmax      R(r,c) = 64.3 rc +  55 r + 129 c      same, without the per-row rescale
    ternary lookup        T(r,c) = 3,239 ceil(c/4) + 44.3 r ceil(c/4)
    rescale               521 per row
    requantize            381 per element

The int8 coefficients come from the synthetic-geometry fit in the [NES cost model](https://github.com/pueo-labs/Tokens4NES/blob/main/docs/cost-model.md). They are for weights in ROM and a 2A03, and the instruction timings are the same. They must be replaced by C64 measurements before any shape is trained. Interrupt time, page crossings and self-modifying code in RAM are the likely differences.

Worked example, the recurrent candidate with 96 state values, 32-wide embeddings and 256 words:

    three gates, one tile    T(288,128) = 32 x 3,239 + 44.3 x 9,216  =   511,917
    rescale 288 rows         288 x 521                               =   150,048
    gate products            2 x 96 x 102                            =    19,584
    requantize state         96 x 381                                =    36,576
    state update                                                     =   718,125
    project to 32            I(32,96) + 32 x 381                     =   240,570
    score 256 words          R(256,32)                               =   544,954
    table reads and glue     [assumption]                            =    20,000
    one generated word                                               = 1,523,649 cycles
    at 931,364 per second                                            =      1.64 s
    at 70% of that                                                   =      2.34 s

Reading a word that the player typed needs only the state update: 0.77 s, or 1.10 s at 70%.

## 6. What fits

See [model-plan.md](model-plan.md) for the comparison and the choice. Summary of sizes that are plausible [estimate]:

- **Stock 64 KiB with one disk drive:** 21 to 28 KiB of weights resident. That is about 20K int8 parameters, or 37K to 61K ternary weights plus an int8 vocabulary. Two to three seconds per word with a game running.
- **1750 REU or EasyFlash:** the whole of `stories260K` at int8 (274,784 bytes in the NES packing). About 28 s per token at full CPU, 40 s at 70%.
- **Not plausible:** `stories260K` resident on a stock machine, or a model read from disk for every token during play.

## 7. Receipts that would change this page

1. The same kernel timed in `x64sc` with the display on and off, and under a 50 Hz SID interrupt.
2. A linker map for the first prompt bench that replaces the reservation table.
3. A measured loader rate with music playing.
4. An NTSC run. NTSC has a different clock, line length and frame rate, so no PAL figure carries over.
