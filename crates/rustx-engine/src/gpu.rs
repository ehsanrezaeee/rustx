#![cfg(not(target_arch = "wasm32"))]
//! Direct native presentation. Failures return to the host's CPU recovery path.
use crate::Engine;
use std::{
    num::NonZeroUsize,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use vello::{
    wgpu::{
        self, util::TextureBlitter, Device, Queue, Surface, SurfaceConfiguration, Texture,
        TextureFormat, TextureView,
    },
    AaConfig, AaSupport, RenderParams, Renderer, RendererOptions,
};
use winit::{dpi::PhysicalSize, window::Window};

pub(crate) enum PresentError {
    Surface(wgpu::SurfaceError),
    Render(String),
}

impl std::fmt::Display for PresentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Surface(error) => error.fmt(f),
            Self::Render(error) => f.write_str(error),
        }
    }
}

fn create_target(width: u32, height: u32, device: &Device) -> (Texture, TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        format: TextureFormat::Rgba8Unorm,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

pub struct Gpu {
    device: Device,
    queue: Queue,
    renderer: Renderer,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    _target_texture: Texture,
    target_view: TextureView,
    blitter: TextureBlitter,
    lost: Arc<AtomicBool>,
}

impl Gpu {
    pub async fn new(window: Arc<Window>) -> Result<Self, String> {
        let wake = Arc::downgrade(&window);
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let preferred = wgpu::Backends::from_env().unwrap_or_else(|| {
            if cfg!(target_os = "windows") {
                wgpu::Backends::DX12
            } else {
                wgpu::Backends::PRIMARY
            }
        });
        let try_backend = |backends: wgpu::Backends, window: Arc<Window>| async move {
            let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
                backends,
                flags: wgpu::InstanceFlags::from_build_config().with_env(),
                backend_options: wgpu::BackendOptions::from_env_or_default(),
            });
            let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
            let adapter =
                wgpu::util::initialize_adapter_from_env_or_default(&instance, Some(&surface))
                    .await
                    .ok_or_else(|| "No compatible GPU adapter".to_owned())?;
            Ok::<_, String>((surface, adapter))
        };
        let (surface, adapter) = match try_backend(preferred, window.clone()).await {
            Ok(pair) => pair,
            Err(_) if cfg!(target_os = "windows") && std::env::var_os("WGPU_BACKEND").is_none() => {
                try_backend(wgpu::Backends::PRIMARY, window).await?
            }
            Err(err) => return Err(err),
        };

        let features =
            adapter.features() & (wgpu::Features::CLEAR_TEXTURE | wgpu::Features::PIPELINE_CACHE);
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: None,
                    required_features: features,
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::MemoryUsage,
                },
                None,
            )
            .await
            .map_err(|e| e.to_string())?;

        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .into_iter()
            .find(|it| matches!(it, TextureFormat::Rgba8Unorm | TextureFormat::Bgra8Unorm))
            .ok_or_else(|| "Unsupported surface format".to_owned())?;

        let config = SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 1,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let (target_texture, target_view) = create_target(width, height, &device);
        let blitter = TextureBlitter::new(&device, format);

        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        let wake_error = wake.clone();
        device.set_device_lost_callback(move |_, _| {
            flag.store(true, Ordering::Release);
            if let Some(w) = wake.upgrade() {
                w.request_redraw();
            }
        });
        let flag = lost.clone();
        device.on_uncaptured_error(Box::new(move |_| {
            flag.store(true, Ordering::Release);
            if let Some(w) = wake_error.upgrade() {
                w.request_redraw();
            }
        }));

        // Use a single shader compilation thread to avoid multiplying driver/naga compiler
        // heaps across every CPU core at startup.
        let renderer = Renderer::new(
            &device,
            RendererOptions {
                antialiasing_support: AaSupport::area_only(),
                num_init_threads: NonZeroUsize::new(1),
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;

        Ok(Self {
            device,
            queue,
            renderer,
            surface,
            config,
            _target_texture: target_texture,
            target_view,
            blitter,
            lost,
        })
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if !self.lost.load(Ordering::Acquire)
            && size.width > 0
            && size.height > 0
            && (self.config.width != size.width || self.config.height != size.height)
        {
            let (texture, view) = create_target(size.width, size.height, &self.device);
            self._target_texture = texture;
            self.target_view = view;
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn draw(&mut self, engine: &Engine) -> Result<(), String> {
        self.present(engine).map_err(|error| error.to_string())
    }

    pub(crate) fn present(&mut self, engine: &Engine) -> Result<(), PresentError> {
        if self.lost.load(Ordering::Acquire) {
            return Err(PresentError::Render("GPU device lost".into()));
        }
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                self.surface
                    .get_current_texture()
                    .map_err(PresentError::Surface)?
            }
            Err(e) => return Err(PresentError::Surface(e)),
        };
        self.renderer
            .render_to_texture(
                &self.device,
                &self.queue,
                &engine.scene,
                &self.target_view,
                &RenderParams {
                    base_color: crate::color(engine.root_background()),
                    width: self.config.width,
                    height: self.config.height,
                    antialiasing_method: AaConfig::Area,
                },
            )
            .map_err(|e| PresentError::Render(e.to_string()))?;
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.blitter.copy(
            &self.device,
            &mut enc,
            &self.target_view,
            &frame.texture.create_view(&Default::default()),
        );
        self.queue.submit([enc.finish()]);
        frame.present();
        Ok(())
    }
}
