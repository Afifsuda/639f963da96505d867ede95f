use crate::gizmo::{
    create_box_mesh, create_finite_plane_mesh, GizmoMode, RotateGizmo, ScaleGizmo, TranslateGizmo,
};
use crate::math::{
    identity_mat4, intersect_ray_object_box, make_axis_rotation_mat4, multiply_mat4, CamBasis, Ray,
};
use crate::rhi::{GpuMesh, MeshUniforms, RenderBackend};
use crate::storage::{SavedObject, SavedTransform};

const GIZMO_REF_DIST: f32 = 4.5;
const GIZMO_MIN_SCALE: f32 = 0.45;
const GIZMO_MAX_SCALE: f32 = 1.35;

pub struct SceneObject {
    pub id: String,
    pub obj_type: String,
    pub mesh: GpuMesh,
    pub color: [f32; 4],
    pub pos: [f32; 3],
    pub rot: [f32; 16],
    pub scale: [f32; 3],
    pub half_extents: [f32; 3],
}

pub struct SceneController {
    pub mode: GizmoMode,
    pub objects: Vec<SceneObject>,
    pub selected_idx: Option<usize>,
    pub light_dir: [f32; 3],
    pub gizmo_sign: [f32; 3],
    pub gizmo_scale: f32,
    pub translate_gizmo: TranslateGizmo,
    pub rotate_gizmo: RotateGizmo,
    pub scale_gizmo: ScaleGizmo,
    next_spawn_id: u64,
}

impl SceneController {
    pub fn new(backend: &RenderBackend) -> Self {
        let objects = vec![
            SceneObject {
                id: "whiteboard".into(),
                obj_type: "whiteboard".into(),
                mesh: create_box_mesh(backend, 0.5),
                color: [0.95, 0.96, 0.98, 1.0],
                pos: [0.0, 0.25, -0.90],
                rot: identity_mat4(),
                scale: [2.4, 1.2, 0.12],
                half_extents: [0.5, 0.5, 0.5],
            },
            SceneObject {
                id: "clock".into(),
                obj_type: "clock".into(),
                mesh: create_box_mesh(backend, 0.17),
                color: [0.22, 0.25, 0.30, 1.0],
                pos: [1.52, 0.55, -0.90],
                rot: identity_mat4(),
                scale: [1.0, 1.0, 0.26],
                half_extents: [0.17, 0.17, 0.17],
            },
            SceneObject {
                id: "cube".into(),
                obj_type: "cube".into(),
                mesh: create_box_mesh(backend, 0.20),
                color: [0.85, 0.85, 0.85, 1.0],
                pos: [-0.70, -0.80, 0.30],
                rot: identity_mat4(),
                scale: [1.0, 1.0, 1.0],
                half_extents: [0.20, 0.20, 0.20],
            },
            SceneObject {
                id: "floor".into(),
                obj_type: "floor".into(),
                mesh: create_finite_plane_mesh(backend, 5.0, 0.0),
                color: [0.74, 0.78, 0.83, 1.0],
                pos: [0.0, -1.00, 0.0],
                rot: identity_mat4(),
                scale: [1.0, 1.0, 1.0],
                half_extents: [2.5, 0.04, 2.5],
            },
        ];

        Self {
            mode: GizmoMode::Translate,
            objects,
            selected_idx: Some(0),
            light_dir: [0.5, 0.8, 0.6],
            gizmo_sign: [1.0, 1.0, 1.0],
            gizmo_scale: 1.0,
            translate_gizmo: TranslateGizmo::new(backend),
            rotate_gizmo: RotateGizmo::new(backend),
            scale_gizmo: ScaleGizmo::new(backend),
            next_spawn_id: 1,
        }
    }

    pub fn spawn_object(&mut self, backend: &RenderBackend, obj_type: &str, custom_id: Option<String>) {
        let id = custom_id.unwrap_or_else(|| {
            let n = self.next_spawn_id;
            self.next_spawn_id += 1;
            format!("{obj_type}_{n}")
        });
        let obj = if obj_type == "plane" {
            SceneObject {
                id,
                obj_type: "plane".into(),
                mesh: create_finite_plane_mesh(backend, 1.0, 0.0),
                color: [0.82, 0.85, 0.89, 1.0],
                pos: [0.0, 0.0, 0.0],
                rot: identity_mat4(),
                scale: [1.0, 1.0, 1.0],
                half_extents: [0.50, 0.04, 0.50],
            }
        } else {
            SceneObject {
                id,
                obj_type: "cube".into(),
                mesh: create_box_mesh(backend, 0.20),
                color: [0.85, 0.85, 0.85, 1.0],
                pos: [0.0, 0.0, 0.0],
                rot: identity_mat4(),
                scale: [1.0, 1.0, 1.0],
                half_extents: [0.20, 0.20, 0.20],
            }
        };
        self.objects.push(obj);
        self.release_gizmo();
        self.selected_idx = Some(self.objects.len() - 1);
    }

