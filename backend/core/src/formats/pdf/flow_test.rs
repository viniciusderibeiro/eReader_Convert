//! Testes de `flow.rs` com páginas sintéticas (sem PDFium).

use super::*;

const PAGE_H: f32 = 800.0;
const LEFT: f32 = 72.0;
const RIGHT: f32 = 520.0;

fn style(bold: bool) -> Style {
    Style {
        bold,
        ..Default::default()
    }
}

/// Linha com a base em `y`, de `left` a `right`.
fn line(text: &str, y: f32, size: f32, left: f32, right: f32, bold: bool) -> Line {
    Line {
        spans: vec![(text.to_string(), style(bold))],
        left,
        right,
        top: y + size * 0.9,
        bottom: y - size * 0.25,
        size,
        chars: text.chars().filter(|c| !c.is_whitespace()).count(),
        ..Default::default()
    }
}

fn body(text: &str, y: f32) -> Line {
    line(text, y, 10.0, LEFT, RIGHT, false)
}

fn page(lines: Vec<Line>) -> PageContent {
    PageContent {
        height: PAGE_H,
        lines,
        ..Default::default()
    }
}

fn texts(doc: &FlowDocument) -> Vec<(Option<u8>, String)> {
    doc.blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some((t.heading, t.plain())),
            _ => None,
        })
        .collect()
}

fn body_lines(first_y: f32, n: usize, word: &str) -> Vec<Line> {
    (0..n)
        .map(|i| {
            body(
                &format!("{word} linha {i} do texto corrido"),
                first_y - 12.0 * i as f32,
            )
        })
        .collect()
}

#[test]
fn headings_get_levels_by_size_and_chapters() {
    let mut lines = vec![line("Capítulo 1", 700.0, 20.0, 200.0, 390.0, true)];
    lines.push(line("Uma seção", 660.0, 14.0, LEFT, 200.0, true));
    lines.extend(body_lines(630.0, 6, "a"));
    let mut lines2 = vec![line("Capítulo 2", 700.0, 20.0, 200.0, 390.0, true)];
    lines2.extend(body_lines(660.0, 6, "b"));
    let mut lines3 = vec![line("Capítulo 3", 700.0, 20.0, 200.0, 390.0, true)];
    lines3.extend(body_lines(660.0, 6, "c"));
    let doc = assemble(
        vec![page(lines), page(lines2), page(lines3)],
        Metadata::default(),
        &[],
    );
    let t = texts(&doc);
    assert_eq!(t[0], (Some(1), "Capítulo 1".into()));
    assert_eq!(t[1], (Some(2), "Uma seção".into()));
    let blocks: Vec<&TextBlock> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some(t),
            _ => None,
        })
        .collect();
    assert!(blocks[0].chapter, "três títulos maiores: capítulos");
    assert!(!blocks[1].chapter, "seção não abre capítulo");
    assert_eq!(blocks[0].align, Some(Align::Center));
    // Seis linhas do corpo, sem quebra de parágrafo, viram um parágrafo só.
    assert_eq!(t[2].0, None);
    assert!(t[2].1.starts_with("a linha 0") && t[2].1.ends_with("a linha 5 do texto corrido"));
}

#[test]
fn single_book_title_makes_second_level_chapters() {
    let mut lines = vec![line("O Livro", 700.0, 30.0, 200.0, 390.0, false)];
    lines.push(line("Parte um", 640.0, 18.0, 200.0, 390.0, false));
    lines.extend(body_lines(600.0, 4, "a"));
    let mut lines2 = vec![line("Parte dois", 700.0, 18.0, 200.0, 390.0, false)];
    lines2.extend(body_lines(660.0, 4, "b"));
    let doc = assemble(vec![page(lines), page(lines2)], Metadata::default(), &[]);
    let chapters: Vec<String> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) if t.chapter => Some(t.plain()),
            _ => None,
        })
        .collect();
    assert_eq!(chapters, ["O Livro", "Parte um", "Parte dois"]);
}

