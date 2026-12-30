//! What the graphics driver must be told before it starts.
//!
//! Without a resizable BAR the processor sees 256 MiB of a card's memory, a window every
//! program on the card shares: the desktop, a browser, another game. Mesa's driver for AMD
//! cards (RADV) puts the command buffers it records in that window, and wgpu records some
//! 650 small ones. Once the window is full (a desktop and a browser take 200 MiB of it by
//! themselves) the kernel tries to move every one of them back into it at every submission:
//! 20 to 35 ms of each frame in one system call on the render thread, 100 with two games
//! running, for 2 ms of the GPU's work. The driver keeps them in system memory when asked
//! to (`RADV_PERFTEST=nosam`), and the same frame takes 4 ms. With a resizable BAR the
//! whole memory is in the window and nothing is asked.

use std::path::Path;

const VARIABLE: &str = "RADV_PERFTEST";

/// Asks the driver to keep command buffers out of a small window of video memory. Before any
/// other thread starts: it changes the environment.
pub fn prepare() {
    let set = std::env::var(VARIABLE).unwrap_or_default();
    let Some(asked) = asked(&set, small_window(Path::new("/sys/class/drm"))) else { return };
    // SAFETY: `main` calls this first, while the process has one thread.
    unsafe { std::env::set_var(VARIABLE, asked) };
}

/// What the variable becomes where it is `set` now, if it changes: a player's own word on
/// where command buffers go (`sam` or `nosam`) stands.
fn asked(set: &str, small_window: bool) -> Option<String> {
    if !small_window || set.split(',').any(|word| word.trim().trim_start_matches("no") == "sam") {
        return None;
    }
    Some(if set.is_empty() { "nosam".into() } else { format!("{set},nosam") })
}

/// Whether an AMD card under `cards` shows the processor only part of its memory.
fn small_window(cards: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(cards) else { return false };
    entries.flatten().any(|card| {
        let bytes = |name: &str| std::fs::read_to_string(card.path().join("device").join(name)).ok()?.trim().parse::<u64>().ok();
        matches!((bytes("mem_info_vis_vram_total"), bytes("mem_info_vram_total")), (Some(seen), Some(all)) if seen < all)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asked only of a card with a small window, beside what else is set, and never against
    /// the player's own choice.
    #[test]
    fn a_small_window_asks_for_command_buffers_in_system_memory() {
        assert_eq!(asked("", true).as_deref(), Some("nosam"));
        assert_eq!(asked("gpl", true).as_deref(), Some("gpl,nosam"));
        assert_eq!(asked("", false), None);
        assert_eq!(asked("sam", true), None);
        assert_eq!(asked("gpl,nosam", true), None);
    }

    #[test]
    fn a_window_as_large_as_the_memory_is_not_small() {
        let cards = std::env::temp_dir().join(format!("voxmar-cards-{}", std::process::id()));
        let device = cards.join("card1/device");
        std::fs::create_dir_all(&device).unwrap();
        assert!(!small_window(&cards));
        std::fs::write(device.join("mem_info_vram_total"), "17163091968\n").unwrap();
        std::fs::write(device.join("mem_info_vis_vram_total"), "268435456\n").unwrap();
        assert!(small_window(&cards));
        std::fs::write(device.join("mem_info_vis_vram_total"), "17163091968\n").unwrap();
        assert!(!small_window(&cards));
        std::fs::remove_dir_all(&cards).unwrap();
        assert!(!small_window(&cards));
    }
}
