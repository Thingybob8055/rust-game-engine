use bevy::{
    asset::{LoadState, embedded_asset, load_embedded_asset},
    core_pipeline::{
        Core3d, Core3dSystems,
        core_3d::{CORE_3D_DEPTH_FORMAT, main_opaque_pass_3d, main_transparent_pass_3d},
    },
    mesh::MeshVertexBufferLayoutRef,
    platform::collections::HashMap,
    prelude::*,
    render::{
        ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        mesh::{RenderMesh, RenderMeshBufferInfo, allocator::MeshAllocator},
        render_asset::{RenderAssetPlugin, RenderAssets},
        render_resource::{
            AddressMode, BindGroup, BindGroupEntries, BindGroupLayoutDescriptor,
            BindGroupLayoutEntries, Buffer, BufferId, CachedRenderPipelineId, ColorTargetState,
            ColorWrites, CompareFunction, DepthStencilState, Extent3d, Face, FilterMode,
            FragmentState, FrontFace, IndexFormat, MultisampleState, PipelineCache, PrimitiveState,
            PrimitiveTopology, RenderPassDescriptor, RenderPipelineDescriptor, Sampler,
            SamplerBindingType, SamplerDescriptor, ShaderStages, SpecializedMeshPipeline,
            SpecializedMeshPipelineError, SpecializedMeshPipelines, StoreOp, TextureDataOrder,
            TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
            TextureView, TextureViewDescriptor, TextureViewId, VertexState,
            binding_types::{sampler, storage_buffer_read_only_sized, texture_2d, uniform_buffer},
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::{FallbackImage, GpuImage},
        view::{
            ExtractedView, RenderVisibleEntities, ViewDepthStencilTexture, ViewTarget, ViewUniform,
            ViewUniformOffset, ViewUniforms,
        },
    },
    shader::ShaderDefVal,
};

use crate::{
    Material, MeshStats,
    instances::{
        MeshInstances, extract_mesh_instances, reset_instance_buffer, upload_mesh_instances,
    },
    lights::{Lights, LightsBuffer, extract_lights, upload_lights},
    material::{GpuMaterial, MaterialUniform, create_material_uniform},
    triangle::triangle_pass,
};

pub(crate) struct MeshPassPlugin;

impl Plugin for MeshPassPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "mesh.wesl");
        app.add_plugins(RenderAssetPlugin::<GpuMaterial>::default());

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<MeshInstances>()
            .init_resource::<MeshStats>()
            .init_resource::<Lights>()
            .init_gpu_resource::<LightsBuffer>()
            .init_gpu_resource::<MeshPipeline>()
            .init_gpu_resource::<SpecializedMeshPipelines<MeshPipeline>>()
            .init_gpu_resource::<Placeholder>()
            .init_gpu_resource::<MeshBindGroups>()
            .add_systems(RenderStartup, reset_instance_buffer)
            .add_systems(ExtractSchedule, (extract_mesh_instances, extract_lights))
            .add_systems(
                Render,
                (
                    queue_meshes.in_set(RenderSystems::Queue),
                    (upload_mesh_instances, upload_lights).in_set(RenderSystems::PrepareResources),
                    (prepare_scene_bind_groups, prepare_material_bind_groups)
                        .in_set(RenderSystems::PrepareBindGroups),
                ),
            )
            .add_systems(
                Core3d,
                mesh_pass
                    .after(main_opaque_pass_3d)
                    .before(triangle_pass)
                    .before(main_transparent_pass_3d)
                    .in_set(Core3dSystems::MainPass),
            );
    }
}

#[derive(Resource)]
struct MeshPipeline {
    view_layout: BindGroupLayoutDescriptor,
    instance_layout: BindGroupLayoutDescriptor,
    material_layout: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
}

