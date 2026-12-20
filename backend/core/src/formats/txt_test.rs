//! Testes de `txt.rs`.

use super::*;

#[test]
fn decodes_supported_encodings() {
    assert_eq!(decode("ação".as_bytes()).unwrap().0, "ação");
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend_from_slice("é".as_bytes());
    assert_eq!(decode(&bom).unwrap().0, "é");
    let utf16: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain("Olá".encode_utf16().flat_map(|u| u.to_le_bytes()))
        .collect();
    assert_eq!(decode(&utf16).unwrap().0, "Olá");
    let (latin, warn) = decode(&[b'a', 0xE7, 0xE3, b'o']).unwrap();
    assert_eq!(latin, "ação");
    assert!(warn.is_some());
    assert!(decode(&[0, 1, 2, 3, 0xFF, 0x00]).is_err());
}

#[test]
fn paragraph_splitting() {
    let t = "Primeira linha\ncontinua aqui.\n\nSegundo pará-\ngrafo.\n";
    assert_eq!(
        paragraphs(t),
        ["Primeira linha continua aqui.", "Segundo parágrafo."]
    );
    assert_eq!(paragraphs("a\nb\nc"), ["a", "b", "c"]);
    assert_eq!(paragraphs("Mato-\nGrosso\n\nx"), ["Mato- Grosso", "x"]);
}

#[test]
fn write_is_utf8_in_order() {
    let doc = FlowDocument {
        blocks: vec![
            Block::Heading {
                level: 1,
                text: "Capítulo".into(),
            },
            Block::Paragraph("Texto.".into()),
        ],
        ..Default::default()
    };
    let mut out = Vec::new();
    write(&doc, &mut out).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), "Capítulo\n\nTexto.\n");
}