#[test]
fn running_headers_and_page_numbers_are_dropped() {
    let pages: Vec<PageContent> = (0..5)
        .map(|i| {
            let mut lines = vec![line("O Nome do Livro", 770.0, 8.0, 250.0, 340.0, false)];
            lines.extend(body_lines(700.0, 3, &format!("p{i}")));
            lines.push(line(&format!("{}", i + 10), 30.0, 8.0, 290.0, 300.0, false));
            page(lines)
        })
        .collect();
    let doc = assemble(pages, Metadata::default(), &[]);
    let all = doc.plain_text();
    assert!(!all.contains("O Nome do Livro"), "{all}");
    assert!(!all.contains("10") && !all.contains("14"), "{all}");
    assert!(all.contains("p3 linha 2"));
}

#[test]
fn hyphenated_line_ends_are_joined() {
    let lines = vec![
        body("uma pala-", 700.0),
        body("vra quebrada e outra pala\u{AD}", 688.0),
        line("vra mais", 676.0, 10.0, LEFT, 200.0, false),
    ];
    let doc = assemble(vec![page(lines)], Metadata::default(), &[]);
    assert_eq!(
        doc.plain_text(),
        "uma palavra quebrada e outra palavra mais"
    );
}

#[test]
fn paragraphs_split_on_indent_and_gap() {
    let lines = vec![
        line(
            "Primeiro parágrafo começa com recuo",
            700.0,
            10.0,
            LEFT + 15.0,
            RIGHT,
            false,
        ),
        body("e continua na linha de baixo até o fim.", 688.0),
        line(
            "Segundo parágrafo com recuo também",
            676.0,
            10.0,
            LEFT + 15.0,
            RIGHT,
            false,
        ),
        line("e termina curto.", 664.0, 10.0, LEFT, 200.0, false),
        body("Terceiro depois de um espaço grande", 630.0),
    ];
    let doc = assemble(vec![page(lines)], Metadata::default(), &[]);
    let t = texts(&doc);
    assert_eq!(t.len(), 3, "{t:?}");
    assert!(t[1].1.starts_with("Segundo"));
}

#[test]
fn paragraph_continues_on_next_page() {
    let p1 = page(vec![
        body("o texto segue", 700.0),
        body("sem ponto final e", 688.0),
    ]);
    let p2 = page(vec![
        body("continua aqui.", 700.0),
        body("Mais uma frase.", 688.0),
    ]);
    let doc = assemble(vec![p1, p2], Metadata::default(), &[]);
    assert!(texts(&doc)[0].1.contains("final e continua aqui."));
}

#[test]
fn bold_line_is_lowest_heading_and_styles_survive() {
    let mut lines = vec![line("Título grande", 700.0, 18.0, LEFT, 300.0, false)];
    lines.push(line("Subtítulo em negrito", 660.0, 10.0, LEFT, 250.0, true));
    lines.push(Line {
        spans: vec![
            ("Texto com ".into(), style(false)),
            ("destaque".into(), style(true)),
            (" no meio, até a margem direita.".into(), style(false)),
        ],
        ..body("x", 630.0)
    });
    let doc = assemble(vec![page(lines)], Metadata::default(), &[]);
    let t = texts(&doc);
    assert_eq!(t[0].0, Some(1));
    assert_eq!(t[1], (Some(2), "Subtítulo em negrito".into()));
    let Block::Text(p) = &doc.blocks[2] else {
        panic!("esperava texto")
    };
    assert_eq!(p.spans.len(), 3);
    assert!(p.spans[1].bold);
}

#[test]
fn bookmark_without_heading_opens_chapter() {
    let p1 = page(body_lines(700.0, 3, "a"));
    let p2 = page(body_lines(700.0, 3, "b"));
    let marks = [Chapter {
        title: "Segundo".into(),
        start_page: 1,
    }];
    let doc = assemble(vec![p1, p2], Metadata::default(), &marks);
    let pos = doc
        .blocks
        .iter()
        .position(|b| matches!(b, Block::Text(t) if t.chapter))
        .expect("capítulo do marcador");
    assert_eq!(doc.blocks[pos].text().as_deref(), Some("Segundo"));
    assert!(doc.blocks[pos + 1].text().unwrap().starts_with("b linha"));
}

