use super::*;

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)]
pub(crate) enum RenderCommands {
    /// Render a composition to PNG sequence or MP4
    Render {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,

        /// Composition name or index (default: first)
        #[arg(short, long)]
        comp: Option<String>,

        /// Output directory (for PNG sequence) or file path (for MP4)
        #[arg(short, long, default_value = "./output")]
        output: String,

        /// Output format: png, mp4, gif
        #[arg(short, long, default_value = "png", value_enum)]
        format: OutputFormat,

        /// Frame range or list (e.g. "1-10,15,20-50" or "0-100"). Sparse selections are supported for PNG/EXR; MP4/GIF require contiguous frames. Overrides from/to if set.
        #[arg(long)]
        frames: Option<String>,

        /// Start frame (inclusive, AE alias: -s)
        #[arg(short = 's', long, default_value = "0")]
        from: u32,

        /// End frame (inclusive, AE alias: -e, default: last frame)
        #[arg(short = 'e', long)]
        to: Option<u32>,

        /// Output width (overrides composition size)
        #[arg(long)]
        width: Option<u32>,

        /// Output height (overrides composition size)
        #[arg(long)]
        height: Option<u32>,

        /// Exposure value for color grading (-5.0 to 5.0)
        #[arg(long, default_value = "0.0")]
        exposure: f32,

        /// LUT mode: 0=none, 1=linear, 2=ACES, 3=active .cube 3D LUT
        #[arg(long, default_value = "0")]
        lut: u32,

        /// Path to custom .cube or .clf (ACES Common LUT Format) 3D LUT file for cinematic color grading (sets lut mode to 3)
        #[arg(long)]
        lut_file: Option<String>,

        /// Path to an OpenColorIO config.ocio file whose FileTransform (.cube/.clf) LUT is applied (sets lut mode to 3)
        #[arg(long)]
        ocio_config: Option<String>,

        /// Optional OCIO Display name used with --ocio-config (e.g. ACES)
        #[arg(long)]
        ocio_display: Option<String>,

        /// Optional OCIO View name used with --ocio-config (e.g. Rec.709, sRGB)
        #[arg(long)]
        ocio_view: Option<String>,

        /// Normalize exported video audio loudness to target integrated LUFS (e.g. -14.0 for web/YouTube, -23.0 for EBU R128 broadcast)
        #[arg(long)]
        normalize_lufs: Option<f32>,

        /// True-peak ceiling in dBTP used with --normalize-lufs (e.g. -1.0)
        #[arg(long, default_value = "-1.0")]
        true_peak: f32,

        /// Sidechain layer ID or name (e.g. "Dialogue") that automatically ducks all other audio layers during export
        #[arg(long)]
        duck_sidechain: Option<String>,

        /// Sidechain trigger threshold in dBFS for --duck-sidechain (e.g. -24.0)
        #[arg(long, default_value = "-24.0")]
        duck_threshold_db: f32,

        /// Gain reduction in dB applied to background audio when --duck-sidechain is active (e.g. 10.0)
        #[arg(long, default_value = "10.0")]
        duck_reduction_db: f32,

        /// Override working color space: rec709, display_p3, rec2020, linear, acescg
        #[arg(long)]
        color_space: Option<String>,

        /// Frame step / cadence for PNG/EXR output (e.g. 2 renders every second frame like AE); MP4/GIF require step 1
        #[arg(long, default_value = "1")]
        step: u32,

        /// Number of worker threads for parallel frame rendering (0 = auto CPU cores)
        #[arg(short = 'j', long, default_value = "0")]
        threads: usize,

        /// Skip already rendered frames on disk (for distributed rendering / render farms)
        #[arg(long)]
        skip_existing: bool,

        /// Enable Multi-Frame Rendering (MFR) across CPU cores
        #[arg(long, default_value = "true")]
        mfr: bool,

        /// Render 8-bit frames with the experimental headless WGPU renderer (requires --features cli-gpu)
        #[arg(long)]
        gpu: bool,

        /// Progress log format: standard (interactive terminal) or json (for render farm controllers/Deadline)
        #[arg(long, default_value = "standard")]
        log_format: String,

        /// Live binding values such as audio.bass=0.75; may be repeated
        #[arg(long = "binding", value_parser = parse_binding_value)]
        bindings: Vec<(String, f64)>,

        /// Dynamic template overrides in LayerName=Value or LayerName.text=Value form; may be repeated
        #[arg(long = "override", value_parser = parse_string_override)]
        overrides: Vec<(String, String)>,

        /// Dynamic expression injection in LayerName.property=expression form (e.g. "Logo.rotation=wiggle(3.0, 25.0)" or "Text.opacity=time*50"); may be repeated
        #[arg(long = "expr", alias = "expression", value_parser = parse_string_override)]
        expressions: Vec<(String, String)>,
    },

