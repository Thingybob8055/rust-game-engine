use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        Core3d, Core3dSystems,
        core_3d::{main_opaque_pass_3d, main_transparent_pass_3d},
    },
    prelude::*,
    render::{
        GpuResourceAppExt, Render, RenderApp, RenderSystems,
        camera::ExtractedCamera,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            CachedRenderPipelineId, ColorTargetState, ColorWrites, FragmentState, MultisampleState,
            PipelineCache, RenderPassDescriptor, RenderPipelineDescriptor, ShaderStages,
            ShaderType, SpecializedRenderPipeline, SpecializedRenderPipelines, TextureFormat,
            VertexState, binding_types::uniform_buffer,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        view::{ExtractedView, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
};

/// Draws a triangle over the opaque scene of the [`Camera3d`] that it is added to.
#[derive(Component, ExtractComponent, ShaderType, Clone, Copy, Debug, Default, PartialEq)]
#[extract_app(RenderApp)]
pub struct Triangle {
    /// The triangle's centroid in the camera's viewport, in clip space: `(-1, -1)` is the bottom
    /// left corner and `(1, 1)` the top right. [`Camera::viewport_to_ndc`] converts a pointer
    /// position to this.
    pub position: Vec2,
}

pub(crate) struct TrianglePlugin;

impl Plugin for TrianglePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "triangle.wesl");
        app.add_plugins((
            ExtractComponentPlugin::<Triangle>::default(),
            UniformComponentPlugin::<Triangle>::default(),
        ));

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_gpu_resource::<TrianglePipeline>()
            .init_gpu_resource::<SpecializedRenderPipelines<TrianglePipeline>>()
            .add_systems(
                Render,
                (
                    queue_triangle_pipelines.in_set(RenderSystems::Queue),
                    prepare_triangle_bind_group.in_set(RenderSystems::PrepareBindGroups),
                ),
            )
            .add_systems(
                Core3d,
                triangle_pass
                    .after(main_opaque_pass_3d)
                    .before(main_transparent_pass_3d)
                    .in_set(Core3dSystems::MainPass),
            );
    }
}

#[derive(Resource)]
struct TrianglePipeline {
    layout: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
}

impl FromWorld for TrianglePipeline {
    fn from_world(world: &mut World) -> Self {
        Self {
            layout: BindGroupLayoutDescriptor::new(
                "triangle_bind_group_layout",
                &BindGroupLayoutEntries::sequential(
                    ShaderStages::VERTEX,
                    (
                        uniform_buffer::<ViewUniform>(true),
                        uniform_buffer::<Triangle>(true),
                    ),
                ),
            ),
            shader: load_embedded_asset!(world.resource::<AssetServer>(), "triangle.wesl"),
        }
    }
}

impl SpecializedRenderPipeline for TrianglePipeline {
    type Key = (TextureFormat, Msaa);

    fn specialize(&self, (format, msaa): Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("triangle_pipeline".into()),
            layout: vec![self.layout.clone()],
            vertex: VertexState {
                shader: self.shader.clone(),
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            multisample: MultisampleState {
                count: msaa.samples(),
                ..default()
            },
            ..default()
        }
    }
}

#[derive(Component)]
pub(crate) struct TrianglePipelineId(CachedRenderPipelineId);

fn queue_triangle_pipelines(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Res<TrianglePipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<TrianglePipeline>>,
    views: Query<(Entity, &ExtractedView, &Msaa), With<Triangle>>,
) {
    for (entity, view, msaa) in &views {
        let id = pipelines.specialize(&pipeline_cache, &pipeline, (view.target_format, *msaa));
        commands.entity(entity).insert(TrianglePipelineId(id));
    }
}

#[derive(Resource)]
pub(crate) struct TriangleBindGroup(BindGroup);

fn prepare_triangle_bind_group(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Res<TrianglePipeline>,
    view_uniforms: Res<ViewUniforms>,
    triangles: Res<ComponentUniforms<Triangle>>,
) {
    let (Some(view), Some(triangle)) = (
        view_uniforms.uniforms.binding(),
        triangles.uniforms().binding(),
    ) else {
        return;
    };
    commands.insert_resource(TriangleBindGroup(render_device.create_bind_group(
        "triangle_bind_group",
        &pipeline_cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((view, triangle)),
    )));
}

type TriangleView = (
    &'static ExtractedCamera,
    &'static ViewTarget,
    &'static TrianglePipelineId,
    &'static ViewUniformOffset,
    &'static DynamicUniformIndex<Triangle>,
);

// `With<Triangle>` matters: when the component is removed, extraction removes only `Triangle` from
// the render world, and the other components here outlive it.
pub(crate) fn triangle_pass(
    view: ViewQuery<TriangleView, With<Triangle>>,
    bind_group: Option<Res<TriangleBindGroup>>,
    pipeline_cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (camera, target, pipeline_id, view_offset, triangle_index) = view.into_inner();
    let (Some(bind_group), Some(pipeline)) = (
        bind_group,
        pipeline_cache.get_render_pipeline(pipeline_id.0),
    ) else {
        return;
    };

    let mut pass = ctx
        .command_encoder()
        .begin_render_pass(&RenderPassDescriptor {
            label: Some("triangle_pass"),
            color_attachments: &[Some(target.get_color_attachment())],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    if let Some(viewport) = &camera.viewport {
        let position = viewport.physical_position.as_vec2();
        let size = viewport.physical_size.as_vec2();
        pass.set_viewport(
            position.x,
            position.y,
            size.x,
            size.y,
            viewport.depth.start,
            viewport.depth.end,
        );
    }
    pass.set_pipeline(pipeline);
    pass.set_bind_group(
        0,
        &bind_group.0,
        &[view_offset.offset, triangle_index.index()],
    );
    pass.draw(0..3, 0..1);
}
