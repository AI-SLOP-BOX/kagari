use super::*;

#[cfg(feature = "wgpu")]
#[test]
fn missing_gpu_retries_after_backoff() {
    let mut slot = SharedGpuRendererSlot::default();
    assert!(slot.initialization_due());
    for _ in 1..GPU_INIT_RETRY_EVERY {
        assert!(!slot.initialization_due());
    }
    assert!(slot.initialization_due());
}

#[test]
fn cancelled_preview_never_returns_a_partial_frame() {
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let job = ViewportPreviewJob {
        key: ViewportPreviewKey {
            revision: 1,
            media_revision: 0,
            frame: 0,
            width: 8,
            height: 8,
        },
        composition: Box::new(kagari_vfx::core::timeline::Composition::new(
            "cancelled_preview".into(),
            "Cancelled Preview".into(),
            8,
            8,
            24,
            1,
        )),
        cancel,
        color_management: "project".to_owned(),
        gamma: "2.2".to_owned(),
        hdr_enabled: false,
    };

    assert!(render_viewport_preview(&job, false).is_none());
}
