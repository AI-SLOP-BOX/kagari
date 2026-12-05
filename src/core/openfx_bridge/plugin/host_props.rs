//! Host-side OpenFX clip property sets, RoD bounds, and image memory allocation.

use super::super::properties::{register_property_set_handle, OfxPropertySet};
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

thread_local! {
    /// Pixel dimensions and frame rate of the frame currently being rendered
    /// through the OpenFX bridge. `clipGetRegionOfDefinition` and the clip
    /// property sets report these instead of hardcoded 1920×1080 / 30 fps, so
    /// plugins see the real composition.
    static CURRENT_RENDER_CONTEXT: Cell<RenderContext> =
        const { Cell::new(RenderContext { width: 1920.0, height: 1080.0, fps: 30.0, pixel_aspect: 1.0, frame: 0.0 }) };
}

#[derive(Clone, Copy)]
pub(crate) struct RenderContext {
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) fps: f64,
    pub(crate) pixel_aspect: f64,
    /// Frame time currently being rendered; `ofx_clip_get_image` rejects
    /// fetches for other times because the host only holds this one frame.
    pub(crate) frame: f64,
}

/// RAII guard installing the active render context for the OpenFX host
/// suites; restores the previous values on drop.
pub(crate) struct OfxRenderDimsGuard {
    previous: RenderContext,
}

impl OfxRenderDimsGuard {
    pub(crate) fn install(
        width: u32,
        height: u32,
        fps: f64,
        pixel_aspect: f64,
        frame: f64,
    ) -> Self {
        let context = RenderContext {
            width: f64::from(width.max(1)),
            height: f64::from(height.max(1)),
            fps: if fps.is_finite() && fps > 0.0 {
                fps
            } else {
                30.0
            },
            pixel_aspect: if (0.1..=10.0).contains(&pixel_aspect) {
                pixel_aspect
            } else {
                1.0
            },
            frame: if frame.is_finite() { frame } else { 0.0 },
        };
        let previous = CURRENT_RENDER_CONTEXT.with(|c| c.replace(context));
        Self { previous }
    }
}

impl Drop for OfxRenderDimsGuard {
    fn drop(&mut self) {
        CURRENT_RENDER_CONTEXT.with(|c| c.set(self.previous));
    }
}

pub(crate) fn current_render_context() -> RenderContext {
    CURRENT_RENDER_CONTEXT.get()
}

struct OfxImageMemoryPool {
    allocations: HashMap<usize, Vec<u8>>,
}

static IMAGE_MEM_POOL: OnceLock<Mutex<OfxImageMemoryPool>> = OnceLock::new();

fn mem_pool() -> &'static Mutex<OfxImageMemoryPool> {
    IMAGE_MEM_POOL.get_or_init(|| {
        Mutex::new(OfxImageMemoryPool {
            allocations: HashMap::new(),
        })
    })
}

static CLIP_PROP_SETS: OnceLock<Mutex<HashMap<usize, usize>>> = OnceLock::new();

pub(crate) unsafe extern "C" fn host_clip_get_property_set(
    clip: *const c_void,
    prop_handle: *mut *mut OfxPropertySet,
) -> std::ffi::c_int {
    if prop_handle.is_null() {
        return 3; // kOfxStatErrBadHandle
    }
    let clip_id = clip as usize;
    let map = CLIP_PROP_SETS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    let ptr = *guard.entry(clip_id).or_insert_with(|| {
        let mut props = OfxPropertySet::new();
        props.set_string(
            "OfxImageEffectPropSupportedComponents",
            0,
            "OfxImageComponentRGBA",
        );
        props.set_string("OfxImageEffectPropComponents", 0, "OfxImageComponentRGBA");
        props.set_string("OfxImageEffectPropPixelDepth", 0, "OfxBitDepthByte");
        props.set_int("OfxImageClipPropConnected", 0, 1);
        // Pixel aspect and frame rate follow the render currently installing
        // its context (the guard wraps plugin.render, so clip handles created
        // during a render see the real composition values); 1.0 and 30 fps
        // remain the fallback defaults.
        let context = current_render_context();
        props.set_double(
            "OfxImageClipPropPixelAspectRatio",
            0,
            context.pixel_aspect,
        );
        props.set_double("OfxImageEffectPropFrameRate", 0, context.fps);
        let raw = Box::into_raw(Box::new(props));
        register_property_set_handle(raw);
        raw as usize
    });
    unsafe { *prop_handle = ptr as *mut OfxPropertySet };
    0
}

pub(crate) unsafe extern "C" fn host_clip_get_rod(
    _clip: *const c_void,
    _time: f64,
    bounds: *mut c_void,
) -> std::ffi::c_int {
    if bounds.is_null() {
        return 3;
    }
    let ctx = current_render_context();
    let rect = bounds.cast::<[f64; 4]>();
    unsafe {
        *rect = [0.0, 0.0, ctx.width, ctx.height];
    }
    0
}

