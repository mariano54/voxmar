// The mark a blow leaves where it lands (marks.rs): a cut, a star or a thud, drawn on a grid.

#import bevy_pbr::mesh_view_bindings::view

struct Out {
    @builtin(position) clip: vec4<f32>,
    // across the mark, -1 to 1 each way, along it first
    @location(0) at: vec2<f32>,
    // what it is (0 a cut, 1 a star, 2 a thud), and how far through its life
    @location(1) kind: vec2<f32>,
    @location(2) colour: vec4<f32>,
};

@vertex
fn vertex(@location(0) place: vec3<f32>, @location(1) at: vec2<f32>, @location(2) kind: vec2<f32>, @location(3) colour: vec4<f32>) -> Out {
    var out: Out;
    // Drawn nearer the eye by a share of the way, no larger for it, so the body it is struck
    // on does not hide it.
    out.clip = view.clip_from_world * vec4(mix(place, view.world_position, 0.45), 1.0);
    out.at = at;
    out.kind = kind;
    out.colour = colour;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let grid = 24.0;
    let p = (floor(in.at * grid) + 0.5) / grid;
    let age = in.kind.y;
    var strength = 0.0;
    if in.kind.x < 0.5 {
        // Drawn from one end to the other at once, then thinning away from where it began.
        let head = min(age / 0.28, 1.0) * 2.0 - 1.0;
        let gone = smoothstep(0.3, 1.0, age);
        let along = p.x;
        let bow = p.y - 0.10 * (1.0 - along * along);
        let wide = 0.135 * (1.0 - pow(abs(along), 1.7)) * (1.0 - gone) * smoothstep(-1.15 + gone * 1.9, -0.2 + gone * 1.6, along);
        if along <= head && abs(bow) < wide {
            strength = select(0.55, 1.0, abs(bow) < wide * 0.55);
        }
    } else if in.kind.x < 1.5 {
        let shut = 1.0 - age;
        let q = abs(p);
        let points = min(q.x + q.y * 12.0, (q.y + q.x * 12.0) * 1.35);
        let small = (abs(p.x + p.y) + abs(p.x - p.y) * 6.0);
        if points < 0.95 * shut || length(p) < 0.13 * shut {
            strength = select(0.6, 1.0, points < 0.6 * shut);
        }
        if min(small, abs(p.x - p.y) + abs(p.x + p.y) * 6.0) < 0.55 * shut {
            strength = max(strength, 0.7);
        }
    } else {
        // A thud: a flash at its heart, and stubby rays struck off round it, no two alike.
        let far = length(p);
        let turn = atan2(p.y, p.x) / 6.2831853 * 9.0 + 9.0;
        let ray = floor(turn);
        let odd = fract(sin(ray * 12.9898) * 43758.547);
        let out = 1.0 - pow(1.0 - age, 2.2);
        let tail = 0.22 + out * (0.45 + 0.25 * odd);
        let head = min(tail + (0.34 + 0.2 * odd) * (1.0 - age), 0.98);
        let wide = 0.34 * (1.0 - age * 0.8) * (1.0 - (far - tail) / max(head - tail, 0.01) * 0.7);
        if far > tail && far < head && abs(fract(turn) - 0.5) < wide {
            strength = select(0.65, 1.0, far < mix(tail, head, 0.55));
        }
        if far < 0.34 * (1.0 - age * 2.6) {
            strength = 1.0;
        }
    }
    if strength <= 0.0 {
        discard;
    }
    return vec4(in.colour.rgb * strength, strength * 0.35);
}
