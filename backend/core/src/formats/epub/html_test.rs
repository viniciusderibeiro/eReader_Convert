//! Testes de `html.rs`.

use super::*;

#[test]
fn extracts_structure_and_ignores_scripts() {
    let x = r#"<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><head>
        <title>T</title><style>p{color:red}</style><script>alert(1)</script></head><body>
        <h1>Capítulo&nbsp;1</h1>
        <p>Era uma   vez <em>um</em> livro&#8230;</p>
        <p>Linha 1<br/>Linha 2</p>
        <div><p>Interno &amp; &mdash; fim</p></div>
        <img src="../images/fig.png" alt="Figura"/>
        <a href="https://exemplo.com">link</a>
        <script>evil()</script>
        </body></html>"#;
    let p = parse(x);
    assert!(p.had_scripts);
    assert!(p.had_external);
    assert_eq!(
        p.blocks,
        vec![
            Block::Heading {
                level: 1,
                // Em títulos, o espaço não separável é normalizado para espaço comum.
                text: "Capítulo 1".into()
            },
            Block::Paragraph("Era uma vez um livro…".into()),
            Block::Paragraph("Linha 1\nLinha 2".into()),
            Block::Paragraph("Interno & — fim".into()),
            Block::Paragraph("link".into()),
        ]
    );
    assert_eq!(
        p.images,
        vec![(4, "../images/fig.png".into(), "Figura".into())]
    );
}

#[test]
fn tolerates_broken_markup() {
    let p = parse("<html><body><p>aberto<p>outro</b></body>");
    assert!(!p.blocks.is_empty());
    let p = parse("<<<>>> &&& \u{0}");
    let _ = p.blocks;
}

proptest::proptest! {
    #[test]
    fn never_panics(s in "\\PC{0,300}") {
        let _ = parse(&s);
    }
}
