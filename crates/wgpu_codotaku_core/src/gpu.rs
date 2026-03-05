#[derive(Clone)]
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

pub struct GpuInfo<'a, 'b> {
    pub adapter_options: wgpu::RequestAdapterOptions<'a, 'b>,
    pub device_config: Box<dyn FnOnce(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static>>,
}

impl Default for GpuInfo<'_, '_> {
    fn default() -> Self {
        Self {
            adapter_options: wgpu::RequestAdapterOptions::default(),
            device_config: Box::new(|_| wgpu::DeviceDescriptor::default()),
        }
    }
}

#[derive(thiserror::Error, Debug)]
pub enum GpuError {
    #[error("{0}")]
    RequestAdapterError(#[from] wgpu::RequestAdapterError),
    #[error("{0}")]
    RequestDeviceError(#[from] wgpu::RequestDeviceError),
}

impl Gpu {
    pub async fn new(instance: wgpu::Instance, info: GpuInfo<'_, '_>) -> Result<Self, GpuError> {
        let adapter = instance.request_adapter(&info.adapter_options).await?;
        let device_descriptor = (info.device_config)(&adapter);
        let (device, queue) = adapter.request_device(&device_descriptor).await?;
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
        })
    }

    pub async fn default_with_compatible_surface(
        instance: wgpu::Instance,
        compatible_surface: &wgpu::Surface<'_>,
    ) -> Result<Self, GpuError> {
        Gpu::new(
            instance,
            GpuInfo {
                adapter_options: wgpu::RequestAdapterOptions {
                    compatible_surface: Some(compatible_surface),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .await
    }
}
