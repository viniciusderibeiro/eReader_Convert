//! CLI de desenvolvimento: executa conversões com o mesmo código do aplicativo.
//!
//! Exemplos:
//!   xconv livro.pdf --to xtch
//!   xconv p1.bmp p2.bmp --to xtc --out saida --name album
//!   xconv livro.epub --to xtc --font-size 10 --margin 4
//!   xconv livro.pdf --inspect
//!   xconv livro.pdf --preview 0 --preview-out previa.png

use std::path::PathBuf;
use std::process::ExitCode;

use ereader_core::imaging::{Depth, DitherAlgorithm, Orientation, Split};
use ereader_core::output::ConflictPolicy;
use ereader_core::pipeline::{self, ConvertRequest, ScreenPlan};
use ereader_core::profile::default_profiles;
use ereader_core::progress::{CancelToken, Progress};
use ereader_core::{ConvertOptions, Format, Limits};

const HELP: &str = "uso: xconv <entradas...> [--to pdf|xtc|xtch|epub|txt|bmp] [--out PASTA] \
[--name NOME] [--profile ID] [--orientation portrait|landscape|auto] [--no-crop] [--split 1|2|3] [--no-enhance] \
[--sharpen F] [--contrast N] [--dither atkinson|floyd] [--no-dither] [--dither-strength F] [--depth mono|gray4|gray8] [--font-size PT] [--margin MM] \
[--font serif|sans|mono] [--align original|justify|left] [--page-image] [--conflict rename|overwrite|skip] [--password SENHA] [--no-ocr] \
[--inspect] [--preview PAGINA --preview-out ARQ.png]";

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro: {e}");
            ExitCode::FAILURE
        }
    }
}

fn parse<T: std::str::FromStr>(v: Option<String>, name: &str) -> Result<T, String> {
    v.ok_or_else(|| format!("{name} requer um valor"))?
        .parse()
        .map_err(|_| format!("valor inválido para {name}"))
}

