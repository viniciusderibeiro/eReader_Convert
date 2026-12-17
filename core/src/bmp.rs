//! BMP: leitura de um ou vários arquivos (uma página por arquivo) e escrita de uma imagem por
//! página em tons de cinza de 8 bits com paleta (decisão D-F9).

use image::{GrayImage, ImageFormat, ImageReader};
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};

use crate::error::{CoreError, Result};
use crate::limits::Limits;
use crate::model::{Metadata, PageImage, PagedSource, RenderHint};

/// Ordena caminhos pela ordem natural do nome ("2.bmp" antes de "10.bmp").
pub fn natural_sort(paths: &mut [PathBuf]) {
    paths.sort_by(|a, b| {
        let na = a
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let nb = b
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        natord::compare(&na, &nb)
    });
}

fn open_reader(path: &Path) -> Result<ImageReader<BufReader<std::fs::File>>> {
    let file = std::fs::File::open(path)?;
    let mut reader = ImageReader::new(BufReader::new(file));
    reader.set_format(ImageFormat::Bmp);
    Ok(reader)
}

/// Lê apenas o cabeçalho e confere as dimensões contra os limites.
pub fn validate(path: &Path, limits: &Limits) -> Result<(u32, u32)> {
    let (w, h) = open_reader(path)?
        .into_dimensions()
        .map_err(|e| CoreError::corrupt(format!("BMP inválido: {e}")))?;
    limits.check_dimensions(w, h)?;
    Ok((w, h))
}

fn decode(path: &Path, limits: &Limits) -> Result<GrayImage> {
    validate(path, limits)?;
    let mut reader = open_reader(path)?;
    let mut img_limits = image::Limits::default();
    img_limits.max_image_width = Some(limits.max_render_dimension);
    img_limits.max_image_height = Some(limits.max_render_dimension);
    img_limits.max_alloc = Some(limits.max_image_pixels.saturating_mul(4));
    reader.limits(img_limits);
    let img = reader
        .decode()
        .map_err(|e| CoreError::corrupt(format!("BMP inválido: {e}")))?;
    Ok(img.to_luma8())
}

/// Sequência de BMPs tratada como documento paginado.
pub struct BmpSource {
    paths: Vec<PathBuf>,
    limits: Limits,
}

impl BmpSource {
    /// Mantém a ordem recebida (a interface pode ter reordenado). Valida todos os cabeçalhos.
    pub fn open(paths: Vec<PathBuf>, limits: &Limits) -> Result<Self> {
        if paths.is_empty() {
            return Err(CoreError::corrupt("nenhuma imagem"));
        }
        limits.check_pages(paths.len())?;
        for p in &paths {
            validate(p, limits)?;
        }
        Ok(Self {
            paths,
            limits: *limits,
        })
    }
}

impl PagedSource for BmpSource {
    fn page_count(&self) -> usize {
        self.paths.len()
    }

    fn metadata(&self) -> Metadata {
        let title = if self.paths.len() == 1 {
            self.paths[0]
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
        } else {
            self.paths[0]
                .parent()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
        };
        Metadata {
            title,
            ..Default::default()
        }
    }

    fn render_page(&mut self, index: usize, _hint: RenderHint) -> Result<PageImage> {
        let path = self
            .paths
            .get(index)
            .ok_or_else(|| CoreError::corrupt(format!("página {} inexistente", index + 1)))?;
        decode(path, &self.limits)
    }
}