    pub fn release_gizmo(&mut self) {
        self.translate_gizmo.active_handle = -1;
        self.rotate_gizmo.active_handle = -1;
        self.scale_gizmo.active_handle = -1;
    }

    pub fn try_pick_gizmo(&mut self, ray: &Ray, cam_basis: &CamBasis) -> bool {
        let Some(idx) = self.selected_idx else { return false };
        let obj = &self.objects[idx];
        match self.mode {
            GizmoMode::Translate => self.translate_gizmo.try_pick(ray, cam_basis, obj.pos, self.gizmo_sign, self.gizmo_scale),
            GizmoMode::Rotate => self.rotate_gizmo.try_pick(ray, obj.pos, &obj.rot, self.gizmo_sign, self.gizmo_scale),
            GizmoMode::Scale => self.scale_gizmo.try_pick(ray, obj.pos, obj.scale, self.gizmo_sign, self.gizmo_scale),
        }
    }

    pub fn drag_gizmo(&mut self, ray: &Ray) {
        let Some(idx) = self.selected_idx else { return };
        let obj = &mut self.objects[idx];
        match self.mode {
            GizmoMode::Translate => self.translate_gizmo.drag(ray, &mut obj.pos),
            GizmoMode::Rotate => self.rotate_gizmo.drag(ray, obj.pos, &mut obj.rot),
            GizmoMode::Scale => self.scale_gizmo.drag(ray, obj.pos, &mut obj.scale),
        }
    }

    pub fn select_at_ray(&mut self, ray: &Ray) {
        let mut best_t = f32::INFINITY;
        let mut best_idx = None;
        for (i, obj) in self.objects.iter().enumerate() {
            if let Some(t) = intersect_ray_object_box(ray, obj.pos, &obj.rot, obj.scale, obj.half_extents) {
                if t < best_t {
                    best_t = t;
                    best_idx = Some(i);
                }
            }
        }
        self.release_gizmo();
        self.selected_idx = best_idx;
    }

    pub fn update_gizmo_basis(&mut self, eye: [f32; 3]) {
        if let Some(idx) = self.selected_idx {
            let p = self.objects[idx].pos;
            let dist = ((eye[0] - p[0]).powi(2) + (eye[1] - p[1]).powi(2) + (eye[2] - p[2]).powi(2)).sqrt();
            self.gizmo_scale = (dist / GIZMO_REF_DIST).clamp(GIZMO_MIN_SCALE, GIZMO_MAX_SCALE);
            self.gizmo_sign = [
                if eye[0] >= p[0] { 1.0 } else { -1.0 },
                if eye[1] >= p[1] { 1.0 } else { -1.0 },
                if eye[2] >= p[2] { 1.0 } else { -1.0 },
            ];
        }
    }

    pub fn to_saved_objects(&self) -> Vec<SavedObject> {
        self.objects
            .iter()
            .map(|o| SavedObject {
                id: o.id.clone(),
                obj_type: o.obj_type.clone(),
                transform: SavedTransform {
                    position: o.pos,
                    rotation_matrix: o.rot,
                    scale: o.scale,
                },
            })
            .collect()
    }

    pub fn build_model_matrix(pos: [f32; 3], rot: &[f32; 16], scale: [f32; 3]) -> [f32; 16] {
        let mut m = *rot;
        m[0] *= scale[0]; m[1] *= scale[0]; m[2] *= scale[0];
        m[4] *= scale[1]; m[5] *= scale[1]; m[6] *= scale[1];
        m[8] *= scale[2]; m[9] *= scale[2]; m[10] *= scale[2];
        m[12] = pos[0];
        m[13] = pos[1];
        m[14] = pos[2];
        m
    }

