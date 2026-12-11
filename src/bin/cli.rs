use clap::Parser;
use kagari_vfx::core::software_renderer::render_frame_to_pixels;
use kagari_vfx::core::timeline::{Composition, Project};

#[path = "cli/ai.rs"]
mod ai;
#[path = "cli/args.rs"]
mod args;
#[path = "cli/mocap.rs"]
mod mocap;
#[path = "cli/project.rs"]
mod project;
#[path = "cli/qc.rs"]
mod qc;
use args::{Cli, Commands, EditCommands, OutputFormat, RenderCommands};
pub(crate) use project::{find_comp, load_project};
use qc::{cmd_qc, QcArgs};
#[path = "cli/bindings.rs"]
mod bindings;
#[path = "cli/dispatch.rs"]
mod dispatch;
#[path = "cli/edit.rs"]
mod edit;
#[path = "cli/frame.rs"]
mod frame;
#[path = "cli/info.rs"]
mod info;
#[path = "cli/render.rs"]
mod render;
#[path = "cli/validate.rs"]
mod validate;
use bindings::{
    cmd_add_sample_binding, cmd_bindings, parse_binding_value, parse_sample_point,
    parse_string_override,
};
use edit::{
    cmd_add_effect, cmd_add_layer, cmd_animate, cmd_init, cmd_mask, cmd_matte, cmd_parent,
    cmd_transition, cmd_trim,
};
use frame::{
    cmd_edl, cmd_fcpxml, cmd_frame, cmd_lottie, cmd_lottie_import, cmd_otio, cmd_usda_import,
};
use info::{cmd_effects, cmd_info, cmd_production_info};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let cli = Cli::parse();
    dispatch::dispatch(cli.command)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_comp() -> Composition {
        Composition::new(
            "qc-contract".to_string(),
            "QC Contract".to_string(),
            4,
            4,
            30,
            1,
        )
    }

    #[test]
    fn qc_report_flags_black_and_soft_frame() {
        let report = qc::build_qc_report(&test_comp(), 0, &[0; 4 * 4 * 4]).unwrap();
        assert!(report.shadow_clipping_percent > 99.0);
        assert!(report
            .warnings
            .iter()
            .any(|warning| warning.contains("Shadow")));
        assert!(report
            .warnings
            .iter()
            .any(|warning| warning.contains("soft-focus")));
    }

    #[test]
    fn qc_json_schema_is_versioned() {
        let report = qc::build_qc_report(&test_comp(), 0, &[255; 4 * 4 * 4]).unwrap();
        let batch = qc::QcBatchReport {
            schema_version: 1,
            composition: "QC Contract".to_string(),
            from_frame: 0,
            to_frame: 0,
            analyzed_frames: 1,
            warning_frames: 1,
            audio_lufs: Some(-14.0),
            audio_true_peak_dbtp: Some(-1.2),
            audio_warnings: Vec::new(),
            missing_assets: Vec::new(),
            frames: vec![report],
        };
        let json = serde_json::to_value(batch).unwrap();
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["frames"].as_array().map(Vec::len), Some(1));
        assert!(json["frames"][0]["warnings"].as_array().is_some());
        assert_eq!(json["audio_lufs"], -14.0);
    }

    #[test]
    fn qc_collects_missing_media_and_lut_assets() {
        use kagari_vfx::core::property::Animatable;
        use kagari_vfx::core::timeline::{Effect, EffectType, Layer, LayerType};

        let mut comp = test_comp();
        let mut layer = Layer::new(
            "img".to_string(),
            "Missing Image".to_string(),
            LayerType::Image {
                path: "/nonexistent/kagari_missing_asset_test.png".to_string(),
            },
            10,
        );
        layer.effects.push(Effect {
            id: "lut".to_string(),
            name: "LUT".to_string(),
            effect_type: EffectType::ColorGradeLUT {
                lut_path: "/nonexistent/kagari_missing_lut_test.clf".to_string(),
                intensity: Animatable::new_constant(1.0),
            },
            enabled: true,
        });
        comp.layers.push(layer);

        let bad_lut =
            std::env::temp_dir().join(format!("kagari_bad_lut_{}.clf", std::process::id()));
        std::fs::write(&bad_lut, "<NotAProcessList/>").unwrap();
        let mut lut_layer = Layer::new(
            "lut_layer".to_string(),
            "Bad LUT Layer".to_string(),
            LayerType::Solid {
                color: [1.0, 1.0, 1.0, 1.0],
            },
            10,
        );
        lut_layer.effects.push(Effect {
            id: "bad_lut".to_string(),
            name: "Bad LUT".to_string(),
            effect_type: EffectType::ColorGradeLUT {
                lut_path: bad_lut.to_string_lossy().into_owned(),
                intensity: Animatable::new_constant(1.0),
            },
            enabled: true,
        });
        comp.layers.push(lut_layer);

        // The test uses absolute paths, so no project-relative base is needed.
        let missing = qc::collect_missing_composition_assets(&comp, None);
        let _ = std::fs::remove_file(&bad_lut);
        assert_eq!(missing.len(), 3);
        assert!(missing[0].contains("kagari_missing_asset_test.png"));
        assert!(missing[1].contains("kagari_missing_lut_test.clf"));
        assert!(missing[2].contains("invalid LUT"));
    }

    #[test]
    fn qc_resolves_relative_media_against_the_project_file_not_the_cwd() {
        use kagari_vfx::core::timeline::{Layer, LayerType};

        let root = std::env::temp_dir().join(format!("kagari_qc_rel_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("bg.png"), b"stub").unwrap();

        let mut project = Project::default();
        project.active_composition_mut().layers.clear();
        project.active_composition_mut().layers.push(Layer::new(
            "img".to_string(),
            "Relative Image".to_string(),
            LayerType::Image {
                path: "bg.png".to_string(),
            },
            2,
        ));
        let proj_path = root.join("proj.json");
        kagari_vfx::core::project_migration::save_project_atomic_from(&project, None, &proj_path)
            .unwrap();
        let report_path = root.join("qc.json");

        // CWD during tests is the crate root, not the temp project dir: before
        // path hydration this QC run reported the asset as missing.
        qc::cmd_qc(qc::QcArgs {
            project_path: proj_path.to_string_lossy().into_owned(),
            comp_ref: None,
            frame: None,
            from: 0,
            to: Some(0),
            json: true,
            output: Some(report_path.to_string_lossy().into_owned()),
            fail_on_warnings: false,
            target_lufs: None,
            loudness_tolerance: 2.0,
            gpu: false,
        })
        .expect("QC should succeed");

        let parsed: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&report_path).unwrap()).unwrap();
        // `missing_assets` is omitted from the JSON when empty.
        let missing_assets = parsed
            .get("missing_assets")
            .map(|value| value.as_array().expect("missing_assets array").len())
            .unwrap_or(0);
        assert_eq!(missing_assets, 0);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn edit_parent_rejects_parent_cycles() {
        use kagari_vfx::core::timeline::{Layer, LayerType};

        let root = std::env::temp_dir().join(format!("kagari_edit_cycle_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let proj_path = root.join("proj.json");

        let mut project = Project::default();
        let comp = project.active_composition_mut();
        comp.layers.clear();
        comp.layers.push(Layer::new(
            "layer_a".to_string(),
            "A".to_string(),
            LayerType::Null,
            10,
        ));
        comp.layers.push(Layer::new(
            "layer_b".to_string(),
            "B".to_string(),
            LayerType::Null,
            10,
        ));
        kagari_vfx::core::project_migration::save_project_atomic_from(&project, None, &proj_path)
            .unwrap();

        let project_path = proj_path.to_string_lossy().into_owned();
        edit::cmd_parent(&project_path, "layer_a", "layer_b", None)
            .expect("first parenting must succeed");
        let result = edit::cmd_parent(&project_path, "layer_b", "layer_a", None);
        assert!(
            result.is_err(),
            "parenting that closes a cycle must be rejected"
        );

        // The roundtripped project must still be cycle-free.
        let reloaded = project::load_project(&project_path).unwrap();
        let b = reloaded
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == "layer_b")
            .unwrap();
        assert_eq!(b.parent_id.as_deref(), None);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn mv_project_file_is_derived_from_the_output_stem() {
        let root = std::env::temp_dir().join(format!("kagari_mv_stem_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let wav_path = root.join("beat.wav");
        let sr = 48_000usize;
        let samples: Vec<f32> = (0..sr / 5)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * 200.0 * i as f32 / sr as f32).sin())
            .collect();
        write_test_wav(&wav_path, &samples, sr as u32);

        let output = root.join("my_video.mp4");
        render::cmd_mv(
            &wav_path.to_string_lossy(),
            None,
            None,
            &output.to_string_lossy(),
            "cyberpunk",
            64,
            64,
            30,
            Some(1),
            true,
        )
        .expect("project-only MV generation should succeed");

        assert!(
            root.join("my_video.json").is_file(),
            "project must be written next to the output using its stem"
        );
        assert!(
            !root.join("mv_project.json").exists(),
            "the legacy fixed CWD-side project name must not be used"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn story_aborts_instead_of_clobbering_a_corrupt_project_file() {
        let root = std::env::temp_dir().join(format!("kagari_story_bad_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let proj_path = root.join("proj.json");
        std::fs::write(&proj_path, "{ not valid json").unwrap();
        let before = std::fs::read_to_string(&proj_path).unwrap();

        let result = render::cmd_story(
            &proj_path.to_string_lossy(),
            "Test Scene",
            "subtitle",
            None,
            None,
            64,
            64,
            30,
            1,
            "cinematic",
        );
        assert!(
            result.is_err(),
            "corrupt project must abort, not regenerate"
        );
        assert_eq!(
            std::fs::read_to_string(&proj_path).unwrap(),
            before,
            "the corrupt project file must be left untouched"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn production_info_json_schema_exposes_cross_domain_contract() {
        let mut document =
            kagari_vfx::core::production_document::ProductionDocument::new(Project::default());
        document.audio.sample_rate = 44_100;
        let value = info::production_info_value(&document);
        assert_eq!(value["schema_version"], document.schema_version);
        assert_eq!(value["sample_rate"], 44_100);
        assert_eq!(value["tempo_changes"], 1);
        assert_eq!(
            value["automation_bindings"].as_array().map(Vec::len),
            Some(0)
        );
    }

    #[test]
    fn render_binding_values_parse_and_reject_non_finite_input() {
        assert_eq!(
            parse_binding_value("audio.bass=0.75").unwrap(),
            ("audio.bass".into(), 0.75)
        );
        assert!(parse_binding_value("audio.bass=NaN").is_err());
        assert!(parse_binding_value(" audio.bass=0.5").is_err());
    }

    #[test]
    fn doctor_and_presets_cli_reports_expose_subsystems_and_bundles() {
        let doc = info::doctor_report_value();
        assert_eq!(doc["subsystems"]["aces_color_management"], true);
        assert_eq!(doc["subsystems"]["deep_compositing"], true);
        assert_eq!(doc["subsystems"]["sfm_camera_tracker"], true);

        let presets = info::presets_report_value();
        assert!(!presets["timeline_presets"].as_array().unwrap().is_empty());
        assert!(!presets["composer_bundles"].as_array().unwrap().is_empty());

        assert!(Cli::try_parse_from(["kagari", "doctor", "--json"]).is_ok());
        assert!(Cli::try_parse_from(["kagari", "presets", "--json"]).is_ok());
        assert!(Cli::try_parse_from(["kagari", "schema"]).is_ok());
    }

    #[test]
    fn cli_schema_json_describes_commands_and_arguments() {
        let schema = info::build_cli_schema_json();
        assert_eq!(schema["schema_version"], 1);
        let subcommands = schema["subcommands"].as_array().expect("subcommands array");
        assert!(subcommands.iter().any(|c| c["name"] == "render"));
        assert!(subcommands.iter().any(|c| c["name"] == "collect"));
        assert!(subcommands
            .iter()
            .any(|c| c["name"] == "audio-to-keyframes"));
        assert!(subcommands.iter().any(|c| c["name"] == "effects"));
        assert!(subcommands.iter().any(|c| c["name"] == "schema"));

        let render_cmd = subcommands
            .iter()
            .find(|c| c["name"] == "render")
            .expect("render subcommand");
        let render_args = render_cmd["args"].as_array().expect("render args");
        for flag in [
            "ocio-config",
            "ocio-display",
            "ocio-view",
            "normalize-lufs",
            "true-peak",
            "duck-sidechain",
            "duck-threshold-db",
            "duck-reduction-db",
            "gpu",
        ] {
            assert!(
                render_args.iter().any(|a| a["long"] == flag),
                "render schema missing --{flag}"
            );
        }

        let qc_cmd = subcommands
            .iter()
            .find(|c| c["name"] == "qc")
            .expect("qc subcommand");
        let qc_args = qc_cmd["args"].as_array().expect("qc args");
        for flag in ["target-lufs", "loudness-tolerance", "gpu"] {
            assert!(
                qc_args.iter().any(|a| a["long"] == flag),
                "qc schema missing --{flag}"
            );
        }

        let frame_cmd = subcommands
            .iter()
            .find(|c| c["name"] == "frame")
            .expect("frame subcommand");
        let frame_args = frame_cmd["args"].as_array().expect("frame args");
        assert!(
            frame_args.iter().any(|a| a["long"] == "scopes"),
            "frame schema missing --scopes"
        );
    }

    fn write_test_wav(path: &std::path::Path, samples: &[f32], sample_rate: u32) {
        let data_len = (samples.len() * 2) as u32;
        let riff_size = 36 + data_len;
        let mut bytes = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&riff_size.to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for &s in samples {
            let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn cli_render_e2e_with_ffmpeg_lufs_ducking_and_ocio_config() {
        if !kagari_vfx::core::ffmpeg_export::is_ffmpeg_available() {
            return;
        }
        use kagari_vfx::core::property::Animatable;
        use kagari_vfx::core::timeline::{Layer, LayerType};

        let root = std::env::temp_dir().join(format!("kagari_cli_e2e_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let dlg_wav = root.join("dialogue.wav");
        let bgm_wav = root.join("bgm.wav");
        let sr = 48_000usize;
        let dlg: Vec<f32> = (0..sr / 2)
            .map(|i| 0.25 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / sr as f32).sin())
            .collect();
        let bgm: Vec<f32> = (0..sr / 2)
            .map(|i| 0.20 * (2.0 * std::f32::consts::PI * 220.0 * i as f32 / sr as f32).sin())
            .collect();
        write_test_wav(&dlg_wav, &dlg, sr as u32);
        write_test_wav(&bgm_wav, &bgm, sr as u32);

        let clf_path = root.join("grade.clf");
        std::fs::write(
            &clf_path,
            r#"<ProcessList id="id" compCLFversion="3.0">
  <Matrix inBitDepth="32f" outBitDepth="32f">
    <Array dim="3 3">1 0 0 0 1 0 0 0 1</Array>
  </Matrix>
</ProcessList>"#,
        )
        .unwrap();
        let ocio_path = root.join("config.ocio");
        std::fs::write(
            &ocio_path,
            "ocio_profile_version: 2\ndisplays:\n  ACES:\n    - !<View> {name: Rec.709, colorspace: Out}\ncolorspaces:\n  - !<ColorSpace>\n    name: Out\n    from_reference: !<FileTransform> {src: grade.clf}\n",
        )
        .unwrap();

        let mut project = Project::default();
        let comp = project.active_composition_mut();
        comp.width = 64;
        comp.height = 64;
        comp.fps = 30;
        comp.duration_frames = 6;
        comp.layers.clear();
        comp.layers.push(Layer::new(
            "bg".into(),
            "Solid".into(),
            LayerType::Solid {
                color: [0.6, 0.3, 0.2, 1.0],
            },
            6,
        ));
        comp.layers.push(Layer::new(
            "dlg".into(),
            "Dialogue".into(),
            LayerType::Audio {
                path: dlg_wav.to_string_lossy().into_owned(),
                volume: Animatable::new_constant(0.0),
            },
            6,
        ));
        comp.layers.push(Layer::new(
            "bgm".into(),
            "BGM".into(),
            LayerType::Audio {
                path: bgm_wav.to_string_lossy().into_owned(),
                volume: Animatable::new_constant(0.0),
            },
            6,
        ));

        let proj_path = root.join("proj.json");
        kagari_vfx::core::project_migration::save_project_atomic_from(&project, None, &proj_path)
            .unwrap();
        let mov_path = root.join("out.mov");

        let res = render::cmd_render(render::RenderArgs {
            project_path: proj_path.to_string_lossy().into_owned(),
            comp_ref: None,
            output: mov_path.to_string_lossy().into_owned(),
            format: OutputFormat::Mp4,
            frames: None,
            from: 0,
            to: Some(5),
            width: None,
            height: None,
            exposure: 0.0,
            lut: 0,
            lut_file: None,
            ocio_config: Some(ocio_path.to_string_lossy().into_owned()),
            ocio_display: Some("ACES".to_owned()),
            ocio_view: Some("Rec.709".to_owned()),
            normalize_lufs: Some(-14.0),
            true_peak_dbtp: -1.0,
            duck_sidechain: Some("Dialogue".to_owned()),
            duck_threshold_db: -24.0,
            duck_reduction_db: 10.0,
            color_space: None,
            step: 1,
            threads: 1,
            skip_existing: false,
            mfr: false,
            gpu: false,
            log_format: "standard".to_owned(),
            bindings: Vec::new(),
            overrides: Vec::new(),
            expressions: Vec::new(),
        });
        kagari_vfx::core::ocio_color::set_active_lut(None);
        res.expect("E2E MOV render with OCIO + LUFS + ducking should succeed");

        let meta = std::fs::metadata(&mov_path).expect("output MOV must exist");
        assert!(meta.len() > 1024, "MOV too small: {} bytes", meta.len());

        let mp4_path = root.join("out.mp4");
        let mp4_res = render::cmd_render(render::RenderArgs {
            project_path: proj_path.to_string_lossy().into_owned(),
            comp_ref: None,
            output: mp4_path.to_string_lossy().into_owned(),
            format: OutputFormat::Mp4,
            frames: None,
            from: 0,
            to: Some(5),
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
            threads: 1,
            skip_existing: false,
            mfr: false,
            gpu: false,
            log_format: "standard".to_owned(),
            bindings: Vec::new(),
            overrides: Vec::new(),
            expressions: Vec::new(),
        });
        mp4_res.expect("E2E MP4 H.264 render should succeed");
        let mp4_meta = std::fs::metadata(&mp4_path).expect("output MP4 must exist");
        assert!(
            mp4_meta.len() > 256,
            "MP4 too small: {} bytes",
            mp4_meta.len()
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(feature = "cli-gpu")]
    #[test]
    fn cli_render_gpu_e2e_exr() {
        use kagari_vfx::core::timeline::{Layer, LayerType};
        if kagari_vfx::core::headless_gpu::HeadlessGpuRenderer::new().is_err() {
            return;
        }
        let root = std::env::temp_dir().join(format!("kagari_cli_gpu_exr_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let mut project = Project::default();
        let comp = project.active_composition_mut();
        comp.width = 32;
        comp.height = 32;
        comp.fps = 30;
        comp.duration_frames = 2;
        comp.layers.clear();
        comp.layers.push(Layer::new(
            "bg".into(),
            "Solid".into(),
            LayerType::Solid {
                color: [0.8, 0.4, 0.2, 1.0],
            },
            2,
        ));

        let proj_path = root.join("proj.json");
        kagari_vfx::core::project_migration::save_project_atomic_from(&project, None, &proj_path)
            .unwrap();
        let exr_dir = root.join("exr_out");

        render::cmd_render(render::RenderArgs {
            project_path: proj_path.to_string_lossy().into_owned(),
            comp_ref: None,
            output: exr_dir.to_string_lossy().into_owned(),
            format: OutputFormat::Exr,
            frames: Some("0".to_owned()),
            from: 0,
            to: Some(0),
            width: None,
            height: None,
            exposure: 1.5,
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
            threads: 1,
            skip_existing: false,
            mfr: false,
            gpu: true,
            log_format: "standard".to_owned(),
            bindings: Vec::new(),
            overrides: Vec::new(),
            expressions: Vec::new(),
        })
        .expect("GPU EXR render should succeed");

        let exr_bytes = std::fs::read(exr_dir.join("frame_00000.exr")).unwrap();
        assert_eq!(&exr_bytes[..4], &[0x76, 0x2f, 0x31, 0x01]);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(feature = "cli-gpu")]
    #[test]
    fn cli_qc_gpu_e2e_produces_json_report() {
        use kagari_vfx::core::timeline::{Layer, LayerType};
        if kagari_vfx::core::headless_gpu::HeadlessGpuRenderer::new().is_err() {
            return;
        }
        let root = std::env::temp_dir().join(format!("kagari_cli_gpu_qc_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let mut project = Project::default();
        let comp = project.active_composition_mut();
        comp.width = 32;
        comp.height = 32;
        comp.fps = 30;
        comp.duration_frames = 3;
        comp.layers.clear();
        comp.layers.push(Layer::new(
            "bg".into(),
            "Solid".into(),
            LayerType::Solid {
                color: [0.5, 0.5, 0.5, 1.0],
            },
            3,
        ));
        let proj_path = root.join("proj.json");
        kagari_vfx::core::project_migration::save_project_atomic_from(&project, None, &proj_path)
            .unwrap();
        let report_path = root.join("qc.json");

        qc::cmd_qc(qc::QcArgs {
            project_path: proj_path.to_string_lossy().into_owned(),
            comp_ref: None,
            frame: None,
            from: 0,
            to: Some(2),
            json: true,
            output: Some(report_path.to_string_lossy().into_owned()),
            fail_on_warnings: false,
            target_lufs: None,
            loudness_tolerance: 2.0,
            gpu: true,
        })
        .expect("GPU QC should succeed");

        let parsed: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&report_path).unwrap()).unwrap();
        assert_eq!(parsed["analyzed_frames"], 3);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cli_audio_to_keyframes_bakes_amplitude_layer() {
        let root = std::env::temp_dir().join(format!("kagari_cli_a2k_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let wav_path = root.join("beat.wav");
        let sr = 48_000usize;
        let samples: Vec<f32> = (0..sr / 5)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * 200.0 * i as f32 / sr as f32).sin())
            .collect();
        write_test_wav(&wav_path, &samples, sr as u32);

        let mut project = Project::default();
        project.active_composition_mut().layers.clear();
        project.active_composition_mut().duration_frames = 6;
        let proj_path = root.join("proj.json");
        kagari_vfx::core::project_migration::save_project_atomic_from(&project, None, &proj_path)
            .unwrap();

        project::cmd_audio_to_keyframes(
            &proj_path.to_string_lossy(),
            None,
            &wav_path.to_string_lossy(),
            true,
        )
        .expect("audio-to-keyframes should succeed");

        let updated = project::load_project(&proj_path.to_string_lossy()).unwrap();
        assert!(updated
            .active_composition()
            .layers
            .iter()
            .any(|l| l.name == "Audio Amplitude"));

        let _ = std::fs::remove_dir_all(&root);
    }
}