#[test]
fn images_are_placed_by_position() {
    let mut p = page(vec![
        body("Antes da figura.", 700.0),
        body("Depois da figura.", 300.0),
    ]);
    p.images.push(Placed {
        top: 650.0,
        bottom: 350.0,
        block: picture(EncodedImage {
            bytes: vec![1],
            mime: "image/png".into(),
        }),
    });
    let doc = assemble(vec![p], Metadata::default(), &[]);
    assert!(
        matches!(doc.blocks[1], Block::Image { .. }),
        "{:?}",
        doc.blocks
    );
}

#[test]
fn page_number_patterns() {
    for s in ["12", "- 12 -", "página 3", "xiv", "3 de 10", "Page 4"] {
        assert!(is_page_number(&running_key(s)), "{s}");
    }
    for s in ["Capítulo 1", "Introdução"] {
        assert!(!is_page_number(&running_key(s)), "{s}");
    }
}

#[test]
fn stacked_strips_become_one_figure() {
    let strips = vec![
        [100.0, 300.0, 200.0, 310.0],
        [100.0, 290.0, 200.0, 300.0],
        [100.0, 280.0, 200.0, 290.5],
        [300.0, 280.0, 400.0, 310.0],
    ];
    assert_eq!(
        merge_tiles(strips),
        [[100.0, 280.0, 200.0, 310.0], [300.0, 280.0, 400.0, 310.0]]
    );
}

#[test]
fn title_page_is_centered_and_heading_breaks_survive() {
    let cover = page(vec![line(
        "O Livro de Título Comprido",
        500.0,
        26.0,
        92.0,
        500.0,
        false,
    )]);
    let mut lines = vec![
        line("Capítulo 1", 700.0, 18.0, 246.0, 346.0, true),
        line("O primeiro sino", 676.0, 18.0, 226.0, 366.0, true),
    ];
    lines.extend(body_lines(630.0, 5, "a"));
    let doc = assemble(vec![cover, page(lines)], Metadata::default(), &[]);
    let headings: Vec<&TextBlock> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) if t.heading.is_some() => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(headings[0].align, Some(Align::Center));
    assert_eq!(headings[1].plain(), "Capítulo 1\nO primeiro sino");
    assert_eq!(headings[1].title(), "Capítulo 1 — O primeiro sino");
}

#[test]
fn heading_wrapped_by_width_is_joined() {
    let mut lines = vec![
        line(
            "Um título comprido que ocupa a",
            700.0,
            18.0,
            LEFT,
            RIGHT - 5.0,
            true,
        ),
        line("linha inteira", 676.0, 18.0, LEFT, 200.0, true),
    ];
    lines.extend(body_lines(630.0, 5, "a"));
    let doc = assemble(vec![page(lines)], Metadata::default(), &[]);
    assert_eq!(
        doc.blocks[0].text().as_deref(),
        Some("Um título comprido que ocupa a linha inteira")
    );
}

/// Barras de um gráfico: 20 retângulos lado a lado.
fn bars(left: f32, bottom: f32) -> Vec<Rect> {
    (0..20)
        .map(|i| {
            let x = left + 11.0 * i as f32;
            [x, bottom, x + 8.0, bottom + 20.0 + 3.0 * i as f32]
        })
        .collect()
}

#[test]
fn chart_becomes_a_figure_with_its_labels() {
    let page_area = 600.0 * PAGE_H;
    let mut lines = body_lines(700.0, 6, "a");
    lines.push(line("Horas do dia", 288.0, 8.0, 150.0, 200.0, false));
    // Um fio longe do gráfico não entra na figura.
    let mut paths = bars(100.0, 300.0);
    paths.push([LEFT, 760.0, RIGHT, 760.5]);
    let found = drawings(&paths, &lines, page_area);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0][0], 100.0);
    assert!(found[0][1] < 288.0 && found[0][3] < 400.0, "{found:?}");
    assert!(inside(&lines[6], found[0]), "a legenda faz parte da figura");
}

