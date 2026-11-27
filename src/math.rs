#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub ox: f32,
    pub oy: f32,
    pub oz: f32,
    pub dx: f32,
    pub dy: f32,
    pub dz: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CamBasis {
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub forward: [f32; 3],
}

pub fn identity_mat4() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ]
}

pub fn make_axis_rotation_mat4(axis: usize, angle: f32) -> [f32; 16] {
    let mut out = identity_mat4();
    let c = angle.cos();
    let s = angle.sin();
    match axis {
        0 => {
            out[5] = c;  out[9] = -s;
            out[6] = s;  out[10] = c;
        }
        1 => {
            out[0] = c;  out[8] = s;
            out[2] = -s; out[10] = c;
        }
        _ => {
            out[0] = c;  out[4] = -s;
            out[1] = s;  out[5] = c;
        }
    }
    out
}

pub fn multiply_mat4(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        let c4 = col * 4;
        let (b0, b1, b2, b3) = (b[c4], b[c4 + 1], b[c4 + 2], b[c4 + 3]);
        out[c4]     = a[0] * b0 + a[4] * b1 + a[8]  * b2 + a[12] * b3;
        out[c4 + 1] = a[1] * b0 + a[5] * b1 + a[9]  * b2 + a[13] * b3;
        out[c4 + 2] = a[2] * b0 + a[6] * b1 + a[10] * b2 + a[14] * b3;
        out[c4 + 3] = a[3] * b0 + a[7] * b1 + a[11] * b2 + a[15] * b3;
    }
    out
}

pub fn perspective_mat4(tan_half_fov: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let f = 1.0 / tan_half_fov;
    let nf = 1.0 / (near - far);
    // Note: wgpu uses [0, 1] depth range, whereas WebGL uses [-1, 1].
    // Standard right-handed perspective for wgpu [0, 1] depth:
    [
        f / aspect, 0.0, 0.0, 0.0,
        0.0, f, 0.0, 0.0,
        0.0, 0.0, far * nf, -1.0,
        0.0, 0.0, (far * near) * nf, 0.0,
    ]
}

pub fn project_ray_to_axis(ray: &Ray, ox: f32, oy: f32, oz: f32, ax: f32, ay: f32, az: f32) -> Option<f32> {
    let wx = ray.ox - ox;
    let wy = ray.oy - oy;
    let wz = ray.oz - oz;

    let b = ray.dx * ax + ray.dy * ay + ray.dz * az;
    let d = ray.dx * wx + ray.dy * wy + ray.dz * wz;
    let e = ax * wx + ay * wy + az * wz;

    let denom = 1.0 - b * b;
    if denom < 0.06 {
        return None;
    }
    Some((e - b * d) / denom)
}

pub fn intersect_ray_plane(ray: &Ray, ox: f32, oy: f32, oz: f32, nx: f32, ny: f32, nz: f32) -> Option<([f32; 3], f32)> {
    let denom = ray.dx * nx + ray.dy * ny + ray.dz * nz;
    if denom.abs() < 0.08 {
        return None;
    }
    let vx = ox - ray.ox;
    let vy = oy - ray.oy;
    let vz = oz - ray.oz;
    let t = (vx * nx + vy * ny + vz * nz) / denom;
    if t < 0.0 {
        return None;
    }
    Some(([ray.ox + ray.dx * t, ray.oy + ray.dy * t, ray.oz + ray.dz * t], denom.abs()))
}

pub fn intersect_ray_object_box(
    ray: &Ray,
    pos: [f32; 3],
    rot: &[f32; 16],
    scale: [f32; 3],
    half_extents: [f32; 3],
) -> Option<f32> {
    let rx = ray.ox - pos[0];
    let ry = ray.oy - pos[1];
    let rz = ray.oz - pos[2];

    let sx = scale[0].max(0.001);
    let sy = scale[1].max(0.001);
    let sz = scale[2].max(0.001);

    let lo = [
        (rx * rot[0] + ry * rot[1] + rz * rot[2]) / sx,
        (rx * rot[4] + ry * rot[5] + rz * rot[6]) / sy,
        (rx * rot[8] + ry * rot[9] + rz * rot[10]) / sz,
    ];
    let ld = [
        (ray.dx * rot[0] + ray.dy * rot[1] + ray.dz * rot[2]) / sx,
        (ray.dx * rot[4] + ray.dy * rot[5] + ray.dz * rot[6]) / sy,
        (ray.dx * rot[8] + ray.dy * rot[9] + ray.dz * rot[10]) / sz,
    ];

    let mut t_min = 0.0f32;
    let mut t_max = f32::INFINITY;

    for i in 0..3 {
        let h = half_extents[i];
        let d = ld[i];
        let o = lo[i];
        if d.abs() < 1e-6 {
            if o < -h || o > h {
                return None;
            }
        } else {
            let inv_d = 1.0 / d;
            let mut t1 = (-h - o) * inv_d;
            let mut t2 = (h - o) * inv_d;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            if t1 > t_min { t_min = t1; }
            if t2 < t_max { t_max = t2; }
            if t_min > t_max {
                return None;
            }
        }
    }

    if t_min >= 0.0 { Some(t_min) } else { None }
}

