use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
use macroquad::prelude::*;

const BALL_TEX: usize = 128;

/// Grey shaded sphere in the left half (tinted per ball) and a white gloss highlight in the right half.
pub fn ball_texture() -> Texture2D {
    let s = BALL_TEX;
    let mut bytes = Vec::with_capacity(s * s * 2 * 4);
    for _ in 0..s {
        for _ in 0..s {
            bytes.extend_from_slice(&[80, 80, 80, 0]);
        }
        for _ in 0..s {
            bytes.extend_from_slice(&[255, 255, 255, 0]);
        }
    }
    let light = vec3(-0.45, -0.6, 0.75).normalize();
    let half = (light + vec3(0.0, 0.0, 1.0)).normalize();
    let bounce = vec3(0.5, 0.7, 0.3).normalize();
    for y in 0..s {
        for x in 0..s {
            let nx = (x as f32 + 0.5) / s as f32 * 2.0 - 1.0;
            let ny = (y as f32 + 0.5) / s as f32 * 2.0 - 1.0;
            let d = (nx * nx + ny * ny).sqrt();
            let edge = ((1.0 - d) * s as f32 * 0.5).clamp(0.0, 1.0);
            if edge <= 0.0 {
                continue;
            }
            let n = vec3(nx, ny, (1.0 - (d * d).min(1.0)).sqrt());
            let diffuse = n.dot(light).max(0.0);
            let rim = n.dot(bounce).max(0.0).powi(3) * 0.3;
            let shade = (0.3 + 0.85 * diffuse + rim).min(1.0);
            let spec = n.dot(half).max(0.0);
            let gloss = (spec.powi(40) * 0.95 + spec.powi(6) * 0.3).min(1.0);

            let i = (y * s * 2 + x) * 4;
            let v = (shade * 255.0) as u8;
            bytes[i..i + 4].copy_from_slice(&[v, v, v, (edge * 255.0) as u8]);
            let j = i + s * 4;
            bytes[j + 3] = (gloss * edge * 255.0) as u8;
        }
    }
    let tex = Texture2D::from_rgba8((s * 2) as u16, s as u16, &bytes);
    tex.set_filter(FilterMode::Linear);
    tex
}

pub fn draw_ball_body(tex: &Texture2D, c: Vec2, r: f32, tint: Color) {
    draw_texture_ex(tex, c.x - r, c.y - r, tint, DrawTextureParams {
        dest_size: Some(vec2(r * 2.0, r * 2.0)),
        source: Some(Rect::new(0.0, 0.0, BALL_TEX as f32, BALL_TEX as f32)),
        ..Default::default()
    });
}

pub fn draw_ball_gloss(tex: &Texture2D, c: Vec2, r: f32) {
    draw_texture_ex(tex, c.x - r, c.y - r, WHITE, DrawTextureParams {
        dest_size: Some(vec2(r * 2.0, r * 2.0)),
        source: Some(Rect::new(BALL_TEX as f32, 0.0, BALL_TEX as f32, BALL_TEX as f32)),
        ..Default::default()
    });
}

const CHROME_VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
varying mediump float t;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec2 Center;
uniform vec2 Span;
uniform float Linear;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
    color = color0 / 255.0;
    // Radial mode: Span = (outer, inner) radius from Center. Linear mode: Span = (top, bottom) y.
    float radial = (Span.x - length(position.xy - Center)) / (Span.x - Span.y);
    float lin = (position.y - Span.x) / (Span.y - Span.x);
    t = mix(radial, lin, Linear);
}
"#;

const CHROME_FS: &str = r#"#version 100
precision mediump float;
varying lowp vec2 uv;
varying lowp vec4 color;
varying mediump float t;
uniform sampler2D Texture;
void main() {
    vec3 sky_top = vec3(0.35, 0.55, 0.92);
    vec3 sky_low = vec3(1.0, 1.0, 1.0);
    vec3 horizon = vec3(0.12, 0.1, 0.2);
    vec3 ground = vec3(0.55, 0.38, 0.22);
    vec3 ground_low = vec3(1.0, 0.93, 0.8);
    vec3 c;
    if (t < 0.5) {
        c = mix(sky_top, sky_low, clamp(t / 0.5, 0.0, 1.0));
    } else if (t < 0.56) {
        c = mix(horizon, ground, (t - 0.5) / 0.06);
    } else {
        c = mix(ground, ground_low, clamp((t - 0.56) / 0.44, 0.0, 1.0));
    }
    float a = texture2D(Texture, uv).a * color.a;
    gl_FragColor = vec4(c * color.rgb, a);
}
"#;

pub fn chrome_material() -> Option<Material> {
    let params = MaterialParams {
        uniforms: vec![
            UniformDesc::new("Center", UniformType::Float2),
            UniformDesc::new("Span", UniformType::Float2),
            UniformDesc::new("Linear", UniformType::Float1),
        ],
        pipeline_params: PipelineParams {
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )),
            ..Default::default()
        },
        ..Default::default()
    };
    match load_material(ShaderSource::Glsl { vertex: CHROME_VS, fragment: CHROME_FS }, params) {
        Ok(m) => Some(m),
        Err(e) => {
            eprintln!("Chrome shader unavailable: {e:?}");
            None
        }
    }
}