#[test]
fn rules_underlines_and_text_boxes_stay_as_text() {
    let page_area = 600.0 * PAGE_H;
    let lines = body_lines(700.0, 30, "texto dentro da caixa");
    // Sublinhados de várias linhas seguidas.
    let underlines: Vec<Rect> = (0..20)
        .map(|i| {
            [
                LEFT,
                700.0 - 12.0 * i as f32,
                300.0,
                700.5 - 12.0 * i as f32,
            ]
        })
        .collect();
    assert!(drawings(&underlines, &lines, page_area).is_empty());
    // Tabela cheia de texto: grade com traços verticais altos.
    let grid: Vec<Rect> = (0..10)
        .map(|i| {
            let x = LEFT + 45.0 * i as f32;
            [x, 340.0, x + 0.5, 710.0]
        })
        .collect();
    let mut close = grid.clone();
    close.extend((0..20).map(|i| {
        [
            LEFT,
            340.0 + 18.0 * i as f32,
            RIGHT,
            340.5 + 18.0 * i as f32,
        ]
    }));
    assert!(drawings(&close, &lines, page_area).is_empty());
}

#[test]
fn running_titles_that_change_are_dropped_by_position() {
    let pages: Vec<PageContent> = (0..10)
        .map(|i| {
            let title = format!(
                "{i}0 Seção chamada {}",
                ["a", "b", "c", "d", "e"][i % 5].repeat(i + 1)
            );
            let mut lines = vec![line(&title, 750.0, 10.0, 300.0, 520.0, false)];
            lines.extend(body_lines(690.0, 5, "x"));
            page(lines)
        })
        .collect();
    let doc = assemble(pages, Metadata::default(), &[]);
    assert!(
        !doc.plain_text().contains("Seção chamada"),
        "{}",
        doc.plain_text()
    );
    assert!(doc.plain_text().contains("x linha 4"));
}

#[test]
fn text_that_starts_high_on_every_page_is_kept() {
    let pages: Vec<PageContent> = (0..10)
        .map(|i| {
            // Textos diferentes em cada página, como num livro.
            let words = [
                "sol", "mar", "rio", "céu", "vento", "pedra", "chuva", "nuvem", "areia", "folha",
            ];
            let lines = (0..30)
                .map(|k| {
                    body(
                        &format!("p{i} {} {k} segue o texto", words[i]),
                        760.0 - 12.0 * k as f32,
                    )
                })
                .collect();
            page(lines)
        })
        .collect();
    let text = assemble(pages, Metadata::default(), &[]).plain_text();
    assert!(
        (0..10).all(|i| text.contains(&format!(
            "p{i} {} 0 segue",
            [
                "sol", "mar", "rio", "céu", "vento", "pedra", "chuva", "nuvem", "areia", "folha"
            ][i]
        ))),
        "{text}"
    );
}

#[test]
fn noisy_ocr_sizes_do_not_create_headings() {
    let sizes = [15.3, 17.4, 14.6, 13.9, 16.8, 15.3];
    let mut lines = vec![line("Título da seção", 700.0, 23.0, LEFT, 260.0, true)];
    lines.extend(sizes.iter().enumerate().map(|(i, &s)| {
        line(
            &format!("prosa {i} com tamanho que oscila"),
            660.0 - 20.0 * i as f32,
            s,
            LEFT,
            RIGHT,
            false,
        )
    }));
    let mut p = page(lines);
    p.scanned = true;
    let doc = assemble(vec![p], Metadata::default(), &[]);
    let t = texts(&doc);
    assert_eq!(t.len(), 2, "{t:?}");
    assert_eq!(t[0], (Some(1), "Título da seção".into()));
    assert!(t[1].0.is_none() && t[1].1.ends_with("prosa 5 com tamanho que oscila"));
}

