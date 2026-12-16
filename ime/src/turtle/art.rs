// Source-derived BGRA animation at the logical window size.
pub const WIDTH: i32 = 182;
pub const HEIGHT: i32 = 136;
const MAX_LENGTH: usize = 12;

pub fn target(length: usize) -> f32 {
    length.min(MAX_LENGTH) as f32 / MAX_LENGTH as f32
}

pub fn advance(current: f32, target: f32, seconds: f32) -> f32 {
    let next = target + (current - target) * (-seconds * 17.0).exp();
    if (next - target).abs() < 0.003 {
        target
    } else {
        next
    }
}

pub fn home(
    work: [i32; 4],
    size: (i32, i32),
    saved: Option<(i32, i32)>,
    margin: i32,
) -> (i32, i32) {
    let [left, top, right, bottom] = work;
    let max_x = (right - size.0).max(left);
    let max_y = (bottom - size.1).max(top);
    let (x, y) = saved.unwrap_or((max_x - margin, max_y - margin));
    (x.clamp(left, max_x), y.clamp(top, max_y))
}

pub fn parse_point(text: &str) -> Option<(i32, i32)> {
    let (x, y) = text.trim().split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

/// A focused control may live on a different thread from its TSF service.
/// Choose a single live turtle window in the foreground process.
pub fn display_thread(
    foreground_is_local: bool,
    foreground_thread: u32,
    focus_thread: u32,
    windows: &std::collections::BTreeSet<u32>,
) -> Option<u32> {
    if !foreground_is_local {
        return None;
    }
    [focus_thread, foreground_thread]
        .into_iter()
        .find(|thread| windows.contains(thread))
        .or_else(|| windows.first().copied())
}

const FRAME_COUNT: usize = 37;
const FRAME_BYTES: usize = (WIDTH * HEIGHT * 4) as usize;
const SPRITES: &[u8] = include_bytes!("sprites/turtle.bgra.zlib");

pub fn draw(pixels: &mut [u32], width: i32, height: i32, stretch: f32) {
    static ATLAS: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let atlas = ATLAS.get_or_init(|| {
        let limit = FRAME_COUNT * FRAME_BYTES;
        let bytes = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(SPRITES, limit)
            .expect("invalid embedded desktop turtle atlas");
        assert_eq!(bytes.len(), limit);
        bytes
    });
    let frame = (stretch.clamp(0., 1.) * (FRAME_COUNT - 1) as f32).round() as usize;
    let sprite = &atlas[frame * FRAME_BYTES..(frame + 1) * FRAME_BYTES];
    if (width, height) == (WIDTH, HEIGHT) {
        for (pixel, bgra) in pixels.iter_mut().zip(sprite.chunks_exact(4)) {
            *pixel = u32::from_le_bytes(bgra.try_into().unwrap());
        }
        return;
    }
    let sample = |x: usize, y: usize, channel: usize| {
        f32::from(sprite[(y * WIDTH as usize + x) * 4 + channel])
    };
    for y in 0..height {
        let source_y =
            ((y as f32 + 0.5) * HEIGHT as f32 / height as f32 - 0.5).clamp(0., (HEIGHT - 1) as f32);
        let y0 = source_y as usize;
        let y1 = (y0 + 1).min(HEIGHT as usize - 1);
        let fy = source_y.fract();
        for x in 0..width {
            let source_x = ((x as f32 + 0.5) * WIDTH as f32 / width as f32 - 0.5)
                .clamp(0., (WIDTH - 1) as f32);
            let x0 = source_x as usize;
            let x1 = (x0 + 1).min(WIDTH as usize - 1);
            let fx = source_x.fract();
            let bgra = std::array::from_fn(|channel| {
                let top = (1. - fx) * sample(x0, y0, channel) + fx * sample(x1, y0, channel);
                let bottom = (1. - fx) * sample(x0, y1, channel) + fx * sample(x1, y1, channel);
                ((1. - fy) * top + fy * bottom).round() as u8
            });
            pixels[(y * width + x) as usize] = u32::from_le_bytes(bgra);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_thread_controls_use_one_turtle_in_the_foreground_process() {
        let hosts = [8, 12].into_iter().collect();
        assert_eq!(display_thread(true, 8, 12, &hosts), Some(12));
        assert_eq!(display_thread(true, 8, 15, &hosts), Some(8));
        assert_eq!(display_thread(true, 19, 15, &hosts), Some(8));
        assert_eq!(display_thread(false, 8, 12, &hosts), None);
        assert_eq!(display_thread(true, 8, 12, &Default::default()), None);
    }

    #[test]
    fn composition_length_animates_both_ways_and_caps() {
        assert_eq!(target(0), 0.0);
        assert!(target(2) < target(5));
        assert_eq!(target(12), target(100));
        let growing = advance(target(2), target(5), 0.016);
        assert!(target(2) < growing && growing < target(5));
        let shrinking = advance(growing, target(0), 0.016);
        assert!(0.0 < shrinking && shrinking < growing);
        assert_eq!(advance(shrinking, 0.0, 1.0), 0.0);
    }

    #[test]
    fn position_supports_secondary_screens_and_unplugged_monitors() {
        assert_eq!(parse_point("-1250,436\r\n"), Some((-1250, 436)));
        assert_eq!(parse_point("1,2,3"), None);
        assert_eq!(home([-1920, 0, 0, 1040], (182, 136), None, 16), (-198, 888));
        assert_eq!(
            home([0, 0, 1920, 1040], (182, 136), Some((-1250, 436)), 16),
            (0, 436)
        );
    }

    #[test]
    fn every_animation_frame_has_valid_premultiplied_pixels() {
        let mut pixels = vec![0; (WIDTH * HEIGHT) as usize];
        for frame in 0..FRAME_COUNT {
            draw(
                &mut pixels,
                WIDTH,
                HEIGHT,
                frame as f32 / (FRAME_COUNT - 1) as f32,
            );
            assert!(pixels.iter().any(|&pixel| pixel >> 24 == 255));
            for pixel in &pixels {
                let [b, g, r, a] = pixel.to_le_bytes();
                assert!(b <= a && g <= a && r <= a);
            }
        }
    }

    #[test]
    fn head_outline_stays_sharp_around_the_third_letter() {
        let mut pixels = vec![0; (WIDTH * HEIGHT) as usize];
        let third_letter_frame = (target(3) * (FRAME_COUNT - 1) as f32).round() as usize;
        for frame in third_letter_frame - 3..=third_letter_frame + 3 {
            draw(
                &mut pixels,
                WIDTH,
                HEIGHT,
                frame as f32 / (FRAME_COUNT - 1) as f32,
            );
            // The head and neck should have an antialiased boundary, but
            // two overlapping silhouettes create a wide translucent band.
            let soft_pixels = pixels
                .chunks_exact(WIDTH as usize)
                .skip(18)
                .take(97)
                .flat_map(|row| row[100..].iter())
                .filter(|&&pixel| (16..=224).contains(&(pixel >> 24)))
                .count();
            assert!(
                soft_pixels <= 180,
                "frame {frame}: {soft_pixels} translucent pixels"
            );
        }
    }

    #[test]
    fn lower_neck_changes_smoothly_between_input_poses() {
        let atlas = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
            SPRITES,
            FRAME_COUNT * FRAME_BYTES,
        )
        .unwrap();
        let mut total = 0;
        let mut samples = 0;
        // Measure the change in pixel velocity under the neck. A steadily
        // moving outline is expected, but frame-local alignment can jump.
        for frame in 17..35 {
            for y in 85..113 {
                for x in 111..142 {
                    let pixel = ((y * WIDTH + x) * 4) as usize;
                    for channel in 0..4 {
                        let value = |index| i32::from(atlas[index * FRAME_BYTES + pixel + channel]);
                        total += (value(frame - 1) - 2 * value(frame) + value(frame + 1)).abs();
                        samples += 1;
                    }
                }
            }
        }
        assert!(
            total < 5 * samples,
            "under-neck flicker score: {}",
            total as f32 / samples as f32
        );
    }

    #[test]
    fn transparent_corners_and_fixed_shell_and_foot() {
        let mut pixels = vec![0; (WIDTH * HEIGHT) as usize];
        draw(&mut pixels, WIDTH, HEIGHT, 0.0);
        let idle = pixels.clone();
        draw(&mut pixels, WIDTH, HEIGHT, 1.0);
        let index = |x, y| (y * WIDTH + x) as usize;
        for (x, y) in [(40, 63), (50, 117)] {
            assert_eq!(idle[index(x, y)], pixels[index(x, y)]);
            assert_eq!(pixels[index(x, y)] >> 24, 255);
        }
        assert_eq!(idle[index(151, 34)], 0);
        assert_eq!(pixels[index(151, 34)] >> 24, 255);
        assert_eq!(pixels[index(0, 0)], 0);
    }
}
