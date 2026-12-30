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
    let grid = vec2(26.0, 15.0);
    let cell = floor(in.swept * grid);
    let swept = (cell + 0.5) / grid;
    let age = swept.x;
    let out = swept.y;
    // Bright where the edge is now and at its far end, thinning back and toward the hand.
    let fresh = pow(1.0 - age, 1.6);
    let rim = smoothstep(0.55, 1.0, out);
    var strength = fresh * (0.22 + 0.78 * rim) * smoothstep(0.0, 0.35, out);
    // The old end breaks up streak by streak.
    let streak = hash(vec2(cell.y, 3.0));
    strength *= smoothstep(1.0, 0.72, age + streak * 0.35);
    strength = floor(strength * 6.0 + 0.5) / 6.0 * in.colour.a;
    if strength <= 0.01 {
        discard;
    }
    let alpha = strength * 0.72;
    return vec4(in.colour.rgb * alpha * (0.85 + 0.9 * rim * fresh), alpha);
}
