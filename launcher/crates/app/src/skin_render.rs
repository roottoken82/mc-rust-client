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
use crate::theme::Theme;

const BASE_CAMERA_DISTANCE: f32 = 76.0;
const TRANSITION_SECONDS: f32 = 0.35;
const MODEL_CENTER_Y: f32 = 16.0;

/// Per-preview interaction, animation and render-target state.
pub struct SkinViewerState {
    user_yaw: f32,
    auto_yaw: f32,
    pitch: f32,
    zoom: f32,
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
            user_yaw: -0.35,
            auto_yaw: 0.0,
            pitch: 0.05,
            zoom: 1.0,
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
    let fallback_texture = skin
        .is_none()
        .then(crate::skins::grey_fallback_shared);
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

    if response.dragged() {
        let delta = response.drag_delta();
        viewer.user_yaw += delta.x * 0.012;
        viewer.pitch = (viewer.pitch + delta.y * 0.006).clamp(-0.45, 0.45);
    } else {
        viewer.auto_yaw += dt * 0.45;
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.0 {
            viewer.zoom = (viewer.zoom * (1.0 + scroll * 0.0015)).clamp(0.6, 1.6);
        }
    }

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
    render_model(
        &params,
        &current_texture,
        previous_texture.as_deref(),
        transition_t,
        &mut viewer.scratch_rgba,
        &mut viewer.scratch_depth,
    );

    let image = ColorImage::from_rgba_unmultiplied([render_w, render_h], &viewer.scratch_rgba);
    match &mut viewer.texture {
        Some(handle) if handle.resolution() == [render_w, render_h] => {
            handle.set(image, TextureOptions::LINEAR);
        }
        _ => {
            viewer.texture = Some(ui.ctx().load_texture(
                "skin_preview_3d",
                image,
                TextureOptions::LINEAR,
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

#[derive(Clone, Copy)]
struct Part {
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

fn render_model(
    params: &RenderParams,
    current: &SkinTexture,
    previous: Option<&SkinTexture>,
    transition_t: f32,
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

    let (sin_yaw, cos_yaw) = params.yaw.sin_cos();
    let (sin_pitch, cos_pitch) = params.pitch.sin_cos();
    let bob = (params.time * 2.0).sin() * 0.45;
    let distance = BASE_CAMERA_DISTANCE / params.zoom;
    let focal = height as f32 * 1.55;
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;
    let light = Vec3::new(0.35, 0.65, 0.7).normalized();

    let rotate = |point: Vec3, translate: bool| -> Vec3 {
        let y = if translate {
            point.y + bob - MODEL_CENTER_Y
        } else {
            point.y
        };
        let x1 = point.x * cos_yaw + point.z * sin_yaw;
        let z1 = -point.x * sin_yaw + point.z * cos_yaw;
        let y2 = y * cos_pitch - z1 * sin_pitch;
        let z2 = y * sin_pitch + z1 * cos_pitch;
        Vec3::new(x1, y2, z2)
    };

    let parts = player_parts(params.variant);
    let mut base_faces = Vec::with_capacity(parts.len() * 6);
    let mut outer_faces = Vec::new();
    for part in &parts {
        base_faces.extend(cuboid_faces(
            part.min,
            part.max,
            0.0,
            part.w,
            part.h,
            part.d,
            part.uv_base,
        ));
        if params.show_layers {
            outer_faces.extend(cuboid_faces(
                part.min,
                part.max,
                part.deform,
                part.w,
                part.h,
                part.d,
                part.uv_outer,
            ));
        }
    }

    // Base layers first, then semi-transparent outer layers blended on top.
    for face in base_faces.iter().chain(outer_faces.iter()) {
        let rotated_corners = face.corners.map(|corner| rotate(corner, true));
        let normal = rotate(face.normal, false).normalized();
        let center = rotated_corners
            .iter()
            .fold(Vec3::default(), |acc, p| acc.add(*p))
            .mul(0.25);
        let view = Vec3::new(0.0 - center.x, 0.0 - center.y, distance - center.z);
        if normal.dot(view) <= 0.0 {
            continue;
        }
        let brightness = (0.56 + 0.44 * normal.dot(light).max(0.0)).clamp(0.45, 1.0);

        let mut projected = [ProjectedVertex {
            x: 0.0,
            y: 0.0,
            inv_depth: 0.0,
            u: 0.0,
            v: 0.0,
        }; 4];
        let mut valid = true;
        for i in 0..4 {
            let p = rotated_corners[i];
            let depth = distance - p.z;
            if depth <= 0.1 {
                valid = false;
                break;
            }
            let inv_depth = 1.0 / depth;
            projected[i] = ProjectedVertex {
                x: cx + p.x * focal * inv_depth,
                y: cy - p.y * focal * inv_depth,
                inv_depth,
                u: face.uvs[i].0,
                v: face.uvs[i].1,
            };
        }
        if !valid {
            continue;
        }
        rasterize_triangle(
            [projected[0], projected[1], projected[2]],
            brightness,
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
            brightness,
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

fn edge(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)
}

#[allow(clippy::too_many_arguments)]
fn rasterize_triangle(
    tri: [ProjectedVertex; 3],
    brightness: f32,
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
            src[0] = (src[0] * brightness).clamp(0.0, 255.0);
            src[1] = (src[1] * brightness).clamp(0.0, 255.0);
            src[2] = (src[2] * brightness).clamp(0.0, 255.0);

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
}
