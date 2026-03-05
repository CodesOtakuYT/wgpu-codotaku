use crate::gpu::Gpu;

pub struct Surface<'window> {
    pub gpu: Gpu,
    pub surface: wgpu::Surface<'window>,
    pub configuration: wgpu::SurfaceConfiguration,
}

pub struct SurfaceInfo {
    pub configuration_selector:
        Box<dyn Fn(&wgpu::SurfaceCapabilities) -> wgpu::SurfaceConfiguration>,
}

impl Default for SurfaceInfo {
    fn default() -> Self {
        Self {
            configuration_selector: Box::new(|caps| {
                let base_format = caps
                    .formats
                    .iter()
                    .copied()
                    .find(|f| f.is_srgb())
                    .unwrap_or(caps.formats[0]);

                wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format: base_format,
                    width: 0,
                    height: 0,
                    present_mode: wgpu::PresentMode::AutoVsync,
                    alpha_mode: caps.alpha_modes[0],
                    view_formats: vec![base_format.add_srgb_suffix()],
                    desired_maximum_frame_latency: 2,
                }
            }),
        }
    }
}

impl<'window> Surface<'window> {
    pub fn new(
        gpu: Gpu,
        target: impl Into<wgpu::SurfaceTarget<'window>>,
        info: SurfaceInfo,
    ) -> Result<Self, wgpu::CreateSurfaceError> {
        let surface = gpu.instance.create_surface(target)?;
        let surface_capabilities = surface.get_capabilities(&gpu.adapter);
        let configuration = (info.configuration_selector)(&surface_capabilities);

        Ok(Self {
            gpu,
            surface,
            configuration,
        })
    }

    pub fn from_raw(gpu: Gpu, surface: wgpu::Surface<'window>, info: SurfaceInfo) -> Self {
        let surface_capabilities = surface.get_capabilities(&gpu.adapter);
        let configuration = (info.configuration_selector)(&surface_capabilities);

        Self {
            gpu,
            surface,
            configuration,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.configuration.width = width;
        self.configuration.height = height;
        self.surface
            .configure(&self.gpu.device, &self.configuration);
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.configuration
            .view_formats
            .first()
            .copied()
            .unwrap_or(self.configuration.format)
    }

    pub fn current_texture(&self) -> Result<wgpu::SurfaceTexture, wgpu::SurfaceError> {
        self.surface.get_current_texture()
    }
}