fn run(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut inputs = Vec::new();
    let mut opts = ConvertOptions::default();
    let mut out_dir = None;
    let mut name = None;
    let mut profile_id = "xteink-x4-classic".to_string();
    let mut conflict = ConflictPolicy::Rename;
    let mut password = None;
    let mut inspect = false;
    let mut preview: Option<usize> = None;
    let mut preview_out = PathBuf::from("previa.png");

    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--to" => {
                let v: String = parse(args.next(), "--to")?;
                opts.target = Format::from_extension(&v).ok_or("formato desconhecido")?;
            }
            "--out" => out_dir = Some(PathBuf::from(parse::<String>(args.next(), "--out")?)),
            "--name" => name = Some(parse::<String>(args.next(), "--name")?),
            "--profile" => profile_id = parse(args.next(), "--profile")?,
            "--orientation" => {
                opts.image.orientation =
                    match parse::<String>(args.next(), "--orientation")?.as_str() {
                        "landscape" => Orientation::Landscape,
                        "auto" => Orientation::Auto,
                        _ => Orientation::Portrait,
                    }
            }
            "--no-crop" => opts.image.crop_margins = false,
            "--split" => {
                opts.image.split = match parse::<u32>(args.next(), "--split")? {
                    2 => Split::Two,
                    3 => Split::Three,
                    _ => Split::None,
                }
            }
            "--no-enhance" => opts.image.enhance = false,
            "--sharpen" => opts.image.sharpen = parse(args.next(), "--sharpen")?,
            "--dither" => {
                opts.image.dither_algorithm =
                    match parse::<String>(args.next(), "--dither")?.as_str() {
                        "floyd" => DitherAlgorithm::FloydSteinberg,
                        _ => DitherAlgorithm::Atkinson,
                    }
            }
            "--contrast" => opts.image.contrast = parse(args.next(), "--contrast")?,
            "--no-dither" => opts.image.dither = false,
            "--dither-strength" => {
                opts.image.dither_strength = parse(args.next(), "--dither-strength")?
            }
            "--depth" => {
                opts.depth = match parse::<String>(args.next(), "--depth")?.as_str() {
                    "mono" => Depth::Mono,
                    "gray8" => Depth::Gray8,
                    _ => Depth::Gray4,
                }
            }
            "--font-size" => opts.text.font_size = parse(args.next(), "--font-size")?,
            "--margin" => opts.text.margin_mm = parse(args.next(), "--margin")?,
            "--font" => {
                use ereader_core::options::FontFamily;
                opts.text.font = match parse::<String>(args.next(), "--font")?.as_str() {
                    "sans" => FontFamily::SansSerif,
                    "mono" => FontFamily::Monospace,
                    _ => FontFamily::Serif,
                }
            }
            "--align" => {
                use ereader_core::options::TextAlign;
                opts.text.align = match parse::<String>(args.next(), "--align")?.as_str() {
                    "justify" => TextAlign::Justify,
                    "left" => TextAlign::Left,
                    _ => TextAlign::Original,
                }
            }
            "--page-image" => opts.pdf_layout = ereader_core::options::PdfLayout::Page,
            "--conflict" => {
                conflict = match parse::<String>(args.next(), "--conflict")?.as_str() {
                    "overwrite" => ConflictPolicy::Overwrite,
                    "skip" => ConflictPolicy::Skip,
                    _ => ConflictPolicy::Rename,
                }
            }
            "--password" => password = Some(parse::<String>(args.next(), "--password")?),
            "--no-ocr" => opts.ocr.enabled = false,
            "--inspect" => inspect = true,
            "--preview" => preview = Some(parse(args.next(), "--preview")?),
            "--preview-out" => {
                preview_out = PathBuf::from(parse::<String>(args.next(), "--preview-out")?)
            }
            s if s.starts_with("--") => return Err(format!("opção desconhecida: {s}\n{HELP}")),
            _ => inputs.push(PathBuf::from(a)),
        }
    }
    if inputs.is_empty() {
        return Err(HELP.into());
    }
    let limits = Limits::default();
    let profiles = default_profiles();
    let profile = profiles
        .find(&profile_id)
        .ok_or("perfil desconhecido")?
        .clone();

    if inspect {
        for p in &inputs {
            let info =
                pipeline::inspect(p, password.as_deref(), &limits).map_err(|e| e.to_string())?;
            println!(
                "{}",
                serde_json::to_string_pretty(&info).map_err(|e| e.to_string())?
            );
        }
        return Ok(());
    }

    if let Some(page) = preview {
        let cancel = CancelToken::new();
        let mut src = pipeline::open_document(&inputs, password.as_deref(), &limits)
            .and_then(|doc| pipeline::prepare_content(doc.content, &opts, &cancel))
            .and_then(|content| pipeline::into_pages(content, &profile, &opts, &cancel))
            .map_err(|e| e.to_string())?;
        let (_, img) = ScreenPlan::new(src.as_mut(), &profile, &opts)
            .and_then(|plan| plan.preview(src.as_mut(), page))
            .map_err(|e| e.to_string())?;
        img.save(&preview_out).map_err(|e| e.to_string())?;
        println!("pré-visualização gravada em {}", preview_out.display());
        return Ok(());
    }

    let req = ConvertRequest {
        inputs,
        output_dir: out_dir,
        output_stem: name,
        profile,
        options: opts,
        conflict,
        limits,
        password,
    };
    let progress = |p: Progress| {
        eprint!("\r{:?} {}/{}        ", p.stage, p.done, p.total);
    };
    let report = pipeline::convert(&req, &progress, &CancelToken::new())
        .map_err(|e| format!("[{}] {e}", e.code()))?;
    eprintln!();
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    Ok(())
}

#[cfg(test)]
#[path = "main_test.rs"]
mod tests;
