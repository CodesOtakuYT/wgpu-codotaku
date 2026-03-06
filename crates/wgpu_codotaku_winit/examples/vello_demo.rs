use std::collections::HashMap;
use std::sync::Arc;
use vello::peniko::color::AlphaColor;
use vello::{peniko, AaConfig, RenderParams, RendererOptions};
use wgpu_codotaku_core::gpu::Gpu;
use wgpu_codotaku_core::surface::Surface;
use wgpu_codotaku_core::wgpu;

use wgpu_codotaku_core::texture_pool::TexturePool;
use wgpu_codotaku_winit::windows::Windows;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{WindowAttributes, WindowId};

struct Gfx {
    gpu: Gpu,
    renderer: vello::Renderer,
    texture_blitter: wgpu::util::TextureBlitter,
    pool: TexturePool,
}

impl Gfx {
    fn new(
        gpu: Gpu,
        renderer_options: RendererOptions,
        render_format: wgpu::TextureFormat,
    ) -> anyhow::Result<Gfx> {
        let renderer = vello::Renderer::new(&gpu.device, renderer_options)?;
        let texture_blitter = wgpu::util::TextureBlitter::new(&gpu.device, render_format);
        Ok(Self {
            gpu,
            renderer,
            texture_blitter,
            pool: Default::default(),
        })
    }

    fn render(
        &mut self,
        target: &wgpu::TextureView,
        encoder: &mut wgpu::CommandEncoder,
        scene: &vello::Scene,
        params: &RenderParams,
    ) -> anyhow::Result<()> {
        let intermediate_target = self.pool.request_2d(
            &self.gpu,
            params.width,
            params.height,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let target_view = intermediate_target.create_view(&wgpu::TextureViewDescriptor::default());

        self.renderer.render_to_texture(
            &self.gpu.device,
            &self.gpu.queue,
            scene,
            &target_view,
            params,
        )?;

        self.texture_blitter
            .copy(&self.gpu.device, encoder, &target_view, target);

        Ok(())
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
        vello::util::RenderContext::new();
        let instance = wgpu::Instance::default();

        Self {
            instance,
            gfx: None,
            windows: Windows::default(),
            scenes: HashMap::new(),
        }
    }

    pub fn create_window(
        &mut self,
        event_loop: &ActiveEventLoop,
        attributes: WindowAttributes,
    ) -> anyhow::Result<WindowId> {
        let window = Arc::new(event_loop.create_window(attributes)?);
        let window_id = window.id();
        self.windows.add(
            window.clone(),
            Surface::new(
                self.gfx.as_ref().unwrap().gpu.clone(),
                window,
                Default::default(),
            )?,
        );
        Ok(window_id)
    }

    pub fn start(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let window = Arc::new(event_loop.create_window(WindowAttributes::default())?);
        let primary_window = window.id();
        let raw_surface = self.instance.create_surface(window.clone())?;
        let gpu = pollster::block_on(Gpu::default_with_compatible_surface(
            self.instance.clone(),
            &raw_surface,
        ))?;
        let surface = Surface::from_raw(gpu.clone(), raw_surface, Default::default());
        let surface_format = surface.format();
        self.windows.add(window, surface);
        let gfx = Gfx::new(gpu.clone(), Default::default(), surface_format)?;
        self.gfx = Some(gfx);
        let secondary_window = self.create_window(event_loop, Default::default())?;

        let mut scene1 = vello::Scene::default();
        scene1.fill(
            peniko::Fill::NonZero,
            vello::kurbo::Affine::IDENTITY,
            peniko::Color::new([1.0, 0.0, 0.0, 1.0]),
            None,
            &vello::kurbo::Circle::new((200.0, 200.0), 100.0),
        );
        let mut scene2 = vello::Scene::default();
        scene2.fill(
            peniko::Fill::NonZero,
            vello::kurbo::Affine::IDENTITY,
            peniko::Color::new([0.0, 0.0, 1.0, 1.0]),
            None,
            &vello::kurbo::Circle::new((200.0, 200.0), 100.0),
        );
        self.scenes.insert(primary_window, scene1);
        self.scenes.insert(secondary_window, scene2);
        Ok(())
    }

    pub fn resume(&mut self, _event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.windows
            .create_surfaces(&self.gfx.as_ref().unwrap().gpu, |_id| Default::default())?;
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

    fn redraw_window(&mut self, window_id: WindowId) {
        if let Some((window, surface)) = self.windows.get(window_id) {
            let surface_texture = surface.current_texture().unwrap();
            let surface_view = surface_texture.texture.create_view(&Default::default());

            let mut encoder = self
                .gfx
                .as_ref()
                .unwrap()
                .gpu
                .device
                .create_command_encoder(&Default::default());

            // The user (App) defines the parameters for this specific frame
            let params = RenderParams {
                base_color: AlphaColor::WHITE,
                width: surface_texture.texture.width(),
                height: surface_texture.texture.height(),
                antialiasing_method: AaConfig::Area,
            };

            self.gfx
                .as_mut()
                .unwrap()
                .render(
                    &surface_view,
                    &mut encoder,
                    self.scenes.get(&window_id).unwrap(),
                    &params,
                )
                .unwrap();

            // The App finishes and submits
            self.gfx
                .as_ref()
                .unwrap()
                .gpu
                .queue
                .submit([encoder.finish()]);
            window.pre_present_notify();
            surface_texture.present();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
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
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.pool.clear();
        }
    }
}

fn main() -> anyhow::Result<()> {
    let app = App::new();
    app.run()?;
    Ok(())
}
