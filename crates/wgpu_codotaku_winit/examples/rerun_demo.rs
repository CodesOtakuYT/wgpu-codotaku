use macaw::{IsoTransform, Vec3};
use re_renderer::view_builder::{Projection, TargetConfiguration};
use re_renderer::{
    Color32, LineDrawableBuilder, RenderConfig, RenderContext, Rgba, Size, ViewBuilder,
};
use std::sync::Arc;
use wgpu_codotaku_core::{
    gpu::Gpu,
    surface::Surface,
    wgpu::{self, TextureFormat},
};
use wgpu_codotaku_winit::windows::Windows;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{WindowAttributes, WindowId},
};

struct App {
    instance: wgpu::Instance,
    gpu: Option<Gpu>,
    windows: Windows,
    render_ctx: Option<RenderContext>,
    start_time: std::time::Instant,
}

impl App {
    pub fn new() -> Self {
        Self {
            instance: wgpu::Instance::default(),
            gpu: None,
            windows: Windows::default(),
            render_ctx: None,
            start_time: std::time::Instant::now(),
        }
    }

    fn render(&mut self, id: WindowId) {
        let (Some(gpu), Some(ctx)) = (&self.gpu, &mut self.render_ctx) else {
            return;
        };
        let Some((window, surface)) = self.windows.get(id) else {
            return;
        };

        let Ok(output) = surface.current_texture() else {
            return;
        };
        let view = output.texture.create_view(&Default::default());
        let size = window.inner_size();
        let t = self.start_time.elapsed().as_secs_f32();

        ctx.begin_frame();

        let mut vb = ViewBuilder::new(
            ctx,
            TargetConfiguration {
                resolution_in_pixel: [size.width, size.height],
                view_from_world: IsoTransform::look_at_rh(
                    Vec3::new(t.cos() * 8., t.sin() * 8., 4.),
                    Vec3::ZERO,
                    Vec3::Z,
                )
                .unwrap(),
                projection_from_view: Projection::Perspective {
                    vertical_fov: 45.0f32.to_radians(),
                    near_plane_distance: 0.1,
                    aspect_ratio: size.width as f32 / size.height as f32,
                },
                ..Default::default()
            },
        )
        .unwrap();

        let mut lb = LineDrawableBuilder::new(ctx);
        lb.batch("axis")
            .add_segment(Vec3::ZERO, Vec3::X * 2.0)
            .color(Color32::RED)
            .radius(Size(0.05));
        lb.batch("axis")
            .add_segment(Vec3::ZERO, Vec3::Y * 2.0)
            .color(Color32::GREEN)
            .radius(Size(0.05));
        lb.batch("axis")
            .add_segment(Vec3::ZERO, Vec3::Z * 2.0)
            .color(Color32::BLUE)
            .radius(Size(0.05));

        vb.queue_draw(ctx, lb.into_draw_data().unwrap());
        let draw_cmd = vb.draw(ctx, Rgba::TRANSPARENT).unwrap();

        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            vb.composite(ctx, &mut pass);
        }

        gpu.queue.submit([draw_cmd, encoder.finish()]);
        output.present();
        ctx.before_submit();
        window.request_redraw();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(gpu) = &self.gpu {
            self.windows
                .create_surfaces(gpu, |_id| Default::default())
                .unwrap();
        } else {
            let window = Arc::new(
                event_loop
                    .create_window(WindowAttributes::default())
                    .unwrap(),
            );
            let surface_raw = self.instance.create_surface(window.clone()).unwrap();
            let gpu = pollster::block_on(Gpu::default_with_compatible_surface(
                self.instance.clone(),
                &surface_raw,
            ))
            .unwrap();

            let render_ctx = RenderContext::new(
                &gpu.adapter,
                gpu.device.clone(),
                gpu.queue.clone(),
                TextureFormat::Bgra8UnormSrgb,
                |caps| RenderConfig::best_for_device_caps(caps),
            )
            .unwrap();

            self.windows.add(
                window,
                Surface::from_raw(gpu.clone(), surface_raw, Default::default()),
            );
            self.gpu = Some(gpu);
            self.render_ctx = Some(render_ctx);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::Resized(size) => self.windows.resize(id, size),
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.render(id),
            _ => {}
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.windows.clear_surfaces();
    }
}

fn main() -> anyhow::Result<()> {
    let mut app = App::new();
    let event_loop = EventLoop::new()?;
    event_loop.run_app(&mut app)?;
    Ok(())
}
