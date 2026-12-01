/// Threshold bloom: pixels above `threshold` luminance bleed outwards with a
/// separable box blur (two O(n) passes) scaled by `intensity`.
pub fn apply_glow_pro(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    threshold: f32,
    radius: u32,
    intensity: f32,
) {
    if width < 2 || height < 2 || pixels.len() < (width as usize) * (height as usize) * 4 {
        return;
    }
    let thr = threshold.clamp(0.0, 1.0);
    let inten = intensity.clamp(0.0, 4.0);
    if inten <= 0.001 {
        return;
    }
    let r = radius.min(128) as usize;

    // Bright pass into f32 planes.
    use rayon::prelude::*;
    let n = (width as usize) * (height as usize);
    let mut plane = vec![0.0f32; n * 3];
    let inv_range = 1.0 / (1.0 - thr).max(1e-3);
    plane
        .par_chunks_exact_mut(3)
        .zip(pixels[..n * 4].par_chunks_exact(4))
        .for_each(|(out, px)| {
            let luma = (px[0] as f32 * 0.2126
                + px[1] as f32 * 0.7152
                + px[2] as f32 * 0.0722)
                / 255.0;
            if luma > thr {
                let k = ((luma - thr) * inv_range).min(1.0);
                out[0] = px[0] as f32 * k;
                out[1] = px[1] as f32 * k;
                out[2] = px[2] as f32 * k;
            }
        });

    // Separable box blur (horizontal then vertical), sliding window.
    if r > 0 {
        box_blur_h(&mut plane, width as usize, height as usize, r);
        box_blur_v(&mut plane, width as usize, height as usize, r);
    }

    // Screen-composite the bloom back over the source, and extend alpha into transparent halos.
    pixels[..n * 4]
        .par_chunks_exact_mut(4)
        .zip(plane.par_chunks_exact(3))
        .for_each(|(px, bl)| {
            let mut bloom_peak = 0.0f32;
            for c in 0..3 {
                let base = px[c] as f32 / 255.0;
                let bloom = ((bl[c] / 255.0) * inten).clamp(0.0, 1.0);
                bloom_peak = bloom_peak.max(bloom);
                let screened = 1.0 - (1.0 - base) * (1.0 - bloom);
                px[c] = (screened.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            if bloom_peak > 0.0 {
                let base_a = px[3] as f32 / 255.0;
                let out_a = (base_a + bloom_peak * (1.0 - base_a)).clamp(0.0, 1.0);
                px[3] = (out_a * 255.0).round() as u8;
            }
        });
}

fn box_blur_h(plane: &mut [f32], w: usize, h: usize, r: usize) {
    use rayon::prelude::*;
    let stride = w * 3;
    plane
        .par_chunks_exact_mut(stride)
        .take(h)
        .for_each(|row_slice| {
            let mut prefix = vec![0.0f32; (w + 1) * 3];
            for x in 0..w {
                let src = x * 3;
                let dst = (x + 1) * 3;
                let prev = x * 3;
                prefix[dst] = prefix[prev] + row_slice[src];
                prefix[dst + 1] = prefix[prev + 1] + row_slice[src + 1];
                prefix[dst + 2] = prefix[prev + 2] + row_slice[src + 2];
            }
            for x in 0..w {
                let lo = x.saturating_sub(r);
                let hi = (x + r).min(w - 1);
                let inv = 1.0 / (hi - lo + 1) as f32;
                let hi_p = (hi + 1) * 3;
                let lo_p = lo * 3;
                let out = x * 3;
                row_slice[out] = (prefix[hi_p] - prefix[lo_p]) * inv;
                row_slice[out + 1] = (prefix[hi_p + 1] - prefix[lo_p + 1]) * inv;
                row_slice[out + 2] = (prefix[hi_p + 2] - prefix[lo_p + 2]) * inv;
            }
        });
}

fn box_blur_v(plane: &mut [f32], w: usize, h: usize, r: usize) {
    use rayon::prelude::*;
    let stride = w * 3;
    let src = plane.to_vec();
    plane
        .par_chunks_exact_mut(stride)
        .enumerate()
        .take(h)
        .for_each(|(y, out_row)| {
            let lo = y.saturating_sub(r);
            let hi = (y + r).min(h - 1);
            let inv = 1.0 / (hi - lo + 1) as f32;
            out_row.fill(0.0);
            for yy in lo..=hi {
                let src_row = &src[yy * stride..yy * stride + stride];
                for (dst, &val) in out_row.iter_mut().zip(src_row.iter()) {
                    *dst += val;
                }
            }
            for dst in out_row.iter_mut() {
                *dst *= inv;
            }
        });
}
