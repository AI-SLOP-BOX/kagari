use super::*;

fn safe_queue_component_name(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = sanitized.trim_matches('_');
    if trimmed.is_empty() {
        "composition".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn cmd_queue(args: QueueArgs) -> Result<(), Box<dyn std::error::Error>> {
    let project = load_project(&args.project_path)?;
    let log_json = args.log_format.eq_ignore_ascii_case("json");

    if args.threads > 0 {
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(args.threads)
            .build_global();
    }

    if !log_json {
        eprintln!(
            "Starting Batch Render Queue for project: {} ({} compositions)",
            args.project_path,
            project.compositions.len()
        );
    } else {
        println!(
            "{}",
            serde_json::json!({"event":"queue_start", "project":args.project_path, "total_compositions":project.compositions.len()})
        );
    }
    // The queue must survive per-composition failures (like AE's render
    // queue): keep going, report each failure, and summarize at the end.
    std::fs::create_dir_all(&args.output)?;
    let total = project.compositions.len();
    let mut failures: Vec<(usize, String, String)> = Vec::new();

    for (idx, comp) in project.compositions.iter().enumerate() {
        let output_stem = format!("{:04}_{}", idx + 1, safe_queue_component_name(&comp.name));
        let comp_out = match args.format {
            OutputFormat::Mp4 => format!("{}/{output_stem}.mp4", args.output),
            OutputFormat::Gif => format!("{}/{output_stem}.gif", args.output),
            OutputFormat::Png | OutputFormat::Exr => format!("{}/{output_stem}", args.output),
        };

        if !log_json {
            eprintln!(
                "\n[{}/{}] Rendering: {}",
                idx + 1,
                project.compositions.len(),
                comp.name
            );
        } else {
            println!(
                "{}",
                serde_json::json!({"event":"queue_comp_start", "index":idx + 1, "name":comp.name, "output":comp_out})
            );
        }

        match cmd_render(RenderArgs {
            project_path: args.project_path.clone(),
            comp_ref: Some(idx.to_string()),
            output: comp_out.clone(),
            format: args.format,
            frames: None,
            from: 0,
            to: None,
            width: None,
            height: None,
            exposure: 0.0,
            lut: 0,
            lut_file: None,
            ocio_config: None,
            ocio_display: None,
            ocio_view: None,
            normalize_lufs: None,
            true_peak_dbtp: -1.0,
            duck_sidechain: None,
            duck_threshold_db: -24.0,
            duck_reduction_db: 10.0,
            color_space: None,
            step: 1,
            threads: args.threads,
            skip_existing: false,
            mfr: true,
            gpu: false,
            log_format: args.log_format.clone(),
            bindings: Vec::new(),
            overrides: Vec::new(),
            expressions: Vec::new(),
        }) {
            Ok(()) => {}
            Err(error) => {
                if !log_json {
                    eprintln!("❌ Failed: {} ({error})", comp.name);
                } else {
                    println!(
                        "{}",
                        serde_json::json!({"event":"queue_comp_failed", "index":idx + 1, "name":comp.name, "output":comp_out, "error":error.to_string()})
                    );
                }
                failures.push((idx + 1, comp.name.clone(), error.to_string()));
            }
        }
    }

    if failures.is_empty() {
        if !log_json {
            eprintln!("\nAll {total} queue compositions completed successfully!");
        } else {
            println!("{{\"event\":\"queue_completed\"}}");
        }
        Ok(())
    } else {
        let summary = failures
            .iter()
            .map(|(index, name, _)| format!("{index}:{name}"))
            .collect::<Vec<_>>()
            .join(", ");
        if !log_json {
            eprintln!(
                "\n{}/{} queue compositions failed: {summary}",
                failures.len(),
                total
            );
        } else {
            println!(
                "{}",
                serde_json::json!({"event":"queue_failed", "failed":failures.len(), "total":total, "compositions":summary})
            );
        }
        Err(format!(
            "{} of {total} queue compositions failed: {summary}",
            failures.len()
        )
        .into())
    }
}
