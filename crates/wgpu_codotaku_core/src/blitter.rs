use crate::gpu::Gpu;
use crate::wgpu;
use std::collections::HashMap;

pub struct Blitter {
    pub gpu: Gpu,
    pub blitters: HashMap<wgpu::TextureFormat, wgpu::util::TextureBlitter>,
}

impl Blitter {
    pub fn new(gpu: Gpu) -> Self {
        Self {
            gpu,
            blitters: HashMap::new(),
        }
    }

    pub fn get_or_create(&mut self, format: wgpu::TextureFormat) -> &wgpu::util::TextureBlitter {
        self.blitters
            .entry(format)
            .or_insert_with(|| wgpu::util::TextureBlitter::new(&self.gpu.device, format))
    }

    pub fn blit(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        destination: &wgpu::TextureView,
    ) {
        let target_format = destination.texture().format();
        self.get_or_create(target_format);
        let blitter = self.blitters.get(&target_format).unwrap();
        blitter.copy(&self.gpu.device, encoder, source, destination);
    }

    pub fn clear(&mut self) {
        self.blitters.clear();
    }
}
