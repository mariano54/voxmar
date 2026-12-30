// The cloud maps (render/cloud_map.rs): the low cloud's 2D body at each texel around the
// eye, and from it its density through the middle of its layer, where shadows look it up.
// Both run as compute dispatches in a single pass so Metal submits one command buffer.

#import voxmar::atmosphere::{Atmosphere, cloud_body_at, cloud_middle_of}

@group(0) @binding(0) var<uniform> atmosphere: Atmosphere;
@group(0) @binding(1) var output: texture_storage_2d<rgba16float, write>;
// For the shade map, the body map.
@group(0) @binding(2) var body_map: texture_2d<f32>;
@group(0) @binding(3) var body_sampler: sampler;

@compute @workgroup_size(8, 8, 1)
fn body(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(output);
    if any(id.xy >= size) {
        return;
    }
    // The texel's centre, from the eye.
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let offset = atmosphere.cloud_map.xy + uv * atmosphere.cloud_map.z;
    textureStore(output, vec2<i32>(id.xy), vec4(cloud_body_at(atmosphere, offset), 0.0, 0.0, 1.0));
}

@compute @workgroup_size(8, 8, 1)
fn shade(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(output);
    if any(id.xy >= size) {
        return;
    }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let offset = atmosphere.cloud_shade.xy + uv * atmosphere.cloud_shade.z;
    // The shade map lies well within the body map.
    let body_uv = (offset - atmosphere.cloud_map.xy) / atmosphere.cloud_map.z;
    let body = textureSampleLevel(body_map, body_sampler, body_uv, 0.0).r;
    textureStore(output, vec2<i32>(id.xy), vec4(cloud_middle_of(atmosphere, body, offset), 0.0, 0.0, 1.0));
}
