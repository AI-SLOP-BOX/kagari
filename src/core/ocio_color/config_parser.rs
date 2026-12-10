use super::{read_bounded_text_file, Lut3D, MAX_OCIO_CONFIG_BYTES, MAX_OCIO_LUT_CANDIDATES};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The subset of an OCIO v1/v2 config that Kagari can execute without a
/// native OCIO dependency: resolving Displays/Views and ColorSpaces to 3D `.cube`/`.clf` FileTransforms.
#[derive(Debug, Clone)]
pub struct LoadedOcioConfig {
    pub path: PathBuf,
    pub lut_path: PathBuf,
    pub lut: Lut3D,
    pub display: Option<String>,
    pub view: Option<String>,
    pub colorspace: Option<String>,
}

fn unquote_yaml_value(raw: &str) -> String {
    raw.trim()
        .trim_matches(|ch: char| matches!(ch, '"' | '\'' | ',' | '}' | ']'))
        .trim()
        .to_owned()
}

fn extract_flow_field(line: &str, key: &str) -> Option<String> {
    let needle = format!("{key}:");
    let (_, after) = line.split_once(&needle)?;
    let trimmed = after.trim_start();
    if let Some(stripped) = trimmed.strip_prefix('"') {
        let end = stripped.find('"')?;
        return Some(stripped[..end].to_owned());
    }
    if let Some(stripped) = trimmed.strip_prefix('\'') {
        let end = stripped.find('\'')?;
        return Some(stripped[..end].to_owned());
    }
    let val: String = trimmed
        .chars()
        .take_while(|&c| !matches!(c, ',' | '}' | ']' | '#'))
        .collect();
    let val = val.trim().to_owned();
    (!val.is_empty()).then_some(val)
}

fn resolve_lut_path(config_path: &Path, src: &str) -> Option<PathBuf> {
    let lower = src.to_ascii_lowercase();
    if src.is_empty() || !(lower.ends_with(".cube") || lower.ends_with(".clf")) {
        return None;
    }
    let p = Path::new(src);
    Some(if p.is_absolute() {
        p.to_path_buf()
    } else {
        config_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(p)
    })
}

#[allow(clippy::type_complexity)]
fn parse_displays_and_colorspaces(
    config: &str,
    config_path: &Path,
) -> (
    Vec<(String, String, String)>,
    HashMap<String, Vec<PathBuf>>,
    Vec<PathBuf>,
) {
    let mut views: Vec<(String, String, String)> = Vec::new();
    let mut colorspace_luts: HashMap<String, Vec<PathBuf>> = HashMap::new();
    let mut all_candidates: Vec<PathBuf> = Vec::new();

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        Other,
        Displays,
        Colorspaces,
    }
    let mut section = Section::Other;
    let mut current_display: Option<String> = None;
    let mut current_cs: Option<String> = None;
    let mut pending_view_name: Option<String> = None;

    for raw_line in config.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start().len();

        if indent == 0 && trimmed.ends_with(':') {
            section = match trimmed {
                "displays:" => Section::Displays,
                "colorspaces:" => Section::Colorspaces,
                _ => Section::Other,
            };
            current_display = None;
            current_cs = None;
            pending_view_name = None;
            continue;
        }

        if let Some(src) = extract_flow_field(trimmed, "src") {
            if let Some(resolved) = resolve_lut_path(config_path, &src) {
                if all_candidates.len() < MAX_OCIO_LUT_CANDIDATES {
                    all_candidates.push(resolved.clone());
                }
                if section == Section::Colorspaces {
                    if let Some(cs) = &current_cs {
                        colorspace_luts
                            .entry(cs.to_ascii_lowercase())
                            .or_default()
                            .push(resolved);
                    }
                }
            }
        }

        match section {
            Section::Displays => {
                if indent <= 2 && trimmed.ends_with(':') && !trimmed.starts_with('-') {
                    current_display = Some(unquote_yaml_value(trimmed.trim_end_matches(':')));
                    pending_view_name = None;
                } else if let Some(disp) = &current_display {
                    if trimmed.contains("!<View>") || trimmed.starts_with("- name:") {
                        if let (Some(vname), Some(cs)) = (
                            extract_flow_field(trimmed, "name"),
                            extract_flow_field(trimmed, "colorspace"),
                        ) {
                            views.push((disp.clone(), vname, cs));
                            pending_view_name = None;
                        } else if let Some(vname) = extract_flow_field(trimmed, "name") {
                            pending_view_name = Some(vname);
                        }
                    } else if let (Some(vname), Some(cs)) = (
                        pending_view_name.as_ref(),
                        extract_flow_field(trimmed, "colorspace"),
                    ) {
                        views.push((disp.clone(), vname.clone(), cs));
                        pending_view_name = None;
                    }
                }
            }
            Section::Colorspaces => {
                if trimmed.contains("!<ColorSpace>") || trimmed.starts_with("- !<ColorSpace>") {
                    current_cs = extract_flow_field(trimmed, "name");
                } else if current_cs.is_none() || trimmed.starts_with("name:") {
                    if let Some(name) = extract_flow_field(trimmed, "name") {
                        current_cs = Some(name);
                    }
                }
            }
            Section::Other => {}
        }
    }

    (views, colorspace_luts, all_candidates)
}

