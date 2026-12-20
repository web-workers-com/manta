//! The GPU renderer of the UI tests.
//!
//! Every harness has its own wgpu device. The tests run in parallel, and
//! creating several devices at the same moment crashes the test process on
//! Windows now and then (an access violation inside the graphics stack,
//! with Vulkan and with DirectX 12). So devices are created one at a time;
//! rendering itself stays parallel.

use std::sync::Mutex;

static CREATE: Mutex<()> = Mutex::new(());

/// A fresh render state, like `egui_kittest::wgpu::create_render_state`.
/// Panics without a usable adapter (the callers catch that to skip).
pub fn render_state() -> egui_wgpu::RenderState {
    let _one_at_a_time = CREATE.lock().unwrap_or_else(|e| e.into_inner());
    egui_kittest::wgpu::create_render_state(
        egui_kittest::wgpu::default_wgpu_setup(),
        egui_wgpu::RendererOptions::PREDICTABLE,
    )
}

/// For `HarnessBuilder::renderer`, in place of `.wgpu()`.
pub fn renderer() -> egui_kittest::wgpu::WgpuTestRenderer {
    egui_kittest::wgpu::WgpuTestRenderer::from_render_state(render_state())
}
