use crate::math::{
    identity_mat4, intersect_ray_plane, make_axis_rotation_mat4, multiply_mat4,
    project_ray_to_axis, CamBasis, Ray,
};
use crate::rhi::{GpuMesh, RenderBackend, Vertex};
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GizmoMode {
    Translate,
    Rotate,
    Scale,
}

pub fn create_box_mesh(backend: &RenderBackend, half: f32) -> GpuMesh {
    let h = half;
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0.0, 0.0, 1.0], [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]]),
        ([0.0, 0.0, -1.0], [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]]),
        ([0.0, 1.0, 0.0], [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]]),
        ([0.0, -1.0, 0.0], [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]]),
        ([1.0, 0.0, 0.0], [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]]),
        ([-1.0, 0.0, 0.0], [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]]),
    ];
    let mut verts = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (f, (n, pts)) in faces.iter().enumerate() {
        let base = (f * 4) as u16;
        let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        for (i, p) in pts.iter().enumerate() {
            verts.push(Vertex { pos: *p, normal: *n, uv: uvs[i] });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    backend.create_mesh(&verts, &indices)
}

pub fn create_finite_plane_mesh(backend: &RenderBackend, size: f32, y_pos: f32) -> GpuMesh {
    let h = size * 0.5;
    let verts = [
        Vertex { pos: [-h, y_pos, h], normal: [0.0, 1.0, 0.0], uv: [0.0, 1.0] },
        Vertex { pos: [h, y_pos, h], normal: [0.0, 1.0, 0.0], uv: [1.0, 1.0] },
        Vertex { pos: [h, y_pos, -h], normal: [0.0, 1.0, 0.0], uv: [1.0, 0.0] },
        Vertex { pos: [-h, y_pos, -h], normal: [0.0, 1.0, 0.0], uv: [0.0, 0.0] },
    ];
    let indices = [0u16, 1, 2, 0, 2, 3];
    backend.create_mesh(&verts, &indices)
}

pub struct TranslateGizmo {
    pub active_handle: i32,
    pub drag_start_obj_pos: [f32; 3],
    pub drag_start_axis_t: f32,
    pub drag_axis_sign: f32,
    pub drag_plane_normal: [f32; 3],
    pub drag_start_hit: [f32; 3],
    pub drag_weight: f32,
    pub axis_x: GpuMesh,
    pub axis_y: GpuMesh,
    pub axis_z: GpuMesh,
    pub plane_yz: GpuMesh,
    pub plane_xz: GpuMesh,
    pub plane_xy: GpuMesh,
    pub center_sphere: GpuMesh,
}

impl TranslateGizmo {
    pub fn new(backend: &RenderBackend) -> Self {
        Self {
            active_handle: -1,
            drag_start_obj_pos: [0.0; 3],
            drag_start_axis_t: 0.0,
            drag_axis_sign: 1.0,
            drag_plane_normal: [0.0; 3],
            drag_start_hit: [0.0; 3],
            drag_weight: 0.85,
            axis_x: Self::create_arrow_mesh(backend, 0),
            axis_y: Self::create_arrow_mesh(backend, 1),
            axis_z: Self::create_arrow_mesh(backend, 2),
            plane_yz: Self::create_plane_mesh(backend, 0, 0.22, 0.44),
            plane_xz: Self::create_plane_mesh(backend, 1, 0.22, 0.44),
            plane_xy: Self::create_plane_mesh(backend, 2, 0.22, 0.44),
            center_sphere: Self::create_sphere_mesh(backend, 0.11, 14, 10),
        }
    }

    fn create_arrow_mesh(backend: &RenderBackend, axis: usize) -> GpuMesh {
        let segs = 12;
        let shaft_r = 0.045;
        let shaft_len = 0.68;
        let cone_r = 0.13;
        let cone_len = 0.24;
        let mut verts = Vec::new();
        let mut indices = Vec::new();

        let mut push_vert = |lx: f32, ly: f32, lz: f32, lnx: f32, lny: f32, lnz: f32| {
            let (x, y, z, nx, ny, nz) = if axis == 0 {
                (ly, -lx, lz, lny, -lnx, lnz)
            } else if axis == 2 {
                (lx, -lz, ly, lnx, -lnz, lny)
            } else {
                (lx, ly, lz, lnx, lny, lnz)
            };
            verts.push(Vertex { pos: [x, y, z], normal: [nx, ny, nz], uv: [0.0, 0.0] });
        };

        let base_cyl = verts.len() as u16;
        for i in 0..=segs {
            let theta = (i as f32 / segs as f32) * PI * 2.0;
            let (c, s) = (theta.cos(), theta.sin());
            push_vert(c * shaft_r, 0.0, s * shaft_r, c, 0.0, s);
            push_vert(c * shaft_r, shaft_len, s * shaft_r, c, 0.0, s);
        }
        for i in 0..segs as u16 {
            let a = base_cyl + i * 2;
            indices.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
        }

        let tip_pos = shaft_len + cone_len;
        let cone_start = verts.len() as u16;
        let slope = cone_r / cone_len;
        let n_len = (slope * slope + 1.0).sqrt();
        let ny = slope / n_len;
        let nr = 1.0 / n_len;
        for i in 0..=segs {
            let theta = (i as f32 / segs as f32) * PI * 2.0;
            let (c, s) = (theta.cos(), theta.sin());
            push_vert(c * cone_r, shaft_len, s * cone_r, c * nr, ny, s * nr);
            push_vert(0.0, tip_pos, 0.0, c * nr, ny, s * nr);
        }
        for i in 0..segs as u16 {
            let a = cone_start + i * 2;
            indices.extend_from_slice(&[a, a + 1, a + 2]);
        }

        backend.create_mesh(&verts, &indices)
    }

    fn create_plane_mesh(backend: &RenderBackend, normal_axis: usize, min_v: f32, max_v: f32) -> GpuMesh {
        let coords = [[min_v, min_v], [max_v, min_v], [max_v, max_v], [min_v, max_v]];
        let mut verts = Vec::with_capacity(4);
        for [u, v] in coords {
            let (pos, normal) = match normal_axis {
                0 => ([0.0, u, v], [1.0, 0.0, 0.0]),
                1 => ([u, 0.0, v], [0.0, 1.0, 0.0]),
                _ => ([u, v, 0.0], [0.0, 0.0, 1.0]),
            };
            verts.push(Vertex { pos, normal, uv: [0.0, 0.0] });
        }
        backend.create_mesh(&verts, &[0, 1, 2, 0, 2, 3])
    }

    fn create_sphere_mesh(backend: &RenderBackend, radius: f32, segs: usize, rings: usize) -> GpuMesh {
        let mut verts = Vec::new();
        let mut indices = Vec::new();
        for r in 0..=rings {
            let phi = (r as f32 / rings as f32) * PI;
            let (sp, cp) = (phi.sin(), phi.cos());
            for s in 0..=segs {
                let theta = (s as f32 / segs as f32) * PI * 2.0;
                let (st, ct) = (theta.sin(), theta.cos());
                let nx = sp * ct;
                let ny = cp;
                let nz = sp * st;
                verts.push(Vertex {
                    pos: [nx * radius, ny * radius, nz * radius],
                    normal: [nx, ny, nz],
                    uv: [0.0, 0.0],
                });
            }
        }
        let stride = (segs + 1) as u16;
        for r in 0..rings as u16 {
            for s in 0..segs as u16 {
                let a = r * stride + s;
                let b = a + stride;
                indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        backend.create_mesh(&verts, &indices)
    }

    pub fn try_pick(&mut self, ray: &Ray, cam_basis: &CamBasis, obj_pos: [f32; 3], gizmo_sign: [f32; 3], gizmo_scale: f32) -> bool {
        let [ox, oy, oz] = obj_pos;
        let vx = ox - ray.ox;
        let vy = oy - ray.oy;
        let vz = oz - ray.oz;
        let proj_s = (vx * ray.dx + vy * ray.dy + vz * ray.dz).max(0.0);
        let cx = ray.ox + ray.dx * proj_s;
        let cy = ray.oy + ray.dy * proj_s;
        let cz = ray.oz + ray.dz * proj_s;
        let center_dist = ((ox - cx).powi(2) + (oy - cy).powi(2) + (oz - cz).powi(2)).sqrt();

        if center_dist <= 0.13 * gizmo_scale {
            if let Some((hit, _)) = intersect_ray_plane(ray, ox, oy, oz, cam_basis.forward[0], cam_basis.forward[1], cam_basis.forward[2]) {
                self.active_handle = 6;
                self.drag_start_obj_pos = obj_pos;
                self.drag_plane_normal = cam_basis.forward;
                self.drag_start_hit = hit;
                return true;
            }
        }

        let min_t = 0.13 * gizmo_scale;
        let max_t = 0.94 * gizmo_scale;
        let mut best_axis = -1i32;
        let mut best_dist = 0.11 * gizmo_scale;
        let mut best_t = 0.0;

        for axis in 0..3 {
            let sign = gizmo_sign[axis];
            let (ax, ay, az) = match axis {
                0 => (sign, 0.0, 0.0),
                1 => (0.0, sign, 0.0),
                _ => (0.0, 0.0, sign),
            };
            if let Some(t) = project_ray_to_axis(ray, ox, oy, oz, ax, ay, az) {
                let clamped_t = t.clamp(min_t, max_t);
                let px = ox + ax * clamped_t;
                let py = oy + ay * clamped_t;
                let pz = oz + az * clamped_t;
                let rx = px - ray.ox;
                let ry = py - ray.oy;
                let rz = pz - ray.oz;
                let proj = (rx * ray.dx + ry * ray.dy + rz * ray.dz).max(0.0);
                let qx = ray.ox + ray.dx * proj;
                let qy = ray.oy + ray.dy * proj;
                let qz = ray.oz + ray.dz * proj;
                let dist = ((px - qx).powi(2) + (py - qy).powi(2) + (pz - qz).powi(2)).sqrt();
                if dist < best_dist {
                    best_dist = dist;
                    best_axis = axis as i32;
                    best_t = t;
                }
            }
        }

        if best_axis != -1 {
            self.active_handle = best_axis;
            self.drag_start_obj_pos = obj_pos;
            self.drag_start_axis_t = best_t;
            self.drag_axis_sign = gizmo_sign[best_axis as usize];
            return true;
        }
        false
    }

    pub fn drag(&self, ray: &Ray, obj_pos: &mut [f32; 3]) {
        if self.active_handle == -1 {
            return;
        }
        if self.active_handle == 6 {
            if let Some((hit, _)) = intersect_ray_plane(
                ray,
                self.drag_start_obj_pos[0],
                self.drag_start_obj_pos[1],
                self.drag_start_obj_pos[2],
                self.drag_plane_normal[0],
                self.drag_plane_normal[1],
                self.drag_plane_normal[2],
            ) {
                let w = self.drag_weight;
                obj_pos[0] = self.drag_start_obj_pos[0] + (hit[0] - self.drag_start_hit[0]) * w;
                obj_pos[1] = self.drag_start_obj_pos[1] + (hit[1] - self.drag_start_hit[1]) * w;
                obj_pos[2] = self.drag_start_obj_pos[2] + (hit[2] - self.drag_start_hit[2]) * w;
            }
            return;
        }
        if (0..=2).contains(&self.active_handle) {
            let axis = self.active_handle as usize;
            let sign = self.drag_axis_sign;
            let (ax, ay, az) = match axis {
                0 => (sign, 0.0, 0.0),
                1 => (0.0, sign, 0.0),
                _ => (0.0, 0.0, sign),
            };
            if let Some(t) = project_ray_to_axis(ray, self.drag_start_obj_pos[0], self.drag_start_obj_pos[1], self.drag_start_obj_pos[2], ax, ay, az) {
                let delta = (t - self.drag_start_axis_t) * sign * self.drag_weight;
                *obj_pos = self.drag_start_obj_pos;
                obj_pos[axis] += delta;
            }
        }
    }
}

pub struct RotateGizmo {
    pub active_handle: i32,
    pub drag_start_rot: [f32; 16],
    pub prev_angle: f32,
    pub accum_angle: f32,
    pub rot_weight: f32,
    pub arc_radius: f32,
    pub arc_x: GpuMesh,
    pub arc_y: GpuMesh,
    pub arc_z: GpuMesh,
}

impl RotateGizmo {
    pub fn new(backend: &RenderBackend) -> Self {
        let arc_radius = 0.78;
        let tube_radius = 0.042;
        Self {
            active_handle: -1,
            drag_start_rot: identity_mat4(),
            prev_angle: 0.0,
            accum_angle: 0.0,
            rot_weight: 0.85,
            arc_radius,
            arc_x: Self::create_quarter_torus(backend, 0, arc_radius, tube_radius, 20, 10),
            arc_y: Self::create_quarter_torus(backend, 1, arc_radius, tube_radius, 20, 10),
            arc_z: Self::create_quarter_torus(backend, 2, arc_radius, tube_radius, 20, 10),
        }
    }

    fn create_quarter_torus(backend: &RenderBackend, axis: usize, r_maj: f32, r_min: f32, arc_segs: usize, tube_segs: usize) -> GpuMesh {
        let mut verts = Vec::new();
        let mut indices = Vec::new();
        let mut push_vert = |u: f32, v: f32, w: f32, nu: f32, nv: f32, nw: f32| {
            let (pos, normal) = match axis {
                0 => ([w, u, v], [nw, nu, nv]),
                1 => ([v, w, u], [nv, nw, nu]),
                _ => ([u, v, w], [nu, nv, nw]),
            };
            verts.push(Vertex { pos, normal, uv: [0.0, 0.0] });
        };

        for i in 0..=arc_segs {
            let theta = (i as f32 / arc_segs as f32) * PI * 0.5;
            let (ct, st) = (theta.cos(), theta.sin());
            for j in 0..=tube_segs {
                let phi = (j as f32 / tube_segs as f32) * PI * 2.0;
                let (cp, sp) = (phi.cos(), phi.sin());
                let radial = r_maj + r_min * cp;
                push_vert(radial * ct, radial * st, r_min * sp, cp * ct, cp * st, sp);
            }
        }
        let stride = (tube_segs + 1) as u16;
        for i in 0..arc_segs as u16 {
            for j in 0..tube_segs as u16 {
                let a = i * stride + j;
                let b = a + stride;
                indices.extend_from_slice(&[a, b, b + 1, a, b + 1, a + 1]);
            }
        }
        backend.create_mesh(&verts, &indices)
    }

    fn plane_angle(axis: usize, dx: f32, dy: f32, dz: f32) -> f32 {
        match axis {
            0 => dz.atan2(dy),
            1 => dx.atan2(dz),
            _ => dy.atan2(dx),
        }
    }

    pub fn try_pick(&mut self, ray: &Ray, obj_pos: [f32; 3], obj_rot: &[f32; 16], gizmo_sign: [f32; 3], gizmo_scale: f32) -> bool {
        let [ox, oy, oz] = obj_pos;
        let scaled_r = self.arc_radius * gizmo_scale;
        let band = 0.14 * gizmo_scale;
        let mut best_axis = -1i32;
        let mut best_err = band;
        let mut best_angle = 0.0;

        for axis in 0..3 {
            let (nx, ny, nz) = match axis {
                0 => (1.0, 0.0, 0.0),
                1 => (0.0, 1.0, 0.0),
                _ => (0.0, 0.0, 1.0),
            };
            if let Some((hit, _)) = intersect_ray_plane(ray, ox, oy, oz, nx, ny, nz) {
                let dx = hit[0] - ox;
                let dy = hit[1] - oy;
                let dz = hit[2] - oz;
                let (u, v) = match axis {
                    0 => (dy * gizmo_sign[1], dz * gizmo_sign[2]),
                    1 => (dz * gizmo_sign[2], dx * gizmo_sign[0]),
                    _ => (dx * gizmo_sign[0], dy * gizmo_sign[1]),
                };
                if u >= -band && v >= -band {
                    let r = (dx * dx + dy * dy + dz * dz).sqrt();
                    let err = (r - scaled_r).abs();
                    if err < best_err {
                        best_err = err;
                        best_axis = axis as i32;
                        best_angle = Self::plane_angle(axis, dx, dy, dz);
                    }
                }
            }
        }

        if best_axis != -1 {
            self.active_handle = best_axis;
            self.drag_start_rot = *obj_rot;
            self.prev_angle = best_angle;
            self.accum_angle = 0.0;
            return true;
        }
        false
    }

    pub fn drag(&mut self, ray: &Ray, obj_pos: [f32; 3], obj_rot: &mut [f32; 16]) {
        if self.active_handle == -1 {
            return;
        }
        let axis = self.active_handle as usize;
        let (nx, ny, nz) = match axis {
            0 => (1.0, 0.0, 0.0),
            1 => (0.0, 1.0, 0.0),
            _ => (0.0, 0.0, 1.0),
        };
        if let Some((hit, _)) = intersect_ray_plane(ray, obj_pos[0], obj_pos[1], obj_pos[2], nx, ny, nz) {
            let cur = Self::plane_angle(axis, hit[0] - obj_pos[0], hit[1] - obj_pos[1], hit[2] - obj_pos[2]);
            let mut delta = cur - self.prev_angle;
            if delta > PI { delta -= PI * 2.0; }
            if delta < -PI { delta += PI * 2.0; }
            self.prev_angle = cur;
            self.accum_angle += delta * self.rot_weight;
            let delta_rot = make_axis_rotation_mat4(axis, self.accum_angle);
            *obj_rot = multiply_mat4(&delta_rot, &self.drag_start_rot);
        }
    }
}

pub struct ScaleGizmo {
    pub active_handle: i32,
    pub drag_start_scale: [f32; 3],
    pub drag_start_axis_t: f32,
    pub drag_axis_sign: f32,
    pub drag_gizmo_scale: f32,
    pub scale_weight: f32,
    pub axis_x: GpuMesh,
    pub axis_y: GpuMesh,
    pub axis_z: GpuMesh,
    pub center_cube: GpuMesh,
}

impl ScaleGizmo {
    pub fn new(backend: &RenderBackend) -> Self {
        Self {
            active_handle: -1,
            drag_start_scale: [1.0; 3],
            drag_start_axis_t: 0.0,
            drag_axis_sign: 1.0,
            drag_gizmo_scale: 1.0,
            scale_weight: 0.85,
            axis_x: Self::create_scale_axis(backend, 0),
            axis_y: Self::create_scale_axis(backend, 1),
            axis_z: Self::create_scale_axis(backend, 2),
            center_cube: create_box_mesh(backend, 0.115),
        }
    }

    fn create_scale_axis(backend: &RenderBackend, axis: usize) -> GpuMesh {
        let segs = 12;
        let shaft_r = 0.045;
        let shaft_len = 0.68;
        let mut verts = Vec::new();
        let mut indices = Vec::new();
        let mut push_vert = |lx: f32, ly: f32, lz: f32, lnx: f32, lny: f32, lnz: f32| {
            let (x, y, z, nx, ny, nz) = if axis == 0 {
                (ly, -lx, lz, lny, -lnx, lnz)
            } else if axis == 2 {
                (lx, -lz, ly, lnx, -lnz, lny)
            } else {
                (lx, ly, lz, lnx, lny, lnz)
            };
            verts.push(Vertex { pos: [x, y, z], normal: [nx, ny, nz], uv: [0.0, 0.0] });
        };

        let base_cyl = verts.len() as u16;
        for i in 0..=segs {
            let theta = (i as f32 / segs as f32) * PI * 2.0;
            let (c, s) = (theta.cos(), theta.sin());
            push_vert(c * shaft_r, 0.0, s * shaft_r, c, 0.0, s);
            push_vert(c * shaft_r, shaft_len, s * shaft_r, c, 0.0, s);
        }
        for i in 0..segs as u16 {
            let a = base_cyl + i * 2;
            indices.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
        }
        backend.create_mesh(&verts, &indices)
    }

    pub fn try_pick(&mut self, ray: &Ray, obj_pos: [f32; 3], obj_scale: [f32; 3], gizmo_sign: [f32; 3], gizmo_scale: f32) -> bool {
        let [ox, oy, oz] = obj_pos;
        let min_t = 0.13 * gizmo_scale;
        let max_t = 0.90 * gizmo_scale;
        let mut best_axis = -1i32;
        let mut best_dist = 0.11 * gizmo_scale;
        let mut best_t = 0.0;

        for axis in 0..3 {
            let sign = gizmo_sign[axis];
            let (ax, ay, az) = match axis {
                0 => (sign, 0.0, 0.0),
                1 => (0.0, sign, 0.0),
                _ => (0.0, 0.0, sign),
            };
            if let Some(t) = project_ray_to_axis(ray, ox, oy, oz, ax, ay, az) {
                let clamped_t = t.clamp(min_t, max_t);
                let px = ox + ax * clamped_t;
                let py = oy + ay * clamped_t;
                let pz = oz + az * clamped_t;
                let rx = px - ray.ox;
                let ry = py - ray.oy;
                let rz = pz - ray.oz;
                let proj = (rx * ray.dx + ry * ray.dy + rz * ray.dz).max(0.0);
                let qx = ray.ox + ray.dx * proj;
                let qy = ray.oy + ray.dy * proj;
                let qz = ray.oz + ray.dz * proj;
                let dist = ((px - qx).powi(2) + (py - qy).powi(2) + (pz - qz).powi(2)).sqrt();
                if dist < best_dist {
                    best_dist = dist;
                    best_axis = axis as i32;
                    best_t = t;
                }
            }
        }

        if best_axis != -1 {
            self.active_handle = best_axis;
            self.drag_start_scale = obj_scale;
            self.drag_start_axis_t = best_t;
            self.drag_axis_sign = gizmo_sign[best_axis as usize];
            self.drag_gizmo_scale = gizmo_scale;
            return true;
        }
        false
    }

    pub fn drag(&self, ray: &Ray, obj_pos: [f32; 3], obj_scale: &mut [f32; 3]) {
        if !(0..=2).contains(&self.active_handle) {
            return;
        }
        let axis = self.active_handle as usize;
        let sign = self.drag_axis_sign;
        let (ax, ay, az) = match axis {
            0 => (sign, 0.0, 0.0),
            1 => (0.0, sign, 0.0),
            _ => (0.0, 0.0, sign),
        };
        if let Some(t) = project_ray_to_axis(ray, obj_pos[0], obj_pos[1], obj_pos[2], ax, ay, az) {
            let delta = (t - self.drag_start_axis_t) * sign * self.scale_weight / self.drag_gizmo_scale;
            *obj_scale = self.drag_start_scale;
            obj_scale[axis] = (self.drag_start_scale[axis] + delta).max(0.1);
        }
    }
}
