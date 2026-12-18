use super::*;

#[derive(Subcommand)]
pub(crate) enum EditCommands {
    AddComp {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Composition name
        #[arg(short, long)]
        name: String,
        #[arg(long, default_value = "1920")]
        width: u32,
        #[arg(long, default_value = "1080")]
        height: u32,
        #[arg(long, default_value = "30")]
        fps: u32,
        #[arg(long, default_value = "300")]
        duration: u32,
    },

    /// Add a timeline marker to a composition or layer
    Marker {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Marker frame
        #[arg(long)]
        frame: u32,
        /// Marker label / comment
        #[arg(long)]
        comment: String,
        /// Add a layer marker to this layer instead of a composition marker
        #[arg(short, long)]
        layer: Option<String>,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },

    /// Delete a layer from an existing composition
    DeleteLayer {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Layer name or id
        #[arg(short, long)]
        layer: String,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },

    /// Duplicate a layer (AE Ctrl+D)
    DuplicateLayer {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Layer name or id
        #[arg(short, long)]
        layer: String,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },

    /// Add a layer to an existing project file
    AddLayer {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Layer name
        #[arg(short, long)]
        name: String,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
        /// Layer type: text, image, solid, video
        #[arg(long, default_value = "text")]
        kind: String,
        /// Content value (text string, file path, or RGBA color)
        #[arg(long)]
        content: Option<String>,
        /// In-point frame
        #[arg(long, default_value = "0")]
        in_frame: u32,
        /// Out-point frame (default: composition duration)
        #[arg(long)]
        out_frame: Option<u32>,
    },

    /// Animate a property of a layer with keyframes
    Animate {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Target layer name or ID
        #[arg(short, long)]
        layer: String,
        /// Property to animate: position, scale, opacity, rotation
        #[arg(long)]
        property: String,
        /// Keyframe specification in frame=value form (e.g. 0=0 or 30=960,540); may be repeated
        #[arg(long = "keyframe")]
        keyframes: Vec<String>,
        /// Easing preset: linear, hold, ease-in, ease-out, ease-in-out (default: ease-in-out)
        #[arg(long, default_value = "ease-in-out")]
        ease: String,
        /// Custom cubic bezier curve in "x1,y1,x2,y2" form (e.g. "0.17,0.67,0.83,0.67" or "0.05,0.9,0.1,1.0")
        #[arg(long)]
        bezier: Option<String>,
        /// AE velocity influence (0.0 to 1.0) applied to incoming/outgoing keyframe handles
        #[arg(long)]
        influence: Option<f32>,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },

    /// Add an effect to a layer (e.g. GaussianBlur, Glow, DropShadow, Levels, Vignette)
    AddEffect {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Target layer name or ID
        #[arg(short, long)]
        layer: String,
        /// Effect type: blur, glow, shadow, levels, vignette, tint, chromatic_aberration
        #[arg(long)]
        kind: String,
        /// Initial parameter value (e.g. radius for blur, intensity for glow)
        #[arg(long)]
        param: Option<f32>,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },

    /// Trim in-point and out-point of a layer (like [ and ] in AE)
    Trim {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Target layer name or ID
        #[arg(short, long)]
        layer: String,
        /// In-point frame
        #[arg(long)]
        in_frame: Option<u32>,
        /// Out-point frame
        #[arg(long)]
        out_frame: Option<u32>,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },

    /// Apply a transition preset (fade_in, fade_out, cross_dissolve, zoom_out, slide_out) to a layer
    Transition {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Target layer name or ID
        #[arg(short, long)]
        layer: String,
        /// Transition type: fade-in, fade-out, zoom-out, slide-out
        #[arg(long)]
        kind: String,
        /// Transition duration in frames (default: 15)
        #[arg(long, default_value = "15")]
        duration: u32,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },

    /// Set layer parenting / hierarchy (Parent Pickwhip equivalent in AE)
    Parent {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Child layer name or ID
        #[arg(short, long)]
        layer: String,
        /// Parent layer name or ID (or "none" to unparent)
        #[arg(long)]
        parent: String,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },

    /// Set track matte mode on a layer (alpha, alpha_inv, luma, luma_inv, none)
    Matte {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Consumer layer name or ID (the layer to be masked)
        #[arg(short, long)]
        layer: String,
        /// Matte mode: alpha, alpha-inv, luma, luma-inv, none
        #[arg(long)]
        mode: String,
        /// Source matte layer name or ID (default: adjacent layer above)
        #[arg(long)]
        source: Option<String>,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },

    /// Add or modify a bezier mask on a layer (rect, ellipse, or closed polygon vertices)
    Mask {
        /// Path to project JSON file
        #[arg(short, long)]
        project: String,
        /// Target layer name or ID
        #[arg(short, long)]
        layer: String,
        /// Mask shape type: rect, ellipse, or polygon
        #[arg(long, default_value = "rect")]
        shape: String,
        /// Comma-separated parameters: for rect: "x,y,w,h"; for ellipse: "cx,cy,rx,ry"; for polygon: "x1,y1,x2,y2,x3,y3..."
        #[arg(long)]
        coords: String,
        /// Mask edge feather radius in pixels
        #[arg(long, default_value = "0.0")]
        feather: f32,
        /// Invert the mask
        #[arg(long)]
        inverted: bool,
        /// Target composition name or index (default: active comp)
        #[arg(short, long)]
        comp: Option<String>,
    },
}
