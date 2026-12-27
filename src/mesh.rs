use crate::math::{V3};

/// Material ids shared with the world shader (WORLD_FS in render.rs).
/// 0 generic, 1 terrain, 2 stone masonry, 3 roof shingle, 4 plaster, 5 wood bark, 6 rock, 7 foliage,
/// 8 unlit additive (no fog), 9 unlit with fog (lit windows), 10 water, 11 waterfall, 12 portal,
/// 13 grass tufts (cut past the grass distance), 14 small detail (flowers, cut past the detail
/// distance), 15 faceted crystal (fresnel rim + sun glint), 16 characters (cloth, skin and fur:
/// soft wrap light with a sky rim and no ground grain).
pub const MAT_GENERIC: f32 = 0.0;
pub const MAT_TERRAIN: f32 = 1.0;
pub const MAT_STONE: f32 = 2.0;
pub const MAT_ROOF: f32 = 3.0;
pub const MAT_PLASTER: f32 = 4.0;
pub const MAT_WOOD: f32 = 5.0;
pub const MAT_ROCK: f32 = 6.0;
pub const MAT_LEAF: f32 = 7.0;
pub const MAT_UNLIT: f32 = 8.0;
pub const MAT_EMISSIVE: f32 = 9.0;
pub const MAT_WATER: f32 = 10.0;
pub const MAT_WATERFALL: f32 = 11.0;
pub const MAT_PORTAL: f32 = 12.0;
pub const MAT_GRASS: f32 = 13.0;
pub const MAT_DETAIL: f32 = 14.0;
pub const MAT_CRYSTAL: f32 = 15.0;
pub const MAT_CHAR: f32 = 16.0;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct WorldVertex {
    pub pos: [f32; 3],
    pub norm: [f32; 3],
    pub color: [f32; 4],
    /// Material id, see MAT_* constants.
    pub mat: f32,
    /// Explicit UV for special materials (waterfall, portal). Other materials use world-projected UVs.
    pub uv: [f32; 2],
}

impl WorldVertex {
    pub fn new(p: V3, n: V3, c: [f32; 4]) -> Self {
        Self {
            pos: [p.x, p.y, p.z],
            norm: [n.x, n.y, n.z],
            color: c,
            mat: 0.0,
            uv: [0.0, 0.0],
        }
    }
    pub fn with_mat(p: V3, n: V3, c: [f32; 4], mat: f32) -> Self {
        Self {
            pos: [p.x, p.y, p.z],
            norm: [n.x, n.y, n.z],
            color: c,
            mat,
            uv: [0.0, 0.0],
        }
    }
    pub fn special(p: V3, n: V3, c: [f32; 4], mat: f32, u: f32, v: f32) -> Self {
        Self {
            pos: [p.x, p.y, p.z],
            norm: [n.x, n.y, n.z],
            color: c,
            mat,
            uv: [u, v],
        }
    }
}

#[derive(Default, Clone)]
pub struct MeshData {
    pub verts: Vec<WorldVertex>,
    pub idx: Vec<u16>,
}