    /// Batch render all compositions in the project (AE Render Queue equivalent)
    Queue {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,

        /// Output root directory where subfolders or files for each comp are written
        #[arg(short, long, default_value = "./output")]
        output: String,

        /// Output format: png, exr, mp4, gif
        #[arg(short, long, default_value = "png", value_enum)]
        format: OutputFormat,

        /// Number of worker threads for parallel frame rendering (0 = auto CPU cores)
        #[arg(short = 'j', long, default_value = "0")]
        threads: usize,

        /// Progress log format: standard or json
        #[arg(long, default_value = "standard")]
        log_format: String,
    },

    /// Render and analyze a frame for exposure clipping and focus quality
    Qc {
        #[arg(short, long)]
        project: String,
        /// Composition name or index (default: first)
        #[arg(short, long)]
        comp: Option<String>,
        /// Analyze one frame; overrides --from and --to
        #[arg(short, long)]
        frame: Option<u32>,
        /// First frame for batch analysis
        #[arg(long, default_value = "0")]
        from: u32,
        /// Last frame for batch analysis (default: composition end)
        #[arg(long)]
        to: Option<u32>,
        /// Emit machine-readable JSON
        #[arg(long)]
        json: bool,
        /// Optional report output path; stdout is used when omitted
        #[arg(short, long)]
        output: Option<String>,
        /// Return a failing exit status when any QC warning is found
        #[arg(long)]
        fail_on_warnings: bool,
        /// Optional target integrated loudness in LUFS (e.g. -14.0 for web, -23.0 for EBU R128)
        #[arg(long)]
        target_lufs: Option<f32>,
        /// Allowed loudness deviation in LU from --target-lufs
        #[arg(long, default_value = "2.0")]
        loudness_tolerance: f32,
        /// Render analyzed frames with the experimental headless WGPU renderer (requires --features cli-gpu)
        #[arg(long)]
        gpu: bool,
    },

    /// Render a single frame to PNG (convenience shorthand)
    Frame {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,

        /// Frame number to render
        #[arg(short, long, default_value = "0")]
        frame: u32,

        /// Output PNG path
        #[arg(short, long, default_value = "./frame.png")]
        output: String,

        /// Output width
        #[arg(long)]
        width: Option<u32>,

        /// Output height
        #[arg(long)]
        height: Option<u32>,

        /// Render with the experimental WGPU preview renderer
        #[arg(long)]
        gpu: bool,

        /// Emit HDR color scopes & center-region telemetry JSON to stdout
        #[arg(long)]
        scopes: bool,
    },

    /// Export the project to Lottie / Bodymovin JSON (transforms + keyframes; effects not included)
    Lottie {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,

        /// Output JSON path
        #[arg(short, long, default_value = "./lottie_export.json")]
        output: String,
    },

    /// Export or Import composition timeline to/from OpenTimelineIO (.otio.json) for Kdenlive, DaVinci, Premiere
    Otio {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,

        /// Composition name or zero-based index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,

        /// OpenTimelineIO JSON path (exported to or imported from)
        #[arg(short, long, default_value = "./timeline.otio.json")]
        output: String,

        /// Import the OTIO file into the project instead of exporting
        #[arg(long)]
        import: bool,
    },

