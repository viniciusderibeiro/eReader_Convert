//! Testes de `scan.rs` com uma foto de página sintética: 400×600 pontos.

use super::*;
use crate::formats::pdf::flow::Style;

const W: f32 = 400.0;
const H: f32 = 600.0;
const PAGE: Rect = [0.0, 0.0, W, H];

fn raster() -> Raster {
    Raster {
        image: GrayImage::from_pixel((W * SCALE) as u32, (H * SCALE) as u32, Luma([250])),
        origin: (0.0, H * SCALE),
        scale: SCALE,
    }
}

fn fill(r: &mut Raster, rect: Rect, v: u8) {
    let [l, t, rt, b] = r.pixels(rect);
    for y in t..b {
        for x in l..rt {
            r.image.put_pixel(x, y, Luma([v]));
        }
    }
}

/// Escreve uma linha: cada letra é um traço vertical. `advance` dá o passo de cada letra.
fn write(
    r: &mut Raster,
    text: &str,
    x: f32,
    y: f32,
    stroke: f32,
    advance: impl Fn(usize) -> f32,
) -> Line {
    let mut line = Line {
        spans: vec![(text.into(), Style::default())],
        left: x,
        bottom: y,
        top: y + 10.0,
        size: 10.0,
        ..Default::default()
    };
    let mut at = x;
    let mut new = true;
    for (i, c) in text.chars().enumerate() {
        let step = advance(i);
        if c == ' ' {
            new = true;
        } else {
            fill(r, [at + 1.0, y + 1.0, at + 1.0 + stroke, y + 9.0], 60);
            line.chars += 1;
            match line.words.last_mut().filter(|_| !new) {
                Some(w) => (w.right, w.chars) = (at + step, w.chars + 1),
                None => line.words.push(Word {
                    left: at,
                    right: at + step,
                    chars: 1,
                }),
            }
            new = false;
            line.right = at + step;
        }
        at += step;
    }
    line
}

fn mono(r: &mut Raster, text: &str, x: f32, y: f32) -> Line {
    write(r, text, x, y, 4.5, |_| 6.0)
}

/// Largura de cada letra numa fonte proporcional, em pontos.
fn proportional(text: &str) -> impl Fn(usize) -> f32 + '_ {
    move |i| match text.chars().nth(i).unwrap_or(' ') {
        'i' | 'l' | 'j' | 't' | 'f' | 'r' | '.' | ',' | ';' | ' ' => 2.6,
        'm' | 'w' => 8.4,
        c if c.is_uppercase() => 7.0,
        _ => 5.0,
    }
}

/// Prosa: letras de larguras variadas.
fn prose(r: &mut Raster, y: f32, bold: bool) -> Line {
    let text = "uma linha de prosa comum, com palavras milimetricamente variadas e um til";
    write(
        r,
        text,
        40.0,
        y,
        if bold { 1.6 } else { 0.8 },
        proportional(text),
    )
}

#[test]
fn code_is_cropped_with_symbols_the_ocr_missed() {
    let mut r = raster();
    // Moldura em volta da listagem.
    for rect in [[45.0, 330.0, 380.0, 331.0], [45.0, 330.0, 46.0, 520.0]] {
        fill(&mut r, rect, 40);
    }
    let mut lines = vec![prose(&mut r, 540.0, false), prose(&mut r, 526.0, false)];
    lines.push(mono(&mut r, "public void run() {", 60.0, 480.0));
    lines.push(mono(&mut r, "int total = 0;", 84.0, 466.0));
    lines.push(mono(&mut r, "total += item.price() * 2;", 84.0, 452.0));
    // A chave final está na foto, mas o OCR não a leu.
    mono(&mut r, "}", 60.0, 438.0);
    lines.push(prose(&mut r, 300.0, false));
    lines.push(prose(&mut r, 286.0, false));

    let out = analyse(&r, lines, PAGE);
    assert_eq!(out.lines.len(), 4, "a prosa continua texto");
    assert_eq!(out.code.len(), 1);
    let code = &out.code[0].1;
    assert_eq!(
        code.rows.len(),
        4,
        "inclui a chave; a moldura não vira linha"
    );
    assert!((code.pitch - 6.0 * SCALE).abs() < 0.5, "{}", code.pitch);
    assert_eq!(code.rows[0].words.len(), 4);
    assert_eq!(code.rows[0].indent, 0);
    assert_eq!(code.rows[1].indent, 48, "24 pontos de recuo");
    assert_eq!(code.rows[3].indent, 0);
    assert!(code.text.starts_with("public void run() {\nint total"));
}

#[test]
fn prose_is_never_taken_for_code() {
    let mut r = raster();
    let mut lines: Vec<Line> = (0..10)
        .map(|i| prose(&mut r, 500.0 - 14.0 * i as f32, false))
        .collect();
    // Item de lista terminado em ponto e vírgula.
    let item = "Sem duplicação de código nem mistura;";
    lines.push(write(&mut r, item, 60.0, 340.0, 0.8, proportional(item)));
    let out = analyse(&r, lines, PAGE);
    assert!(out.code.is_empty() && out.figures.is_empty());
    assert_eq!(out.lines.len(), 11);
}

#[test]
fn figure_is_cropped_and_its_labels_are_not_repeated() {
    let mut r = raster();
    let mut lines: Vec<Line> = (0..4)
        .map(|i| prose(&mut r, 540.0 - 14.0 * i as f32, false))
        .collect();
    fill(&mut r, [100.0, 200.0, 300.0, 400.0], 90);
    lines.push(mono(&mut r, "rótulo", 180.0, 300.0));
    lines.push(prose(&mut r, 150.0, false));
    let out = analyse(&r, lines, PAGE);
    assert_eq!(out.figures.len(), 1);
    let f = out.figures[0].0;
    assert!(
        f[0] <= 100.0 && f[2] >= 300.0 && f[1] <= 200.0 && f[3] >= 400.0,
        "{f:?}"
    );
    assert_eq!(out.lines.len(), 5);
}

#[test]
fn bold_comes_from_stroke_thickness() {
    let mut r = raster();
    let mut lines: Vec<Line> = (0..6)
        .map(|i| prose(&mut r, 500.0 - 14.0 * i as f32, false))
        .collect();
    lines.push(prose(&mut r, 380.0, true));
    let out = analyse(&r, lines, PAGE);
    let bold: Vec<bool> = out.lines.iter().map(|l| l.spans[0].1.bold).collect();
    assert_eq!(bold, [false, false, false, false, false, false, true]);
}

#[test]
fn cover_is_kept_as_a_picture() {
    let mut r = raster();
    fill(&mut r, [0.0, 0.0, W, H * 0.8], 40);
    let title = mono(&mut r, "Título na capa", 60.0, 550.0);
    let out = analyse(&r, vec![title], PAGE);
    assert!(out.picture.is_some() && out.lines.is_empty());
}

#[test]
fn code_signs() {
    for t in [
        "x = 1",
        "a.b(c)",
        "run()",
        "// nota",
        "@Test",
        "return x;",
        "total += 2",
        "if (a) {",
    ] {
        assert!(looks_like_code(t), "{t}");
    }
    for t in [
        "Uma frase comum.",
        "veja a Figura 1.1",
        "se for o caso (raro)",
        "e/ou outros",
    ] {
        assert!(!looks_like_code(t), "{t}");
    }
}
