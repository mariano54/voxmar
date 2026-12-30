// The ribbon a blow leaves (trails.rs), its places already in the camera's axes.

#import voxmar::view_model::view_clip

struct Out {
    @builtin(position) clip: vec4<f32>,
    // how long ago the edge was there (0 now, 1 the ribbon's oldest), how far along the edge
    @location(0) swept: vec2<f32>,
    @location(1) colour: vec4<f32>,
};

@vertex
fn vertex(@location(0) at: vec3<f32>, @location(1) swept: vec2<f32>, @location(2) colour: vec4<f32>) -> Out {
    var out: Out;
    out.clip = view_clip(at);
    out.swept = swept;
    out.colour = colour;
    return out;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.547);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // Drawn on a grid of its own, as the skins are.
    let grid = vec2(44.0, 22.0);
    let cell = floor(in.swept * grid);
    let swept = (cell + 0.5) / grid;
    let age = swept.x;
    let out = swept.y;
    // A crescent: as deep as the edge is long where it is now, narrowing to its far end's path
    // behind it, and gone by the ribbon's end.
    let left = 1.0 - age;
    let inner = 1.0 - 0.62 * pow(left, 1.7);
    if out < inner {
        discard;
    }
    let deep = (out - inner) / max(1.0 - inner, 0.001);
    // The far end's path is a bright line, thinning; the air behind it only a breath, streaked
    // the way it went.
    let line = smoothstep(0.76 + 0.22 * age, 0.985, out) * pow(left, 1.7);
    let streak = 0.55 + 0.45 * hash(vec2(cell.y, 3.0));
    let air = 0.26 * deep * deep * pow(left, 2.0) * streak;
    // The edge itself, just now.
    let edge = smoothstep(0.10, 0.0, age) * 0.45 * smoothstep(0.35, 0.8, out);
    var strength = max(max(line, air), edge) * in.colour.a;
    strength = floor(strength * 14.0 + 0.5) / 14.0;
    if strength <= 0.02 {
        discard;
    }
    // Light more than paint: little of what is behind it is hidden.
    let gleam = in.colour.rgb * strength * (0.75 + 1.1 * line);
    return vec4(gleam, strength * 0.26);
}
