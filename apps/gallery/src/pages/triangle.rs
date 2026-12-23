//! A triangle, drawn by our renderer, that follows the mouse or the first touch.

use bevy::{camera::CameraUpdateSystems, prelude::*};
use engine_render::Triangle;

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Pointer>()
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Camera3d::default(), Triangle::default()));
        })
        .add_systems(
            PostUpdate,
            (track_pointer, follow_pointer)
                .chain()
                .after(CameraUpdateSystems),
        );
}

/// The mouse or the first touch, whichever moved last.
#[derive(Resource, Default)]
pub(super) struct Pointer {
    /// In logical pixels from the window's top left corner. `None` until the pointer first moves.
    position: Option<Vec2>,
    /// The finger being followed, so that a second one does not take over.
    finger: Option<u64>,
}

fn track_pointer(
    mut mouse: MessageReader<CursorMoved>,
    touches: Res<Touches>,
    mut pointer: ResMut<Pointer>,
) {
    if let Some(moved) = mouse.read().last() {
        pointer.position = Some(moved.position);
    }

    let touch = pointer
        .finger
        .and_then(|finger| touches.get_pressed(finger))
        .or_else(|| touches.iter_just_pressed().next());
    pointer.finger = touch.map(|touch| touch.id());
    if let Some(touch) = touch {
        pointer.position = Some(touch.position());
    }
}

/// Runs every frame, not only when the pointer moves, so that the triangle stays under a still
/// pointer while the window is resized.
fn follow_pointer(pointer: Res<Pointer>, mut triangles: Query<(&Camera, &mut Triangle)>) {
    let Some(pointer) = pointer.position else {
        return;
    };
    for (camera, mut triangle) in &mut triangles {
        // A minimized window has no size, which gives an error or a position that is not finite.
        if let Ok(position) = camera.viewport_to_ndc(pointer)
            && position.is_finite()
        {
            triangle.set_if_neq(Triangle { position });
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::{
        input::touch::{TouchInput, TouchPhase},
        prelude::*,
        render::{
            RenderPlugin,
            settings::{RenderCreation, WgpuSettings},
        },
        window::{PrimaryWindow, WindowResized, WindowResolution},
        winit::WinitPlugin,
    };
    use engine_render::Triangle;

    /// The gallery's triangle page in a window of this many physical pixels, without a GPU.
    struct Page {
        app: App,
        window: Entity,
    }

    impl Page {
        fn new(width: u32, height: u32, scale_factor: f32) -> Self {
            let mut app = App::new();
            app.add_plugins(
                DefaultPlugins
                    .set(RenderPlugin {
                        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                            backends: None,
                            ..default()
                        })),
                        ..default()
                    })
                    .set(WindowPlugin {
                        primary_window: Some(Window {
                            resolution: WindowResolution::new(width, height)
                                .with_scale_factor_override(scale_factor),
                            ..default()
                        }),
                        ..default()
                    })
                    .disable::<WinitPlugin>(),
            )
            .add_plugins(super::plugin);
            app.finish();
            app.cleanup();
            app.update();
            let window = app
                .world_mut()
                .query_filtered::<Entity, With<PrimaryWindow>>()
                .single(app.world())
                .expect("WindowPlugin spawns one primary window");
            Self { app, window }
        }

        fn mouse(&mut self, x: f32, y: f32) {
            self.app.world_mut().write_message(CursorMoved {
                window: self.window,
                position: Vec2::new(x, y),
                delta: None,
            });
        }

        fn touch(&mut self, id: u64, phase: TouchPhase, x: f32, y: f32) {
            self.app.world_mut().write_message(TouchInput {
                phase,
                position: Vec2::new(x, y),
                window: self.window,
                force: None,
                id,
            });
        }

        fn resize(&mut self, width: u32, height: u32) {
            let mut window = self
                .app
                .world_mut()
                .get_mut::<Window>(self.window)
                .expect("the window stays open");
            window.resolution.set_physical_resolution(width, height);
            let size = window.size();
            self.app.world_mut().write_message(WindowResized {
                window: self.window,
                width: size.x,
                height: size.y,
            });
        }

        #[track_caller]
        fn assert_triangle_at(&mut self, x: f32, y: f32) {
            self.app.update();
            let world = self.app.world_mut();
            let triangle = world
                .query::<&Triangle>()
                .single(world)
                .expect("the page has one triangle");
            let expected = Vec2::new(x, y);
            assert!(
                triangle.position.abs_diff_eq(expected, 1e-5),
                "{} is not {expected}",
                triangle.position
            );
        }
    }

    #[test]
    fn pointer_maps_to_clip_space_at_any_size_and_scale() {
        for (width, height, scale) in [
            (1280, 720, 1.0),
            (1600, 1200, 2.0),
            (1170, 2532, 3.0),
            (1000, 200, 1.25),
        ] {
            let mut page = Page::new(width, height, scale);
            let (right, bottom) = (width as f32 / scale, height as f32 / scale);

            page.assert_triangle_at(0.0, 0.0);
            page.mouse(0.0, 0.0);
            page.assert_triangle_at(-1.0, 1.0);
            page.mouse(right, bottom);
            page.assert_triangle_at(1.0, -1.0);
            page.mouse(right * 0.75, bottom * 0.25);
            page.assert_triangle_at(0.5, 0.5);
            page.touch(1, TouchPhase::Started, right * 0.25, bottom * 0.75);
            page.assert_triangle_at(-0.5, -0.5);
        }
    }

    #[test]
    fn triangle_stays_under_a_still_pointer_when_the_window_is_resized() {
        let mut page = Page::new(800, 600, 1.0);
        page.mouse(200.0, 150.0);
        page.assert_triangle_at(-0.5, 0.5);
        page.resize(400, 300);
        page.assert_triangle_at(0.0, 0.0);
    }

    #[test]
    fn a_window_without_a_size_leaves_the_triangle_in_place() {
        let mut page = Page::new(800, 600, 1.0);
        page.mouse(200.0, 150.0);
        page.assert_triangle_at(-0.5, 0.5);
        page.resize(0, 0);
        page.assert_triangle_at(-0.5, 0.5);
    }

    #[test]
    fn first_touch_leads_until_it_lifts() {
        let mut page = Page::new(400, 400, 1.0);
        page.mouse(100.0, 100.0);
        page.touch(7, TouchPhase::Started, 200.0, 200.0);
        page.assert_triangle_at(0.0, 0.0);

        page.touch(8, TouchPhase::Started, 0.0, 0.0);
        page.assert_triangle_at(0.0, 0.0);
        page.touch(8, TouchPhase::Moved, 400.0, 0.0);
        page.touch(7, TouchPhase::Moved, 300.0, 300.0);
        page.assert_triangle_at(0.5, -0.5);

        page.touch(7, TouchPhase::Ended, 300.0, 300.0);
        page.assert_triangle_at(0.5, -0.5);
        page.touch(8, TouchPhase::Moved, 0.0, 0.0);
        page.assert_triangle_at(0.5, -0.5);

        page.mouse(100.0, 100.0);
        page.assert_triangle_at(-0.5, 0.5);
    }
}