pub struct OrbitCamera {
    pub radius: f32,
    pub min_radius: f32,
    pub max_radius: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub min_pitch: f32,
    pub max_pitch: f32,
    pub tx: f32,
    pub ty: f32,
    pub tz: f32,
    pub orbit_sensitivity: f32,
    pub pan_sensitivity: f32,
    pub zoom_sensitivity: f32,
    pub eye: [f32; 3],
    pub basis: CamBasis,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            radius: 3.6,
            min_radius: 1.2,
            max_radius: 14.0,
            yaw: 0.6108,
            pitch: 0.4363,
            min_pitch: -1.45,
            max_pitch: 1.45,
            tx: 0.0,
            ty: 0.0,
            tz: 0.0,
            orbit_sensitivity: 0.005,
            pan_sensitivity: 0.0012,
            zoom_sensitivity: 0.006,
            eye: [0.0; 3],
            basis: CamBasis::default(),
        }
    }
}

impl OrbitCamera {
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * self.orbit_sensitivity;
        self.pitch = (self.pitch + dy * self.orbit_sensitivity).clamp(self.min_pitch, self.max_pitch);
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        let cp = self.pitch.cos();
        let sp = self.pitch.sin();
        let cy = self.yaw.cos();
        let sy = self.yaw.sin();

        let bx = cp * sy;
        let by = sp;
        let bz = cp * cy;

        let mut rx = bz;
        let mut ry = 0.0f32;
        let mut rz = -bx;
        let r_len = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-6);
        rx /= r_len; ry /= r_len; rz /= r_len;

        let ux = by * rz - bz * ry;
        let uy = bz * rx - bx * rz;
        let uz = bx * ry - by * rx;

        let scale = self.radius * self.pan_sensitivity;
        self.tx += (-rx * dx + ux * dy) * scale;
        self.ty += (-ry * dx + uy * dy) * scale;
        self.tz += (-rz * dx + uz * dy) * scale;
    }

    pub fn zoom(&mut self, delta: f32) {
        self.radius = (self.radius + delta * self.radius * self.zoom_sensitivity)
            .clamp(self.min_radius, self.max_radius);
    }

    pub fn get_world_ray(&self, ndc_x: f32, ndc_y: f32, aspect: f32, tan_half_fov: f32) -> Ray {
        let r = self.basis.right;
        let u = self.basis.up;
        let f = self.basis.forward;
        let sx = ndc_x * aspect * tan_half_fov;
        let sy = ndc_y * tan_half_fov;

        let dx = f[0] + r[0] * sx + u[0] * sy;
        let dy = f[1] + r[1] * sx + u[1] * sy;
        let dz = f[2] + r[2] * sx + u[2] * sy;
        let len = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-6);

        Ray {
            ox: self.eye[0],
            oy: self.eye[1],
            oz: self.eye[2],
            dx: dx / len,
            dy: dy / len,
            dz: dz / len,
        }
    }

    pub fn get_view_matrix(&mut self) -> [f32; 16] {
        let cp = self.pitch.cos();
        let sp = self.pitch.sin();
        let cy = self.yaw.cos();
        let sy = self.yaw.sin();

        let ex = self.tx + self.radius * cp * sy;
        let ey = self.ty + self.radius * sp;
        let ez = self.tz + self.radius * cp * cy;
        self.eye = [ex, ey, ez];

        let mut bx = ex - self.tx;
        let mut by = ey - self.ty;
        let mut bz = ez - self.tz;
        let dist = (bx * bx + by * by + bz * bz).sqrt().max(1e-6);
        bx /= dist; by /= dist; bz /= dist;

        let mut rx = bz;
        let mut ry = 0.0f32;
        let mut rz = -bx;
        let r_len = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-6);
        rx /= r_len; ry /= r_len; rz /= r_len;

        let ux = by * rz - bz * ry;
        let uy = bz * rx - bx * rz;
        let uz = bx * ry - by * rx;

        self.basis.right = [rx, ry, rz];
        self.basis.up = [ux, uy, uz];
        self.basis.forward = [-bx, -by, -bz];

        let tx_view = -(rx * ex + ry * ey + rz * ez);
        let ty_view = -(ux * ex + uy * ey + uz * ez);
        let tz_view = -(bx * ex + by * ey + bz * ez);

        [
            rx, ux, bx, 0.0,
            ry, uy, by, 0.0,
            rz, uz, bz, 0.0,
            tx_view, ty_view, tz_view, 1.0,
        ]
    }
}
