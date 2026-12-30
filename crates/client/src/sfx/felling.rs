//! Blocks breaking, heard from where they were. A tree coming down is one thing, not a hundred:
//! its logs and leaves leave the world together (`ServerMessage::Timber`), break nothing, and
//! `timber` asks for its creak and its landing (`tree.creak.<size>`, `tree.crash.<size>`).

use bevy::prelude::*;

use super::{Cue, SoundCue};
use crate::breaking::BlockBroken;
use crate::world::ClientWorld;

/// Blocks heard breaking in a frame, at most, so a command that clears a room does not roar.
const MAX_SOUNDS: usize = 4;

/// How big a tree of so many logs is.
pub(crate) fn size(logs: usize) -> &'static str {
    match logs {
        ..6 => "small",
        6..12 => "medium",
        _ => "large",
    }
}

pub(crate) fn hear_breaks(mut broken: MessageReader<BlockBroken>, world: Res<ClientWorld>, mut cues: MessageWriter<SoundCue>) {
    for &BlockBroken { pos, block } in broken.read().take(MAX_SOUNDS) {
        cues.write(SoundCue::for_block(&world, block, Cue::Break).at(pos.as_vec3() + 0.5));
    }
}
