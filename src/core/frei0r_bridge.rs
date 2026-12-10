//! Frei0r 1.x Video Effect Plugin C-ABI Host Bridge.
//!
//! Implements the standard Frei0r (`frei0r.h`) dynamic plugin discovery,
//! lifecycle (`f0r_init`, `f0r_construct`, `f0r_update`, `f0r_destruct`,
//! `f0r_deinit`), parameter metadata inspection, and RGBA8888 / BGRA8888
//! pixel format conversion.

#![allow(dead_code, non_camel_case_types)]

use std::ffi::{c_char, c_double, c_int, c_uint, c_void, CStr};
use std::path::{Path, PathBuf};

/// Frei0r plugin type (`F0R_PLUGIN_TYPE_*`).
pub const F0R_PLUGIN_TYPE_FILTER: c_int = 0;
pub const F0R_PLUGIN_TYPE_SOURCE: c_int = 1;
pub const F0R_PLUGIN_TYPE_MIXER2: c_int = 2;
pub const F0R_PLUGIN_TYPE_MIXER3: c_int = 3;

/// Frei0r color model (`F0R_COLOR_MODEL_*`).
pub const F0R_COLOR_MODEL_BGRA8888: c_int = 0;
pub const F0R_COLOR_MODEL_RGBA8888: c_int = 1;
pub const F0R_COLOR_MODEL_PACKED32: c_int = 2;

