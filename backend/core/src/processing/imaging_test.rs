//! Testes de `imaging.rs`.

use super::*;

fn gradient(w: u32, h: u32) -> GrayImage {
    GrayImage::from_fn(w, h, |x, _| Luma([(x * 255 / (w - 1)) as u8]))
}

#[test]
fn fit_produces_exact_size_and_white_letterbox() {
    let src = GrayImage::from_pixel(1000, 500, Luma([0]));
    let out = fit_contain(&src, 480, 800);
    assert_eq!(out.dimensions(), (480, 800));
    assert_eq!(
        out.get_pixel(240, 5).0[0],
        255,
        "faixa superior deve ser branca"
    );
    assert_eq!(out.get_pixel(240, 400).0[0], 0, "conteúdo centralizado");
}

#[test]
fn auto_orientation_rotates_landscape_pages() {
    let src = GrayImage::from_pixel(800, 480, Luma([0]));
    let opts = ImageOptions {
        orientation: Orientation::Auto,
        ..Default::default()
    };
    let out = &prepare(&src, 480, 800, &opts, 1)[0];
    // Girada, a página preenche a tela inteira.
    assert_eq!(out.get_pixel(240, 5).0[0], 0);
}

/// Página branca com um retângulo preto.
fn page_with_block(w: u32, h: u32, x: [u32; 2], y: [u32; 2]) -> GrayImage {
    GrayImage::from_fn(w, h, |px, py| {
        let inside = (x[0]..x[1]).contains(&px) && (y[0]..y[1]).contains(&py);
        Luma([if inside { 0 } else { 255 }])
    })
}

#[test]
fn crop_removes_white_margins() {
    let src = page_with_block(1000, 1000, [200, 900], [100, 800]);
    let opts = ImageOptions::default();
    let a = content_area(&src, &opts);
    assert_eq!((a.x, a.y, a.w, a.h), (180, 80, 740, 740));

    let off = ImageOptions {
        crop_margins: false,
        ..opts
    };
    assert_eq!(content_area(&src, &off).w, 1000);
    let blank = GrayImage::from_pixel(100, 100, Luma([255]));
    assert_eq!(content_area(&blank, &opts).w, 100);
}

#[test]
fn crop_never_enlarges_a_nearly_empty_page_too_much() {
    // Só um número de página no rodapé.
    let src = page_with_block(1000, 1600, [490, 510], [1500, 1520]);
    let a = content_area(&src, &ImageOptions::default());
    assert_eq!((a.w, a.h), (500, 800));
    assert!(a.y + a.h <= 1600 && a.y <= 1500 && a.y + a.h >= 1520);
}

#[test]
fn short_pages_keep_their_text_at_the_top() {
    // Fim de capítulo: duas linhas no alto de uma página A4.
    let src = page_with_block(1131, 1600, [150, 980], [150, 260]);
    let out = &prepare(&src, 480, 800, &ImageOptions::default(), 1)[0];
    let first = (0..800)
        .find(|&y| out.get_pixel(240, y).0[0] < 128)
        .unwrap();
    assert!(first < 120, "texto começa em y={first}");
    // E a largura continua aproveitada.
    let row: Vec<u32> = (0..480)
        .filter(|&x| out.get_pixel(x, first + 20).0[0] < 128)
        .collect();
    assert!(row.len() > 440, "{} px de largura", row.len());
}

#[test]
fn split_keeps_every_text_line_whole_in_some_strip() {
    // "Linhas de texto" de 20 px com 10 px de espaço; cada uma com um tom próprio.
    let lines = 50u32;
    let src = GrayImage::from_fn(600, lines * 30, |_, y| {
        Luma([if y % 30 < 20 { (y / 30) as u8 } else { 255 }])
    });
    for parts in [2, 3] {
        let strips = split_strips(&src, parts);
        assert_eq!(strips.len(), parts as usize);
        assert!(strips.iter().all(|s| s.height() == strips[0].height()));
        for line in 0..lines {
            let whole = strips.iter().any(|s| {
                let rows = (0..s.height())
                    .filter(|&y| s.get_pixel(0, y).0[0] == line as u8)
                    .count();
                rows == 20
            });
            assert!(whole, "linha {line} cortada com {parts} faixas");
        }
    }
}

#[test]
fn split_strips_fill_the_screen_sideways() {
    let src = page_with_block(1000, 1400, [0, 1000], [0, 1400]);
    let screens = prepare(&src, 480, 800, &ImageOptions::default(), 3);
    assert_eq!(screens.len(), 3);
    for s in &screens {
        assert_eq!(s.dimensions(), (480, 800));
        // A largura da página ocupa os 800 px do lado maior da tela.
        assert_eq!(
            (s.get_pixel(240, 2).0[0], s.get_pixel(240, 797).0[0]),
            (0, 0)
        );
    }
    // O topo da página fica à direita da tela: aparelho girado 90° para ler.
    let top = page_with_block(1000, 1400, [0, 1000], [0, 100]);
    let opts = ImageOptions {
        crop_margins: false,
        ..Default::default()
    };
    let first = &prepare(&top, 480, 800, &opts, 2)[0];
    let dark = |x: u32| first.get_pixel(x, 400).0[0] < 128;
    let xs: Vec<u32> = (0..480).filter(|&x| dark(x)).collect();
    assert!(!xs.is_empty() && xs[0] > 300, "{xs:?}");
}