pub(super) unsafe extern "C" fn host_image_memory_alloc(
    _instance_handle: *const c_void,
    n_bytes: usize,
    memory_handle: *mut *mut c_void,
) -> std::ffi::c_int {
    if memory_handle.is_null() || n_bytes == 0 || n_bytes > 512 * 1024 * 1024 {
        return 2; // kOfxStatErrMemory
    }
    let mut buf = vec![0u8; n_bytes];
    let ptr = buf.as_mut_ptr() as usize;
    let mut guard = mem_pool().lock().unwrap_or_else(|e| e.into_inner());
    guard.allocations.insert(ptr, buf);
    unsafe { *memory_handle = ptr as *mut c_void };
    0
}

pub(super) unsafe extern "C" fn host_image_memory_free(
    memory_handle: *mut c_void,
) -> std::ffi::c_int {
    if memory_handle.is_null() {
        return 3;
    }
    let mut guard = mem_pool().lock().unwrap_or_else(|e| e.into_inner());
    if guard
        .allocations
        .remove(&(memory_handle as usize))
        .is_some()
    {
        0
    } else {
        3
    }
}

pub(super) unsafe extern "C" fn host_image_memory_lock(
    memory_handle: *mut c_void,
    returned_ptr: *mut *mut c_void,
) -> std::ffi::c_int {
    if memory_handle.is_null() || returned_ptr.is_null() {
        return 3;
    }
    let guard = mem_pool().lock().unwrap_or_else(|e| e.into_inner());
    if guard.allocations.contains_key(&(memory_handle as usize)) {
        unsafe { *returned_ptr = memory_handle };
        0
    } else {
        3
    }
}

pub(super) unsafe extern "C" fn host_image_memory_unlock(
    _memory_handle: *mut c_void,
) -> std::ffi::c_int {
    0
}

static PARAM_PROP_MAP: OnceLock<Mutex<HashMap<String, usize>>> = OnceLock::new();
static PARAM_SET_PROP_HANDLE: OnceLock<usize> = OnceLock::new();

fn param_prop_ptr(name: &str, param_type: Option<&str>) -> *mut OfxPropertySet {
    let map = PARAM_PROP_MAP.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    let ptr = *guard.entry(name.to_owned()).or_insert_with(|| {
        let mut props = OfxPropertySet::new();
        props.set_string("OfxPropName", 0, name);
        if let Some(pt) = param_type {
            props.set_string("OfxParamPropType", 0, pt);
        }
        let raw = Box::into_raw(Box::new(props));
        register_property_set_handle(raw);
        raw as usize
    });
    ptr as *mut OfxPropertySet
}

pub(super) unsafe extern "C" fn host_get_param_set(
    image_effect: *const c_void,
    param_set: *mut *mut c_void,
) -> std::ffi::c_int {
    if param_set.is_null() {
        return 3;
    }
    let handle = if image_effect.is_null() {
        1usize as *mut c_void
    } else {
        image_effect as *mut c_void
    };
    unsafe { *param_set = handle };
    0
}

pub(super) unsafe extern "C" fn host_clip_define(
    _image_effect: *const c_void,
    name: *const std::ffi::c_char,
    property_set: *mut *mut OfxPropertySet,
) -> std::ffi::c_int {
    if property_set.is_null() {
        return 3;
    }
    let clip_name = unsafe { super::super::properties::cstr(name) }.unwrap_or("Source");
    let clip_handle = if clip_name == "Output" {
        2usize as *const c_void
    } else {
        1usize as *const c_void
    };
    unsafe { host_clip_get_property_set(clip_handle, property_set) }
}

pub(super) unsafe extern "C" fn host_param_set_get_property_set(
    _param_set: *const c_void,
    prop_handle: *mut *mut OfxPropertySet,
) -> std::ffi::c_int {
    if prop_handle.is_null() {
        return 3;
    }
    let ptr = *PARAM_SET_PROP_HANDLE.get_or_init(|| {
        let mut props = OfxPropertySet::new();
        props.set_string("OfxPropType", 0, "OfxTypeParameterSet");
        let raw = Box::into_raw(Box::new(props));
        register_property_set_handle(raw);
        raw as usize
    });
    unsafe { *prop_handle = ptr as *mut OfxPropertySet };
    0
}

pub(super) fn register_param_props(
    name: &str,
    param_type: &str,
    property_set: *mut *mut OfxPropertySet,
) {
    let ptr = param_prop_ptr(name, Some(param_type));
    if !property_set.is_null() {
        unsafe { *property_set = ptr };
    }
}

