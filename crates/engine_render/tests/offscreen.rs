//! Renders to a texture, reads it back, and checks where the triangle is.
//!
//! Runs on any adapter, including software Vulkan. Without one it reports itself as skipped.

use std::{
    any::Any,
    io::Write,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    thread::sleep,
    time::{Duration, Instant},
};

use bevy::{
    camera::{Hdr, RenderTarget, Viewport},
    core_pipeline::tonemapping::Tonemapping,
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
use engine_render::{EngineRenderPlugin, Triangle};

// Not square, so that a mistake in the aspect ratio shows. A row is 1024 bytes, which needs no
// padding when it is copied to a buffer.
const SIZE: UVec2 = UVec2::new(256, 128);
const DEADLINE: Duration = Duration::from_secs(60);

#[derive(Resource, Default)]
struct Pixels(Option<Vec<u8>>);

struct Offscreen {
    app: App,
    image: Handle<Image>,
    camera: Entity,
}

impl Offscreen {
    /// `None` if the machine has no graphics adapter.
    fn new() -> Option<Self> {
        // Bevy panics when it finds no adapter, and offers no way to ask first.
        let mut app = match catch_unwind(AssertUnwindSafe(build_app)) {
            Ok(app) => app,
            Err(panic) if is_missing_adapter(panic.as_ref()) => return None,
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
                Triangle::default(),
            ))
            .id();

        let mut offscreen = Self { app, image, camera };
        // The shader loads in the background, so the first frames have no triangle.
        let start = Instant::now();
        while offscreen.drawn_pixels().is_empty() {
            assert!(start.elapsed() < DEADLINE, "the triangle never appeared");
        }
        Some(offscreen)
    }

    fn camera(&mut self) -> EntityWorldMut<'_> {
        self.app.world_mut().entity_mut(self.camera)
    }

    /// The centre of every pixel that is not the clear colour, for the scene as it is now.
    fn drawn_pixels(&mut self) -> Vec<Vec2> {
        self.app.world_mut().resource_mut::<Pixels>().0 = None;
        // Not `ReadbackOnce`: it is removed at the start of an update, before it is extracted.
        let readback = self
            .app
            .world_mut()
            .spawn(Readback::texture(self.image.clone()))
            .observe(|event: On<ReadbackComplete>, mut pixels: ResMut<Pixels>| {
                pixels.0 = Some(event.data.clone());
            })
            .id();

        let start = Instant::now();
        let data = loop {
            self.app.update();
            if let Some(data) = self.app.world_mut().resource_mut::<Pixels>().0.take() {
                break data;
            }
            assert!(start.elapsed() < DEADLINE, "the readback never completed");
            sleep(Duration::from_millis(1));
        };

        self.app.world_mut().despawn(readback);

        assert_eq!(data.len(), (SIZE.x * SIZE.y * 4) as usize);
        data.as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, rgba)| rgba[..3] != [0, 0, 0])
            .map(|(index, _)| {
                let index = index as u32;
                UVec2::new(index % SIZE.x, index / SIZE.x).as_vec2() + 0.5
            })
            .collect()
    }

    fn assert_triangle_at(&mut self, position: Vec2, viewport: Rect) {
        self.camera().insert(Triangle { position });
        let pixels = self.drawn_pixels();
        let expected = viewport.min + (position * Vec2::new(0.5, -0.5) + 0.5) * viewport.size();

        assert!(!pixels.is_empty(), "nothing was drawn for {position}");
        let centroid = pixels.iter().sum::<Vec2>() / pixels.len() as f32;
        assert!(
            centroid.distance(expected) < 1.0,
            "drawn at {centroid}, not at {expected}"
        );

        // The shader's radius is a fifth of half the shorter side.
        let radius = viewport.size().min_element() * 0.1;
        let farthest = pixels
            .iter()
            .map(|pixel| pixel.distance(expected))
            .fold(0.0, f32::max);
        assert!(
            (radius - 2.0..radius + 1.0).contains(&farthest),
            "reaches {farthest} pixels from its centre, not {radius}"
        );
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
            .disable::<WinitPlugin>()
            // Keeps each update and its frame in step.
            .disable::<PipelinedRenderingPlugin>(),
    )
    .add_plugins(EngineRenderPlugin)
    .insert_resource(ClearColor(Color::BLACK))
    .init_resource::<Pixels>();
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

#[test]
fn triangle_is_only_where_it_was_told_to_be() {
    let Some(mut offscreen) = Offscreen::new() else {
        // Written directly, because the test harness hides `eprintln!` from a test that passes.
        writeln!(
            std::io::stderr(),
            "SKIPPED: triangle_is_only_where_it_was_told_to_be: no graphics adapter"
        )
        .expect("stderr is open");
        return;
    };

    let full = Rect::from_corners(Vec2::ZERO, SIZE.as_vec2());
    let positions = [
        Vec2::ZERO,
        Vec2::new(-0.7, 0.6),
        Vec2::new(0.7, 0.6),
        Vec2::new(-0.7, -0.6),
        Vec2::new(0.7, -0.6),
    ];
    for position in positions {
        offscreen.assert_triangle_at(position, full);
    }

    // Other pipeline variants: no multisampling, and a floating point target.
    offscreen.camera().insert(Msaa::Off);
    offscreen.assert_triangle_at(Vec2::new(0.5, 0.25), full);
    offscreen.camera().insert(Hdr);
    offscreen.assert_triangle_at(Vec2::new(-0.5, 0.25), full);
    offscreen.camera().remove::<Hdr>().insert(Msaa::Sample4);

    // Half of the target, as in a split screen.
    let viewport = Rect::new(128.0, 0.0, 256.0, 128.0);
    let mut camera = offscreen.camera();
    let mut settings = camera
        .get_mut::<Camera>()
        .expect("Camera3d requires Camera");
    settings.viewport = Some(Viewport {
        physical_position: viewport.min.as_uvec2(),
        physical_size: viewport.size().as_uvec2(),
        ..default()
    });
    offscreen.assert_triangle_at(Vec2::new(-0.5, -0.5), viewport);

    offscreen.camera().remove::<Triangle>();
    assert!(offscreen.drawn_pixels().is_empty());
}
