use crate::gpu::Gpu;
use mini_moka::sync::Cache;
use std::time::Duration;

pub struct TexturePoolConfig {
    pub theoretical_max_memory_bytes: u64,
    pub idle_timeout: Duration,
}

impl Default for TexturePoolConfig {
    fn default() -> Self {
        Self {
            theoretical_max_memory_bytes: 256 * 1024 * 1024,
            idle_timeout: Duration::from_secs(2),
        }
    }
}

pub struct TexturePool {
    textures: Cache<wgpu::TextureDescriptor<'static>, wgpu::Texture>,
}

impl Default for TexturePool {
    fn default() -> Self {
        TexturePool::new(TexturePoolConfig::default())
    }
}

impl TexturePool {
    pub fn new(config: TexturePoolConfig) -> Self {
        let textures = Cache::builder()
            .weigher(|_key, texture: &wgpu::Texture| {
                let bytes = texture
                    .format()
                    .theoretical_memory_footprint(texture.size());
                bytes.try_into().unwrap_or(u32::MAX)
            })
            .max_capacity(config.theoretical_max_memory_bytes)
            .time_to_idle(config.idle_timeout)
            .build();
        Self { textures }
    }

    pub fn request(&self, gpu: &Gpu, desc: wgpu::TextureDescriptor<'static>) -> wgpu::Texture {
        if let Some(texture) = self.textures.get(&desc) {
            texture
        } else {
            let texture = gpu.device.create_texture(&desc);
            self.textures.insert(desc, texture.clone());
            texture
        }
    }

    pub fn remove(&self, key: &wgpu::TextureDescriptor<'static>) {
        self.textures.invalidate(key);
    }

    pub fn clear(&self) {
        self.textures.invalidate_all();
    }

    pub fn theoretical_memory_usage(&self) -> u64 {
        self.textures.weighted_size()
    }

    pub fn count(&self) -> u64 {
        self.textures.entry_count()
    }

    pub fn request_2d(
        &self,
        gpu: &Gpu,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        usage: wgpu::TextureUsages,
    ) -> wgpu::Texture {
        let desc = wgpu::TextureDescriptor {
            label: Some("pooled_2d_texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        };
        self.request(gpu, desc)
    }
}
