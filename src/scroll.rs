//! Small inertial scroll model for the direct scene renderer.
#[derive(Default)]
pub struct ChatScroll {
    pub offset: f32,
    pub velocity: f32,
    pub content_height: f32,
}

impl ChatScroll {
    pub fn drag(&mut self, delta: f32) {
        self.offset = (self.offset + delta).clamp(0.0, self.content_height);
        self.velocity = delta;
    }

    pub fn settle(&mut self, dt: f32) -> bool {
        self.offset = (self.offset + self.velocity * dt).clamp(0.0, self.content_height);
        self.velocity *= (-8.0 * dt).exp();
        if self.velocity.abs() < 0.1 {
            self.velocity = 0.0;
        }
        self.velocity != 0.0
    }
}
