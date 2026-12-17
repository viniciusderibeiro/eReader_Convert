//! Páginas XTG (1 bit) e XTH (4 tons), conforme `docs/formatos/XTC-XTG-XTH-XTCH.md`.

use image::{GrayImage, Luma};

use crate::error::{CoreError, Result};
use crate::limits::Limits;

pub const PAGE_HEADER_LEN: usize = 22;
pub const XTG_MAGIC: [u8; 4] = *b"XTG\0";
pub const XTH_MAGIC: [u8; 4] = *b"XTH\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageKind {
    /// 1 bit por pixel, linhas de cima para baixo.
    Xtg,
    /// 2 bits por pixel em dois planos, colunas da direita para a esquerda.
    Xth,
}

impl PageKind {
    pub fn magic(self) -> [u8; 4] {
        match self {
            Self::Xtg => XTG_MAGIC,
            Self::Xth => XTH_MAGIC,
        }
    }

    /// Tamanho da área de dados para uma página `w`×`h`.
    pub fn data_size(self, w: u32, h: u32) -> u64 {
        let (w, h) = (u64::from(w), u64::from(h));
        match self {
            Self::Xtg => w.div_ceil(8) * h,
            // Ver decisão D-F2: plano por colunas = w * ceil(h/8).
            Self::Xth => 2 * w * h.div_ceil(8),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageHeader {
    pub kind: PageKind,
    pub width: u16,
    pub height: u16,
    pub data_size: u32,
}

/// Interpreta e valida o cabeçalho de 22 bytes.
pub fn parse_header(bytes: &[u8]) -> Result<PageHeader> {
    let h = bytes
        .get(..PAGE_HEADER_LEN)
        .ok_or_else(|| CoreError::corrupt("cabeçalho de página truncado"))?;
    let kind = match [h[0], h[1], h[2], h[3]] {
        XTG_MAGIC => PageKind::Xtg,
        XTH_MAGIC => PageKind::Xth,
        _ => return Err(CoreError::corrupt("assinatura de página XTG/XTH inválida")),
    };
    let width = u16::from_le_bytes([h[4], h[5]]);
    let height = u16::from_le_bytes([h[6], h[7]]);
    let color_mode = h[8];
    let compression = h[9];
    let data_size = u32::from_le_bytes([h[10], h[11], h[12], h[13]]);
    if width == 0 || height == 0 {
        return Err(CoreError::corrupt("página com dimensão zero"));
    }
    if color_mode != 0 {
        return Err(CoreError::corrupt(format!(
            "modo de cor {color_mode} desconhecido"
        )));
    }
    if compression != 0 {
        return Err(CoreError::corrupt(
            "página comprimida não é suportada pela especificação",
        ));
    }
    let expected = kind.data_size(u32::from(width), u32::from(height));
    if u64::from(data_size) != expected {
        return Err(CoreError::corrupt(format!(
            "tamanho de dados {data_size} difere do esperado {expected}"
        )));
    }
    Ok(PageHeader {
        kind,
        width,
        height,
        data_size,
    })
}

fn write_header(out: &mut Vec<u8>, kind: PageKind, w: u16, h: u16) {
    let data_size = kind.data_size(u32::from(w), u32::from(h)) as u32;
    out.extend_from_slice(&kind.magic());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.push(0); // colorMode
    out.push(0); // compression
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes()); // md5 opcional (D-F3)
}

fn check_size(img: &GrayImage) -> Result<(u16, u16)> {
    let w = u16::try_from(img.width()).map_err(|_| CoreError::limit("largura acima de 65535"))?;
    let h = u16::try_from(img.height()).map_err(|_| CoreError::limit("altura acima de 65535"))?;
    if w == 0 || h == 0 {
        return Err(CoreError::corrupt("página com dimensão zero"));
    }
    Ok((w, h))
}

/// Codifica em XTG. Pixels com luminância ≥ 128 viram branco (bit 1, decisão D-F1).
pub fn encode_xtg(img: &GrayImage) -> Result<Vec<u8>> {
    let (w, h) = check_size(img)?;
    let row_bytes = usize::from(w).div_ceil(8);
    let mut out = Vec::with_capacity(PAGE_HEADER_LEN + row_bytes * usize::from(h));
    write_header(&mut out, PageKind::Xtg, w, h);
    for y in 0..u32::from(h) {
        let mut row = vec![0u8; row_bytes];
        for x in 0..u32::from(w) {
            if img.get_pixel(x, y).0[0] >= 128 {
                row[(x / 8) as usize] |= 0x80 >> (x % 8);
            }
        }
        out.extend_from_slice(&row);
    }
    Ok(out)
}

/// Índice do tom (0 = preto … 3 = branco) a partir da luminância.
fn tone_index(luma: u8) -> usize {
    ((u16::from(luma) + 42) / 85).min(3) as usize
}

/// Valor de 2 bits gravado no arquivo para cada tom (preto, cinza escuro, cinza claro, branco).
const XTH_VALUE_FOR_TONE: [u8; 4] = [3, 1, 2, 0];
/// Luminância exibida para cada valor de 2 bits do arquivo.
const XTH_LUMA_FOR_VALUE: [u8; 4] = [255, 85, 170, 0];

/// Codifica em XTH (dois planos, ordem por colunas da direita para a esquerda).
pub fn encode_xth(img: &GrayImage) -> Result<Vec<u8>> {
    let (w, h) = check_size(img)?;
    let col_bytes = usize::from(h).div_ceil(8);
    let plane_len = usize::from(w) * col_bytes;
    let mut plane1 = vec![0u8; plane_len];
    let mut plane2 = vec![0u8; plane_len];
    for (col, x) in (0..u32::from(w)).rev().enumerate() {
        for y in 0..u32::from(h) {
            let value = XTH_VALUE_FOR_TONE[tone_index(img.get_pixel(x, y).0[0])];
            let byte = col * col_bytes + (y / 8) as usize;
            let mask = 0x80u8 >> (y % 8);
            if value & 0b10 != 0 {
                plane1[byte] |= mask;
            }
            if value & 0b01 != 0 {
                plane2[byte] |= mask;
            }
        }
    }
    let mut out = Vec::with_capacity(PAGE_HEADER_LEN + 2 * plane_len);
    write_header(&mut out, PageKind::Xth, w, h);
    out.extend_from_slice(&plane1);
    out.extend_from_slice(&plane2);
    Ok(out)
}

pub fn encode(kind: PageKind, img: &GrayImage) -> Result<Vec<u8>> {
    match kind {
        PageKind::Xtg => encode_xtg(img),
        PageKind::Xth => encode_xth(img),
    }
}

/// Decodifica uma página XTG ou XTH completa (cabeçalho + dados) em tons de cinza 8 bits.
pub fn decode(bytes: &[u8], limits: &Limits) -> Result<GrayImage> {
    let header = parse_header(bytes)?;
    let (w, h) = (u32::from(header.width), u32::from(header.height));
    limits.check_dimensions(w, h)?;
    let end = PAGE_HEADER_LEN + header.data_size as usize;
    let data = bytes
        .get(PAGE_HEADER_LEN..end)
        .ok_or_else(|| CoreError::corrupt("dados da página truncados"))?;
    let mut img = GrayImage::new(w, h);
    match header.kind {
        PageKind::Xtg => {
            let row_bytes = (w as usize).div_ceil(8);
            for y in 0..h {
                let row = &data[y as usize * row_bytes..][..row_bytes];
                for x in 0..w {
                    let bit = row[(x / 8) as usize] & (0x80 >> (x % 8));
                    img.put_pixel(x, y, Luma([if bit != 0 { 255 } else { 0 }]));
                }
            }
        }
        PageKind::Xth => {
            let col_bytes = (h as usize).div_ceil(8);
            let plane_len = w as usize * col_bytes;
            let (p1, p2) = data.split_at(plane_len);
            for (col, x) in (0..w).rev().enumerate() {
                for y in 0..h {
                    let byte = col * col_bytes + (y / 8) as usize;
                    let mask = 0x80u8 >> (y % 8);
                    let hi = u8::from(p1[byte] & mask != 0);
                    let lo = u8::from(p2[byte] & mask != 0);
                    img.put_pixel(x, y, Luma([XTH_LUMA_FOR_VALUE[usize::from(hi << 1 | lo)]]));
                }
            }
        }
    }
    Ok(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xtg_header_and_bits() {
        // 10×2: primeira linha preta com o pixel 9 branco; segunda toda branca.
        let mut img = GrayImage::from_pixel(10, 2, Luma([0]));
        img.put_pixel(9, 0, Luma([255]));
        for x in 0..10 {
            img.put_pixel(x, 1, Luma([255]));
        }
        let bytes = encode_xtg(&img).unwrap();
        assert_eq!(&bytes[..4], b"XTG\0");
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 10);
        assert_eq!(
            u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]),
            4
        );
        assert_eq!(&bytes[22..], &[0x00, 0b0100_0000, 0xFF, 0b1100_0000]);
        assert_eq!(decode(&bytes, &Limits::default()).unwrap(), img);
    }

