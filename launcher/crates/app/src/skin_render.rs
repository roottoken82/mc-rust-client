//! 3D Minecraft player model preview.
//!
//! Rendering approach: a small CPU software cuboid rasterizer (perspective
//! projection, z-buffer, nearest-neighbour skin UV sampling, directional
//! shading and alpha blending for outer layers) writes into an RGBA buffer
//! that is uploaded to an egui texture each frame. This was chosen over a
//! custom egui `PaintCallback` wgpu/glow pipeline because it works with every
//! eframe backend without renderer-specific shader plumbing, and still gives
//! real 3D: rotation, pitch, perspective, zoom, per-face lighting, depth
//! testing, slim/wide arms, outer layers, idle bobbing and crossfade between
//! skin textures. Rendering is kept at a modest resolution and only while a
//! preview widget is visible.

use std::sync::Arc;
use std::time::Duration;

use egui::{
    Color32, ColorImage, CornerRadius, CursorIcon, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, pos2,
};

use crate::skins::{SkinTexture, SkinVariant};
use crate::theme::{Theme, mix, with_alpha};

const BASE_CAMERA_DISTANCE: f32 = 76.0;
const TRANSITION_SECONDS: f32 = 0.35;
const MODEL_CENTER_Y: f32 = 16.0;
const START_YAW: f32 = -std::f32::consts::FRAC_PI_6; // ~-30°
const START_PITCH: f32 = -0.087_266_46; // ~-5°
const PITCH_MIN: f32 = -0.45;
const PITCH_MAX: f32 = 0.45;
const AUTO_ROTATE_SPEED: f32 = 0.22;
const ROTATE_DAMPING: f32 = 5.0;
const ZOOM_SMOOTHING: f32 = 16.0;
const ZOOM_MIN: f32 = 0.6;
const ZOOM_MAX: f32 = 1.6;

/// Per-preview interaction, animation and render-target state.
pub struct SkinViewerState {
    user_yaw: f32,
    auto_yaw: f32,
    yaw_velocity: f32,
    pitch: f32,
    pitch_velocity: f32,
    zoom: f32,
    zoom_target: f32,
    anim_time: f32,
    last_time: Option<f64>,
    current_id: Option<String>,
    current_texture: Option<Arc<SkinTexture>>,
    previous_texture: Option<Arc<SkinTexture>>,
    transition_start: f32,
    texture: Option<TextureHandle>,
    scratch_rgba: Vec<u8>,
    scratch_depth: Vec<f32>,
}

impl Default for SkinViewerState {
    fn default() -> Self {
        Self {
            user_yaw: START_YAW,
            auto_yaw: 0.0,
            yaw_velocity: 0.0,
            pitch: START_PITCH,
            pitch_velocity: 0.0,
            zoom: 1.0,
            zoom_target: 1.0,
            anim_time: 0.0,
            last_time: None,
            current_id: None,
            current_texture: None,
            previous_texture: None,
            transition_start: 0.0,
            texture: None,
            scratch_rgba: Vec::new(),
            scratch_depth: Vec::new(),
        }
    }
}

impl SkinViewerState {
    /// Drop cached transition/texture state (e.g. after switching data dirs).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Advance camera interaction: drag rotation with release inertia, slow
    /// auto-rotation once inertia settles, and damped scroll zoom.
    fn update_camera(&mut self, dt: f32, drag_delta: Option<egui::Vec2>, scroll_delta: f32) {
        let dt = dt.clamp(0.0, 0.1);
        if let Some(delta) = drag_delta {
            let frame_dt = dt.max(1.0 / 120.0);
            let yaw_delta = delta.x * 0.012;
            let pitch_delta = delta.y * 0.006;
            self.user_yaw += yaw_delta;
            self.pitch = (self.pitch + pitch_delta).clamp(PITCH_MIN, PITCH_MAX);
            let inst_yaw = yaw_delta / frame_dt;
            let inst_pitch = pitch_delta / frame_dt;
            self.yaw_velocity = (self.yaw_velocity * 0.35 + inst_yaw * 0.65).clamp(-12.0, 12.0);
            self.pitch_velocity = (self.pitch_velocity * 0.35 + inst_pitch * 0.65).clamp(-8.0, 8.0);
            if (self.pitch - PITCH_MIN).abs() < 1e-4 || (self.pitch - PITCH_MAX).abs() < 1e-4 {
                self.pitch_velocity = 0.0;
            }
        } else if dt > 0.0 {
            self.user_yaw += self.yaw_velocity * dt;
            self.pitch = (self.pitch + self.pitch_velocity * dt).clamp(PITCH_MIN, PITCH_MAX);
            if self.pitch <= PITCH_MIN || self.pitch >= PITCH_MAX {
                self.pitch_velocity = 0.0;
            }
            let decay = (-ROTATE_DAMPING * dt).exp();
            self.yaw_velocity *= decay;
            self.pitch_velocity *= decay;
            if self.yaw_velocity.abs() < 1e-3 {
                self.yaw_velocity = 0.0;
            }
            if self.pitch_velocity.abs() < 1e-3 {
                self.pitch_velocity = 0.0;
            }
            if self.yaw_velocity.abs() < 0.08 {
                self.auto_yaw += dt * AUTO_ROTATE_SPEED;
            }
        }
        if scroll_delta.abs() > 0.0 {
            self.zoom_target =
                (self.zoom_target * (1.0 + scroll_delta * 0.0015)).clamp(ZOOM_MIN, ZOOM_MAX);
        }
        if dt > 0.0 {
            let blend = 1.0 - (-ZOOM_SMOOTHING * dt).exp();
            self.zoom += (self.zoom_target - self.zoom) * blend;
            if (self.zoom - self.zoom_target).abs() < 1e-4 {
                self.zoom = self.zoom_target;
            }
        }
    }
}

