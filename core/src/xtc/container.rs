//! Contêiner XTC (páginas XTG) e XTCH (páginas XTH): escrita em streaming e leitura validada.

use image::GrayImage;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;

use super::page::{self, PAGE_HEADER_LEN, PageKind};
use crate::error::{CoreError, Result};
use crate::format::{XTC_MAGIC, XTCH_MAGIC};
use crate::limits::Limits;
use crate::model::{Chapter, Metadata, PageImage, PagedSource, RenderHint};

pub const HEADER_LEN: u64 = 56;
pub const METADATA_LEN: u64 = 256;
pub const CHAPTER_LEN: u64 = 96;
pub const INDEX_ENTRY_LEN: u64 = 16;
pub const VERSION: u16 = 0x0100;
pub const NO_COVER: u16 = 0xFFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerKind {
    Xtc,
    Xtch,
}

impl ContainerKind {
    pub fn magic(self) -> [u8; 4] {
        match self {
            Self::Xtc => XTC_MAGIC,
            Self::Xtch => XTCH_MAGIC,
        }
    }

    pub fn page_kind(self) -> PageKind {
        match self {
            Self::Xtc => PageKind::Xtg,
            Self::Xtch => PageKind::Xth,
        }
    }
}

/// Direção de leitura gravada no cabeçalho.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReadDirection {
    #[default]
    LeftToRight = 0,
    RightToLeft = 1,
    TopToBottom = 2,
}

/// Dados opcionais gravados no contêiner.
#[derive(Debug, Clone, Default)]
pub struct XtcInfo {
    pub metadata: Metadata,
    pub chapters: Vec<Chapter>,
    pub cover_page: Option<u16>,
    pub direction: ReadDirection,
    /// Data de criação (segundos Unix). `None` usa o relógio atual.
    pub created: Option<u32>,
}

/// Copia `s` para um campo de tamanho fixo, cortando em fronteira de caractere UTF-8 e deixando
/// ao menos um byte NUL no fim.
fn put_str(buf: &mut [u8], s: &str) {
    let max = buf.len().saturating_sub(1);
    let mut end = s.len().min(max);
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    buf[..end].copy_from_slice(&s.as_bytes()[..end]);
    buf[end..].fill(0);
}

fn get_str(buf: &[u8]) -> Option<String> {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let s = String::from_utf8_lossy(&buf[..end]).trim().to_string();
    (!s.is_empty()).then_some(s)
}

#[derive(Debug, Clone, Copy)]
struct IndexEntry {
    offset: u64,
    size: u32,
    width: u16,
    height: u16,
}

/// Escritor em streaming: as páginas são gravadas uma a uma; índice e cabeçalho são completados
/// em [`XtcWriter::finish`].
pub struct XtcWriter<W: Write + Seek> {
    out: W,
    kind: ContainerKind,
    expected_pages: u16,
    index_offset: u64,
    entries: Vec<IndexEntry>,
    pos: u64,
}