    pub fn draw_mesh_pass<'a>(
        &'a self,
        rpass: &mut wgpu::RenderPass<'a>,
        backend: &'a RenderBackend,
        vp: &[f32; 16],
        bind_groups: &mut Vec<wgpu::BindGroup>,
    ) {
        rpass.set_pipeline(&backend.mesh_pipeline);
        for (i, obj) in self.objects.iter().enumerate() {
            let model = Self::build_model_matrix(obj.pos, &obj.rot, obj.scale);
            let mvp = multiply_mat4(vp, &model);
            let mut color = obj.color;
            if self.selected_idx == Some(i) {
                color[0] = (color[0] * 1.12).min(1.0);
                color[1] = (color[1] * 1.08).min(1.0);
            }
            let bg = backend.create_uniform_bg(&MeshUniforms {
                mvp,
                color,
                light_dir: self.light_dir,
                unlit: 0,
                use_tex: 0,
                _pad: [0; 3],
            });
            bind_groups.push(bg);
        }

        for (i, obj) in self.objects.iter().enumerate() {
            rpass.set_bind_group(0, &bind_groups[i], &[]);
            rpass.set_bind_group(1, &backend.default_tex_bg, &[]);
            rpass.set_vertex_buffer(0, obj.mesh.vbo.slice(..));
            rpass.set_index_buffer(obj.mesh.ibo.slice(..), wgpu::IndexFormat::Uint16);
            rpass.draw_indexed(0..obj.mesh.count, 0, 0..1);
        }
    }

    pub fn draw_gizmo_pass<'a>(
        &'a self,
        rpass: &mut wgpu::RenderPass<'a>,
        backend: &'a RenderBackend,
        vp: &[f32; 16],
        bind_groups: &mut Vec<wgpu::BindGroup>,
    ) {
        let Some(idx) = self.selected_idx else { return };
        let pos = self.objects[idx].pos;
        let s = self.gizmo_scale;
        let rot = identity_mat4();
        let model = Self::build_model_matrix(
            pos,
            &rot,
            [self.gizmo_sign[0] * s, self.gizmo_sign[1] * s, self.gizmo_sign[2] * s],
        );
        let mvp = multiply_mat4(vp, &model);

        let active_col = [1.0, 0.92, 0.35, 1.0];
        let cols = [
            [0.92, 0.26, 0.26, 1.0],
            [0.26, 0.84, 0.38, 1.0],
            [0.26, 0.54, 0.94, 1.0],
        ];

        let start = bind_groups.len();
        let mut meshes: Vec<&GpuMesh> = Vec::new();

        match self.mode {
            GizmoMode::Translate => {
                let act = self.translate_gizmo.active_handle;
                let items = [
                    (&self.translate_gizmo.axis_x, if act == 0 { active_col } else { cols[0] }),
                    (&self.translate_gizmo.axis_y, if act == 1 { active_col } else { cols[1] }),
                    (&self.translate_gizmo.axis_z, if act == 2 { active_col } else { cols[2] }),
                    (&self.translate_gizmo.center_sphere, if act == 6 { active_col } else { [0.96, 0.96, 0.96, 1.0] }),
                ];
                for (m, c) in items {
                    meshes.push(m);
                    bind_groups.push(backend.create_uniform_bg(&MeshUniforms {
                        mvp, color: c, light_dir: self.light_dir, unlit: 1, use_tex: 0, _pad: [0; 3],
                    }));
                }
            }
            GizmoMode::Rotate => {
                let act = self.rotate_gizmo.active_handle;
                let items = [
                    (&self.rotate_gizmo.arc_x, if act == 0 { active_col } else { cols[0] }),
                    (&self.rotate_gizmo.arc_y, if act == 1 { active_col } else { cols[1] }),
                    (&self.rotate_gizmo.arc_z, if act == 2 { active_col } else { cols[2] }),
                ];
                for (m, c) in items {
                    meshes.push(m);
                    bind_groups.push(backend.create_uniform_bg(&MeshUniforms {
                        mvp, color: c, light_dir: self.light_dir, unlit: 1, use_tex: 0, _pad: [0; 3],
                    }));
                }
            }
            GizmoMode::Scale => {
                let act = self.scale_gizmo.active_handle;
                let items = [
                    (&self.scale_gizmo.axis_x, if act == 0 { active_col } else { cols[0] }),
                    (&self.scale_gizmo.axis_y, if act == 1 { active_col } else { cols[1] }),
                    (&self.scale_gizmo.axis_z, if act == 2 { active_col } else { cols[2] }),
                    (&self.scale_gizmo.center_cube, if act == 6 { active_col } else { [0.96, 0.96, 0.96, 1.0] }),
                ];
                for (m, c) in items {
                    meshes.push(m);
                    bind_groups.push(backend.create_uniform_bg(&MeshUniforms {
                        mvp, color: c, light_dir: self.light_dir, unlit: 1, use_tex: 0, _pad: [0; 3],
                    }));
                }
            }
        }

        rpass.set_pipeline(&backend.mesh_pipeline_nocull);
        for (i, m) in meshes.iter().enumerate() {
            rpass.set_bind_group(0, &bind_groups[start + i], &[]);
            rpass.set_bind_group(1, &backend.default_tex_bg, &[]);
            rpass.set_vertex_buffer(0, m.vbo.slice(..));
            rpass.set_index_buffer(m.ibo.slice(..), wgpu::IndexFormat::Uint16);
            rpass.draw_indexed(0..m.count, 0, 0..1);
        }
    }
}
