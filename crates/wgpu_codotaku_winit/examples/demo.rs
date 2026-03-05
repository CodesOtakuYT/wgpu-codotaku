use std::sync::Arc;
use wgpu_codotaku_core::gpu::Gpu;
use wgpu_codotaku_core::surface::Surface;
use wgpu_codotaku_core::wgpu;
use wgpu_codotaku_winit::windows::Windows;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{WindowAttributes, WindowId};

struct App {
    instance: wgpu::Instance,
    gpu: Option<Gpu>,
    windows: Windows,
}

impl App {
    pub fn new() -> Self {
        let instance = wgpu::Instance::default();
        Self {
            instance,
            gpu: None,
            windows: Windows::default(),
        }
    }

    pub fn start(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let window = Arc::new(event_loop.create_window(WindowAttributes::default())?);
        let surface = self.instance.create_surface(window.clone())?;
        let gpu = pollster::block_on(Gpu::default_with_compatible_surface(
            self.instance.clone(),
            &surface,
        ))?;
        self.windows.add(
            window,
            Surface::from_raw(gpu.clone(), surface, Default::default()),
        );
        self.gpu = Some(gpu);
        Ok(())
    }

    pub fn resume(&mut self, _event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.windows
            .create_surfaces(self.gpu.as_ref().unwrap(), |_id| Default::default())?;
        Ok(())
    }

    pub fn run(mut self) -> anyhow::Result<()> {
        let event_loop = EventLoop::new()?;
        event_loop.run_app(&mut self)?;
        Ok(())
    }

    fn should_exit(&self) -> bool {
        self.windows.len() == 1
    }

    fn redraw_window(&self, window_id: WindowId) {
        if let Some((window, surface)) = self.windows.get(window_id) {
            let texture = surface.current_texture().unwrap();
            window.pre_present_notify();
            texture.present();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            self.resume(event_loop).unwrap();
        } else {
            self.start(event_loop).unwrap();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::Resized(size) => self.windows.resize(window_id, size),
            WindowEvent::CloseRequested => {
                if self.should_exit() {
                    event_loop.exit();
                } else {
                    self.windows.remove(window_id);
                }
            }
            WindowEvent::RedrawRequested => self.redraw_window(window_id),
            _ => {}
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.windows.clear_surfaces();
    }
}

fn main() -> anyhow::Result<()> {
    let app = App::new();
    app.run()?;
    Ok(())
}
