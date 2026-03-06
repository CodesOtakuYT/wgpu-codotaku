use std::collections::HashMap;
use std::sync::Arc;
use vello::peniko::color::AlphaColor;
use vello::{peniko, AaConfig, RenderParams, RendererOptions};
use wgpu_codotaku_core::gpu::Gpu;
use wgpu_codotaku_core::surface::Surface;
use wgpu_codotaku_core::wgpu;

// Assuming these are in your core crate now
use wgpu_codotaku_core::blitter::Blitter;
use wgpu_codotaku_core::texture_pool::TexturePool;

use wgpu_codotaku_winit::windows::Windows;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{WindowAttributes, WindowId};

/// The specialized renderer for Vello
struct VelloRenderer {
    gpu: Gpu,
    renderer: vello::Renderer,
}

impl VelloRenderer {
    fn new(gpu: Gpu, renderer_options: RendererOptions) -> anyhow::Result<Self> {
        let renderer = vello::Renderer::new(&gpu.device, renderer_options)?;
        Ok(Self { gpu, renderer })
    }

    /// Pure producer: Draws a scene into a pooled texture and returns the view
    fn render(
        &mut self,
        pool: &TexturePool,
        scene: &vello::Scene,
        params: &RenderParams,
    ) -> anyhow::Result<wgpu::TextureView> {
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

/// Orchestrator for all GPU-related state
struct Gfx {
    gpu: Gpu,
    vello: VelloRenderer,
    pool: TexturePool,
    blitter: Blitter,
}

impl Gfx {
    fn new(gpu: Gpu) -> anyhow::Result<Self> {
        let vello = VelloRenderer::new(gpu.clone(), Default::default())?;
        let pool = TexturePool::new(gpu.clone(), Default::default());
        let blitter = Blitter::new(gpu.clone());

        Ok(Self {
            gpu,
            vello,
            pool,
            blitter,
        })
    }
}

struct App {
    instance: wgpu::Instance,
    windows: Windows,
    gfx: Option<Gfx>,
    scenes: HashMap<WindowId, vello::Scene>,
}

impl App {
    pub fn new() -> Self {
        let instance = wgpu::Instance::default();
        Self {
            instance,
            gfx: None,
            windows: Windows::default(),
            scenes: HashMap::new(),
        }
    }

    fn redraw_window(&mut self, window_id: WindowId) {
        let gfx = self.gfx.as_mut().unwrap();

        if let Some((window, surface)) = self.windows.get(window_id) {
            let surface_texture = surface.current_texture().unwrap();
            let surface_view = surface_texture.texture.create_view(&Default::default());

            let mut encoder = gfx.gpu.device.create_command_encoder(&Default::default());

            let params = RenderParams {
                base_color: AlphaColor::WHITE,
                width: surface_texture.texture.width(),
                height: surface_texture.texture.height(),
                antialiasing_method: AaConfig::Area,
            };

            // 1. Render the Vello scene to a pooled texture
            let vello_view = gfx
                .vello
                .render(&gfx.pool, self.scenes.get(&window_id).unwrap(), &params)
                .unwrap();

            // 2. Blit that pooled texture to the actual window surface
            gfx.blitter.blit(&mut encoder, &vello_view, &surface_view);

            gfx.gpu.queue.submit([encoder.finish()]);
            window.pre_present_notify();
            surface_texture.present();
        }
    }

    // --- Window/Surface Lifecycle ---

    pub fn start(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let window = Arc::new(event_loop.create_window(WindowAttributes::default())?);
        let primary_id = window.id();
        let raw_surface = self.instance.create_surface(window.clone())?;

        let gpu = pollster::block_on(Gpu::default_with_compatible_surface(
            self.instance.clone(),
            &raw_surface,
        ))?;

        let surface = Surface::from_raw(gpu.clone(), raw_surface, Default::default());
        self.windows.add(window, surface);

        // Initialize the consolidated Gfx state
        let gfx = Gfx::new(gpu)?;
        self.gfx = Some(gfx);

        // Setup a secondary window to test multi-window support
        let secondary_id = self.create_window(
            event_loop,
            WindowAttributes::default().with_title("Secondary"),
        )?;

        self.setup_scenes(primary_id, secondary_id);
        Ok(())
    }

    fn setup_scenes(&mut self, id1: WindowId, id2: WindowId) {
        let mut s1 = vello::Scene::default();
        s1.fill(
            peniko::Fill::NonZero,
            vello::kurbo::Affine::IDENTITY,
            peniko::Color::new([1.0, 0.0, 0.0, 1.0]),
            None,
            &vello::kurbo::Circle::new((200.0, 200.0), 100.0),
        );

        let mut s2 = vello::Scene::default();
        s2.fill(
            peniko::Fill::NonZero,
            vello::kurbo::Affine::IDENTITY,
            peniko::Color::new([0.0, 0.0, 1.0, 1.0]),
            None,
            &vello::kurbo::Circle::new((200.0, 200.0), 100.0),
        );

        self.scenes.insert(id1, s1);
        self.scenes.insert(id2, s2);
    }

    pub fn create_window(
        &mut self,
        event_loop: &ActiveEventLoop,
        attr: WindowAttributes,
    ) -> anyhow::Result<WindowId> {
        let window = Arc::new(event_loop.create_window(attr)?);
        let id = window.id();
        let gpu = self.gfx.as_ref().unwrap().gpu.clone();
        self.windows.add(
            window.clone(),
            Surface::new(gpu, window, Default::default())?,
        );
        Ok(id)
    }

    pub fn run(mut self) -> anyhow::Result<()> {
        let event_loop = EventLoop::new()?;
        event_loop.run_app(&mut self)?;
        Ok(())
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            self.windows
                .create_surfaces(&self.gfx.as_ref().unwrap().gpu, |_| Default::default())
                .unwrap();
        } else {
            self.start(event_loop).unwrap();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::Resized(size) => self.windows.resize(id, size),
            WindowEvent::CloseRequested => {
                if self.windows.len() <= 1 {
                    event_loop.exit();
                } else {
                    self.windows.remove(id);
                }
            }
            WindowEvent::RedrawRequested => self.redraw_window(id),
            _ => {}
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.windows.clear_surfaces();
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.pool.clear();
            gfx.blitter.clear();
        }
    }
}

fn main() -> anyhow::Result<()> {
    App::new().run()
}
