use std::collections::HashMap;
use std::sync::Arc;
use wgpu_codotaku::core::gpu::Gpu;
use wgpu_codotaku::core::surface::Surface;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

struct App {
    instance: wgpu::Instance,
    gpu: Option<Gpu>,
    windows: HashMap<WindowId, Arc<Window>>,
    surfaces: HashMap<WindowId, Surface<'static>>,
}

impl App {
    pub fn new() -> Self {
        let instance = wgpu::Instance::default();
        Self {
            instance,
            gpu: None,
            windows: HashMap::new(),
            surfaces: HashMap::new(),
        }
    }

    pub fn start(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let window = Arc::new(event_loop.create_window(WindowAttributes::default())?);
        let temp_surface = self.instance.create_surface(window.clone())?;
        let gpu = pollster::block_on(Gpu::default_with_compatible_surface(
            self.instance.clone(),
            &temp_surface,
        ))?;
        self.gpu = Some(gpu);
        self.windows.insert(window.id(), window);
        self.resume(event_loop)?;
        Ok(())
    }

    pub fn resume(&mut self, _event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        if let Some(gpu) = self.gpu.as_ref() {
            self.surfaces
                .extend(self.windows.iter().map(|(&id, window)| {
                    (
                        id,
                        Surface::new(gpu.clone(), window.clone(), Default::default()).unwrap(),
                    )
                }));
        }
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
        let window = self.windows.get(&window_id).unwrap();
        let surface = self.surfaces.get(&window_id).unwrap();
        let texture = surface.current_texture().unwrap();
        window.pre_present_notify();
        texture.present();
    }

    fn remove_window(&mut self, window_id: WindowId) {
        self.surfaces.remove(&window_id);
        self.windows.remove(&window_id);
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
            WindowEvent::Resized(size) => self
                .surfaces
                .get_mut(&window_id)
                .unwrap()
                .resize(size.width, size.height),
            WindowEvent::CloseRequested => {
                if self.should_exit() {
                    event_loop.exit();
                } else {
                    self.remove_window(window_id);
                }
            }
            WindowEvent::RedrawRequested => {
                println!("Redraw");
                self.redraw_window(window_id);
            }
            _ => {}
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.surfaces.clear();
    }
}

fn main() -> anyhow::Result<()> {
    let app = App::new();
    app.run()?;
    Ok(())
}