impl FromWorld for MeshPipeline {
    fn from_world(world: &mut World) -> Self {
        Self {
            view_layout: BindGroupLayoutDescriptor::new(
                "mesh_view_bind_group_layout",
                &BindGroupLayoutEntries::sequential(
                    ShaderStages::VERTEX_FRAGMENT,
                    (
                        uniform_buffer::<ViewUniform>(true),
                        uniform_buffer::<Lights>(false),
                    ),
                ),
            ),
            instance_layout: BindGroupLayoutDescriptor::new(
                "mesh_instance_bind_group_layout",
                &BindGroupLayoutEntries::single(
                    ShaderStages::VERTEX,
                    storage_buffer_read_only_sized(false, None),
                ),
            ),
            material_layout: BindGroupLayoutDescriptor::new(
                "mesh_material_bind_group_layout",
                &BindGroupLayoutEntries::sequential(
                    ShaderStages::FRAGMENT,
                    (
                        uniform_buffer::<MaterialUniform>(false),
                        texture_2d(TextureSampleType::Float { filterable: true }),
                        sampler(SamplerBindingType::Filtering),
                    ),
                ),
            ),
            shader: load_embedded_asset!(world.resource::<AssetServer>(), "mesh.wesl"),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct MeshPipelineKey {
    format: TextureFormat,
    msaa: Msaa,
    topology: PrimitiveTopology,
    strip_index_format: Option<IndexFormat>,
    double_sided: bool,
    mirrored: bool,
}

impl SpecializedMeshPipeline for MeshPipeline {
    type Key = MeshPipelineKey;

    fn specialize(
        &self,
        key: MeshPipelineKey,
        layout: &MeshVertexBufferLayoutRef,
    ) -> Result<RenderPipelineDescriptor, SpecializedMeshPipelineError> {
        let has_normals = layout.0.contains(Mesh::ATTRIBUTE_NORMAL);
        let has_uvs = layout.0.contains(Mesh::ATTRIBUTE_UV_0);
        let mut attributes = vec![Mesh::ATTRIBUTE_POSITION.at_shader_location(0)];
        if has_normals {
            attributes.push(Mesh::ATTRIBUTE_NORMAL.at_shader_location(1));
        }
        if has_uvs {
            attributes.push(Mesh::ATTRIBUTE_UV_0.at_shader_location(2));
        }
        let shader_defs = vec![
            ShaderDefVal::Bool("HAS_NORMALS".into(), has_normals),
            ShaderDefVal::Bool("HAS_UVS".into(), has_uvs),
        ];

        Ok(RenderPipelineDescriptor {
            label: Some("mesh_pipeline".into()),
            layout: vec![
                self.view_layout.clone(),
                self.instance_layout.clone(),
                self.material_layout.clone(),
            ],
            vertex: VertexState {
                shader: self.shader.clone(),
                shader_defs: shader_defs.clone(),
                buffers: vec![layout.0.get_layout(&attributes)?],
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs,
                targets: vec![Some(ColorTargetState {
                    format: key.format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            primitive: PrimitiveState {
                topology: key.topology,
                strip_index_format: key.strip_index_format,
                front_face: if key.mirrored {
                    FrontFace::Cw
                } else {
                    FrontFace::Ccw
                },
                cull_mode: (!key.double_sided).then_some(Face::Back),
                ..default()
            },
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                // Bevy's depth is 1 at the near plane and 0 at infinity.
                depth_compare: Some(CompareFunction::GreaterEqual),
                stencil: default(),
                bias: default(),
            }),
            multisample: MultisampleState {
                count: key.msaa.samples(),
                ..default()
            },
            ..default()
        })
    }
}

/// What this view draws this frame, sorted so that equal state is adjacent.
#[derive(Component)]
struct MeshDraws(Vec<MeshDraw>);

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct MeshDraw {
    pipeline: CachedRenderPipelineId,
    material: AssetId<Material>,
    mesh: AssetId<Mesh>,
    slot: u32,
}

fn queue_meshes(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Res<MeshPipeline>,
    mut pipelines: ResMut<SpecializedMeshPipelines<MeshPipeline>>,
    instances: Res<MeshInstances>,
    (meshes, materials): (
        Res<RenderAssets<RenderMesh>>,
        Res<RenderAssets<GpuMaterial>>,
    ),
    views: Query<(Entity, &ExtractedView, &Msaa, &RenderVisibleEntities), With<Camera3d>>,
) {
    for (view_entity, view, msaa, visible) in &views {
        let visible = visible
            .get::<Mesh3d>()
            .into_iter()
            .flat_map(|visible| visible.iter_visible());

        let mut draws = Vec::new();
        for (_, entity) in visible {
            // Each of these is absent while it loads.
            let Some(instance) = instances.get(*entity) else {
                continue;
            };
            let (Some(mesh), Some(material)) =
                (meshes.get(instance.mesh), materials.get(instance.material))
            else {
                continue;
            };

            let topology = mesh.primitive_topology();
            let key = MeshPipelineKey {
                format: view.target_format,
                msaa: *msaa,
                topology,
                strip_index_format: mesh.index_format().filter(|_| topology.is_strip()),
                double_sided: material.double_sided,
                mirrored: instance.mirrored,
            };
            match pipelines.specialize(&pipeline_cache, &pipeline, key, &mesh.layout) {
                Ok(pipeline) => draws.push(MeshDraw {
                    pipeline,
                    material: instance.material,
                    mesh: instance.mesh,
                    slot: instance.slot,
                }),
                Err(error) => error_once!("A mesh cannot be drawn: {error}"),
            }
        }
        draws.sort_unstable();
        commands.entity(view_entity).insert(MeshDraws(draws));
    }
}

/// Stands in for a texture that failed to load.
#[derive(Resource)]
struct Placeholder {
    /// White, so that the material's own colour cannot hide the pattern.
    uniform: Buffer,
    texture: TextureView,
    sampler: Sampler,
}

impl FromWorld for Placeholder {
    fn from_world(world: &mut World) -> Self {
        const SIZE: u32 = 8;
        const MAGENTA: [u8; 4] = [255, 0, 255, 255];
        const BLACK: [u8; 4] = [0, 0, 0, 255];

        let device = world.resource::<RenderDevice>();
        let texels: Vec<u8> = (0..SIZE * SIZE)
            .flat_map(|i| {
                if (i % SIZE + i / SIZE).is_multiple_of(2) {
                    MAGENTA
                } else {
                    BLACK
                }
            })
            .collect();
        let texture = device.create_texture_with_data(
            world.resource::<RenderQueue>(),
            &TextureDescriptor {
                label: Some("missing_texture_placeholder"),
                size: Extent3d {
                    width: SIZE,
                    height: SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8UnormSrgb,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            TextureDataOrder::default(),
            &texels,
        );
        Self {
            uniform: create_material_uniform(device, Color::WHITE),
            texture: texture.create_view(&TextureViewDescriptor::default()),
            sampler: device.create_sampler(&SamplerDescriptor {
                label: Some("missing_texture_placeholder"),
                address_mode_u: AddressMode::Repeat,
                address_mode_v: AddressMode::Repeat,
                mag_filter: FilterMode::Nearest,
                min_filter: FilterMode::Linear,
                ..default()
            }),
        }
    }
}

#[derive(Resource, Default)]
struct MeshBindGroups {
    view: Option<BindGroup>,
    instances: Option<(BufferId, BindGroup)>,
    materials: HashMap<AssetId<Material>, MaterialBindGroup>,
}

struct MaterialBindGroup {
    /// What the bind group was made from. Both get a new ID when their asset changes.
    source: (BufferId, TextureViewId),
    bind_group: BindGroup,
}

fn prepare_scene_bind_groups(
    mut bind_groups: ResMut<MeshBindGroups>,
    render_device: Res<RenderDevice>,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Res<MeshPipeline>,
    view_uniforms: Res<ViewUniforms>,
    lights: Res<LightsBuffer>,
    instances: Res<MeshInstances>,
) {
    bind_groups.view = view_uniforms
        .uniforms
        .binding()
        .zip(lights.0.binding())
        .map(|(view, lights)| {
            render_device.create_bind_group(
                "mesh_view_bind_group",
                &pipeline_cache.get_bind_group_layout(&pipeline.view_layout),
                &BindGroupEntries::sequential((view, lights)),
            )
        });

    if let Some(buffer) = instances.buffer()
        && bind_groups
            .instances
            .as_ref()
            .is_none_or(|(id, _)| *id != buffer.id())
    {
        let bind_group = render_device.create_bind_group(
            "mesh_instance_bind_group",
            &pipeline_cache.get_bind_group_layout(&pipeline.instance_layout),
            &BindGroupEntries::single(buffer.as_entire_binding()),
        );
        bind_groups.instances = Some((buffer.id(), bind_group));
    }
}

/// Runs over every material each frame, because an image can arrive, change or fail to load without
/// a change to the materials that use it.
fn prepare_material_bind_groups(
    mut bind_groups: ResMut<MeshBindGroups>,
    render_device: Res<RenderDevice>,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Res<MeshPipeline>,
    materials: Res<RenderAssets<GpuMaterial>>,
    (images, asset_server): (Res<RenderAssets<GpuImage>>, Res<AssetServer>),
    (white, placeholder): (Res<FallbackImage>, Res<Placeholder>),
) {
    let bind_groups = &mut bind_groups.materials;
    bind_groups.retain(|id, _| materials.get(*id).is_some());

    for (id, material) in materials.iter() {
        let image = match material.base_color_texture {
            None => Some(&white.d2),
            Some(image) => images.get(image),
        };
        let (uniform, texture, sampler) = match (image, material.base_color_texture) {
            (Some(image), _) => (&material.uniform, &image.texture_view, &image.sampler),
            (None, Some(image))
                if matches!(
                    asset_server.get_load_state(image),
                    Some(LoadState::Failed(_))
                ) =>
            {
                (
                    &placeholder.uniform,
                    &placeholder.texture,
                    &placeholder.sampler,
                )
            }
            _ => continue,
        };

        let source = (uniform.id(), texture.id());
        if bind_groups
            .get(&id)
            .is_some_and(|bind_group| bind_group.source == source)
        {
            continue;
        }
        let bind_group = render_device.create_bind_group(
            "mesh_material_bind_group",
            &pipeline_cache.get_bind_group_layout(&pipeline.material_layout),
            &BindGroupEntries::sequential((uniform.as_entire_binding(), texture, sampler)),
        );
        bind_groups.insert(id, MaterialBindGroup { source, bind_group });
    }
}

type MeshView = (
    &'static ExtractedCamera,
    &'static ViewTarget,
    &'static ViewDepthStencilTexture,
    &'static ViewUniformOffset,
    &'static MeshDraws,
);

fn mesh_pass(
    view: ViewQuery<MeshView>,
    bind_groups: Res<MeshBindGroups>,
    pipeline_cache: Res<PipelineCache>,
    meshes: Res<RenderAssets<RenderMesh>>,
    allocator: Res<MeshAllocator>,
    mut stats: ResMut<MeshStats>,
    mut ctx: RenderContext,
) {
    let (camera, target, depth, view_offset, draws) = view.into_inner();
    let (Some(view_bind_group), Some((_, instance_bind_group))) =
        (&bind_groups.view, &bind_groups.instances)
    else {
        return;
    };
    if draws.0.is_empty() {
        return;
    }

    let color_attachments = [Some(target.get_color_attachment())];
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("mesh_pass"),
        color_attachments: &color_attachments,
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let Some(viewport) = &camera.viewport {
        pass.set_camera_viewport(viewport);
    }
    pass.set_bind_group(0, view_bind_group, &[view_offset.offset]);
    pass.set_bind_group(1, instance_bind_group, &[]);

    for draw in &draws.0 {
        let (Some(pipeline), Some(material), Some(mesh), Some(vertices)) = (
            pipeline_cache.get_render_pipeline(draw.pipeline),
            bind_groups.materials.get(&draw.material),
            meshes.get(draw.mesh),
            allocator.mesh_vertex_slice(&draw.mesh),
        ) else {
            continue;
        };
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(2, &material.bind_group, &[]);
        pass.set_vertex_buffer(0, vertices.buffer.slice(..));

        let instance = draw.slot..draw.slot + 1;
        match mesh.buffer_info {
            RenderMeshBufferInfo::Indexed {
                count,
                index_format,
            } => {
                let Some(indices) = allocator.mesh_index_slice(&draw.mesh) else {
                    continue;
                };
                pass.set_index_buffer(indices.buffer.slice(..), index_format);
                pass.draw_indexed(
                    indices.range.start..indices.range.start + count,
                    vertices.range.start as i32,
                    instance,
                );
            }
            RenderMeshBufferInfo::NonIndexed => pass.draw(vertices.range, instance),
        }
        stats.draws += 1;
    }
}