/// Frei0r parameter type (`F0R_PARAM_*`).
pub const F0R_PARAM_BOOL: c_int = 0;
pub const F0R_PARAM_DOUBLE: c_int = 1;
pub const F0R_PARAM_COLOR: c_int = 2;
pub const F0R_PARAM_POSITION: c_int = 3;
pub const F0R_PARAM_STRING: c_int = 4;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct F0rPluginInfo {
    pub name: *const c_char,
    pub author: *const c_char,
    pub plugin_type: c_int,
    pub color_model: c_int,
    pub frei0r_version: c_int,
    pub major_version: c_int,
    pub minor_version: c_int,
    pub num_params: c_int,
    pub explanation: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct F0rParamInfo {
    pub name: *const c_char,
    pub param_type: c_int,
    pub explanation: *const c_char,
}

pub type F0rInstance = *mut c_void;
pub type F0rInitFn = unsafe extern "C" fn() -> c_int;
pub type F0rDeinitFn = unsafe extern "C" fn();
pub type F0rGetPluginInfoFn = unsafe extern "C" fn(info: *mut F0rPluginInfo);
pub type F0rGetParamInfoFn = unsafe extern "C" fn(info: *mut F0rParamInfo, param_index: c_int);
pub type F0rConstructFn = unsafe extern "C" fn(width: c_uint, height: c_uint) -> F0rInstance;
pub type F0rDestructFn = unsafe extern "C" fn(instance: F0rInstance);
pub type F0rSetParamValueFn =
    unsafe extern "C" fn(instance: F0rInstance, param: *const c_void, param_index: c_int);
pub type F0rGetParamValueFn =
    unsafe extern "C" fn(instance: F0rInstance, param: *mut c_void, param_index: c_int);
pub type F0rUpdateFn = unsafe extern "C" fn(
    instance: F0rInstance,
    time: c_double,
    inframe: *const u32,
    outframe: *mut u32,
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frei0rPluginDescriptor {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frei0rPluginMetadata {
    pub name: String,
    pub author: String,
    pub plugin_type: i32,
    pub color_model: i32,
    pub frei0r_version: i32,
    pub major_version: i32,
    pub minor_version: i32,
    pub num_params: i32,
    pub explanation: String,
    pub params: Vec<Frei0rParamDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frei0rParamDescriptor {
    pub index: i32,
    pub name: String,
    pub param_type: i32,
    pub explanation: String,
}

#[derive(Clone, Copy)]
pub struct Frei0rSymbols {
    pub init: F0rInitFn,
    pub deinit: F0rDeinitFn,
    pub get_plugin_info: F0rGetPluginInfoFn,
    pub get_param_info: Option<F0rGetParamInfoFn>,
    pub construct: F0rConstructFn,
    pub destruct: F0rDestructFn,
    pub set_param_value: Option<F0rSetParamValueFn>,
    pub get_param_value: Option<F0rGetParamValueFn>,
    pub update: F0rUpdateFn,
}

unsafe fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

/// Returns standard platform Frei0r plugin search directories (`$FREI0R_PATH` + OS defaults).
pub fn frei0r_search_paths() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(env_paths) = std::env::var("FREI0R_PATH") {
        let sep = if cfg!(windows) { ';' } else { ':' };
        for p in env_paths.split(sep).filter(|s| !s.trim().is_empty()) {
            candidates.push(PathBuf::from(p.trim()));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(home).join(".frei0r-1").join("lib"));
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from("/opt/homebrew/lib/frei0r-1"));
        candidates.push(PathBuf::from("/usr/local/lib/frei0r-1"));
        candidates.push(PathBuf::from("/Library/Application Support/frei0r-1"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        candidates.push(PathBuf::from("/usr/lib/frei0r-1"));
        candidates.push(PathBuf::from("/usr/lib/x86_64-linux-gnu/frei0r-1"));
        candidates.push(PathBuf::from("/usr/local/lib/frei0r-1"));
    }
    #[cfg(windows)]
    {
        if let Ok(pf) = std::env::var("ProgramFiles") {
            candidates.push(PathBuf::from(pf).join("frei0r-1"));
        }
    }
    candidates.into_iter().filter(|p| p.is_dir()).collect()
}

fn is_shared_lib(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(ext.to_ascii_lowercase().as_str(), "so" | "dylib" | "dll")
}

/// Discovers Frei0r plugins inside a specific directory.
pub fn discover_frei0r_in_dir(dir: &Path) -> Vec<Frei0rPluginDescriptor> {
    let mut found = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return found;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_file() && is_shared_lib(&path) {
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            found.push(Frei0rPluginDescriptor { name, path });
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// Discovers all Frei0r plugins across standard search paths.
pub fn discover_all_frei0r_plugins() -> Vec<Frei0rPluginDescriptor> {
    let mut all = Vec::new();
    for dir in frei0r_search_paths() {
        all.extend(discover_frei0r_in_dir(&dir));
    }
    all.sort_by(|a, b| a.name.cmp(&b.name).then(a.path.cmp(&b.path)));
    all.dedup_by(|a, b| a.path == b.path);
    all
}

/// Live Frei0r plugin instance backed by either a `libloading::Library` or in-process symbols.
pub struct Frei0rPluginInstance {
    _library: Option<libloading::Library>,
    symbols: Frei0rSymbols,
    pub metadata: Frei0rPluginMetadata,
    initialized: bool,
}

impl Frei0rPluginInstance {
    /// Load a dynamic Frei0r plugin library (`.so` / `.dylib` / `.dll`), initialize it,
    /// and read `f0r_plugin_info_t` + `f0r_param_info_t`.
    pub fn attach(path: &Path) -> Result<Self, String> {
        let library = unsafe { libloading::Library::new(path) }
            .map_err(|e| format!("failed to load Frei0r library {}: {e}", path.display()))?;
        let init: F0rInitFn = *unsafe { library.get::<F0rInitFn>(b"f0r_init\0") }
            .map_err(|e| format!("missing f0r_init: {e}"))?;
        let deinit: F0rDeinitFn = *unsafe { library.get::<F0rDeinitFn>(b"f0r_deinit\0") }
            .map_err(|e| format!("missing f0r_deinit: {e}"))?;
        let get_plugin_info: F0rGetPluginInfoFn =
            *unsafe { library.get::<F0rGetPluginInfoFn>(b"f0r_get_plugin_info\0") }
                .map_err(|e| format!("missing f0r_get_plugin_info: {e}"))?;
        let get_param_info: Option<F0rGetParamInfoFn> =
            unsafe { library.get::<F0rGetParamInfoFn>(b"f0r_get_param_info\0") }
                .ok()
                .map(|s| *s);
        let construct: F0rConstructFn =
            *unsafe { library.get::<F0rConstructFn>(b"f0r_construct\0") }
                .map_err(|e| format!("missing f0r_construct: {e}"))?;
        let destruct: F0rDestructFn = *unsafe { library.get::<F0rDestructFn>(b"f0r_destruct\0") }
            .map_err(|e| format!("missing f0r_destruct: {e}"))?;
        let set_param_value: Option<F0rSetParamValueFn> =
            unsafe { library.get::<F0rSetParamValueFn>(b"f0r_set_param_value\0") }
                .ok()
                .map(|s| *s);
        let get_param_value: Option<F0rGetParamValueFn> =
            unsafe { library.get::<F0rGetParamValueFn>(b"f0r_get_param_value\0") }
                .ok()
                .map(|s| *s);
        let update: F0rUpdateFn = *unsafe { library.get::<F0rUpdateFn>(b"f0r_update\0") }
            .map_err(|e| format!("missing f0r_update: {e}"))?;

        let symbols = Frei0rSymbols {
            init,
            deinit,
            get_plugin_info,
            get_param_info,
            construct,
            destruct,
            set_param_value,
            get_param_value,
            update,
        };
        Self::from_symbols_internal(Some(library), symbols)
    }

    /// Construct a Frei0r instance from in-process C-ABI function pointers.
    pub fn from_symbols(symbols: Frei0rSymbols) -> Result<Self, String> {
        Self::from_symbols_internal(None, symbols)
    }

    fn from_symbols_internal(
        library: Option<libloading::Library>,
        symbols: Frei0rSymbols,
    ) -> Result<Self, String> {
        let init_rc = unsafe { (symbols.init)() };
        if init_rc == 0 {
            return Err("f0r_init returned 0 (initialization failed)".to_owned());
        }
        let mut raw_info = F0rPluginInfo {
            name: std::ptr::null(),
            author: std::ptr::null(),
            plugin_type: 0,
            color_model: F0R_COLOR_MODEL_RGBA8888,
            frei0r_version: 1,
            major_version: 1,
            minor_version: 0,
            num_params: 0,
            explanation: std::ptr::null(),
        };
        unsafe { (symbols.get_plugin_info)(&mut raw_info) };
        let mut params = Vec::new();
        if let Some(get_param) = symbols.get_param_info {
            for idx in 0..raw_info.num_params.max(0) {
                let mut pinfo = F0rParamInfo {
                    name: std::ptr::null(),
                    param_type: F0R_PARAM_DOUBLE,
                    explanation: std::ptr::null(),
                };
                unsafe { get_param(&mut pinfo, idx) };
                params.push(Frei0rParamDescriptor {
                    index: idx,
                    name: unsafe { cstr_to_string(pinfo.name) },
                    param_type: pinfo.param_type,
                    explanation: unsafe { cstr_to_string(pinfo.explanation) },
                });
            }
        }
        let metadata = Frei0rPluginMetadata {
            name: unsafe { cstr_to_string(raw_info.name) },
            author: unsafe { cstr_to_string(raw_info.author) },
            plugin_type: raw_info.plugin_type,
            color_model: raw_info.color_model,
            frei0r_version: raw_info.frei0r_version,
            major_version: raw_info.major_version,
            minor_version: raw_info.minor_version,
            num_params: raw_info.num_params,
            explanation: unsafe { cstr_to_string(raw_info.explanation) },
            params,
        };
        Ok(Self {
            _library: library,
            symbols,
            metadata,
            initialized: true,
        })
    }

    /// Render an RGBA8 buffer through this Frei0r filter (`construct` -> `set_param_value` -> `update` -> `destruct`),
    /// automatically handling `BGRA8888` <-> `RGBA8888` channel swizzling.
    pub fn render_rgba8(
        &self,
        input_rgba: &[u8],
        output_rgba: &mut [u8],
        width: u32,
        height: u32,
        time_sec: f64,
        double_params: &[(i32, f64)],
    ) -> Result<(), String> {
        let expected_bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| "Frei0r frame dimensions overflow".to_owned())?;
        if input_rgba.len() != expected_bytes || output_rgba.len() != expected_bytes {
            return Err(format!(
                "Frei0r buffer size mismatch: expected {expected_bytes} bytes"
            ));
        }
        if width == 0 || height == 0 {
            return Err("Frei0r frame dimensions must be > 0".to_owned());
        }
        let instance = unsafe { (self.symbols.construct)(width, height) };
        if instance.is_null() {
            return Err("f0r_construct returned null".to_owned());
        }
        if let Some(set_param) = self.symbols.set_param_value {
            for &(idx, val) in double_params {
                let mut d: c_double = val;
                unsafe {
                    set_param(instance, (&mut d as *mut c_double).cast(), idx);
                }
            }
        }

        let pixel_count = (width as usize) * (height as usize);
        let is_bgra = self.metadata.color_model == F0R_COLOR_MODEL_BGRA8888;
        let mut in_words = vec![0u32; pixel_count];
        let mut out_words = vec![0u32; pixel_count];
        for (i, px) in input_rgba.as_chunks::<4>().0.iter().enumerate() {
            let bytes = if is_bgra {
                [px[2], px[1], px[0], px[3]]
            } else {
                [px[0], px[1], px[2], px[3]]
            };
            in_words[i] = u32::from_ne_bytes(bytes);
        }

        unsafe {
            (self.symbols.update)(
                instance,
                time_sec,
                in_words.as_ptr(),
                out_words.as_mut_ptr(),
            );
            (self.symbols.destruct)(instance);
        }

        for (i, word) in out_words.into_iter().enumerate() {
            let b = word.to_ne_bytes();
            let dst = &mut output_rgba[i * 4..i * 4 + 4];
            if is_bgra {
                dst[0] = b[2];
                dst[1] = b[1];
                dst[2] = b[0];
                dst[3] = b[3];
            } else {
                dst.copy_from_slice(&b);
            }
        }
        Ok(())
    }
}

impl Drop for Frei0rPluginInstance {
    fn drop(&mut self) {
        if self.initialized {
            unsafe { (self.symbols.deinit)() };
            self.initialized = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI32, Ordering};

    static MOCK_INIT_CALLS: AtomicI32 = AtomicI32::new(0);
    static MOCK_DEINIT_CALLS: AtomicI32 = AtomicI32::new(0);

    #[repr(C)]
    struct MockState {
        gain: f64,
    }

    unsafe extern "C" fn mock_init() -> c_int {
        MOCK_INIT_CALLS.fetch_add(1, Ordering::Relaxed);
        1
    }
    unsafe extern "C" fn mock_deinit() {
        MOCK_DEINIT_CALLS.fetch_add(1, Ordering::Relaxed);
    }
    unsafe extern "C" fn mock_get_info(info: *mut F0rPluginInfo) {
        let info = unsafe { &mut *info };
        info.name = c"MockInvertBGRA".as_ptr();
        info.author = c"Kagari Test".as_ptr();
        info.plugin_type = F0R_PLUGIN_TYPE_FILTER;
        info.color_model = F0R_COLOR_MODEL_BGRA8888;
        info.frei0r_version = 1;
        info.major_version = 1;
        info.minor_version = 0;
        info.num_params = 1;
        info.explanation = c"Test BGRA8888 filter".as_ptr();
    }
    unsafe extern "C" fn mock_get_param_info(info: *mut F0rParamInfo, idx: c_int) {
        if idx == 0 {
            let info = unsafe { &mut *info };
            info.name = c"Gain".as_ptr();
            info.param_type = F0R_PARAM_DOUBLE;
            info.explanation = c"Scale factor".as_ptr();
        }
    }
    unsafe extern "C" fn mock_construct(_w: c_uint, _h: c_uint) -> F0rInstance {
        Box::into_raw(Box::new(MockState { gain: 1.0 })).cast()
    }
    unsafe extern "C" fn mock_destruct(inst: F0rInstance) {
        if !inst.is_null() {
            drop(unsafe { Box::from_raw(inst.cast::<MockState>()) });
        }
    }
    unsafe extern "C" fn mock_set_param(inst: F0rInstance, param: *const c_void, idx: c_int) {
        if idx == 0 && !inst.is_null() && !param.is_null() {
            let state = unsafe { &mut *inst.cast::<MockState>() };
            state.gain = unsafe { *param.cast::<c_double>() };
        }
    }
    unsafe extern "C" fn mock_update(
        inst: F0rInstance,
        _time: c_double,
        inframe: *const u32,
        outframe: *mut u32,
    ) {
        let state = unsafe { &*inst.cast::<MockState>() };
        for i in 0..4 {
            let b = unsafe { *inframe.add(i) }.to_ne_bytes();
            let scale = |v: u8| ((f64::from(v) * state.gain).clamp(0.0, 255.0)).round() as u8;
            // BGRA8888: boost B (byte 0), preserve R (byte 2) & A (byte 3)
            unsafe {
                *outframe.add(i) = u32::from_ne_bytes([scale(b[0]), b[1], b[2], b[3]]);
            }
        }
    }

    #[test]
    fn frei0r_c_abi_lifecycle_and_bgra_swizzle_work() {
        let before_init = MOCK_INIT_CALLS.load(Ordering::Relaxed);
        let before_deinit = MOCK_DEINIT_CALLS.load(Ordering::Relaxed);
        {
            let plugin = Frei0rPluginInstance::from_symbols(Frei0rSymbols {
                init: mock_init,
                deinit: mock_deinit,
                get_plugin_info: mock_get_info,
                get_param_info: Some(mock_get_param_info),
                construct: mock_construct,
                destruct: mock_destruct,
                set_param_value: Some(mock_set_param),
                get_param_value: None,
                update: mock_update,
            })
            .unwrap();
            assert_eq!(plugin.metadata.name, "MockInvertBGRA");
            assert_eq!(plugin.metadata.params.len(), 1);
            assert_eq!(plugin.metadata.params[0].name, "Gain");

            // RGBA input: R=10, G=20, B=40, A=255 -> BGRA swaps R/B, gain=2.0 doubles B to 80
            let input = [10, 20, 40, 255].repeat(4);
            let mut output = vec![0u8; 16];
            plugin
                .render_rgba8(&input, &mut output, 2, 2, 0.0, &[(0, 2.0)])
                .unwrap();
            assert_eq!(&output[0..4], &[10, 20, 80, 255]);
        }
        assert_eq!(MOCK_INIT_CALLS.load(Ordering::Relaxed), before_init + 1);
        assert_eq!(MOCK_DEINIT_CALLS.load(Ordering::Relaxed), before_deinit + 1);
    }
}
