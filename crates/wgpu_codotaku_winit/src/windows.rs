use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::Arc;
use wgpu_codotaku_core::gpu::Gpu;
use wgpu_codotaku_core::surface::{Surface, SurfaceInfo};
use wgpu_codotaku_core::wgpu::CreateSurfaceError;
use winit::dpi::PhysicalSize;
use winit::window::{Window, WindowId};

#[derive(Default)]
pub struct Windows {
    windows: HashMap<WindowId, Arc<Window>>,
    surfaces: HashMap<WindowId, Surface<'static>>,
}

impl Windows {
    pub fn add_window(&mut self, window: Arc<Window>) {
        self.windows.insert(window.id(), window);
    }

    pub fn add_surface(&mut self, window_id: WindowId, surface: Surface<'static>) {
        self.surfaces.insert(window_id, surface);
    }

    pub fn remove_window(&mut self, id: WindowId) {
        self.windows.remove(&id);
    }
    pub fn remove_surface(&mut self, window_id: WindowId) {
        self.surfaces.remove(&window_id);
    }

    pub fn add(&mut self, window: Arc<Window>, surface: Surface<'static>) {
        self.add_surface(window.id(), surface);
        self.add_window(window);
    }

    pub fn remove(&mut self, id: WindowId) {
        self.remove_surface(id);
        self.remove_window(id);
    }

    pub fn create_surfaces(
        &mut self,
        gpu: &Gpu,
        surface_info: impl Fn(WindowId) -> SurfaceInfo,
    ) -> Result<(), CreateSurfaceError> {
        for (&id, window) in &self.windows {
            if let Entry::Vacant(entry) = self.surfaces.entry(id) {
                entry.insert(Surface::new(gpu.clone(), window.clone(), surface_info(id))?);
            }
        }
        Ok(())
    }

    pub fn clear_surfaces(&mut self) {
        self.surfaces.clear();
    }

    pub fn get(&'_ self, id: WindowId) -> Option<(&'_ Window, &'_ Surface<'_>)> {
        if let (Some(window), Some(surface)) = (self.windows.get(&id), self.surfaces.get(&id)) {
            Some((window, surface))
        } else {
            None
        }
    }

    pub fn get_mut(&mut self, id: WindowId) -> Option<(&Window, &mut Surface<'static>)> {
        let window = self.windows.get(&id)?;
        let surface = self.surfaces.get_mut(&id)?;

        Some((window, surface))
    }

    pub fn resize(&mut self, id: WindowId, size: PhysicalSize<u32>) {
        self.surfaces
            .get_mut(&id)
            .map(|s| s.resize(size.width, size.height));
    }

    pub fn iter(&self) -> impl Iterator<Item = (WindowId, &Arc<Window>, &Surface<'static>)> {
        self.surfaces
            .iter()
            .filter_map(|(id, surface)| self.windows.get(id).map(|window| (*id, window, surface)))
    }

    pub fn iter_windows(&self) -> impl Iterator<Item = (&WindowId, &Arc<Window>)> {
        self.windows.iter()
    }

    pub fn iter_surfaces(&'_ self) -> impl Iterator<Item = (&'_ WindowId, &'_ Surface<'_>)> {
        self.surfaces.iter()
    }

    pub fn len(&self) -> usize {
        self.windows.len()
    }
}
