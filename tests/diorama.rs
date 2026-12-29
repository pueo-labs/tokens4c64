//! Host-only PAL C64 CRT diorama verification and planted negative controls (#4).
use lateline::diorama::{
    DIORAMA_HEIGHT, DIORAMA_WIDTH, DioramaCamera, DioramaView, PAL_BORDER_X, PAL_BORDER_Y,
    PAL_HEIGHT, PAL_WIDTH, PEPTO_PAL_RGB, PalFrame, SCREEN_ORIGIN_X, SCREEN_ORIGIN_Y, render_svg,
    sha256_hex, verify_svg_readback,
};
use mos6502::{
    cpu::CPU,
    instruction::Nmos6502,
    memory::{Bus, Memory},
};
use std::{fs, path::Path};

fn capture_show_prg_frame(input: &[u8]) -> (PalFrame, String) {
    let prg = fs::read("target/show.prg").expect("assemble target/show.prg first");
    assert_eq!(prg.len(), 470, "show.prg must stay unchanged at 470 bytes");
    let prg_sha = sha256_hex(&prg);

    let mut mem = Memory::new();
    mem.set_bytes(0x0801, &prg[2..]);
    mem.set_byte(0xffe4, 0x60); // synthetic GETIN returns with RTS
    let mut cpu = CPU::new(mem, Nmos6502);
    cpu.registers.program_counter = 2061;

    for &key in std::iter::once(&0u8).chain(input).chain([&0u8]) {
        for _ in 0..10_000 {
            assert!(cpu.single_step());
            if cpu.registers.program_counter == 0xffe4 {
                break;
            }
        }
        assert_eq!(cpu.registers.program_counter, 0xffe4, "GETIN poll timeout");
        cpu.registers.accumulator = key;
        cpu.registers.index_x = 0xff;
        cpu.registers.index_y = 0xff;
    }

    let border = cpu.memory.get_byte(0xd020) & 0x0f;
    let bg = cpu.memory.get_byte(0xd021) & 0x0f;
    let mut screen_ram = [32u8; 1000];
    let mut color_ram = [0u8; 1000];
    for i in 0..1000usize {
        screen_ram[i] = cpu.memory.get_byte(0x0400 + i as u16);
        color_ram[i] = cpu.memory.get_byte(0xd800 + i as u16) & 0x0f;
    }

    (
        PalFrame::with_uniform_border(border, bg, screen_ram, color_ram),
        prg_sha,
    )
}

#[test]
fn host_crt_diorama_matches_unchanged_pal_replay_and_borders() {
    // Canonical replay: type HELLO, preview, air with F1; type RAIN, preview.
    let (frame, prg_sha) = capture_show_prg_frame(b"HELLO\r\x85RAIN\r");
    let pixels = frame.render_rgb();
    assert_eq!(pixels.len(), PAL_WIDTH * PAL_HEIGHT);

    // Verify full uncropped PAL border bands are present and match $D020.
    let border_rgb = PEPTO_PAL_RGB[usize::from(frame.border_per_line[0])];
    for y in 0..PAL_HEIGHT {
        for x in 0..PAL_WIDTH {
            let in_border = !(PAL_BORDER_Y..PAL_HEIGHT - PAL_BORDER_Y).contains(&y)
                || !(PAL_BORDER_X..PAL_WIDTH - PAL_BORDER_X).contains(&x);
            if in_border {
                assert_eq!(
                    pixels[y * PAL_WIDTH + x],
                    border_rgb,
                    "PAL border pixel ({x},{y}) altered"
                );
            }
        }
    }

    let out_dir = Path::new("docs/showcase");
    let refresh = std::env::var_os("C64_SHOWCASE_REFRESH").is_some();
    if refresh {
        fs::create_dir_all(out_dir).unwrap();
    }

    let views = [
        DioramaView::Native,
        DioramaView::Left,
        DioramaView::Fixed,
        DioramaView::Right,
    ];
    let mut rendered = Vec::with_capacity(4);
    for view in views {
        let svg = render_svg(&pixels, view, &prg_sha);
        verify_svg_readback(&svg, &pixels, view, &prg_sha).unwrap();
        let path = out_dir.join(view.file_name());
        if refresh {
            fs::write(&path, &svg).unwrap();
        } else {
            let disk = fs::read_to_string(&path).unwrap_or_else(|_| {
                panic!(
                    "missing {}; run with C64_SHOWCASE_REFRESH=1",
                    path.display()
                )
            });
            assert_eq!(
                disk.replace("\r\n", "\n"),
                svg,
                "{} drifted from target/show.prg replay",
                path.display()
            );
        }
        rendered.push(svg);
    }

    // All three framed views must shift surround layers at distinct parallax depths
    // while keeping the 384x272 PAL screen aperture pinned at (64, 48).
    assert_ne!(rendered[1], rendered[2]);
    assert_ne!(rendered[2], rendered[3]);
    assert_ne!(rendered[1], rendered[3]);
    assert!(rendered[1].contains("translate(-6 0)"));
    assert!(rendered[1].contains("translate(3 0)"));
    assert!(rendered[1].contains("translate(-10 0)"));
    assert!(rendered[3].contains("translate(6 0)"));
    assert!(rendered[3].contains("translate(-3 0)"));
    assert!(rendered[3].contains("translate(10 0)"));
    for framed in &rendered[1..] {
        assert!(framed.contains(&format!("viewBox=\"0 0 {DIORAMA_WIDTH} {DIORAMA_HEIGHT}\"")));
        assert!(framed.contains(&format!(
            "<g transform=\"translate({SCREEN_ORIGIN_X} {SCREEN_ORIGIN_Y})\">"
        )));
    }
    println!(
        "diorama: PAL {}x{} uncropped (border {}x{}) bound to show.prg sha256={}... verified across 4 SVGs",
        PAL_WIDTH,
        PAL_HEIGHT,
        PAL_BORDER_X,
        PAL_BORDER_Y,
        &prg_sha[..12]
    );
}

