use crate::gizmo::GizmoMode;

pub struct UiButton {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: [f32; 4],
    pub radius: f32,
}

pub struct UiOverlay {
    pub active_mode: GizmoMode,
    pub popup_open: bool,
    pub popup_pos: [f32; 2],
}

impl Default for UiOverlay {
    fn default() -> Self {
        Self {
            active_mode: GizmoMode::Translate,
            popup_open: false,
            popup_pos: [0.0, 0.0],
        }
    }
}

impl UiOverlay {
    pub fn toolbar_buttons(&self, screen_w: f32) -> Vec<UiButton> {
        let btn_w = 110.0;
        let btn_h = 56.0;
        let gap = 16.0;
        let total_w = btn_w * 3.0 + gap * 2.0;
        let start_x = (screen_w - total_w) * 0.5;
        let y = 24.0;

        let modes = [GizmoMode::Translate, GizmoMode::Rotate, GizmoMode::Scale];
        let colors = [
            [0.92, 0.26, 0.26, 0.92],
            [0.26, 0.84, 0.38, 0.92],
            [0.26, 0.54, 0.94, 0.92],
        ];

        let mut out = Vec::with_capacity(4);
        out.push(UiButton {
            x: start_x - 14.0,
            y: y - 10.0,
            w: total_w + 28.0,
            h: btn_h + 20.0,
            color: [0.12, 0.14, 0.18, 0.78],
            radius: 20.0,
        });

        for i in 0..3 {
            let active = self.active_mode == modes[i];
            let c = if active {
                colors[i]
            } else {
                [0.24, 0.27, 0.33, 0.85]
            };
            out.push(UiButton {
                x: start_x + (btn_w + gap) * (i as f32),
                y,
                w: btn_w,
                h: btn_h,
                color: c,
                radius: 14.0,
            });
        }

        if self.popup_open {
            let pw = 220.0;
            let ph = 72.0;
            let px = (self.popup_pos[0] - pw * 0.5).clamp(16.0, (screen_w - pw - 16.0).max(16.0));
            let py = (self.popup_pos[1] - ph - 20.0).max(100.0);
            out.push(UiButton {
                x: px,
                y: py,
                w: pw,
                h: ph,
                color: [0.12, 0.14, 0.18, 0.92],
                radius: 18.0,
            });
            out.push(UiButton {
                x: px + 12.0,
                y: py + 12.0,
                w: 92.0,
                h: 48.0,
                color: [0.28, 0.58, 0.96, 0.95],
                radius: 12.0,
            });
            out.push(UiButton {
                x: px + 116.0,
                y: py + 12.0,
                w: 92.0,
                h: 48.0,
                color: [0.30, 0.78, 0.52, 0.95],
                radius: 12.0,
            });
        }

        out
    }

    pub fn hit_test_toolbar(&mut self, x: f32, y: f32, screen_w: f32) -> Option<GizmoMode> {
        let btn_w = 110.0;
        let btn_h = 56.0;
        let gap = 16.0;
        let total_w = btn_w * 3.0 + gap * 2.0;
        let start_x = (screen_w - total_w) * 0.5;
        let by = 24.0;
        let modes = [GizmoMode::Translate, GizmoMode::Rotate, GizmoMode::Scale];

        if y >= by && y <= by + btn_h {
            for i in 0..3 {
                let bx = start_x + (btn_w + gap) * (i as f32);
                if x >= bx && x <= bx + btn_w {
                    self.active_mode = modes[i];
                    self.popup_open = false;
                    return Some(modes[i]);
                }
            }
        }
        None
    }

    pub fn hit_test_popup(&mut self, x: f32, y: f32, screen_w: f32) -> Option<&'static str> {
        if !self.popup_open {
            return None;
        }
        let pw = 220.0;
        let ph = 72.0;
        let px = (self.popup_pos[0] - pw * 0.5).clamp(16.0, (screen_w - pw - 16.0).max(16.0));
        let py = (self.popup_pos[1] - ph - 20.0).max(100.0);

        if y >= py + 12.0 && y <= py + 60.0 {
            if x >= px + 12.0 && x <= px + 104.0 {
                self.popup_open = false;
                return Some("cube");
            }
            if x >= px + 116.0 && x <= px + 208.0 {
                self.popup_open = false;
                return Some("plane");
            }
        }
        None
    }
}
