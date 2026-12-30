// What the player holds, placed in their view (held.rs): its own field of view, and its depth
// in front of all the world's.

#define_import_path voxmar::view_model

#import bevy_pbr::mesh_view_bindings::view

// One over the tangent of half its field of view: 60 degrees up and down, whatever the
// player's own, so a wide view or a sprint does not stretch the hand.
const FOCAL: f32 = 1.7320508;
// Its depth goes in this last share of the range, against the near plane (reverse depth, 1
// at the near plane): it sorts among itself, and no wall the eye stands against cuts it.
const SLIVER: f32 = 0.1;

// Where a point of the view (x right, y up, z back from the eye) is on screen.
fn view_clip(at: vec3<f32>) -> vec4<f32> {
    var clip = view.clip_from_view * vec4(at, 1.0);
    let scale = FOCAL / view.clip_from_view[1][1];
    clip.x *= scale;
    clip.y *= scale;
    clip.z = clip.w * (1.0 - SLIVER) + clip.z * SLIVER;
    return clip;
}
