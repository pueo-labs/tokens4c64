# Model plan

**Status of this page:** background. Designing and training a custom model is one separate open item, and no milestone, tool, app or game waits for it. The shapes, costs and training notes below are sizing examples, not work in progress. `stories260K` is kept as a parity fixture and is not the model for any app or game.

Which models to run on the C64, in what order, and what each must prove. Costs use the formulas in [hardware-budget.md](hardware-budget.md) and are estimates unless marked otherwise. No model has run in this repository yet.

## Two lanes that stay separate

**Parity lane.** An unmodified public checkpoint, run exactly, to prove the arithmetic. `stories260K` from [karpathy/tinyllamas](https://huggingface.co/karpathy/tinyllamas) (MIT on its model card) is the reference the sister repositories already use. It needs no training.

**Player lane.** A small model made for this machine and one job in one game. It has to beat a good authored control on held-out cases, or the authored version ships.

Results from one lane never stand in for the other.

## The first token needs no training and no expansion

`stories260K` does not fit in 64 KiB, but one pass over it does not need to. The NES packing is 274,784 bytes, of which 7,024 are row sums that a signed kernel does not need ([Tokens4NES math.md](https://github.com/pueo-labs/Tokens4NES/blob/main/docs/math.md)). That leaves 267,760 bytes, which is 1.59 disk sides at 168,656 bytes each. A stock C64 can load a slice, multiply, discard it and load the next.

Cost of one forward pass [estimate]:

- arithmetic: 21.7M to 26.0M cycles (NES figures at context 1 and 24 less 6.1% interrupt time), 23 to 28 s
- disk at the stock rate of about 300 bytes per second: 267,760 / 300 = 893 s, about 15 minutes
- disk at 4.0 kB/s: 67 s

This is useless for play and is not a speed claim. It is the cheapest honest proof that the integer math, the packing and the loader agree with an independent reference, on the machine we call the baseline. The same code then runs from REU or cartridge without touching the arithmetic.

One token from a one-token prompt exercises attention over a single position, so softmax is trivial. The receipt must also include a prompt of at least three tokens.

## Designs compared for the player lane

All figures are estimates with the display on. "70%" leaves 30% of the CPU for SID, input and the screen.

| Design | Weight bytes | Cost per output | Full CPU | 70% | Main risk |
| --- | ---: | --- | ---: | ---: | --- |
| A. `stories260K`, int8, REU or cartridge | 274,784 | token at context 24, 26.3M cycles including one DMA byte per weight byte | 28 s | 40 s | Too slow for play, needs expansion |
| B. Transformer, int8, 128 tokens, 2 layers, width 32, 4 heads, FFN 64, context 16 | 21,632 | token, 2.50M cycles | 2.7 s | 3.8 s | Short context, sub-word tokens |
| C. Character transformer, ternary, 102,400 weights read per token | 25,600 | character, 1.13M cycles | 1.2 s | 1.7 s | One character at a time, so a 60-character reply takes over a minute |
| D. Word-level recurrent, ternary gates, 96 state, 32-wide int8 embedding, 256 words | 21,120 | word, 1.52M cycles | 1.6 s | 2.3 s | Needs quantization-aware training, fixed vocabulary |
| D2. Same with 128 state | 28,480 | word, 1.96M cycles | 2.1 s | 3.0 s | Needs the RAM under KERNAL |
| E. N-gram proposes 8 words, design D scores only those 8 | 21,120 + table | word, 1.00M cycles | 1.1 s | 1.5 s | Table and model compete for RAM |
| F. Intent classifier, 64 hashed word features, 24 hidden, 12 classes | 1,824 | decision, 0.14M cycles | 0.15 s | 0.22 s | Chooses, does not write |

Where the rows come from:

- **A** starts from the measured NES figure at context 24, 27.73M cycles including 6.1% interrupt time ([cost model](https://github.com/pueo-labs/Tokens4NES/blob/main/docs/cost-model.md)). Removing that and adding 274,784 DMA cycles gives 26.3M. An independent int8 port with a REU reports [about 60 s per token](https://github.com/OnurGumus/zero-csharp/tree/master/samples/C64Llm).
- **B** is the shape [Soul Player C64](https://github.com/gizmo64k/soulplayer-c64) uses. It reports about 60 s per token. Its public reference code recomputes every position for each token and its README says the multiply is shift and add. Our figure assumes cached keys and values and the quarter-square kernel. It is a prediction about the method, not a measurement of a better program.
- **C** scales the published [elya-nes](https://github.com/Scottcjn/elya-nes) figure of 1,134,432 cycles per token, which is an emulator result on another machine with 4-bit activations.
- **D** is worked through line by line in [hardware-budget.md](hardware-budget.md#5-planning-cost-model).
- **E** saves R(256,32) - R(8,32) = 523,925 cycles per word.

There is precedent for D at larger scale. The [Seance FAQ](https://www.bxfoundry.com/seance_nes/faq.html) describes a word-level GRU with a 176-number state and ternary recurrent weights on a stock-CPU NES, at 1.1 to 1.2 s per word in MAME. It compiles most nonzero weights into code in a 512 KiB ROM. That trades space for speed and does not fit a 64 KiB machine, but it suits the cartridge track.

## Decision

1. **Parity:** A, one pass from disk on the stock machine, then REU and cartridge.
2. **First model in a game:** F. Two letters can share every keyword and mean opposite things. A bag of words cannot separate them, so the features must include word order, for example hashed word pairs and negation scope. The control is a keyword rule.
3. **First model that writes:** D, with B as the matched-size comparison and an n-gram table as the cheap control. E only after D works.
4. **Later:** specialists swapped from disk per scene, and compiled ternary weights on the cartridge track.

Recurrent state has three practical advantages here. It costs 96 bytes, not kilobytes of cache. Undoing a deleted word is a 96-byte copy, so the model can read a letter while the player types it. And it does not slow down as the letter grows. Its weakness is exact recall of an early word, which the held-out tests must probe directly.

Use a gated unit whose reset gate is applied after the multiply. Then all three gate matrices share one input vector and one lookup table. The textbook form needs a second table pass.

## What training must respect

Training waits for a free GPU machine. Before it starts, the fit calculator must accept the shape and reject an oversized one.

- Ternary sums over `c` inputs are bounded by `128c`. For `c` = 128 that is 16,384, inside 16 bits.
- Int8 by int8 sums need 24 bits beyond two products. `dot.s` and the NES kernels already use 24.
- Scales are powers of two where the loss allows it, which removes a multiply per row.
- The trainer runs the exact integer forward pass during validation and selects on that score. Soul Player's notes describe a model that looked fine in float and was blind in integer because the softmax shift was wrong.
- Split by scene and letter family before augmentation. Keep a promotion set the trainer never reads.
- Record teacher, license, data hashes, seeds and rejected runs. No weights or datasets are published without a separate rights review.

## What must be true before a model ships in a game

- Bit-exact with the Rust integer reference on the full held-out set, with a one-byte weight change that fails.
- Better than the authored control on held-out cases at the same wait. Not equal.
- No missed beat and no lost key at normal speed.
- A cancel, a late answer and a wrong answer each leave the game state untouched.