    /// Export or Import composition timeline to/from CMX 3600 EDL (.edl)
    Edl {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,

        /// Composition name or zero-based index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,

        /// CMX 3600 EDL path (exported to or imported from)
        #[arg(short, long, default_value = "./timeline.edl")]
        output: String,

        /// Import the EDL file into the project instead of exporting
        #[arg(long)]
        import: bool,
    },

    /// Export or Import composition timeline to/from Final Cut Pro XML (.fcpxml)
    Fcpxml {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,

        /// Composition name or zero-based index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,

        /// FCPXML path (exported to or imported from)
        #[arg(short, long, default_value = "./timeline.fcpxml")]
        output: String,

        /// Import the FCPXML file into the project instead of exporting
        #[arg(long)]
        import: bool,
    },

    /// Import a Lottie JSON animation as a new composition in the project
    LottieImport {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,

        /// Input Lottie JSON file path
        #[arg(short, long)]
        input: String,
    },

    /// Import a Pixar USDA (.usda) 3D scene/camera as a new composition in the project
    UsdaImport {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,

        /// Input USDA file path
        #[arg(short, long)]
        input: String,
    },

    /// Autonomous Visual & Rhythm Critique: inspect frames for contrast, clipping, sharpness, audio sync, and emit actionable tuning suggestions
    Critique {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
        /// Sample frame interval for critique inspection (default: 15)
        #[arg(long, default_value = "15")]
        sample_step: u32,
        /// Emit machine-readable JSON critique report with specific tuning scores
        #[arg(long)]
        json: bool,
    },

    /// Cinematic Composite Finishing: add 35mm film grain, anamorphic letterbox, lens chromatic aberration, and vignette
    Cinematic {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Preset style: 35mm, vintage, modern-action, anamorphic, noir
        #[arg(long, default_value = "35mm")]
        preset: String,
        /// Physical 35mm film grain intensity (0.0..1.0, default: 0.15)
        #[arg(long, default_value = "0.15")]
        grain: f32,
        /// Anamorphic 2.39:1 letterbox aspect ratio
        #[arg(long, default_value = "true")]
        letterbox: bool,
        /// Lens chromatic aberration fringe offset in pixels (default: 2.5)
        #[arg(long, default_value = "2.5")]
        aberration: f32,
        /// Lens edge vignette darkening intensity (0.0..1.0, default: 0.35)
        #[arg(long, default_value = "0.35")]
        vignette: f32,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },

    /// Autonomous Music Video Production: generate viral kinetic 3D typography, audio-reactive VFX, beat-synced camera work, and final MP4 export
    Mv {
        /// Background song / audio file (MP3, WAV, FLAC, AAC)
        #[arg(short = 'a', long)]
        audio: String,
        /// Lyrics, titles, or prompt keywords (e.g. "YOU ARE ABSOLUTELY RIGHT / LGTM / HUMAN IN THE LOOP")
        #[arg(short = 'l', long)]
        lyrics: Option<String>,
        /// Path to lyrics text file (.txt) with timestamps or lines
        #[arg(long)]
        lyrics_file: Option<String>,
        /// Output project JSON or direct video path (ends in .json or .mp4)
        #[arg(short, long, default_value = "./music_video.mp4")]
        output: String,
        /// Visual aesthetic style: cyberpunk-neon, analog-grunge, kinetic-swiss, deep-space, hyper-pop
        #[arg(long, default_value = "cyberpunk-neon")]
        style: String,
        /// Video resolution width (default: 1920, supports 4K 3840)
        #[arg(long, default_value = "1920")]
        width: u32,
        /// Video resolution height (default: 1080, supports 4K 2160 or 9:16 vertical 1080x1920 for Shorts/TikTok)
        #[arg(long, default_value = "1080")]
        height: u32,
        /// Frame rate (default: 60 for ultra-smooth kinetic motion)
        #[arg(long, default_value = "60")]
        fps: u32,
        /// Maximum duration in seconds to generate (default: auto from audio length or 30s)
        #[arg(short = 'd', long)]
        duration_sec: Option<u32>,
        /// Fast render mode (skip final MP4 render and write project.json only)
        #[arg(long)]
        project_only: bool,
    },
}