#[test]
fn screen_scale_asks_for_more_resolution_when_the_page_is_enlarged() {
    let full = page_with_block(1200, 1600, [0, 1200], [0, 1600]);
    let o = ImageOptions::default();
    assert!((screen_scale(&full, 480, 800, &o, 1) - 0.4).abs() < 1e-6);
    assert!((screen_scale(&full, 480, 800, &o, 3) - 800.0 / 1200.0).abs() < 1e-6);
}

#[test]
fn tone_curve_cleans_paper_and_solidifies_text() {
    // Traços cinza-escuros de 10 px sobre papel amarelado.
    let mut img = GrayImage::from_fn(240, 60, |x, _| {
        let stroke = (40..200).contains(&x) && x % 40 < 10;
        Luma([if stroke { 45 } else { 236 }])
    });
    tone_curve(&mut img);
    assert!(img.pixels().all(|p| p.0[0] == 0 || p.0[0] == 255));
}

#[test]
fn tone_curve_keeps_photo_shadows_up_to_the_border() {
    // Foto com degradê escuro no meio de uma página branca.
    let page = GrayImage::from_fn(300, 300, |x, y| {
        let photo = (50..250).contains(&x) && (50..250).contains(&y);
        Luma([if photo {
            ((x - 50) * 180 / 199) as u8
        } else {
            255
        }])
    });
    let mut img = page.clone();
    tone_curve(&mut img);
    for x in 50..250 {
        assert_eq!(img.get_pixel(x, 150), page.get_pixel(x, 150), "x={x}");
    }
    // Só os cantos, cercados de página branca por dois lados, podem mudar um pouco.
    for x in 70..230 {
        assert_eq!(img.get_pixel(x, 50), page.get_pixel(x, 50), "borda, x={x}");
    }
}

#[test]
fn unsharp_mask_strengthens_edges_only() {
    let mut img = GrayImage::from_fn(20, 20, |x, _| Luma([if x < 10 { 80 } else { 170 }]));
    unsharp_mask(&mut img, 0.5);
    let v = |x: u32| img.get_pixel(x, 10).0[0];
    assert!(v(9) < 80 && v(10) > 170, "{} {}", v(9), v(10));
    assert_eq!((v(2), v(17)), (80, 170));
}

#[test]
fn pages_already_at_screen_size_are_not_sharpened() {
    let src = GrayImage::from_fn(480, 800, |x, _| Luma([if x < 240 { 85 } else { 170 }]));
    let opts = ImageOptions {
        enhance: false,
        ..Default::default()
    };
    assert_eq!(prepare(&src, 480, 800, &opts, 1)[0], src);
}

#[test]
fn quantize_uses_only_allowed_levels() {
    for depth in [Depth::Mono, Depth::Gray4] {
        for dither in [true, false] {
            let mut img = gradient(64, 16);
            let opts = ImageOptions {
                dither,
                ..Default::default()
            };
            quantize(&mut img, depth, &opts);
            assert!(img.pixels().all(|p| depth.levels().contains(&p.0[0])));
        }
    }
}

#[test]
fn dithering_preserves_average_tone() {
    for (algorithm, tolerance) in [
        (DitherAlgorithm::FloydSteinberg, 8.0),
        (DitherAlgorithm::Atkinson, 16.0),
    ] {
        let mut img = GrayImage::from_pixel(100, 100, Luma([128]));
        let opts = ImageOptions {
            dither_strength: 1.0,
            dither_algorithm: algorithm,
            ..Default::default()
        };
        quantize(&mut img, Depth::Mono, &opts);
        let mean: f64 = img.pixels().map(|p| f64::from(p.0[0])).sum::<f64>() / 10_000.0;
        assert!(
            (mean - 128.0).abs() < tolerance,
            "{algorithm:?}: média {mean}"
        );
    }
}

#[test]
fn atkinson_keeps_light_backgrounds_clean() {
    let dots = |algorithm| {
        let mut img = GrayImage::from_pixel(200, 200, Luma([245]));
        let opts = ImageOptions {
            dither_strength: 1.0,
            dither_algorithm: algorithm,
            ..Default::default()
        };
        quantize(&mut img, Depth::Mono, &opts);
        img.pixels().filter(|p| p.0[0] == 0).count()
    };
    let (atkinson, floyd) = (
        dots(DitherAlgorithm::Atkinson),
        dots(DitherAlgorithm::FloydSteinberg),
    );
    assert!(atkinson < floyd, "Atkinson {atkinson}, Floyd {floyd}");
}

#[test]
fn contrast_extremes() {
    let mut img = gradient(256, 1);
    apply_contrast(&mut img, 100);
    assert_eq!(img.get_pixel(10, 0).0[0], 0);
    assert_eq!(img.get_pixel(250, 0).0[0], 255);
    let mut img = gradient(256, 1);
    apply_contrast(&mut img, 0);
    assert_eq!(img, gradient(256, 1));
}
