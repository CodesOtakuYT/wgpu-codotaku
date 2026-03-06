use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::Arc;
use vello::peniko::color::AlphaColor;
use vello::{AaConfig, RenderParams, RendererOptions};
use wgpu_codotaku_core::gpu::Gpu;
use wgpu_codotaku_core::surface::Surface;
use wgpu_codotaku_core::wgpu;

use wgpu_codotaku_winit::windows::Windows;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{WindowAttributes, WindowId};

struct Gfx {
    gpu: Gpu,
    renderer: vello::Renderer,
    texture_blitter: wgpu::util::TextureBlitter,
    render_targets: HashMap<WindowId, (wgpu::Texture, wgpu::TextureView)>,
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
            render_targets: HashMap::new(),
        })
    }

    fn create_target(gpu: &Gpu, width: u32, height: u32) -> (wgpu::Texture, wgpu::TextureView) {
        let target_texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            format: wgpu::TextureFormat::Rgba8Unorm,
            view_formats: &[],
        });
        let target_view = target_texture.create_view(&wgpu::TextureViewDescriptor::default());
        (target_texture, target_view)
    }

    fn prepare_target(
        &mut self,
        window_id: WindowId,
        width: u32,
        height: u32,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        match self.render_targets.entry(window_id) {
            Entry::Occupied(mut entry) => {
                let (texture, view) = entry.get();
                let size = texture.size();
                if size.width == width && size.height == height {
                    (texture.clone(), view.clone())
                } else {
                    let (texture, view) = Self::create_target(&self.gpu, width, height);
                    entry.insert((texture.clone(), view.clone()));
                    (texture, view)
                }
            }
            Entry::Vacant(entry) => {
                let (texture, view) = Self::create_target(&self.gpu, width, height);
                entry.insert((texture.clone(), view.clone()));
                (texture, view)
            }
        }
    }

    fn render(
        &mut self,
        window_id: WindowId,
        surface_texture: &wgpu::Texture,
        scene: &vello::Scene,
    ) -> anyhow::Result<()> {
        let surface_view = surface_texture.create_view(&Default::default());

        let (texture, view) =
            self.prepare_target(window_id, surface_texture.width(), surface_texture.height());

        self.renderer.render_to_texture(
            &self.gpu.device,
            &self.gpu.queue,
            scene,
            &view,
            &RenderParams {
                base_color: AlphaColor::WHITE,
                width: texture.width(),
                height: texture.height(),
                antialiasing_method: AaConfig::Area,
            },
        )?;

        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());

        self.texture_blitter
            .copy(&self.gpu.device, &mut encoder, &view, &surface_view);

        self.gpu.queue.submit(std::iter::once(encoder.finish()));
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
            vello::peniko::Fill::NonZero,
            vello::kurbo::Affine::IDENTITY,
            vello::peniko::Color::new([1.0, 0.0, 0.0, 1.0]),
            None,
            &vello::kurbo::Circle::new((200.0, 200.0), 100.0),
        );
        let mut scene2 = vello::Scene::default();
        scene2.fill(
            vello::peniko::Fill::NonZero,
            vello::kurbo::Affine::IDENTITY,
            vello::peniko::Color::new([0.0, 0.0, 1.0, 1.0]),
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
            self.gfx
                .as_mut()
                .unwrap()
                .render(
                    window_id,
                    &surface_texture.texture,
                    self.scenes.get(&window_id).unwrap(),
                )
                .unwrap();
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
    }
}

fn main() -> anyhow::Result<()> {
    let app = App::new();
    app.run()?;
    Ok(())
}
