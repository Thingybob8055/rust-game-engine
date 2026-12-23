use bevy::{
    camera::{Hdr, Viewport},
    prelude::*,
};
use engine_render::Triangle;

use crate::{Offscreen, SIZE};

/// Where the triangle's pixels are.
fn triangle_pixels(offscreen: &mut Offscreen) -> Vec<Vec2> {
    let pixels = offscreen.pixels();
    (0..SIZE.y)
        .flat_map(|y| (0..SIZE.x).map(move |x| UVec2::new(x, y)))
        .filter(|&pixel| pixels.at(pixel) != [0, 0, 0])
        .map(|pixel| pixel.as_vec2() + 0.5)
        .collect()
}

#[track_caller]
fn assert_triangle_at(offscreen: &mut Offscreen, position: Vec2, viewport: Rect) {
    offscreen.camera().insert(Triangle { position });
    let pixels = triangle_pixels(offscreen);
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

#[test]
fn triangle_is_only_where_it_was_told_to_be() {
    let Some(mut offscreen) = Offscreen::new("triangle_is_only_where_it_was_told_to_be") else {
        return;
    };
    offscreen.camera().insert(Triangle::default());
    offscreen.update_until("the triangle appears", |offscreen| {
        !triangle_pixels(offscreen).is_empty()
    });

    let full = Rect::from_corners(Vec2::ZERO, SIZE.as_vec2());
    let positions = [
        Vec2::ZERO,
        Vec2::new(-0.7, 0.6),
        Vec2::new(0.7, 0.6),
        Vec2::new(-0.7, -0.6),
        Vec2::new(0.7, -0.6),
    ];
    for position in positions {
        assert_triangle_at(&mut offscreen, position, full);
    }

    // Other pipeline variants: no multisampling, and a floating point target.
    offscreen.camera().insert(Msaa::Off);
    assert_triangle_at(&mut offscreen, Vec2::new(0.5, 0.25), full);
    offscreen.camera().insert(Hdr);
    assert_triangle_at(&mut offscreen, Vec2::new(-0.5, 0.25), full);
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
    assert_triangle_at(&mut offscreen, Vec2::new(-0.5, -0.5), viewport);

    offscreen.camera().remove::<Triangle>();
    assert!(triangle_pixels(&mut offscreen).is_empty());
}