pub(super) unsafe extern "C" fn host_param_get_handle(
    _param_set: *const c_void,
    name: *const std::ffi::c_char,
    param: *mut *mut c_void,
    property_set: *mut *mut OfxPropertySet,
) -> std::ffi::c_int {
    if param.is_null() {
        return 3;
    }
    let Some(param_name) = (unsafe { super::super::properties::cstr(name) }) else {
        return 3;
    };
    let props_ptr = param_prop_ptr(param_name, None);
    unsafe { *param = props_ptr.cast::<c_void>() };
    if !property_set.is_null() {
        unsafe { *property_set = props_ptr };
    }
    0
}

pub(super) unsafe extern "C" fn host_param_get_property_set(
    param: *const c_void,
    prop_handle: *mut *mut OfxPropertySet,
) -> std::ffi::c_int {
    if param.is_null() || prop_handle.is_null() {
        return 3;
    }
    unsafe { *prop_handle = param as *mut OfxPropertySet };
    0
}

#[cfg(test)]
mod tests {
    use super::super::{kagari_fetch_suite, OfxImageEffectSuiteV1};
    use std::ffi::CString;

    #[test]
    fn openfx_host_clip_props_rod_and_memory_suite_work() {
        let suite_name = CString::new("OfxImageEffectSuite").unwrap();
        let suite_ptr = unsafe { kagari_fetch_suite(std::ptr::null_mut(), suite_name.as_ptr(), 1) }
            as *const OfxImageEffectSuiteV1;
        assert!(!suite_ptr.is_null());
        let suite = unsafe { &*suite_ptr };

        let mut props = std::ptr::null_mut();
        assert_eq!(
            unsafe { (suite.clip_get_property_set)(1usize as *const _, &mut props) },
            0
        );
        assert!(!props.is_null());
        let prop_ref = unsafe { &*props };
        assert_eq!(
            prop_ref.get_string("OfxImageEffectPropComponents", 0),
            Some("OfxImageComponentRGBA")
        );

        let mut rod = [0.0_f64; 4];
        assert_eq!(
            unsafe {
                (suite.clip_get_region_of_definition)(
                    1usize as *const _,
                    0.0,
                    rod.as_mut_ptr().cast(),
                )
            },
            0
        );
        assert_eq!(rod, [0.0, 0.0, 1920.0, 1080.0]);

        let mut handle = std::ptr::null_mut();
        assert_eq!(
            unsafe { (suite.image_memory_alloc)(std::ptr::null(), 256, &mut handle) },
            0
        );
        assert!(!handle.is_null());
        let mut locked = std::ptr::null_mut();
        assert_eq!(unsafe { (suite.image_memory_lock)(handle, &mut locked) }, 0);
        assert_eq!(locked, handle);
        assert_eq!(unsafe { (suite.image_memory_unlock)(handle) }, 0);
        assert_eq!(unsafe { (suite.image_memory_free)(handle) }, 0);

        let mut param_set = std::ptr::null_mut();
        assert_eq!(
            unsafe { (suite.get_param_set)(1usize as *const _, &mut param_set) },
            0
        );
        assert!(!param_set.is_null());

        let mut out_clip_props = std::ptr::null_mut();
        let out_name = CString::new("Output").unwrap();
        assert_eq!(
            unsafe {
                (suite.clip_define)(1usize as *const _, out_name.as_ptr(), &mut out_clip_props)
            },
            0
        );
        assert!(!out_clip_props.is_null());

        let param_suite_name = CString::new("OfxParamSuite").unwrap();
        let p_suite_ptr =
            unsafe { kagari_fetch_suite(std::ptr::null_mut(), param_suite_name.as_ptr(), 1) }
                as *const crate::core::openfx_bridge::OfxParamSuiteV1;
        let p_suite = unsafe { &*p_suite_ptr };
        let pt = CString::new("OfxParamTypeDouble").unwrap();
        let pn = CString::new("blur_radius").unwrap();
        let mut def_props = std::ptr::null_mut();
        assert_eq!(
            unsafe { (p_suite.param_define)(param_set, pt.as_ptr(), pn.as_ptr(), &mut def_props) },
            0
        );
        assert!(!def_props.is_null());
        let mut p_handle = std::ptr::null_mut();
        let mut get_props = std::ptr::null_mut();
        assert_eq!(
            unsafe {
                (p_suite.param_get_handle)(param_set, pn.as_ptr(), &mut p_handle, &mut get_props)
            },
            0
        );
        assert_eq!(def_props, get_props);
        let mut via_param = std::ptr::null_mut();
        assert_eq!(
            unsafe { (p_suite.param_get_property_set)(p_handle, &mut via_param) },
            0
        );
        assert_eq!(via_param, def_props);
        assert_eq!(
            unsafe { &*via_param }.get_string("OfxParamPropType", 0),
            Some("OfxParamTypeDouble")
        );
    }
}
