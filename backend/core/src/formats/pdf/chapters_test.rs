//! Testes de `chapters.rs` com páginas sintéticas.

use super::*;

const H: f32 = 800.0;

fn line(text: &str, y: f32) -> Line {
    Line {
        spans: vec![(text.to_string(), Default::default())],
        left: 72.0,
        right: 500.0,
        top: y + 9.0,
        bottom: y - 2.0,
        size: 10.0,
        chars: text.chars().filter(|c| !c.is_whitespace()).count(),
        ..Default::default()
    }
}

fn page(texts: &[&str]) -> PageContent {
    PageContent {
        height: H,
        lines: texts
            .iter()
            .enumerate()
            .map(|(i, t)| line(t, 700.0 - 14.0 * i as f32))
            .collect(),
        ..Default::default()
    }
}

#[test]
fn toc_entries_lose_numbering_leaders_and_page() {
    let e = entry("1. Sobre a avaliação ________________ 4").unwrap();
    assert_eq!(
        (e.title.as_str(), e.printed),
        ("Sobre a avaliação", Some(4))
    );
    let e = entry("14. \"Princípios da arte da guerra\"______ 55").unwrap();
    assert_eq!(e.key, "principiosdaartedaguerra");
    let e = entry("Capítulo 3: Funções .......... 31").unwrap();
    assert_eq!((e.title.as_str(), e.printed), ("Funções", Some(31)));
    assert_eq!(entry("Prefácio 1").unwrap().printed, Some(1));
    assert_eq!(
        entry("IV. Os nove terrenos").unwrap().title,
        "Os nove terrenos"
    );
    // Sem número de página nem numeração: texto comum.
    assert!(entry("Sun Tzu disse: a guerra é de vital importância").is_none());
    assert!(entry("42").is_none());
}

#[test]
fn toc_is_found_after_its_title_and_continues_on_next_page() {
    let pages = vec![
        page(&["A ARTE DA GUERRA"]),
        page(&[
            "SUMÁRIO",
            "1. Sobre a avaliação ______ 4",
            "2. Sobre o princípio das ações ______ 7",
        ]),
        page(&[
            "3. Sobre as proposições ______ 10",
            "4. Sobre a medida ______ 13",
            "5. Sobre a firmeza ______ 17",
        ]),
        page(&[
            "Sobre a avaliação",
            "Sun Tzu disse: a guerra é de vital importância",
        ]),
    ];
    let toc = find_toc(&pages).expect("sumário");
    assert_eq!(toc.page, 2);
    assert_eq!(toc.entries.len(), 5);
    assert_eq!(toc.find("Sobre a avaliação"), Some(0));
    assert_eq!(toc.find("5 Sobre a Firmeza"), Some(4));
    assert_eq!(toc.find("Sobre a guerra"), None);
}

#[test]
fn index_with_more_words_is_not_a_toc() {
    let pages = vec![page(&[
        "Índice para catálogo sistemático:",
        "1. Literatura infantil 028.5",
        "2. Literatura infantil 82-93",
        "3. Conto de fadas 82-93",
    ])];
    assert_eq!(find_toc(&pages), None);
}

#[test]
fn titles_match_despite_ocr_errors_and_extra_words() {
    assert!(same_title("nomessignificativos", "nomessignificatlvos"));
    assert!(same_title(
        &title_key("Capítulo 2 Nomes Significativos"),
        &title_key("Nomes Significativos")
    ));
    assert!(!same_title("funcoes", "classes"));
    assert!(!same_title(
        "introducao",
        "introducaoaoestudodaguerraantiga"
    ));
}

#[test]
fn running_heads_give_chapters_starting_at_the_opener() {
    let head = |t: &str| line(t, 770.0);
    let mut pages = Vec::new();
    for (n, title) in [(1, "Código Limpo"), (2, "Nomes"), (3, "Funções")] {
        // Abertura sem cabeçalho, depois duas páginas com ele.
        pages.push(page(&["texto da abertura"]));
        for k in 0..2 {
            let mut p = page(&["texto"]);
            p.lines
                .push(head(&format!("{} Capítulo {n}: {title}", 10 * n + k)));
            pages.push(p);
        }
    }
    let found = running_chapters(&pages);
    let got: Vec<(&str, usize)> = found
        .iter()
        .map(|c| (c.title.as_str(), c.start_page))
        .collect();
    assert_eq!(got, [("Código Limpo", 0), ("Nomes", 3), ("Funções", 6)]);
}

#[test]
fn chapter_mentioned_once_in_the_text_is_not_a_running_head() {
    let mut pages: Vec<PageContent> = (0..6).map(|_| page(&["texto"])).collect();
    pages[2]
        .lines
        .push(line("como vimos no capítulo 3: funções", 770.0));
    assert!(running_chapters(&pages).is_empty());
}

#[test]
fn toc_entries_that_are_only_numbers_are_kept() {
    let e = entry("III................................ 19").unwrap();
    assert_eq!((e.key.as_str(), e.printed), ("iii", Some(19)));
    assert_eq!(entry("V ....... 30").unwrap().key, "v");
    assert_eq!(entry("Capítulo 4 .......... 41").unwrap().key, "4");
    // Número sem página não é entrada.
    assert!(entry("IV").is_none());
    let toc = Toc {
        page: 0,
        entries: vec![entry("I ..... 5").unwrap(), entry("II ..... 12").unwrap()],
    };
    assert_eq!(toc.find("II"), Some(1));
    assert_eq!(toc.find("I"), Some(0));
    assert_eq!(toc.find("III"), None);
}
