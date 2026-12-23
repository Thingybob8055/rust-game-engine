use std::mem::take;

use bevy::{
    math::{Affine3, Affine3Ext},
    prelude::*,
    render::{
        Extract,
        render_resource::{Buffer, BufferUsages, RawBufferVec},
        renderer::{RenderDevice, RenderQueue},
        sync_world::{MainEntity, MainEntityHashMap},
    },
};

use crate::{Material, Material3d, MeshStats};

/// The rows of the matrix from the mesh's space to the world, as `mesh.wesl` reads it.
type InstanceTransform = [Vec4; 3];

/// Every mesh instance in the world, visible or not. It outlives a frame: extraction only applies
/// what changed.
#[derive(Resource)]
pub(crate) struct MeshInstances {
    by_entity: MainEntityHashMap<MeshInstance>,
    /// Indexed by [`MeshInstance::slot`].
    transforms: RawBufferVec<InstanceTransform>,
    free_slots: Vec<u32>,
    /// Slots that differ from the GPU's copy. May hold a slot twice.
    changed_slots: Vec<u32>,
}

#[derive(Clone, Copy)]
pub(crate) struct MeshInstance {
    pub(crate) mesh: AssetId<Mesh>,
    pub(crate) material: AssetId<Material>,
    pub(crate) slot: u32,
    /// The transform turns the mesh inside out, so its front faces wind the other way.
    pub(crate) mirrored: bool,
}

impl Default for MeshInstances {
    fn default() -> Self {
        Self {
            by_entity: default(),
            transforms: new_transform_buffer(),
            free_slots: default(),
            changed_slots: default(),
        }
    }
}

fn new_transform_buffer() -> RawBufferVec<InstanceTransform> {
    let mut buffer = RawBufferVec::new(BufferUsages::STORAGE);
    buffer.set_label(Some("mesh_instances"));
    buffer
}

impl MeshInstances {
    pub(crate) fn get(&self, entity: MainEntity) -> Option<&MeshInstance> {
        self.by_entity.get(&entity)
    }

    pub(crate) fn buffer(&self) -> Option<&Buffer> {
        self.transforms.buffer()
    }

    fn insert(
        &mut self,
        entity: MainEntity,
        mesh: AssetId<Mesh>,
        material: AssetId<Material>,
        transform: &GlobalTransform,
    ) {
        let affine = Affine3::from(transform.affine());
        let rows = affine.to_transpose();

        let known = self.by_entity.get(&entity).map(|instance| instance.slot);
        let slot = match known.or_else(|| self.free_slots.pop()) {
            Some(slot) => slot,
            None => self.transforms.push(rows) as u32,
        };
        // A new mesh or material alone needs no upload.
        if known.is_none() || self.transforms.get(slot) != Some(&rows) {
            self.transforms.set(slot, rows);
            self.changed_slots.push(slot);
        }
        self.by_entity.insert(
            entity,
            MeshInstance {
                mesh,
                material,
                slot,
                mirrored: affine.matrix3.determinant() < 0.0,
            },
        );
    }

    fn remove(&mut self, entity: MainEntity) {
        if let Some(instance) = self.by_entity.remove(&entity) {
            self.free_slots.push(instance.slot);
        }
    }

    /// Returns how many instances were sent.
    fn upload(&mut self, device: &RenderDevice, queue: &RenderQueue) -> usize {
        if self.changed_slots.is_empty() && self.buffer().is_some() {
            return 0;
        }
        let mut changed = take(&mut self.changed_slots);
        let count = self.transforms.len();
        if count == 0 {
            return 0;
        }

        if count > self.transforms.capacity() {
            self.transforms.reserve(count.next_power_of_two(), device);
            self.transforms.write_buffer(device, queue);
            return count;
        }

        changed.sort_unstable();
        changed.dedup();
        for run in changed.chunk_by(|a, b| a + 1 == *b) {
            let start = run[0] as usize;
            if let Err(error) = self
                .transforms
                .write_buffer_range(queue, start..start + run.len())
            {
                error_once!("Mesh instances were not sent to the GPU: {error}");
            }
        }
        changed.len()
    }
}

type InstanceComponents = (
    Entity,
    &'static Mesh3d,
    &'static Material3d,
    &'static GlobalTransform,
);
type InstanceChanged = Or<(
    Changed<Mesh3d>,
    Changed<Material3d>,
    Changed<GlobalTransform>,
)>;
type InstanceComplete = (With<Mesh3d>, With<Material3d>);

pub(crate) fn extract_mesh_instances(
    mut instances: ResMut<MeshInstances>,
    changed: Extract<Query<InstanceComponents, InstanceChanged>>,
    complete: Extract<Query<(), InstanceComplete>>,
    mut removed_meshes: Extract<RemovedComponents<Mesh3d>>,
    mut removed_materials: Extract<RemovedComponents<Material3d>>,
) {
    for entity in removed_meshes.read().chain(removed_materials.read()) {
        // The component may have been added again since.
        if !complete.contains(entity) {
            instances.remove(entity.into());
        }
    }
    for (entity, mesh, material, transform) in &changed {
        instances.insert(entity.into(), mesh.id(), material.id(), transform);
    }
}

/// The new device's buffer starts empty, so the next upload sends everything.
pub(crate) fn reset_instance_buffer(mut instances: ResMut<MeshInstances>) {
    let mut transforms = new_transform_buffer();
    *transforms.values_mut() = take(instances.transforms.values_mut());
    instances.transforms = transforms;
}

pub(crate) fn upload_mesh_instances(
    mut instances: ResMut<MeshInstances>,
    mut stats: ResMut<MeshStats>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    *stats = MeshStats {
        instances_uploaded: instances.upload(&device, &queue),
        draws: 0,
    };
}
