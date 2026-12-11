use kagari_vfx::core::local_ai_models::{
    diagnose_local_ai, discover_local_ai_models, primary_local_ai_model_dir,
    run_local_ai_image_model, setup_local_ai_environment_in, LocalAiFormat, LocalAiModel,
    LocalAiTask,
};
use std::path::PathBuf;

use super::args::AiCommands;

pub(super) fn cmd_ai(command: AiCommands) -> Result<(), Box<dyn std::error::Error>> {
    match command {
        AiCommands::Scan { json } => {
            let report = diagnose_local_ai();
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("{}", report.summary_line());
                for m in &report.discovered_models {
                    println!(
                        "  - {} [{} / {}] ({})",
                        m.name,
                        m.task.label(),
                        m.format.label(),
                        m.path.display()
                    );
                }
            }
        }
        AiCommands::Setup {
            install_runner,
            json,
        } => {
            let dir = primary_local_ai_model_dir();
            let res = setup_local_ai_environment_in(&dir, install_runner)
                .map_err(std::io::Error::other)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                println!("{}", res.message);
                println!("  Guide: {}", res.guide_path.display());
            }
        }
        AiCommands::Run {
            model,
            input,
            output,
        } => {
            let resolved_model = resolve_model(&model)?;
            let img = image::open(&input)?.to_rgba8();
            let (w, h) = img.dimensions();
            let out_bytes = run_local_ai_image_model(&resolved_model, w, h, img.as_raw())
                .map_err(std::io::Error::other)?;
            let out_img = image::RgbaImage::from_raw(w, h, out_bytes).ok_or_else(|| {
                std::io::Error::other("AI output buffer dimensions did not match input")
            })?;
            out_img.save(&output)?;
            println!(
                "Local AI [{}] processed {} ({}x{}) -> {}",
                resolved_model.name, input, w, h, output
            );
        }
    }
    Ok(())
}

fn resolve_model(query: &str) -> Result<LocalAiModel, Box<dyn std::error::Error>> {
    let candidate = PathBuf::from(query);
    if candidate.is_file() {
        let name = candidate
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("model")
            .to_owned();
        let ext = candidate.extension().and_then(|s| s.to_str()).unwrap_or("");
        let format = if ext.eq_ignore_ascii_case("onnx") {
            LocalAiFormat::Onnx
        } else if ext.eq_ignore_ascii_case("safetensors") {
            LocalAiFormat::SafeTensors
        } else if ext.eq_ignore_ascii_case("gguf") {
            LocalAiFormat::Gguf
        } else {
            LocalAiFormat::CoreMl
        };
        let size_bytes = std::fs::metadata(&candidate).map(|m| m.len()).unwrap_or(0);
        return Ok(LocalAiModel {
            task: LocalAiTask::infer_from_name(&name),
            name,
            format,
            path: candidate,
            size_bytes,
        });
    }
    let models = discover_local_ai_models();
    let needle = query.to_ascii_lowercase();
    models
        .into_iter()
        .find(|m| {
            m.name.eq_ignore_ascii_case(query) || m.name.to_ascii_lowercase().contains(&needle)
        })
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Local AI model '{query}' not found (run `kagari ai scan` first)"),
            )
            .into()
        })
}
