use vello::{RenderParams, RendererOptions};
use wgpu_codotaku_core::gpu::Gpu;
use wgpu_codotaku_core::texture_pool::TexturePool;
use wgpu_codotaku_core::wgpu;

pub struct VelloRenderer {
    pub gpu: Gpu,
    pub renderer: vello::Renderer,
}

impl VelloRenderer {
    pub fn new(gpu: Gpu, renderer_options: RendererOptions) -> Result<Self, vello::Error> {
        let renderer = vello::Renderer::new(&gpu.device, renderer_options)?;
        Ok(Self { gpu, renderer })
    }

    pub fn render(
        &mut self,
        pool: &TexturePool,
        scene: &vello::Scene,
        params: &RenderParams,
    ) -> Result<wgpu::TextureView, vello::Error> {
        let intermediate_target = pool.request_2d(
            params.width,
            params.height,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let target_view = intermediate_target.create_view(&Default::default());

        self.renderer.render_to_texture(
            &self.gpu.device,
            &self.gpu.queue,
            scene,
            &target_view,
            params,
        )?;

        Ok(target_view)
    }
}