/// Render an interactive 3D skin preview into an exact `size` rectangle.
/// The geometry is always drawn: when `skin` is `None`, the procedural grey
/// fallback texture is rendered instead of a placeholder message.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    viewer: &mut SkinViewerState,
    skin: Option<(&str, &Arc<SkinTexture>)>,
    variant: SkinVariant,
    show_layers: bool,
    size: egui::Vec2,
    theme: &Theme,
) -> egui::Response {
    let fallback_texture = skin.is_none().then(crate::skins::grey_fallback_shared);
    let (skin_id, skin_texture): (&str, &Arc<SkinTexture>) = match skin {
        Some((id, texture)) => (id, texture),
        None => (
            "builtin:grey",
            fallback_texture
                .as_ref()
                .expect("grey fallback texture created"),
        ),
    };
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(10), theme.elevated);
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, theme.border()),
        StrokeKind::Inside,
    );

    let now = ui.input(|i| i.time);
    let dt = viewer
        .last_time
        .map(|last| (now - last) as f32)
        .unwrap_or(0.0)
        .clamp(0.0, 0.1);
    viewer.last_time = Some(now);
    viewer.anim_time += dt;

    let drag_delta = response.dragged().then(|| response.drag_delta());
    let scroll_delta = if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.0 { scroll } else { 0.0 }
    } else {
        0.0
    };
    viewer.update_camera(dt, drag_delta, scroll_delta);

    let dragging = response.dragged();
    let response = response.on_hover_cursor(if dragging {
        CursorIcon::Grabbing
    } else {
        CursorIcon::Grab
    });

    // Update the displayed skin, starting a crossfade when it changes.
    let target_id = Some(skin_id.to_string());
    if target_id != viewer.current_id {
        if viewer.current_texture.is_some() {
            viewer.previous_texture = viewer.current_texture.take();
            viewer.transition_start = viewer.anim_time;
        } else {
            viewer.previous_texture = None;
        }
        viewer.current_id = target_id;
    }
    viewer.current_texture = Some(Arc::clone(skin_texture));
    let current_texture = Arc::clone(skin_texture);

    let transition_t = if viewer.previous_texture.is_some() {
        let raw =
            ((viewer.anim_time - viewer.transition_start) / TRANSITION_SECONDS).clamp(0.0, 1.0);
        if raw >= 1.0 {
            viewer.previous_texture = None;
        }
        raw * raw * (3.0 - 2.0 * raw)
    } else {
        1.0
    };
    let previous_texture = if transition_t < 1.0 {
        viewer.previous_texture.clone()
    } else {
        None
    };

    let ppp = ui.ctx().pixels_per_point().clamp(1.0, 1.5);
    let render_w = (rect.width() * ppp).round().clamp(120.0, 480.0) as usize;
    let render_h = (rect.height() * ppp).round().clamp(120.0, 640.0) as usize;

    let params = RenderParams {
        width: render_w,
        height: render_h,
        yaw: viewer.user_yaw + viewer.auto_yaw,
        pitch: viewer.pitch,
        zoom: viewer.zoom,
        variant,
        show_layers,
        time: viewer.anim_time,
    };
    let palette = StagePalette::from_theme(theme);
    render_scene(
        &params,
        &current_texture,
        previous_texture.as_deref(),
        transition_t,
        Some(&palette),
        &mut viewer.scratch_rgba,
        &mut viewer.scratch_depth,
    );

    let image = ColorImage::from_rgba_unmultiplied([render_w, render_h], &viewer.scratch_rgba);
    match &mut viewer.texture {
        Some(handle) if handle.resolution() == [render_w, render_h] => {
            handle.set(image, TextureOptions::NEAREST);
        }
        _ => {
            viewer.texture = Some(ui.ctx().load_texture(
                "skin_preview_3d",
                image,
                TextureOptions::NEAREST,
            ));
        }
    }
    if let Some(handle) = &viewer.texture {
        painter.image(
            handle.id(),
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, theme.border()),
        StrokeKind::Inside,
    );
    ui.ctx().request_repaint_after(Duration::from_millis(33));
    response
}

#[derive(Clone, Copy)]
struct RenderParams {
    width: usize,
    height: usize,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    variant: SkinVariant,
    show_layers: bool,
    time: f32,
}