#[test]
fn code_keeps_line_breaks_and_indentation() {
    let mono = |text: &str, y: f32, left: f32| {
        let mut l = line(text, y, 10.0, left, left + 6.0 * text.len() as f32, false);
        l.spans[0].1.mono = true;
        l
    };
    let mut lines = body_lines(700.0, 3, "a");
    lines.push(mono("if (x) {", 650.0, LEFT));
    lines.push(mono("y();", 638.0, LEFT + 24.0));
    lines.push(mono("}", 626.0, LEFT));
    lines.extend(body_lines(600.0, 3, "b"));
    let doc = assemble(vec![page(lines)], Metadata::default(), &[]);
    let Block::Text(code) = &doc.blocks[1] else {
        panic!("{:?}", doc.blocks)
    };
    assert!(code.code && code.heading.is_none());
    assert_eq!(code.plain(), "if (x) {\n    y();\n}");
    assert_eq!(doc.blocks.len(), 3);
}

fn chapter_titles(doc: &FlowDocument) -> Vec<String> {
    doc.blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) if t.chapter => Some(t.plain()),
            _ => None,
        })
        .collect()
}

/// Como *A Arte da Guerra*: título do livro e epígrafe maiores que os capítulos, e um sumário.
fn book_with_toc(toc: bool) -> Vec<PageContent> {
    let names = ["Sobre a avaliação", "Sobre as ações", "Sobre a firmeza"];
    let mut pages = vec![page(vec![line(
        "A ARTE DA GUERRA",
        600.0,
        24.0,
        150.0,
        450.0,
        false,
    )])];
    let mut summary = vec![body("SUMÁRIO", 700.0)];
    for (i, n) in names.iter().enumerate() {
        summary.push(body(
            &format!("{}. {n} ________ {}", i + 1, 4 + i),
            680.0 - 14.0 * i as f32,
        ));
    }
    pages.push(page(if toc {
        summary
    } else {
        body_lines(700.0, 3, "s")
    }));
    pages.push(page(vec![line(
        "SUN TZU — 500 A.C.",
        600.0,
        20.0,
        150.0,
        450.0,
        false,
    )]));
    for (i, n) in names.iter().enumerate() {
        let mut lines = vec![line(n, 720.0, 16.0, LEFT, 300.0, false)];
        lines.extend(body_lines(690.0, 5, &format!("c{i}")));
        pages.push(page(lines));
    }
    pages
}

#[test]
fn repeated_size_makes_chapters_below_one_off_titles() {
    let doc = assemble(book_with_toc(false), Metadata::default(), &[]);
    let chapters = chapter_titles(&doc);
    assert!(
        chapters.ends_with(&[
            "Sobre a avaliação".to_string(),
            "Sobre as ações".into(),
            "Sobre a firmeza".into()
        ]),
        "{chapters:?}"
    );
}

#[test]
fn printed_toc_confirms_chapters() {
    let doc = assemble(book_with_toc(true), Metadata::default(), &[]);
    assert_eq!(
        chapter_titles(&doc),
        ["Sobre a avaliação", "Sobre as ações", "Sobre a firmeza"]
    );
}

#[test]
fn running_head_opens_chapter_whose_title_is_only_in_a_picture() {
    let mut pages = Vec::new();
    for (n, title) in [(1, "Código Limpo"), (2, "Nomes"), (3, "Funções")] {
        let mut opener = body_lines(600.0, 3, &format!("abre{n}"));
        if n != 3 {
            opener.insert(0, line(title, 700.0, 24.0, LEFT, 300.0, false));
        }
        pages.push(page(opener));
        for k in 0..2 {
            let mut lines = vec![line(
                &format!("{} Capítulo {n}: {title}", 10 * n + k),
                770.0,
                9.0,
                LEFT,
                300.0,
                false,
            )];
            lines.extend(body_lines(700.0, 3, &format!("t{n}{k}")));
            pages.push(page(lines));
        }
    }
    let doc = assemble(pages, Metadata::default(), &[]);
    assert_eq!(chapter_titles(&doc), ["Código Limpo", "Nomes", "Funções"]);
    assert!(
        !doc.plain_text().contains("Capítulo 2"),
        "cabeçalho descartado"
    );
}

