use std::f32::consts::PI;

use bevy::{
    asset::RenderAssetUsages,
    camera::{Exposure, Hdr, ScalingMode},
    gltf::GltfAssetLabel,
    prelude::*,
    render::{
        RenderApp,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
    world_serialization::WorldAssetRoot,
};
use engine_render::{Material, Material3d, MeshStats};

use crate::{LOG, Offscreen, Pixels, SIZE};

const BLACK: [u8; 3] = [0, 0, 0];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];
const MAGENTA: [u8; 3] = [255, 0, 255];

/// Pixels in a world unit, for the camera in [`Scene::new`].
const UNIT: f32 = 64.0;

/// A camera that looks along -Z at a plane of 4 by 2 units, and a light behind it that shows a
/// surface facing them in exactly its own colour.
struct Scene {
    offscreen: Offscreen,
    light: Entity,
}

impl Scene {
    fn new(test: &str) -> Option<Self> {
        let mut offscreen = Offscreen::new(test)?;
        offscreen.camera().insert((
            Transform::from_xyz(0.0, 0.0, 5.0),
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::Fixed {
                    width: SIZE.x as f32 / UNIT,
                    height: SIZE.y as f32 / UNIT,
                },
                ..OrthographicProjection::default_3d()
            }),
        ));
        let world = offscreen.app.world_mut();
        world.insert_resource(GlobalAmbientLight::NONE);
        let light = world
            .spawn(DirectionalLight {
                illuminance: PI / Exposure::default().exposure(),
                ..default()
            })
            .id();
        Some(Self { offscreen, light })
    }

    fn world(&mut self) -> &mut World {
        self.offscreen.app.world_mut()
    }

    /// Spawns `tests/assets/quads.gltf`: one unit quad each at x = -1, 0 and 1. Their textures are
    /// red, green, blue and white quarters, a missing file, and none.
    fn with_quads(mut self) -> Self {
        let scene = self
            .world()
            .resource::<AssetServer>()
            .load(GltfAssetLabel::Scene(0).from_asset("quads.gltf"));
        self.world().spawn(WorldAssetRoot(scene));
        self.offscreen
            .update_until("all quads are drawn", |offscreen| {
                stats(offscreen).draws == 3
            });
        self
    }

    fn spawn(&mut self, mesh: Mesh, material: Material, transform: Transform) -> Entity {
        let mesh = self.world().resource_mut::<Assets<Mesh>>().add(mesh);
        let material = self
            .world()
            .resource_mut::<Assets<Material>>()
            .add(material);
        self.world()
            .spawn((Mesh3d(mesh), Material3d(material), transform))
            .id()
    }

    /// The mesh of a named node of the glTF scene. glTF gives the name to its parent.
    fn quad(&mut self, name: &str) -> Entity {
        let world = self.world();
        world
            .query::<(&Name, &Children)>()
            .iter(world)
            .find(|(found, _)| found.as_str() == name)
            .map(|(_, children)| children[0])
            .expect("the scene has a node with this name")
    }

    /// Changes the asset, as a hot reload does.
    fn change<A: Asset>(&mut self, id: AssetId<A>, change: impl FnOnce(&mut A)) {
        let mut assets = self.world().resource_mut::<Assets<A>>();
        change(&mut assets.get_mut(id).expect("the asset is loaded"));
    }

    fn material_of(&mut self, entity: Entity) -> AssetId<Material> {
        self.world()
            .get::<Material3d>(entity)
            .expect("the entity has a material")
            .id()
    }

    fn wait_for_draws(&mut self, draws: usize) {
        self.offscreen
            .update_until(&format!("{draws} meshes are drawn"), |offscreen| {
                stats(offscreen).draws == draws
            });
    }

    /// Runs one frame and returns what it did.
    fn frame(&mut self) -> MeshStats {
        self.offscreen.app.update();
        stats(&self.offscreen)
    }

    fn pixels(&mut self) -> Pixels {
        self.offscreen.pixels()
    }
}

fn stats(offscreen: &Offscreen) -> MeshStats {
    *offscreen
        .app
        .sub_app(RenderApp)
        .world()
        .resource::<MeshStats>()
}

