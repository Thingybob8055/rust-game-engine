//! Renders to a texture, reads it back, and checks the pixels.
//!
//! Runs on any adapter, including software Vulkan. Without one, each test reports itself as
//! skipped.

mod meshes;
mod triangle;

use std::{
    any::Any,
    io::{self, Write},
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    sync::Mutex,
    thread::sleep,
    time::{Duration, Instant},
};

use bevy::{
    camera::RenderTarget,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    log::{
        LogPlugin,
        tracing_subscriber::{Layer, fmt},
    },
    prelude::*,
    render::{
        RenderPlugin,
        gpu_readback::{Readback, ReadbackComplete},
        pipelined_rendering::PipelinedRenderingPlugin,
        render_resource::{TextureFormat, TextureUsages},
        settings::{Backends, RenderCreation, WgpuFeatures, WgpuSettings, WgpuSettingsPriority},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use engine_render::EngineRenderPlugin;

// Not square, so that a mistake in the aspect ratio shows. A row is 1024 bytes, which needs no
// padding when it is copied to a buffer.
const SIZE: UVec2 = UVec2::new(256, 128);
const DEADLINE: Duration = Duration::from_secs(60);

/// Everything logged by every test in this process.
static LOG: Mutex<String> = Mutex::new(String::new());

struct LogWriter;

impl Write for LogWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        LOG.lock()
            .expect("no test panics while it writes")
            .push_str(&String::from_utf8_lossy(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Resource, Default)]
struct ReadPixels(Option<Vec<u8>>);

struct Pixels(Vec<u8>);

impl Pixels {
    fn at(&self, pixel: UVec2) -> [u8; 3] {
        let start = ((pixel.y * SIZE.x + pixel.x) * 4) as usize;
        [self.0[start], self.0[start + 1], self.0[start + 2]]
    }
}

struct Offscreen {
    app: App,
    image: Handle<Image>,
    camera: Entity,
}

impl Offscreen {
    /// `None`, and a note that `test` was skipped, if the machine has no graphics adapter.
    fn new(test: &str) -> Option<Self> {
        // Bevy panics when it finds no adapter, and offers no way to ask first.
        let mut app = match catch_unwind(AssertUnwindSafe(build_app)) {
            Ok(app) => app,
            Err(panic) if is_missing_adapter(panic.as_ref()) => {
                // Written directly, because the test harness hides `eprintln!` from a test that
                // passes.
                writeln!(io::stderr(), "SKIPPED: {test}: no graphics adapter")
                    .expect("stderr is open");
                return None;
            }
            Err(panic) => resume_unwind(panic),
        };

        let mut image =
            Image::new_target_texture(SIZE.x, SIZE.y, TextureFormat::Rgba8UnormSrgb, None);
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        let camera = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                RenderTarget::Image(image.clone().into()),
                Tonemapping::None,
                DebandDither::Disabled,
            ))
            .id();
        Some(Self { app, image, camera })
    }

    fn camera(&mut self) -> EntityWorldMut<'_> {
        self.app.world_mut().entity_mut(self.camera)
    }

    /// Shaders and assets load in the background, so the first frames lack them.
    fn update_until(&mut self, event: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < DEADLINE, "never happened: {event}");
            self.app.update();
            sleep(Duration::from_millis(1));
        }
    }

    /// The target, for the world as it is now.
    fn pixels(&mut self) -> Pixels {
        self.app.world_mut().resource_mut::<ReadPixels>().0 = None;
        // Not `ReadbackOnce`: it is removed at the start of an update, before it is extracted.
        let readback = self
            .app
            .world_mut()
            .spawn(Readback::texture(self.image.clone()))
            .observe(
                |event: On<ReadbackComplete>, mut pixels: ResMut<ReadPixels>| {
                    pixels.0 = Some(event.data.clone());
                },
            )
            .id();

        let start = Instant::now();
        let data = loop {
            self.app.update();
            if let Some(data) = self.app.world_mut().resource_mut::<ReadPixels>().0.take() {
                break data;
            }
            assert!(start.elapsed() < DEADLINE, "the readback never completed");
            sleep(Duration::from_millis(1));
        };

        self.app.world_mut().despawn(readback);
        assert_eq!(data.len(), (SIZE.x * SIZE.y * 4) as usize);
        Pixels(data)
    }
}

fn build_app() -> App {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(RenderPlugin {
                // Exactly what every WebGPU browser guarantees.
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                    backends: Some(Backends::PRIMARY),
                    priority: WgpuSettingsPriority::WebGPU,
                    features: WgpuFeatures::empty(),
                    ..default()
                })),
                synchronous_pipeline_compilation: true,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(AssetPlugin {
                file_path: "tests/assets".into(),
                ..default()
            })
            // Only the first app's logger is installed, and it serves every test.
            .set(LogPlugin {
                custom_layer: |_| {
                    Some(
                        fmt::layer()
                            .with_ansi(false)
                            .with_writer(|| LogWriter)
                            .boxed(),
                    )
                },
                ..default()
            })
            .disable::<WinitPlugin>()
            // Keeps each update and its frame in step.
            .disable::<PipelinedRenderingPlugin>(),
    )
    .add_plugins(EngineRenderPlugin)
    .insert_resource(ClearColor(Color::BLACK))
    .init_resource::<ReadPixels>();
    app.finish();
    app.cleanup();
    app
}

fn is_missing_adapter(panic: &(dyn Any + Send)) -> bool {
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied());
    message.is_some_and(|message| message.contains("Unable to find a GPU"))
}
