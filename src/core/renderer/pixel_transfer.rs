use super::f16;
use crate::core::color_science::WorkingColorSpace;

fn quantize(v: f32) -> u8 {
    if v.is_finite() {
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    } else {
        0
    }
}

pub(crate) fn decode_rgba16f_row_to_rgba8(
    src_row: &[u8],
    dst_row: &mut [u8],
    working_color_space: WorkingColorSpace,
    blend_linear: bool,
) {
    if blend_linear || working_color_space != WorkingColorSpace::Rec709 {
        return decode_color_managed(src_row, dst_row, working_color_space, blend_linear);
    }
    // The default path maps each half independently, including alpha.
    static LUT: std::sync::OnceLock<Box<[u8]>> = std::sync::OnceLock::new();
    let lut = LUT.get_or_init(|| {
        (0..=u16::MAX)
            .map(|bits| quantize(f16::from_bits(bits).to_f32()))
            .collect()
    });
    for (src, dst) in src_row
        .as_chunks::<8>()
        .0
        .iter()
        .zip(dst_row.as_chunks_mut::<4>().0)
    {
        *dst =
            std::array::from_fn(|i| lut[u16::from_le_bytes([src[i * 2], src[i * 2 + 1]]) as usize]);
    }
}

fn decode_color_managed(
    src_row: &[u8],
    dst_row: &mut [u8],
    working_color_space: crate::core::color_science::WorkingColorSpace,
    blend_linear: bool,
) {
    let needs_space_convert =
        working_color_space != crate::core::color_science::WorkingColorSpace::Rec709;
    for (px_src, px_dst) in src_row
        .as_chunks::<8>()
        .0
        .iter()
        .zip(dst_row.as_chunks_mut::<4>().0)
    {
        let mut rgb = [
            f16::from_le_bytes([px_src[0], px_src[1]]).to_f32(),
            f16::from_le_bytes([px_src[2], px_src[3]]).to_f32(),
            f16::from_le_bytes([px_src[4], px_src[5]]).to_f32(),
        ];
        let a = f16::from_le_bytes([px_src[6], px_src[7]]).to_f32();
        if blend_linear && a > 1e-5 {
            let inv_a = 1.0 / a;
            rgb =
                rgb.map(|c| crate::core::color::linear_to_srgb_piecewise((c * inv_a).max(0.0)) * a);
        }
        if needs_space_convert {
            rgb = crate::core::color_science::convert_color_space(
                rgb,
                working_color_space,
                crate::core::color_science::WorkingColorSpace::Rec709,
            );
        }
        px_dst[0] = quantize(rgb[0]);
        px_dst[1] = quantize(rgb[1]);
        px_dst[2] = quantize(rgb[2]);
        px_dst[3] = quantize(a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_readback_matches_every_half_pattern_and_preserves_padding() {
        let src: Vec<u8> = (0..=u16::MAX).flat_map(u16::to_le_bytes).collect();
        let mut expected = vec![37; 65539];
        let mut actual = expected.clone();
        decode_color_managed(&src, &mut expected, WorkingColorSpace::Rec709, false);
        decode_rgba16f_row_to_rgba8(&src, &mut actual, WorkingColorSpace::Rec709, false);
        assert_eq!(actual, expected);
    }

    #[test]
    fn texture_upload_preserves_every_channel_and_alpha_pair() {
        let mut pixels = Vec::new();
        let mut expected = Vec::new();
        for a in 0..=255u8 {
            for r in 0..=255u8 {
                let g = 255 - r;
                let b = r.rotate_left(3);
                pixels.extend([r, g, b, a]);
                let alpha = a as f32 / 255.0;
                for value in [r, g, b] {
                    expected.extend(f16::from_f32(value as f32 / 255.0 * alpha).to_le_bytes());
                }
                expected.extend(f16::from_f32(alpha).to_le_bytes());
            }
        }
        let upload = super::super::helpers::rgba8_to_rgba16f_bytes;
        assert_eq!(upload(&pixels).unwrap(), expected);
        assert!(upload(&pixels[1..]).is_none());
    }

    #[test]
    #[ignore = "timing probe for mapped rows, excludes GPU synchronization"]
    fn readback_conversion_probe() {
        use std::hint::black_box;
        let src: Vec<u8> = (0..1920 * 4)
            .flat_map(|i| f16::from_f32(((i * 73) % 256) as f32 / 255.0).to_le_bytes())
            .collect();
        let mut dst = vec![0; 1920 * 4];
        for (name, decode) in [
            (
                "reference",
                decode_color_managed as fn(&[u8], &mut [u8], WorkingColorSpace, bool),
            ),
            ("lookup", decode_rgba16f_row_to_rgba8),
        ] {
            let mut samples = Vec::new();
            for _ in 0..9 {
                let start = std::time::Instant::now();
                for _ in 0..1080 {
                    decode(
                        black_box(&src),
                        black_box(&mut dst),
                        WorkingColorSpace::Rec709,
                        false,
                    );
                }
                samples.push(start.elapsed());
            }
            samples.sort();
            println!("1080p {name} median {:?}", samples[4]);
        }
    }
}