#[test]
fn mosaic_tiles_become_one_picture() {
    let tiles = vec![
        [-1.0, 307.0, 243.0, 548.0],
        [242.0, 0.0, 346.0, 548.0],
        [-1.0, 68.0, 243.0, 308.0],
        [-1.0, 0.0, 243.0, 68.0],
        [400.0, 0.0, 420.0, 20.0],
    ];
    assert_eq!(
        merge_tiles(tiles),
        [[-1.0, 0.0, 346.0, 548.0], [400.0, 0.0, 420.0, 20.0]]
    );
}

#[test]
fn illustration_is_cut_above_the_text_over_it() {
    let r = [0.0, 0.0, 346.0, 547.0];
    let text = vec![
        line("Era uma vez uma menina", 120.0, 12.0, 20.0, 320.0, false),
        line("chamada Chapeuzinho.", 105.0, 12.0, 20.0, 320.0, false),
    ];
    let cut = clear_of_text(r, &text);
    assert_eq!((cut[0], cut[2], cut[3]), (0.0, 346.0, 547.0));
    assert!(cut[1] > 125.0 && cut[1] < 140.0, "{cut:?}");
    // Texto no meio: nenhuma parte basta, fica a ilustração inteira.
    let middle: Vec<Line> = (0..5)
        .map(|i| line("meio", 330.0 - 30.0 * i as f32, 12.0, 20.0, 320.0, false))
        .collect();
    assert_eq!(clear_of_text(r, &middle), r);
}

/// Como *A Revolução dos Bichos*: o sumário lista os capítulos só pelo número romano.
#[test]
fn toc_with_roman_numerals_confirms_every_chapter_of_that_size() {
    let romans = ["I", "II", "III", "IV", "V", "VI"];
    let mut pages = vec![page(vec![line(
        "A Revolução dos Bichos",
        600.0,
        30.0,
        100.0,
        480.0,
        true,
    )])];
    let mut summary = vec![
        body("SUMÁRIO", 700.0),
        body("Apresentação ................ 1", 686.0),
        body("CAPÍTULOS", 672.0),
    ];
    for (i, r) in romans.iter().enumerate() {
        summary.push(body(
            &format!("{r} ........................ {}", 2 + i),
            658.0 - 14.0 * i as f32,
        ));
    }
    pages.push(page(summary));
    for (i, r) in romans.iter().enumerate() {
        let mut lines = vec![line(r, 640.0, 19.0, 280.0, 300.0, false)];
        lines.extend(body_lines(600.0, 5, &format!("c{i}")));
        pages.push(page(lines));
    }
    let doc = assemble(pages, Metadata::default(), &[]);
    assert_eq!(chapter_titles(&doc), romans);
}

#[test]
fn isolated_bold_lines_are_chapters_when_no_size_repeats() {
    let mut pages = vec![page(vec![line(
        "O Livro", 600.0, 26.0, 200.0, 390.0, false,
    )])];
    for n in ["Primeiro", "Segundo", "Terceiro"] {
        let mut lines = vec![line(n, 700.0, 10.0, LEFT, 200.0, true)];
        lines.extend(body_lines(670.0, 5, n));
        pages.push(page(lines));
    }
    let doc = assemble(pages, Metadata::default(), &[]);
    assert_eq!(
        chapter_titles(&doc),
        ["O Livro", "Primeiro", "Segundo", "Terceiro"]
    );
}

#[test]
fn big_roman_numeral_at_the_top_is_not_a_page_number() {
    let pages: Vec<PageContent> = ["I", "II", "III"]
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let mut lines = vec![line(r, 760.0, 20.0, 280.0, 300.0, false)];
            lines.extend(body_lines(700.0, 5, &format!("p{i}")));
            page(lines)
        })
        .collect();
    let doc = assemble(pages, Metadata::default(), &[]);
    assert_eq!(chapter_titles(&doc), ["I", "II", "III"]);
}
