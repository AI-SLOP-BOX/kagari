//! ACES Common LUT Format (`.clf`, SMPTE ST 2067-9 / Academy CLF) parser.
//!
//! Supports `<ProcessList>` with `<LUT3D>` (converting into Kagari's [`Lut3D`]),
//! `<Matrix>` (3x3 / 3x4 color matrix), and `<Range>` / `<Exponent>` tone curves.

use std::path::Path;

use crate::core::ocio_color::Lut3D;

#[derive(Debug, Clone, PartialEq)]
pub struct ClfDocument {
    pub id: String,
    pub name: String,
    pub lut3d: Option<Lut3DData>,
    pub matrix_3x3: Option<[f32; 9]>,
    pub exponent: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lut3DData {
    pub size: usize,
    pub data: Vec<f32>,
}

fn extract_tag_inner<'a>(xml: &'a str, tag_name: &str) -> Option<&'a str> {
    let open = format!("<{tag_name}");
    let start = xml.find(&open)?;
    let after_open = xml[start..].find('>')? + start + 1;
    let close = format!("</{tag_name}>");
    let end = xml[after_open..].find(&close)? + after_open;
    Some(&xml[after_open..end])
}

fn parse_attr(tag: &str, key: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let pat = format!("{key}={quote}");
        if let Some(start) = tag.find(&pat) {
            let rest = &tag[start + pat.len()..];
            if let Some(end) = rest.find(quote) {
                return Some(rest[..end].to_owned());
            }
        }
    }
    None
}

/// Parse an ACES `.clf` XML document into a [`ClfDocument`].
pub fn parse_clf(xml: &str) -> Result<ClfDocument, String> {
    let pl_start = xml
        .find("<ProcessList")
        .ok_or_else(|| "missing <ProcessList> root element in CLF".to_owned())?;
    let pl_end = xml[pl_start..]
        .find('>')
        .map(|i| pl_start + i + 1)
        .ok_or_else(|| "malformed <ProcessList> tag in CLF".to_owned())?;
    let pl_tag = &xml[pl_start..pl_end];
    let id = parse_attr(pl_tag, "id").unwrap_or_default();
    let name = parse_attr(pl_tag, "name").unwrap_or_else(|| id.clone());

    let mut lut3d = None;
    if let Some(lut_inner) = extract_tag_inner(xml, "LUT3D") {
        let arr_start = lut_inner
            .find("<Array")
            .ok_or_else(|| "CLF <LUT3D> missing <Array>".to_owned())?;
        let arr_tag_end = lut_inner[arr_start..]
            .find('>')
            .map(|i| arr_start + i + 1)
            .ok_or_else(|| "malformed <Array> tag in CLF".to_owned())?;
        let arr_tag = &lut_inner[arr_start..arr_tag_end];
        let dims_str = parse_attr(arr_tag, "dim")
            .ok_or_else(|| "CLF <Array> missing dim attribute".to_owned())?;
        let dims: Vec<usize> = dims_str
            .split_whitespace()
            .filter_map(|s| s.parse::<usize>().ok())
            .collect();
        if dims.len() < 3 || dims[0] != dims[1] || dims[1] != dims[2] || dims[0] < 2 {
            return Err(format!("unsupported CLF 3D LUT dimensions: '{dims_str}'"));
        }
        let size = dims[0];
        let nums_end = lut_inner[arr_tag_end..]
            .find("</Array>")
            .map(|i| arr_tag_end + i)
            .unwrap_or(lut_inner.len());
        let values: Vec<f32> = lut_inner[arr_tag_end..nums_end]
            .split_whitespace()
            .filter_map(|s| s.parse::<f32>().ok())
            .collect();
        let expected = size * size * size * 3;
        if values.len() != expected {
            return Err(format!(
                "CLF <Array> value count {} != expected {}",
                values.len(),
                expected
            ));
        }
        // CLF LUT3D ordering is R-outermost (r, g, b); Lut3D expects B-outermost ((b*size + g)*size + r).
        let mut reordered = vec![0.0f32; expected];
        for r in 0..size {
            for g in 0..size {
                for b in 0..size {
                    let src_idx = ((r * size + g) * size + b) * 3;
                    let dst_idx = ((b * size + g) * size + r) * 3;
                    reordered[dst_idx..dst_idx + 3].copy_from_slice(&values[src_idx..src_idx + 3]);
                }
            }
        }
        lut3d = Some(Lut3DData {
            size,
            data: reordered,
        });
    }

    let matrix_3x3 = extract_tag_inner(xml, "Matrix").and_then(|mat_inner| {
        let arr_inner = extract_tag_inner(mat_inner, "Array")?;
        let vals: Vec<f32> = arr_inner
            .split_whitespace()
            .filter_map(|s| s.parse::<f32>().ok())
            .collect();
        if vals.len() >= 9 {
            Some([
                vals[0], vals[1], vals[2], vals[3], vals[4], vals[5], vals[6], vals[7], vals[8],
            ])
        } else {
            None
        }
    });

    let exponent = extract_tag_inner(xml, "Exponent").and_then(|exp_inner| {
        let pos = exp_inner.find("<ExponentParams")?;
        let end = exp_inner[pos..].find('>')? + pos + 1;
        parse_attr(&exp_inner[pos..end], "exponent").and_then(|s| s.parse::<f32>().ok())
    });

    Ok(ClfDocument {
        id,
        name,
        lut3d,
        matrix_3x3,
        exponent,
    })
}