/// Grava uma imagem como BMP de 8 bits com paleta de cinzas (linhas de baixo para cima).
pub fn write_gray_bmp<W: Write>(out: &mut W, img: &GrayImage) -> Result<()> {
    let (w, h) = img.dimensions();
    let row = (w as usize).div_ceil(4) * 4;
    let palette_len = 256 * 4;
    let data_offset = 14 + 40 + palette_len;
    let image_size = row * h as usize;
    let file_size = u32::try_from(data_offset + image_size)
        .map_err(|_| CoreError::limit("imagem grande demais para BMP"))?;
    let wi = i32::try_from(w).map_err(|_| CoreError::limit("largura inválida"))?;
    let hi = i32::try_from(h).map_err(|_| CoreError::limit("altura inválida"))?;

    let mut header = Vec::with_capacity(data_offset);
    header.extend_from_slice(b"BM");
    header.extend_from_slice(&file_size.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&(data_offset as u32).to_le_bytes());
    header.extend_from_slice(&40u32.to_le_bytes());
    header.extend_from_slice(&wi.to_le_bytes());
    header.extend_from_slice(&hi.to_le_bytes());
    header.extend_from_slice(&1u16.to_le_bytes()); // planos
    header.extend_from_slice(&8u16.to_le_bytes()); // bits por pixel
    header.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    header.extend_from_slice(&(image_size as u32).to_le_bytes());
    header.extend_from_slice(&2835i32.to_le_bytes()); // 72 dpi
    header.extend_from_slice(&2835i32.to_le_bytes());
    header.extend_from_slice(&256u32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    for i in 0..=255u8 {
        header.extend_from_slice(&[i, i, i, 0]);
    }
    out.write_all(&header)?;

    let mut line = vec![0u8; row];
    for y in (0..h).rev() {
        let start = (y * w) as usize;
        line[..w as usize].copy_from_slice(&img.as_raw()[start..start + w as usize]);
        out.write_all(&line)?;
    }
    Ok(())
}

/// Nomes dos arquivos de saída para `pages` páginas com o nome-base `stem`.
pub fn output_names(stem: &str, pages: usize) -> Vec<String> {
    if pages == 1 {
        return vec![format!("{stem}.bmp")];
    }
    let digits = pages.to_string().len().max(3);
    (1..=pages)
        .map(|i| format!("{stem}_{i:0digits$}.bmp"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    #[test]
    fn natural_order() {
        let mut v: Vec<PathBuf> = ["p10.bmp", "p2.bmp", "P1.bmp"]
            .iter()
            .map(PathBuf::from)
            .collect();
        natural_sort(&mut v);
        let names: Vec<_> = v.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["P1.bmp", "p2.bmp", "p10.bmp"]);
    }

    #[test]
    fn write_then_read_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let img = GrayImage::from_fn(7, 5, |x, y| Luma([((x * 30 + y * 7) % 256) as u8]));
        let p = dir.path().join("a.bmp");
        let mut f = std::fs::File::create(&p).unwrap();
        write_gray_bmp(&mut f, &img).unwrap();
        drop(f);
        assert_eq!(
            crate::format::sniff(&std::fs::read(&p).unwrap()),
            Some(crate::Format::Bmp)
        );
        let mut src = BmpSource::open(vec![p], &Limits::default()).unwrap();
        let hint = RenderHint {
            max_width: 10,
            max_height: 10,
        };
        assert_eq!(src.render_page(0, hint).unwrap(), img);
    }

    #[test]
    fn rejects_corrupt_and_oversized() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("bad.bmp");
        std::fs::write(&p, b"BM\x00\x00garbage-garbage-garbage-garbage").unwrap();
        assert!(BmpSource::open(vec![p], &Limits::default()).is_err());

        let big = dir.path().join("big.bmp");
        let mut f = std::fs::File::create(&big).unwrap();
        write_gray_bmp(&mut f, &GrayImage::new(300, 10)).unwrap();
        drop(f);
        let limits = Limits {
            max_render_dimension: 200,
            ..Limits::default()
        };
        assert_eq!(
            BmpSource::open(vec![big], &limits).err().unwrap().code(),
            "limit_exceeded"
        );
    }

    #[test]
    fn names_are_numbered() {
        assert_eq!(output_names("livro", 1), ["livro.bmp"]);
        assert_eq!(output_names("livro", 2), ["livro_001.bmp", "livro_002.bmp"]);
        assert_eq!(output_names("x", 1200)[0], "x_0001.bmp");
    }
}
