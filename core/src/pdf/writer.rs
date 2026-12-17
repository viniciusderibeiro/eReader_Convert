//! Gerador de PDF mínimo e em streaming (implementação própria).
//!
//! Cada página é uma imagem em tons de cinza (1, 2 ou 8 bits, compressão Flate) do tamanho da tela
//! do aparelho. Quando há texto conhecido da página (PDF de origem com texto ou OCR), ele é gravado
//! como camada invisível (modo de renderização 3), deixando o PDF pesquisável.
//!
//! Escolhido no lugar do PDFium para a escrita porque o PDFium mantém todas as páginas criadas em
//! memória até salvar (ver decisão D-A5 em docs/DECISOES.md).

use flate2::Compression;
use flate2::write::ZlibEncoder;
use image::GrayImage;
use std::io::{Seek, Write};

use crate::error::{CoreError, Result};
use crate::imaging::Depth;
use crate::model::{Chapter, Metadata};

const CATALOG: usize = 1;
const PAGES: usize = 2;
const INFO: usize = 3;
const FONT: usize = 4;
const FIRST_PAGE_OBJ: usize = 5;
const OBJS_PER_PAGE: usize = 3;

pub struct PdfPageWriter<W: Write + Seek> {
    out: CountingWriter<W>,
    offsets: Vec<u64>,
    page_count: usize,
    written: usize,
    depth: Depth,
    ppi: f32,
    metadata: Metadata,
    chapters: Vec<Chapter>,
}

struct CountingWriter<W: Write> {
    inner: W,
    pos: u64,
}

impl<W: Write> Write for CountingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.pos += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Codifica texto como string PDF: UTF-16BE com BOM, em hexadecimal.
fn pdf_text_string(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for unit in s.encode_utf16() {
        out.push_str(&format!("{unit:04X}"));
    }
    out.push('>');
    out
}

/// Codifica texto em WinAnsi para a fonte Helvetica padrão, escapando para string literal PDF.
fn winansi_literal(s: &str) -> String {
    let (bytes, _, _) = encoding_rs::WINDOWS_1252.encode(s);
    let mut out = String::with_capacity(bytes.len() + 2);
    out.push('(');
    for &b in bytes.iter() {
        match b {
            b'(' | b')' | b'\\' => {
                out.push('\\');
                out.push(b as char);
            }
            0x20..=0x7E => out.push(b as char),
            _ => out.push_str(&format!("\\{b:03o}")),
        }
    }
    out.push(')');
    out
}

fn pack_bits(img: &GrayImage, bits: u8) -> Vec<u8> {
    let (w, h) = img.dimensions();
    if bits == 8 {
        return img.as_raw().clone();
    }
    let per_byte = 8 / u32::from(bits);
    let row_bytes = w.div_ceil(per_byte) as usize;
    let max = (1u16 << bits) - 1;
    let mut out = vec![0u8; row_bytes * h as usize];
    for y in 0..h {
        for x in 0..w {
            let luma = u16::from(img.get_pixel(x, y).0[0]);
            // DeviceGray: 0 = preto, máximo = branco.
            let v = ((luma * max + 127) / 255) as u8;
            let shift = 8 - bits * (1 + (x % per_byte) as u8);
            out[y as usize * row_bytes + (x / per_byte) as usize] |= v << shift;
        }
    }
    out
}

fn deflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