/// Builder for indexed world geometry. Indices are u16, so keep each mesh under 65k vertices.
pub struct MeshBuilder {
    pub verts: Vec<WorldVertex>,
    pub idx: Vec<u16>,
    /// Material id assigned to every vertex added from now on.
    pub cur_mat: f32,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self {
            verts: Vec::new(),
            idx: Vec::new(),
            cur_mat: 0.0,
        }
    }

    /// Select the material for all following geometry (MAT_* constants in this module).
    pub fn set_mat(&mut self, m: f32) {
        self.cur_mat = m;
    }

    pub fn vert(&mut self, p: V3, n: V3, c: [f32; 4]) -> u16 {
        let i = self.verts.len();
        self.verts.push(WorldVertex::with_mat(p, n, c, self.cur_mat));
        i as u16
    }

    pub fn tri_idx(&mut self, a: u16, b: u16, c: u16) {
        self.idx.push(a);
        self.idx.push(b);
        self.idx.push(c);
    }

    /// Triangle with a flat normal computed from winding (counter-clockwise seen from outside).
    pub fn tri(&mut self, a: V3, b: V3, c: V3, color: [f32; 4]) {
        let n = (b - a).cross(c - a).norm();
        let ia = self.vert(a, n, color);
        let ib = self.vert(b, n, color);
        let ic = self.vert(c, n, color);
        self.tri_idx(ia, ib, ic);
    }

    /// Triangle with explicit normals (smooth shading).
    pub fn tri_n(&mut self, a: V3, na: V3, b: V3, nb: V3, c: V3, nc: V3, color: [f32; 4]) {
        let ia = self.vert(a, na, color);
        let ib = self.vert(b, nb, color);
        let ic = self.vert(c, nc, color);
        self.tri_idx(ia, ib, ic);
    }

    /// Quad p0,p1,p2,p3 with counter-clockwise winding. Explicit normal is shared by all corners.
    pub fn quad_n(&mut self, p0: V3, p1: V3, p2: V3, p3: V3, n: V3, color: [f32; 4]) {
        let a = self.vert(p0, n, color);
        let b = self.vert(p1, n, color);
        let c = self.vert(p2, n, color);
        let d = self.vert(p3, n, color);
        self.idx.extend_from_slice(&[a, b, c, a, c, d]);
    }

    /// Axis-aligned quad in the XZ plane facing up.
    pub fn ground_quad(&mut self, p0: V3, p1: V3, p2: V3, p3: V3, color: [f32; 4]) {
        self.quad_n(p0, p1, p2, p3, V3::UP, color);
    }

    /// Oriented box described by half-axis vectors. Basis must be right handed.
    pub fn box_axes(&mut self, c: V3, ax: V3, ay: V3, az: V3, color: [f32; 4]) {
        let nx = ay.cross(az).norm();
        let ny = az.cross(ax).norm();
        let nz = ax.cross(ay).norm();
        let px = c + ax;
        let mx = c - ax;
        let py = c + ay;
        let my = c - ay;
        let pz = c + az;
        let mz = c - az;
        // +X and -X
        self.quad_n(px - ay - az, px + ay - az, px + ay + az, px - ay + az, nx, color);
        self.quad_n(mx + ay - az, mx - ay - az, mx - ay + az, mx + ay + az, -nx, color);
        // +Y and -Y
        self.quad_n(py - az - ax, py - az + ax, py + az + ax, py + az - ax, ny, color);
        self.quad_n(my + az - ax, my + az + ax, my - az + ax, my - az - ax, -ny, color);
        // +Z and -Z
        self.quad_n(pz - ax - ay, pz + ax - ay, pz + ax + ay, pz - ax + ay, nz, color);
        self.quad_n(mz + ax - ay, mz - ax - ay, mz - ax + ay, mz + ax + ay, -nz, color);
    }

    /// Box with yaw around Y (radians) and half extents (hx, hy, hz).
    pub fn box_yaw(&mut self, center: V3, hx: f32, hy: f32, hz: f32, yaw: f32, color: [f32; 4]) {
        let (s, c) = yaw.sin_cos();
        let ax = V3::new(c * hx, 0.0, -s * hx);
        let ay = V3::new(0.0, hy, 0.0);
        let az = V3::new(s * hz, 0.0, c * hz);
        self.box_axes(center, ax, ay, az, color);
    }

    pub fn box_aabb(&mut self, center: V3, hx: f32, hy: f32, hz: f32, color: [f32; 4]) {
        self.box_yaw(center, hx, hy, hz, 0.0, color);
    }

    /// Box between two points with a square cross section.
    pub fn beam(&mut self, a: V3, b: V3, radius: f32, color: [f32; 4]) {
        let d = b - a;
        let len = d.len();
        if len < 0.0001 {
            return;
        }
        let dir = d * (1.0 / len);
        let mut side = dir.cross(V3::UP);
        if side.len() < 0.01 {
            side = dir.cross(V3::new(1.0, 0.0, 0.0));
        }
        let side = side.norm() * radius;
        let up = dir.cross(side).norm() * radius;
        let ax = side;
        let ay = dir * (len * 0.5);
        let az = up;
        // dir x side x up may be left-handed; box_axes only uses cross products for normals.
        let c = (a + b) * 0.5;
        let nx = ay.cross(az).norm();
        let ny = az.cross(ax).norm();
        let nz = ax.cross(ay).norm();
        let px = c + ax;
        let mx = c - ax;
        let py = c + ay;
        let my = c - ay;
        let pz = c + az;
        let mz = c - az;
        self.quad_n(px - ay - az, px + ay - az, px + ay + az, px - ay + az, nx, color);
        self.quad_n(mx + ay - az, mx - ay - az, mx - ay + az, mx + ay + az, -nx, color);
        self.quad_n(py - az - ax, py - az + ax, py + az + ax, py + az - ax, ny, color);
        self.quad_n(my + az - ax, my + az + ax, my - az + ax, my - az - ax, -ny, color);
        self.quad_n(pz - ax - ay, pz + ax - ay, pz + ax + ay, pz - ax + ay, nz, color);
        self.quad_n(mz + ax - ay, mz - ax - ay, mz - ax + ay, mz + ax + ay, -nz, color);
    }

    /// Tapered round prism between two points (radius r0 at `a`, radius r1 at `b`), smooth shaded,
    /// with flat end caps. Good for limbs, tails, horns, necks and staffs.
    pub fn taper(&mut self, a: V3, b: V3, r0: f32, r1: f32, sides: usize, color: [f32; 4]) {
        let d = b - a;
        let len = d.len();
        if len < 1e-4 {
            return;
        }
        let n = sides.max(4);
        let dir = d * (1.0 / len);
        let mut side = dir.cross(V3::UP);
        if side.len() < 0.01 {
            side = dir.cross(V3::new(1.0, 0.0, 0.0));
        }
        let side = side.norm();
        let up = dir.cross(side).norm();
        let slope = (r0 - r1) / len;
        let ring = |mb: &mut MeshBuilder, c: V3, r: f32| {
            for i in 0..=n {
                let th = std::f32::consts::TAU * i as f32 / n as f32;
                let radial = side * th.cos() + up * th.sin();
                let p = c + radial * r;
                let nrm = (radial + dir * slope).norm();
                mb.verts.push(WorldVertex::with_mat(p, nrm, color, mb.cur_mat));
            }
        };
        let base = self.verts.len() as u16;
        ring(self, a, r0);
        ring(self, b, r1);
        let row = (n + 1) as u16;
        for i in 0..n as u16 {
            let a0 = base + i;
            let b0 = a0 + 1;
            let c0 = a0 + row;
            let d0 = c0 + 1;
            self.idx.extend_from_slice(&[a0, c0, b0, b0, c0, d0]);
        }
        for (c, r, nb) in [(a, r0, -dir), (b, r1, dir)] {
            if r <= 1e-4 {
                continue;
            }
            let ic = self.vert(c, nb, color);
            for i in 0..n as u16 {
                let th0 = std::f32::consts::TAU * i as f32 / n as f32;
                let th1 = std::f32::consts::TAU * (i + 1) as f32 / n as f32;
                let p0 = c + (side * th0.cos() + up * th0.sin()) * r;
                let p1 = c + (side * th1.cos() + up * th1.sin()) * r;
                let i0 = self.vert(p0, nb, color);
                let i1 = self.vert(p1, nb, color);
                self.tri_idx(ic, i0, i1);
            }
        }
    }

    /// Tapered elliptical column standing on `base` (height along Y), rotated by `yaw`.
    /// Radii are half widths on X and Z. Good for tunics, torsos, sleeves and skirts.
    pub fn frustum(&mut self, base: V3, rx0: f32, rz0: f32, rx1: f32, rz1: f32, height: f32, sides: usize, yaw: f32, color: [f32; 4]) {
        let n = sides.max(4);
        let (sy, cy) = yaw.sin_cos();
        let rot = |x: f32, z: f32| -> (f32, f32) { (x * cy + z * sy, -x * sy + z * cy) };
        let mut ring = |mb: &mut MeshBuilder, y: f32, rx: f32, rz: f32, ny: f32| {
            for i in 0..=n {
                let th = std::f32::consts::TAU * i as f32 / n as f32;
                let (lx, lz) = rot(th.cos() * rx, th.sin() * rz);
                let (nx0, nz0) = rot(th.cos(), th.sin());
                let _ = ny;
                let nrm = V3::new(nx0, (rx - rx1 + rz - rz1) * 0.5 / height.max(0.05), nz0).norm();
                let p = base + V3::new(lx, y, lz);
                mb.verts.push(WorldVertex::with_mat(p, nrm, color, mb.cur_mat));
            }
        };
        let i0 = self.verts.len() as u16;
        ring(self, 0.0, rx0, rz0, 0.0);
        ring(self, height, rx1, rz1, 1.0);
        let row = (n + 1) as u16;
        for i in 0..n as u16 {
            let a0 = i0 + i;
            let b0 = a0 + 1;
            let c0 = a0 + row;
            let d0 = c0 + 1;
            self.idx.extend_from_slice(&[a0, c0, b0, b0, c0, d0]);
        }
        let top_c = base + V3::new(0.0, height, 0.0);
        let bot_c = base;
        let it = self.vert(top_c, V3::UP, color);
        let ib = self.vert(bot_c, -V3::UP, color);
        for i in 0..n as u16 {
            let th0 = std::f32::consts::TAU * i as f32 / n as f32;
            let th1 = std::f32::consts::TAU * (i + 1) as f32 / n as f32;
            let (tx0, tz0) = rot(th0.cos() * rx1, th0.sin() * rz1);
            let (tx1, tz1) = rot(th1.cos() * rx1, th1.sin() * rz1);
            let (bx0, bz0) = rot(th0.cos() * rx0, th0.sin() * rz0);
            let (bx1, bz1) = rot(th1.cos() * rx0, th1.sin() * rz0);
            let a = self.vert(top_c + V3::new(tx0, 0.0, tz0), V3::UP, color);
            let b = self.vert(top_c + V3::new(tx1, 0.0, tz1), V3::UP, color);
            self.tri_idx(it, a, b);
            let c = self.vert(bot_c + V3::new(bx0, 0.0, bz0), -V3::UP, color);
            let d = self.vert(bot_c + V3::new(bx1, 0.0, bz1), -V3::UP, color);
            self.tri_idx(ib, d, c);
        }
    }

    /// Low-poly ellipsoid, smooth shaded.
    pub fn ellipsoid(&mut self, center: V3, radii: V3, segs: usize, rings: usize, color: [f32; 4], yaw: f32) {
        let segs = segs.max(4);
        let rings = rings.max(2);
        let (sy, cy) = yaw.sin_cos();
        let rot = |x: f32, z: f32| -> (f32, f32) { (x * cy + z * sy, -x * sy + z * cy) };
        let base = self.verts.len() as u16;
        for r in 0..=rings {
            let phi = std::f32::consts::PI * (r as f32) / (rings as f32);
            let y = phi.cos();
            let rr = phi.sin();
            for s in 0..=segs {
                let th = std::f32::consts::TAU * (s as f32) / (segs as f32);
                let ux = th.cos() * rr;
                let uz = th.sin() * rr;
                let (rx, rz) = rot(ux * radii.x, uz * radii.z);
                let p = V3::new(center.x + rx, center.y + y * radii.y, center.z + rz);
                let (nx0, nz0) = rot(ux / radii.x, uz / radii.z);
                let n = V3::new(nx0, y / radii.y, nz0).norm();
                self.verts.push(WorldVertex::with_mat(p, n, color, self.cur_mat));
            }
        }
        let row = (segs + 1) as u16;
        for r in 0..rings as u16 {
            for s in 0..segs as u16 {
                let a = base + r * row + s;
                let b = a + 1;
                let c = a + row;
                let d = c + 1;
                self.idx.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }

    /// Cone with a base cap. Useful for conifers, roofs, spikes and tents.
    pub fn cone(&mut self, base: V3, radius: f32, height: f32, sides: usize, color: [f32; 4]) {
        let n = sides.max(3);
        let apex = base + V3::new(0.0, height, 0.0);
        for i in 0..n {
            let a0 = std::f32::consts::TAU * (i as f32) / (n as f32);
            let a1 = std::f32::consts::TAU * ((i + 1) as f32) / (n as f32);
            let p0 = base + V3::new(a0.cos() * radius, 0.0, a0.sin() * radius);
            let p1 = base + V3::new(a1.cos() * radius, 0.0, a1.sin() * radius);
            let mid = (a0 + a1) * 0.5;
            let nrm = V3::new(mid.cos() * height, radius, mid.sin() * height).norm();
            let ia = self.vert(p0, nrm, color);
            let ib = self.vert(p1, nrm, color);
            let ic = self.vert(apex, nrm, color);
            self.tri_idx(ia, ib, ic);
            // base
            let dn = V3::new(0.0, -1.0, 0.0);
            let ja = self.vert(p0, dn, color);
            let jb = self.vert(p1, dn, color);
            let jc = self.vert(base, dn, color);
            self.tri_idx(ja, jc, jb);
        }
    }

    /// Rectangular pyramid (hip roof), base centered at `base`.
    pub fn pyramid(&mut self, base: V3, hx: f32, hz: f32, height: f32, color: [f32; 4]) {
        let apex = base + V3::new(0.0, height, 0.0);
        let p = [
            base + V3::new(-hx, 0.0, -hz),
            base + V3::new(hx, 0.0, -hz),
            base + V3::new(hx, 0.0, hz),
            base + V3::new(-hx, 0.0, hz),
        ];
        for i in 0..4 {
            let a = p[i];
            let b = p[(i + 1) % 4];
            // Outward normal from apex and edge.
            let n = (b - a).cross(apex - a).norm();
            let n = if n.y < 0.0 { -n } else { n };
            let ia = self.vert(a, n, color);
            let ib = self.vert(b, n, color);
            let ic = self.vert(apex, n, color);
            self.tri_idx(ia, ib, ic);
        }
        // base underside
        self.ground_quad(p[3], p[2], p[1], p[0], color);
    }

    /// A vertical prism with a regular polygon footprint (towers, trunks, crystals).
    pub fn prism(&mut self, base: V3, radius_bottom: f32, radius_top: f32, height: f32, sides: usize, color: [f32; 4]) {
        let n = sides.max(3);
        let top_y = base.y + height;
        for i in 0..n {
            let a0 = std::f32::consts::TAU * (i as f32) / (n as f32);
            let a1 = std::f32::consts::TAU * ((i + 1) as f32) / (n as f32);
            let b0 = base + V3::new(a0.cos() * radius_bottom, 0.0, a0.sin() * radius_bottom);
            let b1 = base + V3::new(a1.cos() * radius_bottom, 0.0, a1.sin() * radius_bottom);
            let t0 = V3::new(base.x + a0.cos() * radius_top, top_y, base.z + a0.sin() * radius_top);
            let t1 = V3::new(base.x + a1.cos() * radius_top, top_y, base.z + a1.sin() * radius_top);
            let mid = (a0 + a1) * 0.5;
            let nrm = V3::new(mid.cos(), (radius_bottom - radius_top) / height.max(0.1), mid.sin()).norm();
            self.quad_n(b0, b1, t1, t0, nrm, color);
        }
        // top cap
        for i in 1..n - 1 {
            let a0 = std::f32::consts::TAU * (i as f32) / (n as f32);
            let a1 = std::f32::consts::TAU * ((i + 1) as f32) / (n as f32);
            let p0 = V3::new(base.x + a0.cos() * radius_top, top_y, base.z + a0.sin() * radius_top);
            let p1 = V3::new(base.x + a1.cos() * radius_top, top_y, base.z + a1.sin() * radius_top);
            self.tri(base + V3::new(0.0, height, 0.0), p0, p1, color);
        }
    }

    /// Unlit camera-facing quad for particles and glows.
    pub fn billboard(&mut self, center: V3, right: V3, up: V3, size: f32, color: [f32; 4]) {
        let r = right * size;
        let u = up * size;
        let n = V3::ZERO;
        let a = self.vert(center - r - u, n, color);
        let b = self.vert(center + r - u, n, color);
        let c = self.vert(center + r + u, n, color);
        let d = self.vert(center - r + u, n, color);
        self.idx.extend_from_slice(&[a, b, c, a, c, d]);
    }

    /// Append another builder's indexed geometry (e.g. an unlit glow sub-mesh).
    pub fn append_mesh(&mut self, other: MeshBuilder) {
        let base = self.verts.len() as u16;
        self.verts.extend(other.verts);
        self.idx.extend(other.idx.into_iter().map(|i| i.wrapping_add(base)));
    }

    pub fn finish(self) -> MeshData {
        MeshData {
            verts: self.verts,
            idx: self.idx,
        }
    }
}

impl MeshData {
    /// Append all triangles to a non-indexed vertex list (for dynamic batches).
    pub fn append_to(&self, out: &mut Vec<WorldVertex>) {
        for &i in &self.idx {
            if let Some(v) = self.verts.get(i as usize) {
                out.push(*v);
            }
        }
    }
}
