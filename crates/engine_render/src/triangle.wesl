import bevy_render::view::View;

struct Triangle {
    position: vec2<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> triangle: Triangle;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec3<f32>,
}

// Distance from the centroid to a corner, where 1 is half of the viewport's shorter side.
const RADIUS: f32 = 0.2;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> VertexOutput {
    // Equilateral and centred on the origin, so the centroid lands exactly on `triangle.position`.
    var corners = array<vec2<f32>, 3>(
        vec2(0.0, 1.0),
        vec2(-0.8660254, -0.5),
        vec2(0.8660254, -0.5),
    );
    var colors = array<vec3<f32>, 3>(
        vec3(1.0, 0.1, 0.1),
        vec3(0.1, 1.0, 0.1),
        vec3(0.1, 0.3, 1.0),
    );

    let size = view.viewport.zw;
    let keep_aspect = min(size.x, size.y) / size;

    var out: VertexOutput;
    out.clip_position = vec4(triangle.position + corners[index] * RADIUS * keep_aspect, 0.0, 1.0);
    out.color = colors[index];
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4(in.color, 1.0);
}