impl<W: Write + Seek> PdfPageWriter<W> {
    pub fn begin(
        out: W,
        page_count: usize,
        depth: Depth,
        ppi: u32,
        metadata: Metadata,
        chapters: Vec<Chapter>,
    ) -> Result<Self> {
        if page_count == 0 {
            return Err(CoreError::corrupt("documento sem páginas"));
        }
        let mut w = Self {
            out: CountingWriter { inner: out, pos: 0 },
            offsets: vec![0; FIRST_PAGE_OBJ + page_count * OBJS_PER_PAGE],
            page_count,
            written: 0,
            depth,
            ppi: ppi.max(1) as f32,
            metadata,
            chapters,
        };
        w.out.write_all(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n")?;
        Ok(w)
    }

    fn start_obj(&mut self, n: usize) -> Result<()> {
        self.offsets[n] = self.out.pos;
        writeln!(self.out, "{n} 0 obj")?;
        Ok(())
    }

    /// Grava a próxima página. `text` é o texto da página para a camada pesquisável.
    pub fn write_page(&mut self, img: &GrayImage, text: Option<&str>) -> Result<()> {
        if self.written >= self.page_count {
            return Err(CoreError::corrupt("mais páginas que o declarado"));
        }
        let base = FIRST_PAGE_OBJ + self.written * OBJS_PER_PAGE;
        let (page_obj, content_obj, image_obj) = (base, base + 1, base + 2);
        let (pw, ph) = img.dimensions();
        let wpt = pw as f32 * 72.0 / self.ppi;
        let hpt = ph as f32 * 72.0 / self.ppi;

        // Página.
        self.start_obj(page_obj)?;
        write!(
            self.out,
            "<< /Type /Page /Parent {PAGES} 0 R /MediaBox [0 0 {wpt:.2} {hpt:.2}] \
             /Resources << /XObject << /Im0 {image_obj} 0 R >> /Font << /F1 {FONT} 0 R >> >> \
             /Contents {content_obj} 0 R >>\nendobj\n"
        )?;

        // Conteúdo: imagem em página inteira e texto invisível.
        let mut content = format!("q {wpt:.2} 0 0 {hpt:.2} 0 0 cm /Im0 Do Q\n");
        if let Some(text) = text.filter(|t| !t.trim().is_empty()) {
            let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
            let size = (hpt / (lines.len().max(1) as f32 + 1.0)).clamp(1.0, 12.0);
            content.push_str(&format!(
                "BT 3 Tr /F1 {size:.2} Tf {size:.2} TL 2 {:.2} Td\n",
                hpt - size
            ));
            for line in lines {
                content.push_str(&winansi_literal(line));
                content.push_str(" Tj T*\n");
            }
            content.push_str("ET\n");
        }
        let content = deflate(content.as_bytes())?;
        self.start_obj(content_obj)?;
        write!(
            self.out,
            "<< /Length {} /Filter /FlateDecode >>\nstream\n",
            content.len()
        )?;
        self.out.write_all(&content)?;
        self.out.write_all(b"\nendstream\nendobj\n")?;

        // Imagem.
        let bits = match self.depth {
            Depth::Mono => 1,
            Depth::Gray4 => 2,
            Depth::Gray8 => 8,
        };
        let data = deflate(&pack_bits(img, bits))?;
        self.start_obj(image_obj)?;
        write!(
            self.out,
            "<< /Type /XObject /Subtype /Image /Width {pw} /Height {ph} /ColorSpace /DeviceGray \
             /BitsPerComponent {bits} /Filter /FlateDecode /Length {} >>\nstream\n",
            data.len()
        )?;
        self.out.write_all(&data)?;
        self.out.write_all(b"\nendstream\nendobj\n")?;

        self.written += 1;
        Ok(())
    }

    pub fn finish(mut self) -> Result<W> {
        if self.written != self.page_count {
            return Err(CoreError::corrupt(format!(
                "{} de {} páginas gravadas",
                self.written, self.page_count
            )));
        }
        let kids: Vec<String> = (0..self.page_count)
            .map(|i| format!("{} 0 R", FIRST_PAGE_OBJ + i * OBJS_PER_PAGE))
            .collect();

        // Sumário (outline), apenas em nível único.
        let chapters: Vec<Chapter> = self
            .chapters
            .iter()
            .filter(|c| c.start_page < self.page_count)
            .cloned()
            .collect();
        let outline_root = self.offsets.len();
        let has_outline = !chapters.is_empty();
        if has_outline {
            self.offsets.resize(outline_root + 1 + chapters.len(), 0);
        }

        self.start_obj(PAGES)?;
        write!(
            self.out,
            "<< /Type /Pages /Count {} /Kids [{}] >>\nendobj\n",
            self.page_count,
            kids.join(" ")
        )?;

        self.start_obj(CATALOG)?;
        if has_outline {
            write!(
                self.out,
                "<< /Type /Catalog /Pages {PAGES} 0 R /Outlines {outline_root} 0 R /PageMode /UseOutlines >>\nendobj\n"
            )?;
        } else {
            write!(
                self.out,
                "<< /Type /Catalog /Pages {PAGES} 0 R >>\nendobj\n"
            )?;
        }

        self.start_obj(INFO)?;
        let mut info = String::from("<< /Producer (eReader Convert)");
        if let Some(t) = &self.metadata.title {
            info.push_str(&format!(" /Title {}", pdf_text_string(t)));
        }
        if let Some(a) = self.metadata.author_line() {
            info.push_str(&format!(" /Author {}", pdf_text_string(&a)));
        }
        info.push_str(" >>\nendobj\n");
        self.out.write_all(info.as_bytes())?;

        self.start_obj(FONT)?;
        self.out.write_all(
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>\nendobj\n",
        )?;

        if has_outline {
            let first = outline_root + 1;
            let last = outline_root + chapters.len();
            self.start_obj(outline_root)?;
            write!(
                self.out,
                "<< /Type /Outlines /First {first} 0 R /Last {last} 0 R /Count {} >>\nendobj\n",
                chapters.len()
            )?;
            for (i, c) in chapters.iter().enumerate() {
                let n = first + i;
                let page = FIRST_PAGE_OBJ + c.start_page * OBJS_PER_PAGE;
                let mut entry = format!(
                    "<< /Title {} /Parent {outline_root} 0 R /Dest [{page} 0 R /Fit]",
                    pdf_text_string(&c.title)
                );
                if i > 0 {
                    entry.push_str(&format!(" /Prev {} 0 R", n - 1));
                }
                if n < last {
                    entry.push_str(&format!(" /Next {} 0 R", n + 1));
                }
                entry.push_str(" >>\nendobj\n");
                self.start_obj(n)?;
                self.out.write_all(entry.as_bytes())?;
            }
        }

        let xref_pos = self.out.pos;
        write!(
            self.out,
            "xref\n0 {}\n0000000000 65535 f \n",
            self.offsets.len()
        )?;
        for off in &self.offsets[1..] {
            writeln!(self.out, "{off:010} 00000 n ")?;
        }
        write!(
            self.out,
            "trailer\n<< /Size {} /Root {CATALOG} 0 R /Info {INFO} 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
            self.offsets.len()
        )?;
        self.out.flush()?;
        Ok(self.out.inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;
    use std::io::Cursor;

    fn build(depth: Depth, pages: usize, text: Option<&str>) -> Vec<u8> {
        let meta = Metadata {
            title: Some("Título ç".into()),
            ..Default::default()
        };
        let chapters = vec![Chapter {
            title: "Cap. 1".into(),
            start_page: 0,
        }];
        let mut w =
            PdfPageWriter::begin(Cursor::new(Vec::new()), pages, depth, 217, meta, chapters)
                .unwrap();
        for i in 0..pages {
            let img = GrayImage::from_pixel(48, 80, Luma([(i * 80 % 256) as u8]));
            w.write_page(&img, text).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn structure_is_consistent() {
        let pdf = build(Depth::Gray4, 3, Some("Olá (mundo)\nlinha 2"));
        let s = String::from_utf8_lossy(&pdf);
        assert!(s.starts_with("%PDF-1.7"));
        assert!(s.contains("/Count 3"));
        assert!(s.contains("/BitsPerComponent 2"));
        assert!(s.contains("/Outlines"));
        assert!(s.trim_end().ends_with("%%EOF"));
        // Cada offset do xref aponta para "N 0 obj".
        let xref = s.rfind("xref\n").unwrap();
        let table = &s[xref..];
        for (n, line) in table
            .lines()
            .skip(3)
            .take_while(|l| l.ends_with(" n "))
            .enumerate()
        {
            let off: usize = line[..10].parse().unwrap();
            assert!(
                s[off..].starts_with(&format!("{} 0 obj", n + 1)),
                "objeto {}",
                n + 1
            );
        }
    }

    #[test]
    fn pack_bits_maps_extremes() {
        let mut img = GrayImage::from_pixel(9, 1, Luma([255]));
        img.put_pixel(0, 0, Luma([0]));
        assert_eq!(pack_bits(&img, 1), vec![0b0111_1111, 0b1000_0000]);
        let img = GrayImage::from_fn(4, 1, |x, _| Luma([[0, 85, 170, 255][x as usize]]));
        assert_eq!(pack_bits(&img, 2), vec![0b00_01_10_11]);
    }

    #[test]
    fn escapes_text() {
        assert_eq!(winansi_literal("a(b)\\ç"), "(a\\(b\\)\\\\\\347)");
        assert_eq!(pdf_text_string("Aé"), "<FEFF004100E9>");
    }

    #[test]
    fn page_count_enforced() {
        let w = PdfPageWriter::begin(
            Cursor::new(Vec::new()),
            2,
            Depth::Mono,
            217,
            Metadata::default(),
            vec![],
        )
        .unwrap();
        assert!(w.finish().is_err());
    }
}
