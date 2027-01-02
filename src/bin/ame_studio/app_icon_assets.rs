//! Static UI icon assets inserted into the asset store at startup.

use super::*;

pub(crate) fn insert_ui_icons(assets: &mut AssetStore) -> Result<(), Box<dyn std::error::Error>> {
    for (id, svg, color) in [
        ("kagari.nav.home", ame_studio_icons::SVG_HOME, "#aeb7bd"),
        (
            "kagari.nav.home.active",
            ame_studio_icons::SVG_HOME,
            "#ff8a36",
        ),
        (
            "kagari.nav.projects",
            ame_studio_icons::SVG_FOLDER,
            "#aeb7bd",
        ),
        (
            "kagari.nav.projects.active",
            ame_studio_icons::SVG_FOLDER,
            "#ff8a36",
        ),
        (
            "kagari.nav.documents",
            ame_studio_icons::SVG_DOCUMENT,
            "#aeb7bd",
        ),
        (
            "kagari.nav.documents.active",
            ame_studio_icons::SVG_DOCUMENT,
            "#ff8a36",
        ),
        (
            "kagari.nav.settings",
            ame_studio_icons::SVG_SETTINGS,
            "#aeb7bd",
        ),
        (
            "kagari.nav.settings.active",
            ame_studio_icons::SVG_SETTINGS,
            "#ff8a36",
        ),
        ("kagari.nav.exit", ame_studio_icons::SVG_POWER, "#aeb7bd"),
        ("kagari.home.plus", ame_studio_icons::SVG_PLUS, "#ffffff"),
        (
            "kagari.home.open",
            ame_studio_icons::SVG_OPEN_FOLDER,
            "#dce0e4",
        ),
        ("kagari.docs.intro", ame_studio_icons::SVG_HOME, "#aeb7bd"),
        (
            "kagari.docs.layers",
            ame_studio_icons::SVG_LAYERS,
            "#aeb7bd",
        ),
        (
            "kagari.docs.effects",
            ame_studio_icons::SVG_EFFECTS,
            "#aeb7bd",
        ),
        (
            "kagari.docs.tracking",
            ame_studio_icons::SVG_TRACKING,
            "#aeb7bd",
        ),
        (
            "kagari.docs.export",
            ame_studio_icons::SVG_EXPORT,
            "#aeb7bd",
        ),
        ("kagari.icon.undo", ame_studio_icons::SVG_UNDO, "#d0d7de"),
        ("kagari.icon.redo", ame_studio_icons::SVG_REDO, "#d0d7de"),
        (
            "kagari.icon.refresh",
            ame_studio_icons::SVG_REFRESH,
            "#d0d7de",
        ),
        (
            "kagari.icon.keyframe",
            ame_studio_icons::SVG_KEYFRAME_DIAMOND,
            "#58a6ff",
        ),
        (
            "kagari.icon.keyframe.prev",
            ame_studio_icons::SVG_KEYFRAME_PREV,
            "#d0d7de",
        ),
        (
            "kagari.icon.keyframe.next",
            ame_studio_icons::SVG_KEYFRAME_NEXT,
            "#d0d7de",
        ),
        (
            "kagari.icon.ease",
            ame_studio_icons::SVG_EASE_CURVE,
            "#f58c4b",
        ),
        (
            "kagari.icon.adjustment",
            ame_studio_icons::SVG_ADJUSTMENT,
            "#79c0ff",
        ),
        (
            "kagari.icon.particle",
            ame_studio_icons::SVG_PARTICLE,
            "#d2a8ff",
        ),
        (
            "kagari.icon.camera",
            ame_studio_icons::SVG_CAMERA,
            "#7ee787",
        ),
        ("kagari.icon.light", ame_studio_icons::SVG_LIGHT, "#ffa657"),
        ("kagari.icon.graph", ame_studio_icons::SVG_GRAPH, "#58a6ff"),
        (
            "kagari.icon.motion_blur",
            ame_studio_icons::SVG_MOTION_BLUR,
            "#d0d7de",
        ),
        ("kagari.icon.solo", ame_studio_icons::SVG_SOLO, "#f58c4b"),
        ("kagari.icon.play", ame_studio_icons::SVG_PLAY, "#ffffff"),
        ("kagari.icon.pause", ame_studio_icons::SVG_PAUSE, "#f58c4b"),
        ("kagari.icon.stop", ame_studio_icons::SVG_STOP, "#f85149"),
        (
            "kagari.icon.rewind",
            ame_studio_icons::SVG_REWIND,
            "#d0d7de",
        ),
        (
            "kagari.icon.forward",
            ame_studio_icons::SVG_FORWARD,
            "#d0d7de",
        ),
        (
            "kagari.icon.step_back",
            ame_studio_icons::SVG_PREV_FRAME,
            "#d0d7de",
        ),
        (
            "kagari.icon.step_forward",
            ame_studio_icons::SVG_NEXT_FRAME,
            "#d0d7de",
        ),
        (
            "kagari.icon.repeat",
            ame_studio_icons::SVG_REPEAT,
            "#d0d7de",
        ),
        (
            "kagari.icon.repeat.active",
            ame_studio_icons::SVG_REPEAT,
            "#ff8a36",
        ),
    ] {
        let svg = svg.replace("stroke=\"white\"", &format!("stroke=\"{color}\""));
        assets.insert(
            AssetKey::new(id, 1)?,
            Ok(AssetData::new(AssetMime::Svg, svg.into_bytes())?),
        );
    }
    Ok(())
}