impl LoadedOcioConfig {
    pub fn load(path: &Path) -> Result<Self, String> {
        Self::load_display_view(path, None, None)
    }

    pub fn load_display_view(
        path: &Path,
        display: Option<&str>,
        view: Option<&str>,
    ) -> Result<Self, String> {
        let config = read_bounded_text_file(path, MAX_OCIO_CONFIG_BYTES)
            .map_err(|error| format!("could not read config.ocio: {error}"))?;
        if !config.contains("ocio_profile_version")
            && !config.contains("colorspaces:")
            && !config.contains("ColorSpace")
        {
            return Err("file does not look like an OCIO config".into());
        }

        let (views, colorspace_luts, all_candidates) =
            parse_displays_and_colorspaces(&config, path);

        let mut selected_display = display.map(str::to_owned);
        let mut selected_view = view.map(str::to_owned);
        let mut selected_cs = None;

        let candidates = if display.is_some() || view.is_some() {
            let matched = views.iter().find(|(d, v, _)| {
                display.is_none_or(|req_d| d.eq_ignore_ascii_case(req_d))
                    && view.is_none_or(|req_v| v.eq_ignore_ascii_case(req_v))
            });
            let Some((disp, vw, cs)) = matched else {
                return Err(format!(
                    "OCIO display/view ({:?} / {:?}) not found in config",
                    display.unwrap_or("*"),
                    view.unwrap_or("*")
                ));
            };
            selected_display = Some(disp.clone());
            selected_view = Some(vw.clone());
            selected_cs = Some(cs.clone());
            colorspace_luts
                .get(&cs.to_ascii_lowercase())
                .cloned()
                .ok_or_else(|| {
                    format!("OCIO ColorSpace '{cs}' has no readable .cube/.clf FileTransform")
                })?
        } else {
            all_candidates
        };

        for lut_path in candidates {
            let contents = match read_bounded_text_file(&lut_path, MAX_OCIO_CONFIG_BYTES) {
                Ok(contents) => contents,
                Err(_) => continue,
            };
            if let Ok(lut) = Lut3D::parse_lut(&contents, Some(&lut_path)) {
                return Ok(Self {
                    path: path.to_path_buf(),
                    lut_path,
                    lut,
                    display: selected_display,
                    view: selected_view,
                    colorspace: selected_cs,
                });
            }
        }

        Err("config.ocio has no readable FileTransform .cube/.clf LUT".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocio_load_display_view_selects_matching_colorspace_lut() {
        let dir = std::env::temp_dir().join(format!("kagari_ocio_dv_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let srgb_lut = dir.join("srgb.cube");
        let rec709_lut = dir.join("rec709.cube");
        let cube_body = "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n";
        std::fs::write(&srgb_lut, cube_body).unwrap();
        std::fs::write(&rec709_lut, cube_body).unwrap();

        let cfg_path = dir.join("config.ocio");
        std::fs::write(
            &cfg_path,
            r#"ocio_profile_version: 2
displays:
  ACES:
    - !<View> {name: sRGB, colorspace: Output - sRGB}
    - !<View> {name: Rec.709, colorspace: Output - Rec.709}
colorspaces:
  - !<ColorSpace>
    name: Output - sRGB
    from_reference: !<FileTransform> {src: srgb.cube}
  - !<ColorSpace>
    name: Output - Rec.709
    from_reference: !<FileTransform> {src: rec709.cube}
"#,
        )
        .unwrap();

        let loaded =
            LoadedOcioConfig::load_display_view(&cfg_path, Some("ACES"), Some("Rec.709")).unwrap();
        assert_eq!(loaded.display.as_deref(), Some("ACES"));
        assert_eq!(loaded.view.as_deref(), Some("Rec.709"));
        assert_eq!(loaded.colorspace.as_deref(), Some("Output - Rec.709"));
        assert_eq!(loaded.lut_path, rec709_lut);

        assert!(
            LoadedOcioConfig::load_display_view(&cfg_path, Some("ACES"), Some("Missing")).is_err()
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