#[test]
fn diorama_preserves_border_raster_bars_and_bounded_camera_steps() {
    // Verify intentional PAL border raster bars are NEVER cropped or overwritten.
    let mut frame = PalFrame::with_uniform_border(0, 6, [32; 1000], [14; 1000]);
    frame.border_per_line[12..20].fill(7); // yellow raster bar in top PAL border
    frame.border_per_line[(PAL_HEIGHT - 20)..(PAL_HEIGHT - 12)].fill(3); // cyan raster bar in bottom PAL border
    let pixels = frame.render_rgb();
    let digest = sha256_hex(b"synthetic-raster-bar-fixture");
    let svg = render_svg(&pixels, DioramaView::Right, &digest);
    verify_svg_readback(&svg, &pixels, DioramaView::Right, &digest).unwrap();
    assert_eq!(pixels[14 * PAL_WIDTH + 4], PEPTO_PAL_RGB[7]);
    assert_eq!(pixels[(PAL_HEIGHT - 16) * PAL_WIDTH + 4], PEPTO_PAL_RGB[3]);

    // Bounded keyboard camera clamps cleanly to Left (-1) .. Right (+1).
    let mut cam = DioramaCamera::default();
    assert_eq!(cam.view(), DioramaView::Fixed);
    cam.step_left();
    assert_eq!(cam.view(), DioramaView::Left);
    cam.step_left();
    assert_eq!(cam.view(), DioramaView::Left);
    cam.step_right();
    assert_eq!(cam.view(), DioramaView::Fixed);
    cam.step_right();
    assert_eq!(cam.view(), DioramaView::Right);
    cam.step_right();
    assert_eq!(cam.view(), DioramaView::Right);
    cam.center();
    assert_eq!(cam.view(), DioramaView::Fixed);
}

#[test]
fn planted_negative_controls_fail_closed() {
    let (frame, prg_sha) = capture_show_prg_frame(b"HELLO\r\x85RAIN\r");
    let pixels = frame.render_rgb();
    let fixed_svg = render_svg(&pixels, DioramaView::Fixed, &prg_sha);
    verify_svg_readback(&fixed_svg, &pixels, DioramaView::Fixed, &prg_sha).unwrap();

    // Control 1: 1-pixel mutation inside the active 320x200 display MUST be caught.
    let mut bad_active = pixels.clone();
    let active_idx = (PAL_BORDER_Y + 7 * 8 + 2) * PAL_WIDTH + (PAL_BORDER_X + 4 * 8 + 2);
    bad_active[active_idx][0] ^= 0xff;
    assert!(verify_svg_readback(&fixed_svg, &bad_active, DioramaView::Fixed, &prg_sha).is_err());

    // Control 2: 1-pixel mutation inside the PAL border (raster evidence) MUST be caught.
    let mut bad_border = pixels.clone();
    bad_border[4 * PAL_WIDTH + 4] = PEPTO_PAL_RGB[2];
    assert!(verify_svg_readback(&fixed_svg, &bad_border, DioramaView::Fixed, &prg_sha).is_err());

    // Control 3: 1-bit tampered PRG digest MUST fail closed.
    let mut bad_prg = fs::read("target/show.prg").unwrap();
    bad_prg[20] ^= 0x01;
    let bad_sha = sha256_hex(&bad_prg);
    assert_ne!(bad_sha, prg_sha);
    assert!(verify_svg_readback(&fixed_svg, &pixels, DioramaView::Fixed, &bad_sha).is_err());

    // Control 4: trailing glass layer drawn AFTER screen payload (occluding display) MUST fail.
    let occluded = fixed_svg.replace(
        "</svg>\n",
        "<rect x=\"64\" y=\"48\" width=\"384\" height=\"272\" opacity=\".1\"/>\n</svg>\n",
    );
    assert!(verify_svg_readback(&occluded, &pixels, DioramaView::Fixed, &prg_sha).is_err());

    // Control 5: shifted screen aperture away from (64, 48) MUST fail.
    let shifted = fixed_svg.replace("translate(64 48)", "translate(65 48)");
    assert!(verify_svg_readback(&shifted, &pixels, DioramaView::Fixed, &prg_sha).is_err());
}