/// The colour of the pixel that covers this point of the plane.
fn at(pixels: &Pixels, x: f32, y: f32) -> [u8; 3] {
    let pixel = Vec2::new(x, -y) * UNIT + SIZE.as_vec2() / 2.0;
    pixels.at(pixel.as_uvec2())
}

#[track_caller]
fn assert_color(pixels: &Pixels, x: f32, y: f32, expected: [u8; 3]) {
    let found = at(pixels, x, y);
    assert!(
        found
            .iter()
            .zip(expected)
            .all(|(found, expected)| found.abs_diff(expected) <= 2),
        "({x}, {y}) is {found:?}, not {expected:?}"
    );
}

fn plain(base_color: Color) -> Material {
    Material {
        base_color,
        ..default()
    }
}

fn image(texel: [u8; 4]) -> Image {
    Image::new_fill(
        Extent3d::default(),
        TextureDimension::D2,
        &texel,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn quad() -> Mesh {
    Rectangle::new(1.0, 1.0).into()
}

#[test]
fn a_gltf_scene_has_its_textures_and_colours() {
    let Some(scene) = Scene::new("a_gltf_scene_has_its_textures_and_colours") else {
        return;
    };
    let mut scene = scene.with_quads();
    let pixels = scene.pixels();

    assert_color(&pixels, -1.25, 0.25, RED);
    assert_color(&pixels, -0.75, 0.25, GREEN);
    assert_color(&pixels, -1.25, -0.25, BLUE);
    assert_color(&pixels, -0.75, -0.25, WHITE);
    assert_color(&pixels, -0.44, 0.44, MAGENTA);
    assert_color(&pixels, -0.31, 0.44, BLACK);
    // glTF colours are linear: half is 188 in sRGB.
    assert_color(&pixels, 1.0, 0.0, [255, 188, 0]);
    assert_color(&pixels, 1.75, 0.0, BLACK);

    // The light goes, the ambient light stays.
    let light = scene.light;
    scene.world().entity_mut(light).insert(Visibility::Hidden);
    assert_color(&scene.pixels(), -0.75, -0.25, BLACK);
    let half = 0.5 / Exposure::default().exposure();
    scene.world().insert_resource(GlobalAmbientLight {
        brightness: half,
        ..default()
    });
    assert_color(&scene.pixels(), -0.75, -0.25, [188, 188, 188]);
}

#[test]
fn a_missing_texture_shows_a_checkerboard_and_logs_once() {
    let Some(mut scene) = Scene::new("a_missing_texture_shows_a_checkerboard_and_logs_once") else {
        return;
    };
    // No other test loads this file, because they share the log.
    let texture: Handle<Image> = scene.world().resource::<AssetServer>().load("absent.png");
    for (x, base_color) in [(-1.0, Color::WHITE), (1.0, Color::BLACK)] {
        let material = Material {
            base_color,
            base_color_texture: Some(texture.clone()),
            ..default()
        };
        scene.spawn(quad(), material, Transform::from_xyz(x, 0.0, 0.0));
    }
    scene.wait_for_draws(2);
    let pixels = scene.pixels();
    for x in [-1.0, 1.0] {
        assert_color(&pixels, x - 0.44, 0.44, MAGENTA);
        assert_color(&pixels, x - 0.31, 0.44, BLACK);
        assert_color(&pixels, x - 0.31, 0.31, MAGENTA);
    }

    for _ in 0..100 {
        scene.frame();
    }
    let log = LOG.lock().expect("no test panics while it writes").clone();
    let lines: Vec<_> = log
        .lines()
        .filter(|line| line.contains("absent.png"))
        .collect();
    assert_eq!(lines.len(), 1, "{lines:#?}");

    // The file turns up after all.
    scene
        .world()
        .resource_mut::<Assets<Image>>()
        .insert(&texture, image([0, 255, 0, 255]))
        .expect("the handle is alive");
    assert_color(&scene.pixels(), -1.0, 0.0, GREEN);
}

#[test]
fn only_changes_are_sent_to_the_gpu() {
    let Some(scene) = Scene::new("only_changes_are_sent_to_the_gpu") else {
        return;
    };
    let mut scene = scene.with_quads();
    let still = MeshStats {
        instances_uploaded: 0,
        draws: 3,
    };
    for _ in 0..10 {
        assert_eq!(scene.frame(), still);
    }

    // The camera and the light are not instances.
    scene
        .offscreen
        .camera()
        .insert(Transform::from_xyz(0.0, 0.5, 5.0));
    assert_eq!(scene.frame(), still);
    assert_color(&scene.pixels(), 1.0, -0.9, [255, 188, 0]);
    scene
        .offscreen
        .camera()
        .insert(Transform::from_xyz(0.0, 0.0, 5.0));
    assert_eq!(scene.frame(), still);

    let plain = scene.quad("Plain");
    scene
        .world()
        .entity_mut(plain)
        .insert(Transform::from_xyz(0.0, 0.5, 0.0));
    assert_eq!(scene.frame().instances_uploaded, 1);
    assert_eq!(scene.frame(), still);
    assert_color(&scene.pixels(), 1.0, 0.9, [255, 188, 0]);
    assert_color(&scene.pixels(), 1.0, -0.25, BLACK);

    // A mesh or material of its own is no change to the instance's data.
    let green = scene
        .world()
        .resource_mut::<Assets<Material>>()
        .add(self::plain(Color::srgb(0.0, 1.0, 0.0)));
    scene.world().entity_mut(plain).insert(Material3d(green));
    assert_eq!(scene.frame().instances_uploaded, 0);
    assert_color(&scene.pixels(), 1.0, 0.9, GREEN);

    let hidden = MeshStats {
        instances_uploaded: 0,
        draws: 2,
    };
    scene.world().entity_mut(plain).insert(Visibility::Hidden);
    assert_eq!(scene.frame(), hidden);
    assert_color(&scene.pixels(), 1.0, 0.9, BLACK);
    scene
        .world()
        .entity_mut(plain)
        .insert(Visibility::Inherited);
    assert_eq!(scene.frame(), still);

    scene.world().entity_mut(plain).remove::<Material3d>();
    assert_eq!(scene.frame(), hidden);
    let textured = scene.quad("Textured");
    scene.world().entity_mut(textured).despawn();
    assert_eq!(scene.frame().draws, 1);
    assert_color(&scene.pixels(), -1.25, 0.25, BLACK);

    // Takes a slot that is free again, and leaves the other instances alone.
    scene.spawn(
        quad(),
        self::plain(Color::WHITE),
        Transform::from_xyz(-1.0, 0.0, 0.0),
    );
    assert_eq!(scene.frame().instances_uploaded, 1);
    assert_eq!(scene.frame(), hidden);
    let pixels = scene.pixels();
    assert_color(&pixels, -1.25, 0.25, WHITE);
    assert_color(&pixels, -0.44, 0.44, MAGENTA);

    // More than the buffer had room for.
    for i in 0..100 {
        scene.spawn(
            quad(),
            self::plain(Color::WHITE),
            Transform::from_xyz(1.0, 0.0, -0.01 * i as f32),
        );
    }
    scene.frame();
    let grown = scene.frame();
    assert_eq!((grown.instances_uploaded, grown.draws), (0, 102));
    let pixels = scene.pixels();
    assert_color(&pixels, 1.0, 0.0, WHITE);
    assert_color(&pixels, -0.44, 0.44, MAGENTA);
}

#[test]
fn a_changed_asset_is_drawn_as_it_is_now() {
    let Some(mut scene) = Scene::new("a_changed_asset_is_drawn_as_it_is_now") else {
        return;
    };
    let entity = scene.spawn(quad(), plain(Color::WHITE), Transform::default());
    scene.wait_for_draws(1);
    assert_color(&scene.pixels(), 0.0, 0.0, WHITE);

    let material = scene.material_of(entity);
    scene.change(material, |material| {
        material.base_color = Color::srgb(1.0, 0.0, 0.0);
    });
    assert_color(&scene.pixels(), 0.0, 0.0, RED);

    let mesh = scene
        .world()
        .get::<Mesh3d>(entity)
        .expect("it has a mesh")
        .id();
    scene.change(mesh, |mesh| *mesh = Rectangle::new(3.0, 1.0).into());
    assert_color(&scene.pixels(), 1.25, 0.0, RED);

    let image = image([255, 255, 255, 255]);
    let image = scene.world().resource_mut::<Assets<Image>>().add(image);
    let texture = image.id();
    scene.change(material, |material| {
        material.base_color = Color::WHITE;
        material.base_color_texture = Some(image);
    });
    assert_color(&scene.pixels(), 0.0, 0.0, WHITE);
    scene.change(texture, |image| {
        image.data = Some(vec![0, 0, 255, 255]);
    });
    assert_color(&scene.pixels(), 0.0, 0.0, BLUE);
}

#[test]
fn the_nearest_front_face_is_drawn() {
    let Some(mut scene) = Scene::new("the_nearest_front_face_is_drawn") else {
        return;
    };
    let turned = Quat::from_rotation_y(PI);
    // In both orders, so that neither can pass by being drawn last.
    for (x, colors) in [(-1.5, [RED, GREEN]), (-0.5, [GREEN, RED])] {
        for (z, [r, g, b]) in [(1.0, colors[0]), (0.0, colors[1])] {
            scene.spawn(
                quad(),
                plain(Color::srgb_u8(r, g, b)),
                Transform::from_xyz(x, 0.5, z),
            );
        }
    }
    let one_sided = plain(Color::WHITE);
    let double_sided = Material {
        double_sided: true,
        ..one_sided.clone()
    };
    let mirror = Vec3::new(-1.0, 1.0, 1.0);
    scene.spawn(
        quad(),
        one_sided.clone(),
        Transform::from_xyz(0.5, 0.5, 0.0).with_rotation(turned),
    );
    scene.spawn(
        quad(),
        double_sided.clone(),
        Transform::from_xyz(1.5, 0.5, 0.0).with_rotation(turned),
    );
    scene.spawn(
        quad(),
        one_sided.clone(),
        Transform::from_xyz(-1.5, -0.5, 0.0).with_scale(mirror),
    );
    scene.spawn(
        quad(),
        one_sided,
        Transform::from_xyz(-0.5, -0.5, 0.0)
            .with_scale(mirror)
            .with_rotation(turned),
    );
    scene.spawn(
        quad(),
        double_sided,
        Transform::from_xyz(0.5, -0.5, 0.0)
            .with_scale(mirror)
            .with_rotation(turned),
    );
    // Without normals there is nothing to light, so the colour is drawn as it is.
    let mut flat = quad();
    flat.remove_attribute(Mesh::ATTRIBUTE_NORMAL);
    flat.remove_attribute(Mesh::ATTRIBUTE_UV_0);
    scene.spawn(
        flat,
        plain(Color::srgb(0.0, 0.0, 1.0)),
        Transform::from_xyz(1.5, -0.5, 0.0),
    );

    scene.wait_for_draws(10);

    // Other pipeline variants: no multisampling, and a floating point target.
    for variant in 0..3 {
        match variant {
            0 => {}
            1 => {
                scene.offscreen.camera().insert(Msaa::Off);
            }
            _ => {
                scene.offscreen.camera().insert(Hdr);
            }
        }
        let pixels = scene.pixels();
        assert_color(&pixels, -1.5, 0.5, RED);
        assert_color(&pixels, -0.5, 0.5, GREEN);
        assert_color(&pixels, 0.5, 0.5, BLACK);
        assert_color(&pixels, 1.5, 0.5, WHITE);
        assert_color(&pixels, -1.5, -0.5, WHITE);
        assert_color(&pixels, -0.5, -0.5, BLACK);
        assert_color(&pixels, 0.5, -0.5, WHITE);
        assert_color(&pixels, 1.5, -0.5, BLUE);
    }
}

#[test]
fn ui_is_drawn_over_meshes() {
    let Some(mut scene) = Scene::new("ui_is_drawn_over_meshes") else {
        return;
    };
    scene.spawn(quad(), plain(Color::WHITE), Transform::default());
    let camera = scene.offscreen.camera;
    scene.world().spawn((
        UiTargetCamera(camera),
        Node {
            width: percent(50),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgb(0.0, 1.0, 0.0)),
    ));
    scene.wait_for_draws(1);
    scene
        .offscreen
        .update_until("the UI is drawn", |offscreen| {
            at(&offscreen.pixels(), -1.0, 0.0) != BLACK
        });
    let pixels = scene.pixels();
    assert_color(&pixels, -0.25, 0.0, GREEN);
    assert_color(&pixels, 0.25, 0.0, WHITE);
}