    #[test]
    fn xth_layout_480x800_matches_spec_sizes() {
        let img = GrayImage::from_pixel(480, 800, Luma([255]));
        let bytes = encode_xth(&img).unwrap();
        assert_eq!(&bytes[..4], b"XTH\0");
        assert_eq!(bytes.len(), 22 + 96_000);
        assert!(
            bytes[22..].iter().all(|&b| b == 0),
            "branco = valor 0 nos dois planos"
        );
    }

    #[test]
    fn xth_column_order_and_value_mapping() {
        // 2×8: coluna direita (x=1) vem primeiro. Pixel (1,0) preto, (0,0) cinza claro.
        let mut img = GrayImage::from_pixel(2, 8, Luma([255]));
        img.put_pixel(1, 0, Luma([0])); // valor 3 → bit alto 1, bit baixo 1
        img.put_pixel(0, 0, Luma([170])); // valor 2 → bit alto 1, bit baixo 0
        img.put_pixel(0, 7, Luma([85])); // valor 1 → bit alto 0, bit baixo 1
        let b = encode_xth(&img).unwrap();
        let (p1, p2) = (&b[22..24], &b[24..26]);
        assert_eq!(p1, &[0x80, 0x80]);
        assert_eq!(p2, &[0x80, 0x01]);
        assert_eq!(decode(&b, &Limits::default()).unwrap(), img);
    }

    #[test]
    fn xth_round_trip_odd_height() {
        let img = GrayImage::from_fn(13, 11, |x, y| {
            Luma([[0, 85, 170, 255][((x + y) % 4) as usize]])
        });
        let b = encode_xth(&img).unwrap();
        assert_eq!(b.len(), 22 + 2 * 13 * 2);
        assert_eq!(decode(&b, &Limits::default()).unwrap(), img);
    }

    #[test]
    fn rejects_bad_headers() {
        let img = GrayImage::from_pixel(8, 8, Luma([0]));
        let mut b = encode_xtg(&img).unwrap();
        assert!(decode(&b[..20], &Limits::default()).is_err());
        b[9] = 1; // compressão
        assert!(decode(&b, &Limits::default()).is_err());
        let mut b = encode_xtg(&img).unwrap();
        b[10] = 99; // dataSize
        assert!(decode(&b, &Limits::default()).is_err());
        let b = encode_xtg(&img).unwrap();
        assert!(decode(&b[..b.len() - 1], &Limits::default()).is_err());
    }

    proptest::proptest! {
        #[test]
        fn decode_never_panics(data in proptest::collection::vec(proptest::num::u8::ANY, 0..200)) {
            let _ = decode(&data, &Limits::default());
        }
    }
}
