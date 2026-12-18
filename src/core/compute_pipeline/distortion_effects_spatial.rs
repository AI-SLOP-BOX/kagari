use super::*;

impl GpuComputeContext {
    pub fn gpu_offset(
        &self,
        pixels: &mut [u8],
        w: u32,
        h: u32,
        shift_x: i32,
        shift_y: i32,
    ) -> bool {
        self.dispatch_fx(
            pixels,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: 0,
                mode: 17,
                angle: 0.0,
                brightness: 0.0,
                contrast: 1.0,
                saturation: 1.0,
                hue_shift: 0.0,
                param_f3: shift_x as f32,
                param_f4: shift_y as f32,
                param_f5: 0.0,
                param_f6: 0.0,
                param_f7: 0.0,
                param_f8: 0.0,
                _pad: 0.0,
            },
            "gpu_offset",
        )
    }
    pub fn gpu_twirl(
        &self,
        pixels: &mut [u8],
        w: u32,
        h: u32,
        angle: f32,
        cx: f32,
        cy: f32,
    ) -> bool {
        self.dispatch_fx(
            pixels,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: 0,
                mode: 18,
                angle: 0.0,
                brightness: angle,
                contrast: 1.0,
                saturation: 1.0,
                hue_shift: 0.0,
                param_f3: 0.0,
                param_f4: 0.0,
                param_f5: cx,
                param_f6: cy,
                param_f7: 0.0,
                param_f8: 0.0,
                _pad: 0.0,
            },
            "gpu_twirl",
        )
    }
    pub fn gpu_bulge(
        &self,
        pixels: &mut [u8],
        w: u32,
        h: u32,
        strength: f32,
        cx: f32,
        cy: f32,
    ) -> bool {
        self.dispatch_fx(
            pixels,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: 0,
                mode: 19,
                angle: 0.0,
                brightness: strength,
                contrast: 1.0,
                saturation: 1.0,
                hue_shift: 0.0,
                param_f3: 0.0,
                param_f4: 0.0,
                param_f5: cx,
                param_f6: cy,
                param_f7: 0.0,
                param_f8: 0.0,
                _pad: 0.0,
            },
            "gpu_bulge",
        )
    }
    pub fn gpu_spherize(
        &self,
        pixels: &mut [u8],
        w: u32,
        h: u32,
        strength: f32,
        cx: f32,
        cy: f32,
    ) -> bool {
        self.dispatch_fx(
            pixels,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: 0,
                mode: 20,
                angle: 0.0,
                brightness: strength,
                contrast: 1.0,
                saturation: 1.0,
                hue_shift: 0.0,
                param_f3: 0.0,
                param_f4: 0.0,
                param_f5: cx,
                param_f6: cy,
                param_f7: 0.0,
                param_f8: 0.0,
                _pad: 0.0,
            },
            "gpu_spherize",
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn gpu_wave_warp(
        &self,
        pixels: &mut [u8],
        w: u32,
        h: u32,
        amplitude: f32,
        frequency: f32,
        phase: f32,
        direction: f32,
    ) -> bool {
        self.dispatch_fx(
            pixels,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: 0,
                mode: 21,
                angle: phase,
                brightness: amplitude,
                contrast: frequency,
                saturation: 1.0,
                hue_shift: 0.0,
                param_f3: 0.0,
                param_f4: 0.0,
                param_f5: direction,
                param_f6: 0.0,
                param_f7: 0.0,
                param_f8: 0.0,
                _pad: 0.0,
            },
            "gpu_wave",
        )
    }
    pub fn gpu_turbulent_displace(
        &self,
        pixels: &mut [u8],
        w: u32,
        h: u32,
        amplitude: f32,
        scale: f32,
    ) -> bool {
        self.dispatch_fx(
            pixels,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: 0,
                mode: 22,
                angle: 0.0,
                brightness: amplitude,
                contrast: scale,
                saturation: 1.0,
                hue_shift: 0.0,
                param_f3: 0.0,
                param_f4: 0.0,
                param_f5: 0.0,
                param_f6: 0.0,
                param_f7: 0.0,
                param_f8: 0.0,
                _pad: 0.0,
            },
            "gpu_turb",
        )
    }
    pub fn gpu_chromatic_aberration(&self, pixels: &mut [u8], w: u32, h: u32, amount: f32) -> bool {
        self.dispatch_fx(
            pixels,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: 0,
                mode: 23,
                angle: 0.0,
                brightness: amount,
                contrast: 1.0,
                saturation: 1.0,
                hue_shift: 0.0,
                param_f3: 0.0,
                param_f4: 0.0,
                param_f5: 0.0,
                param_f6: 0.0,
                param_f7: 0.0,
                param_f8: 0.0,
                _pad: 0.0,
            },
            "gpu_chroma",
        )
    }
    pub fn gpu_vignette(
        &self,
        pixels: &mut [u8],
        w: u32,
        h: u32,
        radius: f32,
        softness: f32,
    ) -> bool {
        self.vignette_kernel(pixels, w, h, radius, softness, None)
    }

    pub(crate) fn vignette_kernel(
        &self,
        pixels: &mut [u8],
        w: u32,
        h: u32,
        radius: f32,
        softness: f32,
        style: Option<(f32, [f32; 4])>,
    ) -> bool {
        let (strength, color) = style.unwrap_or((1.0, [0.0; 4]));
        self.dispatch_fx(
            pixels,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: 0,
                mode: 24,
                angle: 0.0,
                brightness: radius,
                contrast: softness,
                saturation: strength,
                hue_shift: 0.0,
                param_f3: color[0],
                param_f4: color[1],
                param_f5: color[2],
                param_f6: 0.0,
                param_f7: 0.0,
                param_f8: if style.is_some() { 1.0 } else { 0.0 },
                _pad: 0.0,
            },
            "gpu_vign",
        )
    }
    pub fn gpu_minimax(
        &self,
        pixels: &mut [u8],
        w: u32,
        h: u32,
        radius: u32,
        maximize: bool,
    ) -> bool {
        self.dispatch_fx(
            pixels,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: radius.min(16),
                mode: 25,
                angle: 0.0,
                brightness: 0.0,
                contrast: 1.0,
                saturation: 1.0,
                hue_shift: 0.0,
                param_f3: 0.0,
                param_f4: 0.0,
                param_f5: if maximize { 1.0 } else { 0.0 },
                param_f6: 0.0,
                param_f7: 0.0,
                param_f8: 0.0,
                _pad: 0.0,
            },
            "gpu_mini",
        )
    }
    pub fn gpu_linear_wipe(
        &self,
        p: &mut [u8],
        w: u32,
        h: u32,
        completion: f32,
        angle: f32,
        feather: f32,
    ) -> bool {
        self.dispatch_fx(
            p,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: 0,
                mode: 26,
                angle,
                brightness: completion,
                contrast: feather,
                saturation: 1.0,
                hue_shift: 0.0,
                param_f3: 0.0,
                param_f4: 0.0,
                param_f5: 0.0,
                param_f6: 0.0,
                param_f7: 0.0,
                param_f8: 0.0,
                _pad: 0.0,
            },
            "gpu_lwipe",
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn gpu_shift_channels(
        &self,
        p: &mut [u8],
        w: u32,
        h: u32,
        r: u32,
        g: u32,
        b: u32,
        a: u32,
    ) -> bool {
        self.dispatch_fx(
            p,
            w,
            h,
            ParamsUniform {
                width: w,
                height: h,
                radius: 0,
                mode: 28,
                angle: 0.0,
                brightness: r as f32,
                contrast: g as f32,
                saturation: b as f32,
                hue_shift: a as f32,
                param_f3: 0.0,
                param_f4: 0.0,
                param_f5: 0.0,
                param_f6: 0.0,
                param_f7: 0.0,
                param_f8: 0.0,
                _pad: 0.0,
            },
            "gpu_shift",
        )
    }
}