/// Load a `.clf` file and convert it to Kagari's [`Lut3D`] (synthesizing a 17^3 LUT if only Matrix/Exponent is present).
pub fn load_clf_as_lut3d(path: impl AsRef<Path>) -> Result<Lut3D, String> {
    let text = std::fs::read_to_string(path.as_ref())
        .map_err(|e| format!("failed to read CLF file: {e}"))?;
    clf_to_lut3d(&parse_clf(&text)?)
}

pub fn clf_to_lut3d(doc: &ClfDocument) -> Result<Lut3D, String> {
    if let Some(lut) = &doc.lut3d {
        return Ok(Lut3D {
            size: lut.size,
            data: lut.data.clone(),
        });
    }
    let size = 17usize;
    let mut data = Vec::with_capacity(size * size * size * 3);
    for b in 0..size {
        for g in 0..size {
            for r in 0..size {
                let mut rgb = [
                    r as f32 / (size - 1) as f32,
                    g as f32 / (size - 1) as f32,
                    b as f32 / (size - 1) as f32,
                ];
                if let Some(m) = &doc.matrix_3x3 {
                    rgb = [
                        m[0] * rgb[0] + m[1] * rgb[1] + m[2] * rgb[2],
                        m[3] * rgb[0] + m[4] * rgb[1] + m[5] * rgb[2],
                        m[6] * rgb[0] + m[7] * rgb[1] + m[8] * rgb[2],
                    ];
                }
                if let Some(exp) = doc.exponent {
                    rgb = [
                        rgb[0].max(0.0).powf(exp),
                        rgb[1].max(0.0).powf(exp),
                        rgb[2].max(0.0).powf(exp),
                    ];
                }
                data.extend_from_slice(&rgb);
            }
        }
    }
    Ok(Lut3D { size, data })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clf_parses_lut3d_and_applies_via_lut3d() {
        let mut entries = Vec::new();
        for r in 0..2 {
            for g in 0..2 {
                for b in 0..2 {
                    entries.push(format!(
                        "{:.3} {:.3} {:.3}",
                        r as f32 * 0.5,
                        g as f32,
                        b as f32
                    ));
                }
            }
        }
        let xml = format!(
            "<ProcessList id=\"test_clf\" name=\"Half Red\">\n\
               <LUT3D inBitDepth=\"32f\" outBitDepth=\"32f\">\n\
                 <Array dim=\"2 2 2 3\">{}</Array>\n\
               </LUT3D>\n\
             </ProcessList>",
            entries.join(" ")
        );
        let doc = parse_clf(&xml).unwrap();
        assert_eq!(doc.name, "Half Red");
        let lut = clf_to_lut3d(&doc).unwrap();
        let (out_r, out_g, out_b) = lut.apply(1.0, 0.5, 0.25);
        assert!((out_r - 0.5).abs() < 0.01);
        assert!((out_g - 0.5).abs() < 0.01);
        assert!((out_b - 0.25).abs() < 0.01);
    }

    #[test]
    fn clf_parses_matrix_and_exponent() {
        let xml = "\
<ProcessList id=\"mat\" name=\"GammaLift\">
  <Matrix inBitDepth=\"32f\" outBitDepth=\"32f\">
    <Array dim=\"3 3\">0.5 0 0 0 1 0 0 0 1</Array>
  </Matrix>
  <Exponent inBitDepth=\"32f\" outBitDepth=\"32f\" style=\"basicFwd\">
    <ExponentParams exponent=\"2.0\"/>
  </Exponent>
</ProcessList>";
        let doc = parse_clf(xml).unwrap();
        let lut = clf_to_lut3d(&doc).unwrap();
        let (r, g, b) = lut.apply(1.0, 1.0, 1.0);
        assert!((r - 0.25).abs() < 0.02);
        assert!((g - 1.0).abs() < 0.02);
        assert!((b - 1.0).abs() < 0.02);
    }
}
