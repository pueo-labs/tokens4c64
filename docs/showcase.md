# Host Showcase: PAL C64 CRT Diorama

Exploratory **host showcase** only for [issue 4](https://github.com/pueo-labs/tokens4c64/issues/4). Nothing here enters the 6510 PRG, changes VIC-II timing, implies NTSC support, or claims a VICE or physical C64 hardware pass.

## Canonical capture vs framed CRT diorama

The unadorned PAL host CPU replay capture is canonical:

- **Canonical unadorned frame (`docs/showcase/native.svg`, 384x272 PAL at 2x = 768x544):** full 320x200 active 40x25 character display plus uncropped 32-pixel left/right and 36-pixel top/bottom PAL borders (`$D020`), captured directly from the `mos6502` CPU replay of unchanged `target/show.prg` (`470 B`, SHA-256 `3c9a49fdc5a4d2042856e9810fcb20dc2ec69644e1f5d268b5d995f85bdeae32`) after typing `HELLO`, `Return`, `F1` (air), `RAIN`, `Return` (preview). Uses a 100% original 8x8 uppercase host bitmap font (no Commodore Character ROM bytes).
- **Three framed CRT diorama views (`docs/showcase/left.svg`, `docs/showcase/fixed.svg`, `docs/showcase/right.svg`, 512x368 at 2x = 1024x736):** surround the exact same 384x272 bordered PAL frame with a monitor bezel and outer glass specular highlights that shift at three distinct parallax depths (`rear = 6 * v`, `chassis = -3 * v`, `glass_shine = 10 * v` for `v in {-1, 0, +1}`). The 384x272 PAL screen group stays locked at `(64, 48)` and is painted **last**, outside every surround and glass layer, so zero border or active pixels are cropped, tinted, or occluded.

## Verification and planted negative controls

Run from the repository root after assembling `target/show.prg`:

~~~sh
cargo fmt --check
cargo clippy --all-targets --frozen -- -D warnings
cargo test --frozen --test diorama -- --nocapture
~~~

To regenerate all four SVGs after an intentional change to `asm/show.s`, run with `C64_SHOWCASE_REFRESH=1`, inspect the diff, then re-run without it.

`tests/diorama.rs` verifies:
1. Byte-identical `<g shape-rendering="crispEdges">` payload across `native.svg`, `left.svg`, `fixed.svg`, and `right.svg`, with every one of the `384 * 272 = 104,448` pixels independently read back with zero gaps and zero overlaps.
2. Full preservation of uncropped PAL border bands (including a synthetic top/bottom PAL border raster-bar fixture proving raster evidence is never cropped).
3. Bounded keyboard camera stepping (`DioramaCamera`, clamped `-1..=+1`; no webcam tracking or external UI framework).
4. Five planted negative controls that must fail closed: (a) 1-pixel mutation inside the 320x200 active display, (b) 1-pixel mutation inside the PAL border, (c) 1-bit tampered `show.prg` SHA-256 digest, (d) a trailing glass layer painted after the screen payload, and (e) a 1-pixel shift of the `(64, 48)` screen aperture.

## Honest limits

This showcase uses `mos6502` CPU replay of `$0400/$D800/$D020/$D021` plus an original host 8x8 bitmap font. Replacing the host-rendered frame with a recorded stock PAL VICE x64sc capture (using user-supplied system ROMs) and checking readability in a blind comparison remain open under [issue 4](https://github.com/pueo-labs/tokens4c64/issues/4).