#[derive(Clone, Copy, Default)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    fn add(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    fn mul(self, scalar: f32) -> Vec3 {
        Vec3::new(self.x * scalar, self.y * scalar, self.z * scalar)
    }

    fn dot(self, other: Vec3) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    fn normalized(self) -> Vec3 {
        let len = self.dot(self).sqrt();
        if len <= 1e-6 {
            Vec3::new(0.0, 0.0, 1.0)
        } else {
            self.mul(1.0 / len)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PartKind {
    Head,
    Torso,
    RightArm,
    LeftArm,
    RightLeg,
    LeftLeg,
}

impl PartKind {
    fn bobs(self) -> bool {
        matches!(
            self,
            Self::Head | Self::Torso | Self::RightArm | Self::LeftArm
        )
    }

    fn arm_sway_sign(self) -> Option<f32> {
        match self {
            Self::RightArm => Some(1.0),
            Self::LeftArm => Some(-1.0),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
struct Part {
    kind: PartKind,
    min: Vec3,
    max: Vec3,
    /// Width (x), height (y), depth (z) in model pixels.
    w: f32,
    h: f32,
    d: f32,
    uv_base: (f32, f32),
    uv_outer: (f32, f32),
    deform: f32,
}

fn player_parts(variant: SkinVariant) -> Vec<Part> {
    let arm_w = variant.arm_width() as f32;
    let right_arm_min_x = -4.0 - arm_w;
    let left_arm_max_x = 4.0 + arm_w;
    vec![
        Part {
            kind: PartKind::Head,
            min: Vec3::new(-4.0, 24.0, -4.0),
            max: Vec3::new(4.0, 32.0, 4.0),
            w: 8.0,
            h: 8.0,
            d: 8.0,
            uv_base: (0.0, 0.0),
            uv_outer: (32.0, 0.0),
            deform: 0.5,
        },
        Part {
            kind: PartKind::Torso,
            min: Vec3::new(-4.0, 12.0, -2.0),
            max: Vec3::new(4.0, 24.0, 2.0),
            w: 8.0,
            h: 12.0,
            d: 4.0,
            uv_base: (16.0, 16.0),
            uv_outer: (16.0, 32.0),
            deform: 0.25,
        },
        Part {
            kind: PartKind::RightArm,
            min: Vec3::new(right_arm_min_x, 12.0, -2.0),
            max: Vec3::new(-4.0, 24.0, 2.0),
            w: arm_w,
            h: 12.0,
            d: 4.0,
            uv_base: (40.0, 16.0),
            uv_outer: (40.0, 32.0),
            deform: 0.25,
        },
        Part {
            kind: PartKind::LeftArm,
            min: Vec3::new(4.0, 12.0, -2.0),
            max: Vec3::new(left_arm_max_x, 24.0, 2.0),
            w: arm_w,
            h: 12.0,
            d: 4.0,
            uv_base: (32.0, 48.0),
            uv_outer: (48.0, 48.0),
            deform: 0.25,
        },
        Part {
            kind: PartKind::RightLeg,
            min: Vec3::new(-4.0, 0.0, -2.0),
            max: Vec3::new(0.0, 12.0, 2.0),
            w: 4.0,
            h: 12.0,
            d: 4.0,
            uv_base: (0.0, 16.0),
            uv_outer: (0.0, 32.0),
            deform: 0.25,
        },
        Part {
            kind: PartKind::LeftLeg,
            min: Vec3::new(0.0, 0.0, -2.0),
            max: Vec3::new(4.0, 12.0, 2.0),
            w: 4.0,
            h: 12.0,
            d: 4.0,
            uv_base: (16.0, 48.0),
            uv_outer: (0.0, 48.0),
            deform: 0.25,
        },
    ]
}

#[derive(Clone)]
struct Face {
    corners: [Vec3; 4],
    uvs: [(f32, f32); 4],
    normal: Vec3,
}

/// Build the six faces of a cuboid with the standard Minecraft box UV layout.
/// `expand` grows the geometry without changing the UV dimensions (outer
/// hat/jacket/sleeve/pant layers).
fn cuboid_faces(
    min: Vec3,
    max: Vec3,
    expand: f32,
    w: f32,
    h: f32,
    d: f32,
    uv_origin: (f32, f32),
) -> [Face; 6] {
    let x0 = min.x - expand;
    let x1 = max.x + expand;
    let y0 = min.y - expand;
    let y1 = max.y + expand;
    let z0 = min.z - expand;
    let z1 = max.z + expand;
    let (u0, v0) = uv_origin;

    let u_top = u0 + d;
    let v_top = v0;
    let u_bottom = u0 + d + w;
    let u_right = u0;
    let v_side = v0 + d;
    let u_front = u0 + d;
    let u_left = u0 + d + w;
    let u_back = u0 + d + w + d;

    [
        // Front (+Z)
        Face {
            corners: [
                Vec3::new(x0, y1, z1),
                Vec3::new(x1, y1, z1),
                Vec3::new(x1, y0, z1),
                Vec3::new(x0, y0, z1),
            ],
            uvs: [
                (u_front, v_side),
                (u_front + w, v_side),
                (u_front + w, v_side + h),
                (u_front, v_side + h),
            ],
            normal: Vec3::new(0.0, 0.0, 1.0),
        },
        // Back (-Z)
        Face {
            corners: [
                Vec3::new(x1, y1, z0),
                Vec3::new(x0, y1, z0),
                Vec3::new(x0, y0, z0),
                Vec3::new(x1, y0, z0),
            ],
            uvs: [
                (u_back, v_side),
                (u_back + w, v_side),
                (u_back + w, v_side + h),
                (u_back, v_side + h),
            ],
            normal: Vec3::new(0.0, 0.0, -1.0),
        },
        // Right side (-X)
        Face {
            corners: [
                Vec3::new(x0, y1, z0),
                Vec3::new(x0, y1, z1),
                Vec3::new(x0, y0, z1),
                Vec3::new(x0, y0, z0),
            ],
            uvs: [
                (u_right, v_side),
                (u_right + d, v_side),
                (u_right + d, v_side + h),
                (u_right, v_side + h),
            ],
            normal: Vec3::new(-1.0, 0.0, 0.0),
        },
        // Left side (+X)
        Face {
            corners: [
                Vec3::new(x1, y1, z1),
                Vec3::new(x1, y1, z0),
                Vec3::new(x1, y0, z0),
                Vec3::new(x1, y0, z1),
            ],
            uvs: [
                (u_left, v_side),
                (u_left + d, v_side),
                (u_left + d, v_side + h),
                (u_left, v_side + h),
            ],
            normal: Vec3::new(1.0, 0.0, 0.0),
        },
        // Top (+Y)
        Face {
            corners: [
                Vec3::new(x0, y1, z0),
                Vec3::new(x1, y1, z0),
                Vec3::new(x1, y1, z1),
                Vec3::new(x0, y1, z1),
            ],
            uvs: [
                (u_top, v_top),
                (u_top + w, v_top),
                (u_top + w, v_top + d),
                (u_top, v_top + d),
            ],
            normal: Vec3::new(0.0, 1.0, 0.0),
        },
        // Bottom (-Y)
        Face {
            corners: [
                Vec3::new(x0, y0, z1),
                Vec3::new(x1, y0, z1),
                Vec3::new(x1, y0, z0),
                Vec3::new(x0, y0, z0),
            ],
            uvs: [
                (u_bottom, v_top),
                (u_bottom + w, v_top),
                (u_bottom + w, v_top + d),
                (u_bottom, v_top + d),
            ],
            normal: Vec3::new(0.0, -1.0, 0.0),
        },
    ]
}

#[derive(Clone, Copy)]
struct ProjectedVertex {
    x: f32,
    y: f32,
    inv_depth: f32,
    u: f32,
    v: f32,
}

#[derive(Clone, Copy)]
struct StagePalette {
    ground_top: Color32,
    ground_side: Color32,
    ground_rim: Color32,
    shadow: Color32,
    outline: Color32,
}

impl StagePalette {
    fn from_theme(theme: &Theme) -> Self {
        let is_light = luminance(theme.elevated) >= 128.0;
        let base = theme.elevated;
        let text = theme.text;
        let ground_top = with_alpha(mix(base, text, if is_light { 0.065 } else { 0.075 }), 230);
        let ground_side = with_alpha(mix(base, text, if is_light { 0.16 } else { 0.17 }), 235);
        let ground_rim = with_alpha(mix(base, text, if is_light { 0.24 } else { 0.26 }), 180);
        let shadow = if is_light {
            with_alpha(mix(theme.background, text, 0.45), 105)
        } else {
            with_alpha(theme.background, 150)
        };
        let outline = if is_light {
            with_alpha(mix(theme.background, text, 0.50), 90)
        } else {
            with_alpha(theme.text, 70)
        };
        Self {
            ground_top,
            ground_side,
            ground_rim,
            shadow,
            outline,
        }
    }
}

fn luminance(color: Color32) -> f32 {
    0.299 * color.r() as f32 + 0.587 * color.g() as f32 + 0.114 * color.b() as f32
}

#[derive(Clone, Copy)]
struct Camera {
    width: usize,
    height: usize,
    cx: f32,
    cy: f32,
    focal: f32,
    distance: f32,
    sin_yaw: f32,
    cos_yaw: f32,
    sin_pitch: f32,
    cos_pitch: f32,
}

impl Camera {
    fn new(params: &RenderParams) -> Self {
        let width = params.width;
        let height = params.height;
        let (sin_yaw, cos_yaw) = params.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = params.pitch.sin_cos();
        let distance = BASE_CAMERA_DISTANCE / params.zoom.clamp(0.1, 4.0);

        // Conservative rotated AABB of the full model (outer layers, bob and
        // arm sway included) used to guarantee no clipping at any zoom/size.
        const HALF_X: f32 = 9.0;
        const HALF_Y: f32 = 17.0;
        const HALF_Z: f32 = 5.0;
        let x_bound = HALF_X * cos_yaw.abs() + HALF_Z * sin_yaw.abs();
        let z_after_yaw = HALF_X * sin_yaw.abs() + HALF_Z * cos_yaw.abs();
        let y_bound = HALF_Y * cos_pitch.abs() + z_after_yaw * sin_pitch.abs();
        let z_bound = HALF_Y * sin_pitch.abs() + z_after_yaw * cos_pitch.abs();
        let depth_span = (distance - z_bound).max(1.0);
        let horizontal_budget = width as f32 * 0.44;
        let vertical_budget = height as f32 * 0.39;
        let fit_focal = (horizontal_budget / x_bound.max(1e-3))
            .min(vertical_budget / y_bound.max(1e-3))
            * depth_span;
        let focal = (height as f32 * 1.38).min(fit_focal);

        Self {
            width,
            height,
            cx: width as f32 * 0.5,
            cy: height as f32 * 0.455,
            focal,
            distance,
            sin_yaw,
            cos_yaw,
            sin_pitch,
            cos_pitch,
        }
    }

    fn rotate_vec(&self, v: Vec3) -> Vec3 {
        let x1 = v.x * self.cos_yaw + v.z * self.sin_yaw;
        let z1 = -v.x * self.sin_yaw + v.z * self.cos_yaw;
        let y2 = v.y * self.cos_pitch - z1 * self.sin_pitch;
        let z2 = v.y * self.sin_pitch + z1 * self.cos_pitch;
        Vec3::new(x1, y2, z2)
    }

    fn rotate_point(&self, point: Vec3) -> Vec3 {
        self.rotate_vec(Vec3::new(point.x, point.y - MODEL_CENTER_Y, point.z))
    }

    fn project(&self, point: Vec3) -> Option<(f32, f32, f32)> {
        let depth = self.distance - point.z;
        if depth <= 0.1 {
            return None;
        }
        let inv_depth = 1.0 / depth;
        Some((
            self.cx + point.x * self.focal * inv_depth,
            self.cy - point.y * self.focal * inv_depth,
            depth,
        ))
    }
}

#[derive(Clone, Copy)]
struct IdlePose {
    bob: f32,
    arm_sway: f32,
}

impl IdlePose {
    fn at(time: f32) -> Self {
        let breath = (time * 1.55).sin();
        let sway = (time * 1.55 + 0.35).sin();
        Self {
            bob: breath * 0.32,
            arm_sway: sway * 0.045,
        }
    }
}

fn apply_idle_pose(kind: PartKind, pose: IdlePose, face: &mut Face) {
    let arm_angle = kind.arm_sway_sign().map(|sign| pose.arm_sway * sign);
    let (sin_arm, cos_arm) = arm_angle.map(|angle| angle.sin_cos()).unwrap_or((0.0, 1.0));
    for corner in &mut face.corners {
        if arm_angle.is_some() {
            let dy = corner.y - 24.0;
            let dz = corner.z;
            corner.y = 24.0 + dy * cos_arm - dz * sin_arm;
            corner.z = dz * cos_arm + dy * sin_arm;
        }
        if kind.bobs() {
            corner.y += pose.bob;
        }
    }
    if arm_angle.is_some() {
        let normal = face.normal;
        face.normal = Vec3::new(
            normal.x,
            normal.y * cos_arm - normal.z * sin_arm,
            normal.z * cos_arm + normal.y * sin_arm,
        );
    }
}

fn render_scene(
    params: &RenderParams,
    current: &SkinTexture,
    previous: Option<&SkinTexture>,
    transition_t: f32,
    palette: Option<&StagePalette>,
    rgba: &mut Vec<u8>,
    depth_buffer: &mut Vec<f32>,
) {
    let width = params.width;
    let height = params.height;
    let pixel_count = width * height;
    rgba.clear();
    rgba.resize(pixel_count * 4, 0);
    depth_buffer.clear();
    depth_buffer.resize(pixel_count, f32::INFINITY);

    let camera = Camera::new(params);
    if let Some(palette) = palette {
        paint_stage(params, &camera, palette, rgba);
    }
    render_model_into(
        params,
        &camera,
        current,
        previous,
        transition_t,
        rgba,
        depth_buffer,
    );
    if let Some(palette) = palette {
        paint_silhouette_outline(width, height, palette, rgba, depth_buffer);
    }
}

#[cfg(test)]
fn render_model(
    params: &RenderParams,
    current: &SkinTexture,
    previous: Option<&SkinTexture>,
    transition_t: f32,
    rgba: &mut Vec<u8>,
    depth_buffer: &mut Vec<f32>,
) {
    render_scene(
        params,
        current,
        previous,
        transition_t,
        None,
        rgba,
        depth_buffer,
    );
}

fn render_model_into(
    params: &RenderParams,
    camera: &Camera,
    current: &SkinTexture,
    previous: Option<&SkinTexture>,
    transition_t: f32,
    rgba: &mut [u8],
    depth_buffer: &mut [f32],
) {
    let width = params.width;
    let height = params.height;
    let key_dir = Vec3::new(0.35, 0.65, 0.70).normalized();
    let rim_dir = Vec3::new(-0.55, 0.45, -0.75).normalized();
    let idle = IdlePose::at(params.time);

    let parts = player_parts(params.variant);
    let mut base_faces = Vec::with_capacity(parts.len() * 6);
    let mut outer_faces = Vec::new();
    for part in &parts {
        for mut face in cuboid_faces(
            part.min,
            part.max,
            0.0,
            part.w,
            part.h,
            part.d,
            part.uv_base,
        ) {
            apply_idle_pose(part.kind, idle, &mut face);
            base_faces.push(face);
        }
        if params.show_layers {
            for mut face in cuboid_faces(
                part.min,
                part.max,
                part.deform,
                part.w,
                part.h,
                part.d,
                part.uv_outer,
            ) {
                apply_idle_pose(part.kind, idle, &mut face);
                outer_faces.push(face);
            }
        }
    }

    // Base layers first, then semi-transparent outer layers blended on top.
    for face in base_faces.iter().chain(outer_faces.iter()) {
        let rotated_corners = face.corners.map(|corner| camera.rotate_point(corner));
        let normal = camera.rotate_vec(face.normal).normalized();
        let center = rotated_corners
            .iter()
            .fold(Vec3::default(), |acc, p| acc.add(*p))
            .mul(0.25);
        let view = Vec3::new(0.0 - center.x, 0.0 - center.y, camera.distance - center.z);
        if normal.dot(view) <= 0.0 {
            continue;
        }

        let key = normal.dot(key_dir).max(0.0);
        let rim = normal.dot(rim_dir).max(0.0).powf(1.4);
        let bounce = (-normal.y).max(0.0);
        let lum = (0.50 + 0.38 * key + 0.20 * rim + 0.10 * bounce).clamp(0.42, 1.02);
        let shade = [
            (lum * (1.0 - 0.02 * rim + 0.050 * bounce)).clamp(0.36, 1.15),
            (lum * (1.0 + 0.01 * rim + 0.035 * bounce)).clamp(0.36, 1.15),
            (lum * (1.0 + 0.05 * rim - 0.045 * bounce)).clamp(0.36, 1.15),
        ];

        let mut projected = [ProjectedVertex {
            x: 0.0,
            y: 0.0,
            inv_depth: 0.0,
            u: 0.0,
            v: 0.0,
        }; 4];
        let mut valid = true;
        for i in 0..4 {
            let Some((x, y, depth)) = camera.project(rotated_corners[i]) else {
                valid = false;
                break;
            };
            projected[i] = ProjectedVertex {
                x,
                y,
                inv_depth: 1.0 / depth,
                u: face.uvs[i].0,
                v: face.uvs[i].1,
            };
        }
        if !valid {
            continue;
        }
        rasterize_triangle(
            [projected[0], projected[1], projected[2]],
            shade,
            width,
            height,
            current,
            previous,
            transition_t,
            rgba,
            depth_buffer,
        );
        rasterize_triangle(
            [projected[0], projected[2], projected[3]],
            shade,
            width,
            height,
            current,
            previous,
            transition_t,
            rgba,
            depth_buffer,
        );
    }
}

fn paint_stage(params: &RenderParams, camera: &Camera, palette: &StagePalette, rgba: &mut [u8]) {
    let ground = camera.rotate_vec(Vec3::new(0.0, -MODEL_CENTER_Y, 0.0));
    let Some((gx, gy, gdepth)) = camera.project(ground) else {
        return;
    };
    let scale = camera.focal / gdepth;
    let rx = (10.5 * scale).max(4.0);
    let pitch_tilt = params.pitch.abs().clamp(0.0, PITCH_MAX);
    let ry = (rx * (0.24 + 0.55 * pitch_tilt)).max(1.6);
    let thickness = (camera.height as f32 * 0.014).clamp(1.5, 4.0);

    paint_ellipse(
        rgba,
        camera.width,
        camera.height,
        gx,
        gy + thickness,
        rx,
        ry,
        palette.ground_side,
    );
    paint_ellipse(
        rgba,
        camera.width,
        camera.height,
        gx,
        gy,
        rx + 1.4,
        ry + 1.0,
        palette.ground_rim,
    );
    paint_ellipse(
        rgba,
        camera.width,
        camera.height,
        gx,
        gy,
        rx,
        ry,
        palette.ground_top,
    );

    let shadow_scale = 0.94 + 0.06 * params.zoom.clamp(ZOOM_MIN, ZOOM_MAX);
    let srx = (6.8 * scale * shadow_scale).max(2.0);
    let sry = (srx * (0.30 + 0.18 * pitch_tilt)).max(1.2);
    paint_soft_shadow(
        rgba,
        camera.width,
        camera.height,
        gx,
        gy - ry * 0.04,
        srx,
        sry,
        palette.shadow,
    );
}

fn ellipse_bounds(
    width: usize,
    height: usize,
    cx: f32,
    rx: f32,
    cy: f32,
    ry: f32,
) -> Option<(i32, i32, i32, i32)> {
    let min_x = ((cx - rx - 1.0).floor() as i32).max(0);
    let max_x = ((cx + rx + 1.0).ceil() as i32).min(width as i32 - 1);
    let min_y = ((cy - ry - 1.0).floor() as i32).max(0);
    let max_y = ((cy + ry + 1.0).ceil() as i32).min(height as i32 - 1);
    if min_x > max_x || min_y > max_y {
        None
    } else {
        Some((min_x, max_x, min_y, max_y))
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_ellipse(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    color: Color32,
) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let Some((min_x, max_x, min_y, max_y)) = ellipse_bounds(width, height, cx, rx, cy, ry) else {
        return;
    };
    let edge_scale = rx.min(ry).max(1.0);
    for y in min_y..=max_y {
        let dy = (y as f32 + 0.5 - cy) / ry;
        for x in min_x..=max_x {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let r = (dx * dx + dy * dy).sqrt();
            let coverage = ((1.0 - r) * edge_scale + 0.5).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let alpha = (color.a() as f32 * coverage).round() as u8;
            if alpha == 0 {
                continue;
            }
            let offset = (y as usize * width + x as usize) * 4;
            blend_straight_alpha(
                &mut rgba[offset..offset + 4],
                [color.r(), color.g(), color.b(), alpha],
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_soft_shadow(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    color: Color32,
) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let Some((min_x, max_x, min_y, max_y)) = ellipse_bounds(width, height, cx, rx, cy, ry) else {
        return;
    };
    for y in min_y..=max_y {
        let dy = (y as f32 + 0.5 - cy) / ry;
        for x in min_x..=max_x {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let r2 = dx * dx + dy * dy;
            if r2 >= 1.0 {
                continue;
            }
            let falloff = (1.0 - r2) * (1.0 - r2);
            let alpha = (color.a() as f32 * falloff).round() as u8;
            if alpha == 0 {
                continue;
            }
            let offset = (y as usize * width + x as usize) * 4;
            blend_straight_alpha(
                &mut rgba[offset..offset + 4],
                [color.r(), color.g(), color.b(), alpha],
            );
        }
    }
}

fn paint_silhouette_outline(
    width: usize,
    height: usize,
    palette: &StagePalette,
    rgba: &mut [u8],
    depth_buffer: &[f32],
) {
    let outline = palette.outline;
    if outline.a() == 0 || width < 3 || height < 3 {
        return;
    }
    let src = [outline.r(), outline.g(), outline.b(), outline.a()];
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let idx = y * width + x;
            if depth_buffer[idx].is_finite() {
                continue;
            }
            let near_model = depth_buffer[idx - 1].is_finite()
                || depth_buffer[idx + 1].is_finite()
                || depth_buffer[idx - width].is_finite()
                || depth_buffer[idx + width].is_finite();
            if near_model {
                let offset = idx * 4;
                blend_straight_alpha(&mut rgba[offset..offset + 4], src);
            }
        }
    }
}

fn edge(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)
}

#[allow(clippy::too_many_arguments)]
fn rasterize_triangle(
    tri: [ProjectedVertex; 3],
    shade: [f32; 3],
    width: usize,
    height: usize,
    current: &SkinTexture,
    previous: Option<&SkinTexture>,
    transition_t: f32,
    rgba: &mut [u8],
    depth_buffer: &mut [f32],
) {
    let p0 = (tri[0].x, tri[0].y);
    let p1 = (tri[1].x, tri[1].y);
    let p2 = (tri[2].x, tri[2].y);
    let area = edge(p0, p1, p2);
    if area.abs() < 1e-5 {
        return;
    }
    let inv_area = 1.0 / area;
    let min_x = p0.0.min(p1.0).min(p2.0).floor().max(0.0) as i32;
    let max_x = p0.0.max(p1.0).max(p2.0).ceil().min(width as f32 - 1.0) as i32;
    let min_y = p0.1.min(p1.1).min(p2.1).floor().max(0.0) as i32;
    let max_y = p0.1.max(p1.1).max(p2.1).ceil().min(height as f32 - 1.0) as i32;
    if min_x > max_x || min_y > max_y {
        return;
    }

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let w0 = edge(p1, p2, (px, py)) * inv_area;
            let w1 = edge(p2, p0, (px, py)) * inv_area;
            let w2 = edge(p0, p1, (px, py)) * inv_area;
            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                continue;
            }
            let inv_depth = w0 * tri[0].inv_depth + w1 * tri[1].inv_depth + w2 * tri[2].inv_depth;
            if inv_depth <= 1e-6 {
                continue;
            }
            let depth = 1.0 / inv_depth;
            let idx = y as usize * width + x as usize;
            if depth >= depth_buffer[idx] {
                continue;
            }
            let u = (w0 * tri[0].u * tri[0].inv_depth
                + w1 * tri[1].u * tri[1].inv_depth
                + w2 * tri[2].u * tri[2].inv_depth)
                * depth;
            let v = (w0 * tri[0].v * tri[0].inv_depth
                + w1 * tri[1].v * tri[1].inv_depth
                + w2 * tri[2].v * tri[2].inv_depth)
                * depth;

            let current_px = current.sample(u, v);
            let mut src = [
                current_px[0] as f32,
                current_px[1] as f32,
                current_px[2] as f32,
                current_px[3] as f32,
            ];
            if let Some(previous) = previous
                && transition_t < 1.0
            {
                let old_px = previous.sample(u, v);
                let new_a = current_px[3] as f32 / 255.0 * transition_t;
                let old_a = old_px[3] as f32 / 255.0 * (1.0 - transition_t);
                let out_a = new_a + old_a;
                if out_a > 1e-4 {
                    for channel in 0..3 {
                        src[channel] = (current_px[channel] as f32 * new_a
                            + old_px[channel] as f32 * old_a)
                            / out_a;
                    }
                    src[3] = out_a * 255.0;
                } else {
                    src[3] = 0.0;
                }
            }
            if src[3] <= 0.5 {
                continue;
            }
            src[0] = (src[0] * shade[0]).clamp(0.0, 255.0);
            src[1] = (src[1] * shade[1]).clamp(0.0, 255.0);
            src[2] = (src[2] * shade[2]).clamp(0.0, 255.0);

            let offset = idx * 4;
            blend_straight_alpha(
                &mut rgba[offset..offset + 4],
                [src[0] as u8, src[1] as u8, src[2] as u8, src[3] as u8],
            );
            depth_buffer[idx] = depth;
        }
    }
}

fn blend_straight_alpha(dst: &mut [u8], src: [u8; 4]) {
    let sa = src[3] as f32 / 255.0;
    if sa <= 0.0 {
        return;
    }
    if sa >= 0.999 {
        dst.copy_from_slice(&src);
        return;
    }
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return;
    }
    for channel in 0..3 {
        let s = src[channel] as f32;
        let d = dst[channel] as f32;
        dst[channel] = ((s * sa + d * da * (1.0 - sa)) / out_a).round() as u8;
    }
    dst[3] = (out_a * 255.0).round() as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_skin(color: [u8; 4]) -> SkinTexture {
        let pixels = color.iter().copied().cycle().take(64 * 64 * 4).collect();
        SkinTexture::from_rgba(pixels).unwrap()
    }

    fn render(params: &RenderParams, skin: &SkinTexture) -> Vec<u8> {
        let mut rgba = Vec::new();
        let mut depth = Vec::new();
        render_model(params, skin, None, 1.0, &mut rgba, &mut depth);
        rgba
    }

    #[test]
    fn renders_visible_model_pixels_with_shading() {
        let skin = solid_skin([200, 120, 80, 255]);
        let params = RenderParams {
            width: 160,
            height: 200,
            yaw: 0.4,
            pitch: 0.1,
            zoom: 1.0,
            variant: SkinVariant::Classic,
            show_layers: false,
            time: 0.0,
        };
        let rgba = render(&params, &skin);
        let opaque = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 200)
            .count();
        assert!(opaque > 1000, "expected model pixels, got {opaque}");
        let colors: std::collections::HashSet<[u8; 3]> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 200)
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        assert!(colors.len() > 1, "expected directional shading variation");
    }

    #[test]
    fn transparent_skin_renders_nothing() {
        let skin = solid_skin([0, 0, 0, 0]);
        let params = RenderParams {
            width: 120,
            height: 160,
            yaw: 0.0,
            pitch: 0.0,
            zoom: 1.0,
            variant: SkinVariant::Classic,
            show_layers: false,
            time: 0.0,
        };
        let rgba = render(&params, &skin);
        assert!(rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0));
    }

    #[test]
    fn missing_skin_renders_grey_3d_geometry_instead_of_message() {
        let ctx = egui::Context::default();
        let mut viewer = SkinViewerState::default();
        let theme = Theme::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            show(
                ui,
                &mut viewer,
                None,
                SkinVariant::Classic,
                true,
                egui::vec2(180.0, 220.0),
                &theme,
            );
        });
        output.textures_delta.clear();
        assert_eq!(viewer.current_id.as_deref(), Some("builtin:grey"));
        assert!(viewer.current_texture.is_some());
        assert!(
            viewer
                .scratch_rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 200)
                .count()
                > 1000
        );
    }

    #[test]
    fn generated_steve_and_grey_models_render_with_layers() {
        for (skin, variant) in [
            (crate::skins::default_steve_texture(), SkinVariant::Classic),
            (crate::skins::grey_fallback_texture(), SkinVariant::Classic),
            (crate::skins::grey_fallback_texture(), SkinVariant::Slim),
        ] {
            let params = RenderParams {
                width: 180,
                height: 220,
                yaw: 0.5,
                pitch: 0.1,
                zoom: 1.0,
                variant,
                show_layers: true,
                time: 0.4,
            };
            let rgba = render(&params, &skin);
            let opaque = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 200)
                .count();
            assert!(opaque > 1000, "expected visible 3D model, got {opaque}");
        }
    }

    #[test]
    fn slim_and_wide_models_differ() {
        let skin = solid_skin([10, 150, 240, 255]);
        let mut wide = RenderParams {
            width: 140,
            height: 180,
            yaw: 0.6,
            pitch: 0.0,
            zoom: 1.0,
            variant: SkinVariant::Classic,
            show_layers: false,
            time: 0.0,
        };
        let wide_pixels = render(&wide, &skin);
        wide.variant = SkinVariant::Slim;
        let slim_pixels = render(&wide, &skin);
        assert_ne!(wide_pixels, slim_pixels);
    }

    #[test]
    fn camera_starts_rotated_and_damps_release_inertia() {
        let mut viewer = SkinViewerState::default();
        assert!((viewer.user_yaw - START_YAW).abs() < 1e-4);
        assert!((viewer.pitch - START_PITCH).abs() < 1e-4);

        viewer.update_camera(1.0 / 60.0, Some(egui::vec2(12.0, -6.0)), 0.0);
        let release_velocity = viewer.yaw_velocity;
        assert!(release_velocity > 0.0);
        let yaw_at_release = viewer.user_yaw;
        viewer.update_camera(1.0 / 60.0, None, 0.0);
        assert!(viewer.user_yaw > yaw_at_release);
        assert!(viewer.yaw_velocity.abs() < release_velocity.abs());

        for _ in 0..600 {
            viewer.update_camera(1.0 / 60.0, None, 0.0);
        }
        assert!(viewer.yaw_velocity.abs() < 1e-3);
        assert!(viewer.pitch_velocity.abs() < 1e-3);

        viewer.update_camera(1.0 / 60.0, Some(egui::vec2(0.0, 10_000.0)), 0.0);
        assert!((viewer.pitch - PITCH_MAX).abs() < 1e-4);

        viewer.update_camera(1.0 / 60.0, None, 40.0);
        assert!(viewer.zoom_target > 1.0);
        assert!(viewer.zoom > 1.0 && viewer.zoom < viewer.zoom_target);
        let zoom_after_scroll = viewer.zoom;
        viewer.update_camera(1.0 / 60.0, None, 0.0);
        assert!(viewer.zoom > zoom_after_scroll);
    }

    #[test]
    fn stage_renders_ground_and_shadow_below_model_even_with_transparent_skin() {
        let skin = solid_skin([0, 0, 0, 0]);
        let params = RenderParams {
            width: 180,
            height: 220,
            yaw: START_YAW,
            pitch: START_PITCH,
            zoom: 1.0,
            variant: SkinVariant::Classic,
            show_layers: true,
            time: 0.0,
        };
        let palette = StagePalette::from_theme(&Theme::default());
        let mut rgba = Vec::new();
        let mut depth = Vec::new();
        render_scene(
            &params,
            &skin,
            None,
            1.0,
            Some(&palette),
            &mut rgba,
            &mut depth,
        );
        let visible = rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
        assert!(visible > 500, "expected stage pixels, got {visible}");
        let alpha_at = |x: usize, y: usize| rgba[(y * params.width + x) * 4 + 3];
        let bottom_band = (params.height * 6 / 10..params.height)
            .any(|y| (0..params.width).any(|x| alpha_at(x, y) > 0));
        assert!(bottom_band, "stage should sit below the player");
        let top_band =
            (0..params.height / 5).any(|y| (0..params.width).any(|x| alpha_at(x, y) > 0));
        assert!(!top_band, "stage must not cover the upper preview area");
    }

    #[test]
    fn model_is_not_clipped_at_extreme_zoom_and_aspects() {
        let skin = solid_skin([200, 120, 80, 255]);
        let palette = StagePalette::from_theme(&Theme::default());
        for (width, height) in [(120, 160), (180, 220), (320, 180), (140, 360)] {
            for zoom in [ZOOM_MIN, 1.0, ZOOM_MAX] {
                for (yaw, pitch) in [
                    (START_YAW, START_PITCH),
                    (0.9, PITCH_MAX),
                    (-1.2, PITCH_MIN),
                ] {
                    let params = RenderParams {
                        width,
                        height,
                        yaw,
                        pitch,
                        zoom,
                        variant: SkinVariant::Classic,
                        show_layers: true,
                        time: 0.7,
                    };
                    let mut rgba = Vec::new();
                    let mut depth = Vec::new();
                    render_scene(
                        &params,
                        &skin,
                        None,
                        1.0,
                        Some(&palette),
                        &mut rgba,
                        &mut depth,
                    );
                    for x in 0..width {
                        for y in [0, height - 1] {
                            assert_eq!(
                                rgba[(y * width + x) * 4 + 3],
                                0,
                                "clipped at {width}x{height} zoom {zoom} yaw {yaw} pitch {pitch} ({x},{y})"
                            );
                        }
                    }
                    for y in 0..height {
                        for x in [0, width - 1] {
                            assert_eq!(
                                rgba[(y * width + x) * 4 + 3],
                                0,
                                "clipped at {width}x{height} zoom {zoom} yaw {yaw} pitch {pitch} ({x},{y})"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn skin_switch_starts_and_completes_crossfade() {
        let ctx = egui::Context::default();
        let mut viewer = SkinViewerState::default();
        let theme = Theme::default();
        let skin_a = Arc::new(solid_skin([255, 0, 0, 255]));
        let skin_b = Arc::new(solid_skin([0, 0, 255, 255]));
        let run =
            |viewer: &mut SkinViewerState, id: &str, texture: &Arc<SkinTexture>, time: f64| {
                let raw = egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(raw, |ui| {
                    show(
                        ui,
                        viewer,
                        Some((id, texture)),
                        SkinVariant::Classic,
                        true,
                        egui::vec2(180.0, 220.0),
                        &theme,
                    );
                });
                output.textures_delta.clear();
            };
        run(&mut viewer, "skin-a", &skin_a, 0.0);
        assert_eq!(viewer.current_id.as_deref(), Some("skin-a"));
        assert!(viewer.previous_texture.is_none());

        run(&mut viewer, "skin-b", &skin_b, 0.016);
        assert_eq!(viewer.current_id.as_deref(), Some("skin-b"));
        assert!(
            viewer.previous_texture.is_some(),
            "skin switch should start a crossfade"
        );

        for step in 1..=8 {
            run(&mut viewer, "skin-b", &skin_b, 0.016 + step as f64 * 0.05);
        }
        assert!(
            viewer.previous_texture.is_none(),
            "crossfade should complete"
        );
    }
}
