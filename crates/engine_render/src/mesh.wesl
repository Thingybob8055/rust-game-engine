import bevy_render::view::View;

const PI: f32 = 3.14159265358979;

struct Lights {
    to_light: vec3<f32>,
    directional: vec3<f32>,
    ambient: vec3<f32>,
}

struct Material {
    base_color: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> lights: Lights;

// Each column holds a row of the matrix from the mesh's space to the world.
@group(1) @binding(0) var<storage, read> instances: array<mat3x4<f32>>;

@group(2) @binding(0) var<uniform> material: Material;
@group(2) @binding(1) var base_color_texture: texture_2d<f32>;
@group(2) @binding(2) var base_color_sampler: sampler;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @if(HAS_NORMALS) @location(1) normal: vec3<f32>,
    @if(HAS_UVS) @location(2) uv: vec2<f32>,
}

struct Varyings {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

@vertex
fn vertex(in: Vertex) -> Varyings {
    let rows = instances[in.instance];
    let world_position = vec4(in.position, 1.0) * rows;

    var out: Varyings;
    out.clip_position = view.clip_from_world * vec4(world_position, 1.0);
    @if(HAS_NORMALS) {
        out.normal = world_normal(rows, in.normal);
    }
    @if(HAS_UVS) {
        out.uv = in.uv;
    }
    return out;
}

// Multiplies by the inverse transpose, up to scale, without dividing: a mesh that is flattened on
// one axis has no inverse.
fn world_normal(rows: mat3x4<f32>, normal: vec3<f32>) -> vec3<f32> {
    let cofactors = mat3x3(
        cross(rows[1].xyz, rows[2].xyz),
        cross(rows[2].xyz, rows[0].xyz),
        cross(rows[0].xyz, rows[1].xyz),
    );
    let mirrored = dot(rows[0].xyz, cofactors[0]) < 0.0;
    return normal * cofactors * select(1.0, -1.0, mirrored);
}

@fragment
fn fragment(in: Varyings, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    let color = material.base_color.rgb
        * textureSample(base_color_texture, base_color_sampler, in.uv).rgb;

    // Nothing to light it with, as for lines and points.
    @if(!HAS_NORMALS) {
        return vec4(color, 1.0);
    }
    @if(HAS_NORMALS) {
        let normal = normalize(select(-in.normal, in.normal, front_facing));
        let facing = max(dot(normal, lights.to_light), 0.0);
        let light = lights.directional * facing / PI + lights.ambient;
        return vec4(color * light * view.exposure, 1.0);
    }
}
