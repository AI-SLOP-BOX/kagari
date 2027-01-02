//! FreeFrameGL (FFGL 1.6 / 2.x) Real-Time GPU Video Plugin C-ABI Host Bridge.
//!
//! Defines the standard FreeFrame `plugMain(functionCode, inputValue, instanceID)`
//! C-ABI entrypoint, plugin info structs (`FF_GETINFO`, `FF_INITIALISE`,
//! `FF_INSTANTIATE`, `FF_DEINSTANTIATE`, `FF_PROCESSFRAME`, `FF_PROCESSOPENGL`),
//! platform plugin discovery, and dynamic loading via `libloading`.

#![allow(dead_code, non_camel_case_types)]

use std::ffi::{c_char, c_uint, c_void, CStr};
use std::path::{Path, PathBuf};

pub const FF_SUCCESS: u32 = 0;
pub const FF_FAIL: u32 = 0xFFFF_FFFF;

pub const FF_GETINFO: u32 = 0;
pub const FF_INITIALISE: u32 = 1;
pub const FF_DEINITIALISE: u32 = 2;
pub const FF_PROCESSFRAME: u32 = 3;
pub const FF_GETNUMPARAMETERS: u32 = 4;
pub const FF_GETPARAMETERNAME: u32 = 5;
pub const FF_GETPARAMETERDEFAULT: u32 = 6;
pub const FF_GETPARAMETER: u32 = 8;
pub const FF_SETPARAMETER: u32 = 7;
pub const FF_INSTANTIATE: u32 = 10;
pub const FF_DEINSTANTIATE: u32 = 11;
pub const FF_GETEXTENDEDINFO: u32 = 13;
pub const FF_PROCESSOPENGL: u32 = 17;
pub const FF_INSTANTIATEGL: u32 = 18;
pub const FF_DEINSTANTIATEGL: u32 = 19;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfPluginInfoStruct {
    pub api_major_version: u32,
    pub api_minor_version: u32,
    pub plugin_unique_id: [u8; 4],
    pub plugin_name: [u8; 16],
    pub plugin_type: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfVideoInfoStruct {
    pub frame_width: u32,
    pub frame_height: u32,
    pub bit_depth: u32,
    pub orientation: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfGlTextureStruct {
    pub width: u32,
    pub height: u32,
    pub hardware_width: u32,
    pub hardware_height: u32,
    pub handle: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfProcessOpenGlStruct {
    pub num_input_textures: u32,
    pub input_textures: *const *const FfGlTextureStruct,
    pub host_fbo: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union FfMixed {
    pub uint_val: usize,
    pub ptr_val: *mut c_void,
}

pub type FfPlugMainFn = unsafe extern "C" fn(
    function_code: u32,
    input_value: FfMixed,
    instance_id: *mut c_void,
) -> FfMixed;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfglPluginDescriptor {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfglPluginMetadata {
    pub api_major: u32,
    pub api_minor: u32,
    pub unique_id: String,
    pub name: String,
    pub plugin_type: u32,
    pub num_parameters: u32,
}

/// Standard platform FreeFrameGL search paths (`$FFGL_PATH` + OS defaults).
pub fn ffgl_search_paths() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(env) = std::env::var("FFGL_PATH") {
        let sep = if cfg!(windows) { ';' } else { ':' };
        for p in env.split(sep).filter(|s| !s.trim().is_empty()) {
            dirs.push(PathBuf::from(p.trim()));
        }
    }
    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from("/Library/Graphics/FreeFrame Plug-Ins"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        dirs.push(PathBuf::from("/usr/local/lib/freeframe"));
        dirs.push(PathBuf::from("/usr/lib/freeframe"));
    }
    #[cfg(windows)]
    {
        if let Ok(pf) = std::env::var("ProgramFiles") {
            dirs.push(PathBuf::from(pf).join("FreeFrame"));
        }
    }
    dirs.into_iter().filter(|p| p.is_dir()).collect()
}

pub fn discover_all_ffgl_plugins() -> Vec<FfglPluginDescriptor> {
    let mut found = Vec::new();
    for dir in ffgl_search_paths() {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let ext_ok = p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                matches!(
                    e.to_ascii_lowercase().as_str(),
                    "bundle" | "so" | "dylib" | "dll"
                )
            });
            if ext_ok {
                let name = p
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                found.push(FfglPluginDescriptor { name, path: p });
            }
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

pub struct FfglPluginInstance {
    _library: Option<libloading::Library>,
    plug_main: FfPlugMainFn,
    pub metadata: FfglPluginMetadata,
    initialized: bool,
}

impl FfglPluginInstance {
    pub fn attach(path: &Path) -> Result<Self, String> {
        let library = unsafe { libloading::Library::new(path) }
            .map_err(|e| format!("failed to load FFGL library {}: {e}", path.display()))?;
        let plug_main: FfPlugMainFn = *unsafe { library.get::<FfPlugMainFn>(b"plugMain\0") }
            .map_err(|e| format!("missing plugMain symbol: {e}"))?;
        Self::from_plug_main(Some(library), plug_main)
    }

    pub fn from_symbol(plug_main: FfPlugMainFn) -> Result<Self, String> {
        Self::from_plug_main(None, plug_main)
    }

    fn from_plug_main(
        library: Option<libloading::Library>,
        plug_main: FfPlugMainFn,
    ) -> Result<Self, String> {
        let zero = FfMixed { uint_val: 0 };
        let info_ret = unsafe { plug_main(FF_GETINFO, zero, std::ptr::null_mut()) };
        if unsafe { info_ret.ptr_val.is_null() } {
            return Err("FF_GETINFO returned null".to_owned());
        }
        let info = unsafe { &*(info_ret.ptr_val as *const FfPluginInfoStruct) };
        let name_end = info
            .plugin_name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(info.plugin_name.len());
        let name = String::from_utf8_lossy(&info.plugin_name[..name_end])
            .trim()
            .to_owned();
        let unique_id = String::from_utf8_lossy(&info.plugin_unique_id).into_owned();

        let init_ret = unsafe { plug_main(FF_INITIALISE, zero, std::ptr::null_mut()) };
        if unsafe { init_ret.uint_val } as u32 == FF_FAIL {
            return Err("FF_INITIALISE returned FF_FAIL".to_owned());
        }

        let num_ret = unsafe { plug_main(FF_GETNUMPARAMETERS, zero, std::ptr::null_mut()) };
        let num_parameters = unsafe { num_ret.uint_val } as u32;

        Ok(Self {
            _library: library,
            plug_main,
            metadata: FfglPluginMetadata {
                api_major: info.api_major_version,
                api_minor: info.api_minor_version,
                unique_id,
                name,
                plugin_type: info.plugin_type,
                num_parameters,
            },
            initialized: true,
        })
    }

    pub fn parameter_name(&self, index: u32) -> Option<String> {
        let ret = unsafe {
            (self.plug_main)(
                FF_GETPARAMETERNAME,
                FfMixed {
                    uint_val: index as usize,
                },
                std::ptr::null_mut(),
            )
        };
        let ptr = unsafe { ret.ptr_val } as *const c_char;
        if ptr.is_null() {
            None
        } else {
            Some(
                unsafe { CStr::from_ptr(ptr) }
                    .to_string_lossy()
                    .into_owned(),
            )
        }
    }

    /// Process an RGBA32 frame through `FF_INSTANTIATE` -> `FF_PROCESSFRAME` -> `FF_DEINSTANTIATE`.
    pub fn process_frame_rgba8(
        &self,
        pixels: &mut [u8],
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| "FFGL dimensions overflow".to_owned())?;
        if pixels.len() != expected {
            return Err("FFGL pixel buffer length mismatch".to_owned());
        }
        let mut vinfo = FfVideoInfoStruct {
            frame_width: width,
            frame_height: height,
            bit_depth: 2, // 32-bit RGBA
            orientation: 1,
        };
        let inst = unsafe {
            (self.plug_main)(
                FF_INSTANTIATE,
                FfMixed {
                    ptr_val: (&mut vinfo as *mut FfVideoInfoStruct).cast(),
                },
                std::ptr::null_mut(),
            )
        };
        let inst_id = unsafe { inst.ptr_val };
        if inst_id.is_null() || inst_id as usize == FF_FAIL as usize {
            return Err("FF_INSTANTIATE failed".to_owned());
        }

        let proc_ret = unsafe {
            (self.plug_main)(
                FF_PROCESSFRAME,
                FfMixed {
                    ptr_val: pixels.as_mut_ptr().cast(),
                },
                inst_id,
            )
        };
        let _ = unsafe { (self.plug_main)(FF_DEINSTANTIATE, FfMixed { uint_val: 0 }, inst_id) };
        if unsafe { proc_ret.uint_val } as u32 == FF_FAIL {
            return Err("FF_PROCESSFRAME returned FF_FAIL".to_owned());
        }
        Ok(())
    }
}

impl Drop for FfglPluginInstance {
    fn drop(&mut self) {
        if self.initialized {
            let _ = unsafe {
                (self.plug_main)(
                    FF_DEINITIALISE,
                    FfMixed { uint_val: 0 },
                    std::ptr::null_mut(),
                )
            };
            self.initialized = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static MOCK_INFO: FfPluginInfoStruct = FfPluginInfoStruct {
        api_major_version: 2,
        api_minor_version: 1,
        plugin_unique_id: *b"KGR1",
        plugin_name: *b"KagariFFGLTest\0\0",
        plugin_type: 0,
    };

    unsafe extern "C" fn mock_plug_main(
        code: u32,
        input: FfMixed,
        instance_id: *mut c_void,
    ) -> FfMixed {
        match code {
            FF_GETINFO => FfMixed {
                ptr_val: (&MOCK_INFO as *const FfPluginInfoStruct).cast_mut().cast(),
            },
            FF_INITIALISE | FF_DEINITIALISE | FF_DEINSTANTIATE => FfMixed {
                uint_val: FF_SUCCESS as usize,
            },
            FF_GETNUMPARAMETERS => FfMixed { uint_val: 1 },
            FF_GETPARAMETERNAME => FfMixed {
                ptr_val: c"Intensity".as_ptr().cast_mut().cast(),
            },
            FF_INSTANTIATE => FfMixed {
                ptr_val: 0x1234usize as *mut c_void,
            },
            FF_PROCESSFRAME => {
                if instance_id.is_null() {
                    return FfMixed {
                        uint_val: FF_FAIL as usize,
                    };
                }
                let ptr = unsafe { input.ptr_val } as *mut u8;
                if !ptr.is_null() {
                    unsafe {
                        *ptr = (*ptr).saturating_add(40);
                    }
                }
                FfMixed {
                    uint_val: FF_SUCCESS as usize,
                }
            }
            _ => FfMixed {
                uint_val: FF_FAIL as usize,
            },
        }
    }

    #[test]
    fn ffgl_c_abi_roundtrip_works() {
        let plugin = FfglPluginInstance::from_symbol(mock_plug_main).unwrap();
        assert_eq!(plugin.metadata.name, "KagariFFGLTest");
        assert_eq!(plugin.metadata.api_major, 2);
        assert_eq!(plugin.parameter_name(0).as_deref(), Some("Intensity"));

        let mut frame = vec![10u8, 20, 30, 255, 0, 0, 0, 255];
        plugin.process_frame_rgba8(&mut frame, 2, 1).unwrap();
        assert_eq!(frame[0], 50);
    }
}
