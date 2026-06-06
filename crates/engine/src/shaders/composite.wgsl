// Composite pass.
//
// This is the seed of Dash's compositor: a single fullscreen pass that
// (1) generates an animated background entirely on the GPU, and then
// (2) composites the vello-rendered UI layer on top of it.
//
// vello writes the UI into an offscreen Rgba8Unorm texture with
// premultiplied alpha; we blend it over the procedural background here.
// Everything the user sees passes through this shader, which is where
// global graphics effects (bloom, glass, chromatic aberration, ...) will
// eventually live.

struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var ui_tex: texture_2d<f32>;
@group(0) @binding(2) var ui_samp: sampler;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// Fullscreen triangle — no vertex buffer needed.
@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VsOut {
    var verts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0),
    );
    let xy = verts[vi];
    var out: VsOut;
    out.clip = vec4<f32>(xy, 0.0, 1.0);
    // Map clip-space [-1,1] to uv [0,1] with y flipped for texture sampling.
    out.uv = vec2<f32>((xy.x + 1.0) * 0.5, (1.0 - xy.y) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let t = u.time;
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);

    // Radial energy field — a placeholder "futuristic" backdrop.
    let r = length(p);
    let ang = atan2(p.y, p.x);
    let pulse = 0.5 + 0.5 * sin(t * 0.6 + r * 9.0 - ang * 2.0);
    var col = mix(
        vec3<f32>(0.015, 0.025, 0.06),
        vec3<f32>(0.04, 0.13, 0.30),
        pulse,
    );

    // Faint scanning grid.
    let g = step(0.985, fract(uv.x * 48.0)) + step(0.985, fract(uv.y * 48.0));
    col += vec3<f32>(0.0, 0.10, 0.18) * g * (0.25 + 0.2 * sin(t));

    // Composite vello UI layer (premultiplied alpha "over").
    let ui = textureSample(ui_tex, ui_samp, uv);
    col = col * (1.0 - ui.a) + ui.rgb;

    return vec4<f32>(col, 1.0);
}
