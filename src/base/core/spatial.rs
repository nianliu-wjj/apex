/// Simple pinhole perspective 3D camera shared by retained views and renderers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3D {
    position: [f32; 3],
    fov_y_deg: f32,
    near: f32,
    far: f32,
}

impl Camera3D {
    /// Creates a perspective camera looking down the `-Z` axis from `position`.
    #[must_use]
    pub fn new(position: [f32; 3], fov_y_deg: f32, near: f32, far: f32) -> Self {
        let near = near.max(0.01);
        Self {
            position,
            fov_y_deg: if fov_y_deg.is_nan() {
                60.0
            } else {
                fov_y_deg.clamp(15.0, 140.0)
            },
            near,
            far: far.max(near + 1.0),
        }
    }

    /// Projects a world-space 3D point onto viewport `[width, height]`, returning `([sx, sy], depth)`.
    #[must_use]
    pub fn project(&self, world: [f32; 3], viewport: [f32; 2]) -> Option<([f32; 2], f32)> {
        let dx = world[0] - self.position[0];
        let dy = world[1] - self.position[1];
        let depth = self.position[2] - world[2];
        if !depth.is_finite()
            || depth < self.near
            || depth > self.far
            || !viewport
                .into_iter()
                .all(|extent| extent.is_finite() && extent > 0.0)
        {
            return None;
        }
        let half_rad = (self.fov_y_deg * 0.5).to_radians();
        let f = 1.0 / half_rad.tan();
        let aspect = viewport[0] / viewport[1];
        let ndc_x = (dx * f / aspect) / depth;
        let ndc_y = (dy * f) / depth;
        let sx = (ndc_x * 0.5 + 0.5) * viewport[0];
        let sy = (0.5 - ndc_y * 0.5) * viewport[1];
        (sx.is_finite() && sy.is_finite()).then_some(([sx, sy], depth))
    }
}

#[cfg(test)]
mod tests {
    use super::Camera3D;

    #[test]
    fn camera_projects_finite_coordinates_and_enforces_depth_planes() {
        let screen = [160.0, 100.0];
        let camera = Camera3D::new([1.0, 2.0, 8.0], f32::NAN, 2.0, 6.0);
        assert_eq!(
            camera.project([1.0, 2.0, 6.0], screen),
            Some(([80.0, 50.0], 2.0))
        );
        assert_eq!(
            camera.project([1.0, 2.0, 2.0], screen),
            Some(([80.0, 50.0], 6.0))
        );
        for point in [
            [1.0, 2.0, 6.5],
            [1.0, 2.0, 1.0],
            [f32::INFINITY, 2.0, 6.0],
            [1.0, 2.0, f32::NAN],
        ] {
            assert_eq!(camera.project(point, screen), None);
        }
        for invalid in [[0.0, 100.0], [160.0, f32::INFINITY], [f32::NAN, 100.0]] {
            assert_eq!(camera.project([1.0, 2.0, 6.0], invalid), None);
        }
    }
}