impl<W: Write + Seek> XtcWriter<W> {
    pub fn begin(
        mut out: W,
        kind: ContainerKind,
        page_count: usize,
        info: &XtcInfo,
    ) -> Result<Self> {
        let expected_pages = u16::try_from(page_count)
            .ok()
            .filter(|&n| n > 0)
            .ok_or_else(|| CoreError::limit("o XTC aceita de 1 a 65535 páginas"))?;
        let chapters: Vec<&Chapter> = info
            .chapters
            .iter()
            .filter(|c| c.start_page < page_count)
            .take(usize::from(u16::MAX))
            .collect();

        let metadata_offset = HEADER_LEN;
        let chapter_offset = metadata_offset + METADATA_LEN;
        let index_offset = chapter_offset + CHAPTER_LEN * chapters.len() as u64;
        let data_offset = index_offset + INDEX_ENTRY_LEN * u64::from(expected_pages);

        // Cabeçalho.
        let mut header = Vec::with_capacity(HEADER_LEN as usize);
        header.extend_from_slice(&kind.magic());
        header.extend_from_slice(&VERSION.to_le_bytes());
        header.extend_from_slice(&expected_pages.to_le_bytes());
        header.push(info.direction as u8);
        header.push(1); // hasMetadata
        header.push(0); // hasThumbnails (D-F6)
        header.push(u8::from(!chapters.is_empty()));
        header.extend_from_slice(&0u32.to_le_bytes()); // currentPage (D-F5)
        header.extend_from_slice(&metadata_offset.to_le_bytes());
        header.extend_from_slice(&index_offset.to_le_bytes());
        header.extend_from_slice(&data_offset.to_le_bytes());
        header.extend_from_slice(&0u64.to_le_bytes()); // thumbOffset
        let chapter_field = if chapters.is_empty() {
            0
        } else {
            chapter_offset
        };
        header.extend_from_slice(&chapter_field.to_le_bytes());
        debug_assert_eq!(header.len() as u64, HEADER_LEN);
        out.write_all(&header)?;

        // Metadados.
        let mut meta = [0u8; METADATA_LEN as usize];
        let m = &info.metadata;
        put_str(
            &mut meta[0x00..0x80],
            m.title.as_deref().unwrap_or_default(),
        );
        put_str(&mut meta[0x80..0xC0], &m.author_line().unwrap_or_default());
        put_str(
            &mut meta[0xC0..0xE0],
            m.publisher.as_deref().unwrap_or_default(),
        );
        put_str(
            &mut meta[0xE0..0xF0],
            m.language.as_deref().unwrap_or_default(),
        );
        let created = info.created.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs().min(u64::from(u32::MAX)) as u32)
                .unwrap_or(0)
        });
        meta[0xF0..0xF4].copy_from_slice(&created.to_le_bytes());
        let cover = info
            .cover_page
            .filter(|&c| c < expected_pages)
            .unwrap_or(NO_COVER);
        meta[0xF4..0xF6].copy_from_slice(&cover.to_le_bytes());
        meta[0xF6..0xF8].copy_from_slice(&(chapters.len() as u16).to_le_bytes());
        out.write_all(&meta)?;

        // Capítulos: a página final é a anterior ao próximo capítulo.
        for (i, c) in chapters.iter().enumerate() {
            let mut entry = [0u8; CHAPTER_LEN as usize];
            put_str(&mut entry[..80], &c.title);
            let start = c.start_page as u16;
            let next_start = chapters.get(i + 1).map_or(page_count, |n| n.start_page);
            let end = next_start
                .saturating_sub(1)
                .max(c.start_page)
                .min(page_count - 1) as u16;
            entry[80..82].copy_from_slice(&start.to_le_bytes());
            entry[82..84].copy_from_slice(&end.to_le_bytes());
            out.write_all(&entry)?;
        }

        // Índice provisório (zerado), preenchido em finish().
        out.write_all(&vec![
            0u8;
            (INDEX_ENTRY_LEN * u64::from(expected_pages)) as usize
        ])?;

        Ok(Self {
            out,
            kind,
            expected_pages,
            index_offset,
            entries: Vec::with_capacity(usize::from(expected_pages)),
            pos: data_offset,
        })
    }

    /// Grava a próxima página. A imagem deve estar quantizada para o tipo do contêiner.
    pub fn write_page(&mut self, img: &GrayImage) -> Result<()> {
        if self.entries.len() >= usize::from(self.expected_pages) {
            return Err(CoreError::Corrupt("mais páginas que o declarado".into()));
        }
        let bytes = page::encode(self.kind.page_kind(), img)?;
        self.out.write_all(&bytes)?;
        self.entries.push(IndexEntry {
            offset: self.pos,
            size: bytes.len() as u32,
            width: img.width() as u16,
            height: img.height() as u16,
        });
        self.pos += bytes.len() as u64;
        Ok(())
    }

    pub fn finish(mut self) -> Result<W> {
        if self.entries.len() != usize::from(self.expected_pages) {
            return Err(CoreError::Corrupt(format!(
                "{} de {} páginas gravadas",
                self.entries.len(),
                self.expected_pages
            )));
        }
        let mut index = Vec::with_capacity(self.entries.len() * INDEX_ENTRY_LEN as usize);
        for e in &self.entries {
            index.extend_from_slice(&e.offset.to_le_bytes());
            index.extend_from_slice(&e.size.to_le_bytes());
            index.extend_from_slice(&e.width.to_le_bytes());
            index.extend_from_slice(&e.height.to_le_bytes());
        }
        self.out.seek(SeekFrom::Start(self.index_offset))?;
        self.out.write_all(&index)?;
        self.out.seek(SeekFrom::End(0))?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// Cabeçalho do contêiner já validado.
#[derive(Debug, Clone)]
pub struct XtcHeader {
    pub kind: ContainerKind,
    pub version: u16,
    pub page_count: u16,
    pub direction: u8,
    pub metadata: Metadata,
    pub cover_page: Option<u16>,
    pub chapters: Vec<Chapter>,
}

fn read_exact_at<R: Read + Seek>(r: &mut R, offset: u64, len: usize) -> Result<Vec<u8>> {
    r.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).map_err(|e| match e.kind() {
        std::io::ErrorKind::UnexpectedEof => CoreError::corrupt("arquivo XTC truncado"),
        _ => CoreError::Io(e),
    })?;
    Ok(buf)
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn u64_at(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}

fn within(offset: u64, len: u64, file_len: u64) -> bool {
    offset.checked_add(len).is_some_and(|end| end <= file_len)
}

/// Leitor de XTC/XTCH que carrega uma página por vez.
pub struct XtcReader<R: Read + Seek + Send> {
    input: R,
    header: XtcHeader,
    entries: Vec<IndexEntry>,
    limits: Limits,
}

impl XtcReader<BufReader<File>> {
    pub fn open(path: &Path, limits: &Limits) -> Result<Self> {
        let file = File::open(path)?;
        Self::new(BufReader::new(file), limits)
    }
}

impl<R: Read + Seek + Send> XtcReader<R> {
    pub fn new(mut input: R, limits: &Limits) -> Result<Self> {
        let file_len = input.seek(SeekFrom::End(0))?;
        if file_len < HEADER_LEN {
            return Err(CoreError::corrupt("arquivo menor que o cabeçalho XTC"));
        }
        let h = read_exact_at(&mut input, 0, HEADER_LEN as usize)?;
        let kind = match [h[0], h[1], h[2], h[3]] {
            XTC_MAGIC => ContainerKind::Xtc,
            XTCH_MAGIC => ContainerKind::Xtch,
            _ => return Err(CoreError::corrupt("assinatura XTC/XTCH inválida")),
        };
        let version = u16_at(&h, 0x04);
        if version >> 8 != 1 {
            return Err(CoreError::corrupt(format!(
                "versão {version:#06x} não suportada"
            )));
        }
        let page_count = u16_at(&h, 0x06);
        if page_count == 0 {
            return Err(CoreError::corrupt("documento sem páginas"));
        }
        limits.check_pages(usize::from(page_count))?;
        let direction = h[0x08];
        let has_metadata = h[0x09] != 0;
        let has_chapters = h[0x0B] != 0;
        let metadata_offset = u64_at(&h, 0x10);
        let index_offset = u64_at(&h, 0x18);
        let chapter_offset = u64_at(&h, 0x30);

        let index_len = INDEX_ENTRY_LEN * u64::from(page_count);
        if !within(index_offset, index_len, file_len) {
            return Err(CoreError::corrupt("índice de páginas fora do arquivo"));
        }
        let raw_index = read_exact_at(&mut input, index_offset, index_len as usize)?;
        let mut entries = Vec::with_capacity(usize::from(page_count));
        for (i, e) in raw_index
            .as_chunks::<{ INDEX_ENTRY_LEN as usize }>()
            .0
            .iter()
            .enumerate()
        {
            let entry = IndexEntry {
                offset: u64_at(e, 0),
                size: u32_at(e, 8),
                width: u16_at(e, 12),
                height: u16_at(e, 14),
            };
            if (entry.size as usize) < PAGE_HEADER_LEN
                || !within(entry.offset, u64::from(entry.size), file_len)
            {
                return Err(CoreError::corrupt(format!(
                    "página {} fora do arquivo",
                    i + 1
                )));
            }
            limits.check_dimensions(u32::from(entry.width), u32::from(entry.height))?;
            entries.push(entry);
        }

        let mut metadata = Metadata::default();
        let mut cover_page = None;
        let mut chapter_count = 0u16;
        if has_metadata {
            if !within(metadata_offset, METADATA_LEN, file_len) {
                return Err(CoreError::corrupt("metadados fora do arquivo"));
            }
            let m = read_exact_at(&mut input, metadata_offset, METADATA_LEN as usize)?;
            metadata.title = get_str(&m[0x00..0x80]);
            metadata.authors = get_str(&m[0x80..0xC0]).into_iter().collect();
            metadata.publisher = get_str(&m[0xC0..0xE0]);
            metadata.language = get_str(&m[0xE0..0xF0]);
            let cover = u16_at(&m, 0xF4);
            cover_page = (cover != NO_COVER && cover < page_count).then_some(cover);
            chapter_count = u16_at(&m, 0xF6);
        }

        let mut chapters = Vec::new();
        if has_chapters && chapter_count > 0 && chapter_offset != 0 {
            let len = CHAPTER_LEN * u64::from(chapter_count);
            if !within(chapter_offset, len, file_len) {
                return Err(CoreError::corrupt("tabela de capítulos fora do arquivo"));
            }
            let raw = read_exact_at(&mut input, chapter_offset, len as usize)?;
            for c in raw.as_chunks::<{ CHAPTER_LEN as usize }>().0 {
                let start = usize::from(u16_at(c, 80));
                if start < usize::from(page_count) {
                    chapters.push(Chapter {
                        title: get_str(&c[..80]).unwrap_or_else(|| format!("Página {}", start + 1)),
                        start_page: start,
                    });
                }
            }
        }

        Ok(Self {
            input,
            header: XtcHeader {
                kind,
                version,
                page_count,
                direction,
                metadata,
                cover_page,
                chapters,
            },
            entries,
            limits: *limits,
        })
    }

    pub fn header(&self) -> &XtcHeader {
        &self.header
    }

    pub fn read_page(&mut self, index: usize) -> Result<GrayImage> {
        let e = *self
            .entries
            .get(index)
            .ok_or_else(|| CoreError::corrupt(format!("página {} inexistente", index + 1)))?;
        let bytes = read_exact_at(&mut self.input, e.offset, e.size as usize)?;
        let img = page::decode(&bytes, &self.limits)?;
        if (img.width(), img.height()) != (u32::from(e.width), u32::from(e.height)) {
            return Err(CoreError::corrupt(format!(
                "dimensões da página {} divergem do índice",
                index + 1
            )));
        }
        Ok(img)
    }
}

impl<R: Read + Seek + Send> PagedSource for XtcReader<R> {
    fn page_count(&self) -> usize {
        usize::from(self.header.page_count)
    }

    fn metadata(&self) -> Metadata {
        self.header.metadata.clone()
    }

    fn chapters(&self) -> Vec<Chapter> {
        self.header.chapters.clone()
    }

    fn render_page(&mut self, index: usize, _hint: RenderHint) -> Result<PageImage> {
        self.read_page(index)
    }

    fn is_reduced_palette(&self) -> Option<u8> {
        Some(match self.header.kind {
            ContainerKind::Xtc => 2,
            ContainerKind::Xtch => 4,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;
    use std::io::Cursor;

    fn page(v: u8) -> GrayImage {
        GrayImage::from_pixel(480, 800, Luma([v]))
    }

    fn sample_info() -> XtcInfo {
        XtcInfo {
            metadata: Metadata {
                title: Some("Dom Casmurro — edição de teste".into()),
                authors: vec!["Autor".into()],
                language: Some("pt-BR".into()),
                ..Default::default()
            },
            chapters: vec![
                Chapter {
                    title: "Um".into(),
                    start_page: 0,
                },
                Chapter {
                    title: "Dois".into(),
                    start_page: 2,
                },
            ],
            cover_page: Some(0),
            created: Some(1_700_000_000),
            ..Default::default()
        }
    }

    fn build(kind: ContainerKind, pages: &[GrayImage]) -> Vec<u8> {
        let mut w =
            XtcWriter::begin(Cursor::new(Vec::new()), kind, pages.len(), &sample_info()).unwrap();
        for p in pages {
            w.write_page(p).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn layout_matches_spec() {
        let bytes = build(ContainerKind::Xtc, &[page(0), page(255), page(0)]);
        assert_eq!(&bytes[..4], b"XTC\0");
        assert_eq!(u16_at(&bytes, 4), 0x0100);
        assert_eq!(u16_at(&bytes, 6), 3);
        assert_eq!(bytes[0x09], 1);
        assert_eq!(bytes[0x0B], 1);
        assert_eq!(u64_at(&bytes, 0x10), 56);
        assert_eq!(u64_at(&bytes, 0x30), 56 + 256);
        let index = u64_at(&bytes, 0x18);
        assert_eq!(index, 56 + 256 + 2 * 96);
        let data = u64_at(&bytes, 0x20);
        assert_eq!(data, index + 3 * 16);
        // Primeira entrada do índice aponta para a área de dados e inclui o cabeçalho de 22 bytes.
        assert_eq!(u64_at(&bytes, index as usize), data);
        assert_eq!(u32_at(&bytes, index as usize + 8), 22 + 60 * 800);
        assert_eq!(&bytes[data as usize..data as usize + 4], b"XTG\0");
        // Capítulo 1 termina na página anterior ao capítulo 2.
        let c0 = (56 + 256) as usize;
        assert_eq!((u16_at(&bytes, c0 + 80), u16_at(&bytes, c0 + 82)), (0, 1));
        let c1 = c0 + 96;
        assert_eq!((u16_at(&bytes, c1 + 80), u16_at(&bytes, c1 + 82)), (2, 2));
    }

    #[test]
    fn round_trip_xtch() {
        let pages = [page(0), page(85), page(170), page(255)];
        let bytes = build(ContainerKind::Xtch, &pages);
        assert_eq!(&bytes[..4], b"XTCH");
        let mut r = XtcReader::new(Cursor::new(bytes), &Limits::default()).unwrap();
        assert_eq!(r.page_count(), 4);
        assert_eq!(
            r.header().metadata.title.as_deref(),
            Some("Dom Casmurro — edição de teste")
        );
        assert_eq!(r.header().cover_page, Some(0));
        assert_eq!(r.chapters().len(), 2);
        for (i, p) in pages.iter().enumerate() {
            assert_eq!(&r.read_page(i).unwrap(), p);
        }
        assert!(r.read_page(4).is_err());
    }

    #[test]
    fn utf8_fields_truncate_on_char_boundary() {
        let mut buf = [0u8; 16];
        put_str(&mut buf, "ááááááááááá"); // 2 bytes cada
        assert_eq!(buf[15], 0);
        assert!(std::str::from_utf8(&buf[..buf.iter().position(|&b| b == 0).unwrap()]).is_ok());
    }

    #[test]
    fn rejects_corrupt_containers() {
        let good = build(ContainerKind::Xtc, &[page(0)]);
        let limits = Limits::default();
        assert!(XtcReader::new(Cursor::new(good[..40].to_vec()), &limits).is_err());
        let mut bad_magic = good.clone();
        bad_magic[0] = b'Y';
        assert!(XtcReader::new(Cursor::new(bad_magic), &limits).is_err());
        let mut zero_pages = good.clone();
        zero_pages[6] = 0;
        assert!(XtcReader::new(Cursor::new(zero_pages), &limits).is_err());
        let mut bad_index = good.clone();
        let idx = u64_at(&good, 0x18) as usize;
        bad_index[idx..idx + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(XtcReader::new(Cursor::new(bad_index), &limits).is_err());
        let truncated = good[..good.len() - 10].to_vec();
        assert!(XtcReader::new(Cursor::new(truncated), &limits).is_err());
    }

    #[test]
    fn writer_enforces_page_count() {
        let mut w = XtcWriter::begin(
            Cursor::new(Vec::new()),
            ContainerKind::Xtc,
            1,
            &XtcInfo::default(),
        )
        .unwrap();
        w.write_page(&page(0)).unwrap();
        assert!(w.write_page(&page(0)).is_err());
        let w = XtcWriter::begin(
            Cursor::new(Vec::new()),
            ContainerKind::Xtc,
            2,
            &XtcInfo::default(),
        )
        .unwrap();
        assert!(w.finish().is_err());
        assert!(
            XtcWriter::begin(
                Cursor::new(Vec::new()),
                ContainerKind::Xtc,
                0,
                &XtcInfo::default()
            )
            .is_err()
        );
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(256))]
        #[test]
        fn reader_never_panics(data in proptest::collection::vec(proptest::num::u8::ANY, 0..600)) {
            let _ = XtcReader::new(Cursor::new(data), &Limits::default());
        }
    }
}
