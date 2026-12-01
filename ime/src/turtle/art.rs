// The artwork is drawn in logical pixels. Only the head and neck geometry move.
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

type Rgb = [u8; 3];

struct Canvas<'a> {
    pixels: &'a mut [u32],
    width: i32,
    height: i32,
}

impl Canvas<'_> {
    fn shape(
        &mut self,
        center: (f32, f32),
        radii: (f32, f32),
        colors: (Rgb, Rgb),
        distance: impl Fn(f32, f32) -> f32,
    ) {
        let sx = self.width as f32 / WIDTH as f32;
        let sy = self.height as f32 / HEIGHT as f32;
        let (cx, cy) = center;
        let (rx, ry) = radii;
        let left = (((cx - rx) * sx).floor() as i32 - 1).max(0);
        let right = (((cx + rx) * sx).ceil() as i32 + 1).min(self.width);
        let top = (((cy - ry) * sy).floor() as i32 - 1).max(0);
        let bottom = (((cy + ry) * sy).ceil() as i32 + 1).min(self.height);
        for row in top..bottom {
            let y = ((row as f32 + 0.5) / sy - cy) / ry;
            let shade = (y * 0.5 + 0.5).clamp(0.0, 1.0);
            for col in left..right {
                let x = ((col as f32 + 0.5) / sx - cx) / rx;
                let coverage = (0.5 - distance(x, y) * (rx * sx).min(ry * sy)).clamp(0.0, 1.0);
                let a = (coverage * 255.0).round() as u32;
                if a == 0 {
                    continue;
                }
                let pixel = &mut self.pixels[(row * self.width + col) as usize];
                let old = *pixel;
                let over = |shift: u32, foreground: u32| {
                    (foreground * a + ((old >> shift) & 255u32) * (255 - a) + 127) / 255
                };
                let color = |i: usize| {
                    (f32::from(colors.0[i]) * (1.0 - shade) + f32::from(colors.1[i]) * shade)
                        .round() as u32
                };
                *pixel = over(24, 255) << 24
                    | over(16, color(0)) << 16
                    | over(8, color(1)) << 8
                    | over(0, color(2));
            }
        }
    }

    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, light: Rgb, dark: Rgb) {
        self.shape((x, y), (rx, ry), (light, dark), |x, y| x.hypot(y) - 1.0);
    }
}

pub fn draw(pixels: &mut [u32], width: i32, height: i32, stretch: f32) {
    pixels.fill(0);
    let mut c = Canvas {
        pixels,
        width,
        height,
    };
    let mint = [202, 242, 215];
    let jade = [103, 170, 139];
    let rim = [109, 176, 142];
    let cream = [255, 233, 163];
    let ink = [38, 52, 45];
    // Far feet, belly, shell, and shell markings remain anchored.
    c.oval(37., 111., 17., 14., mint, jade);
    c.oval(92., 112., 18., 14., mint, jade);
    c.oval(64., 99., 47., 21., mint, jade);
    c.oval(59., 77., 46., 39., [149, 211, 168], [76, 140, 112]);
    c.oval(60., 93., 48., 20., [161, 219, 177], rim);
    c.oval(59., 72., 44., 34., [157, 221, 178], [92, 161, 128]);
    for (x, y, radius) in [(40., 68., 16.), (71., 51., 11.)] {
        c.shape(
            (x, y),
            (radius, radius),
            ([255, 247, 195], cream),
            |x, y| {
                // The lobes cap the top and the diagonal folds into the lower point.
                let x = x.abs() * 0.64;
                let y = (1.0 - y) * 0.59;
                let distance = if x + y > 1.0 {
                    (x - 0.25).hypot(y - 0.75) - 0.5 * std::f32::consts::FRAC_1_SQRT_2
                } else {
                    let diagonal = (x + y).max(0.0) * 0.5;
                    let d = x.hypot(y - 1.0).min((x - diagonal).hypot(y - diagonal));
                    d.copysign(x - y)
                };
                distance / 0.59
            },
        );
    }
    c.oval(56., 113., 18., 15., mint, jade);

    let head_x = 106. + 45. * stretch;
    let head_y = 92. - 58. * stretch;
    // Two rounded segments keep a constant neck width and lift the neck in an arc.
    let (ax, ay) = (86., 97.);
    let (dx, dy) = (head_x - ax, head_y - ay);
    let (rx, ry) = (dx.abs() / 2. + 16., dy.abs() / 2. + 16.);
    let (mx, my) = (dx * 0.54 + 7.0 * stretch, dy * 0.46 + 13.0 * stretch);
    c.shape(
        ((head_x + ax) / 2., (head_y + ay) / 2.),
        (rx, ry),
        (mint, jade),
        |x, y| {
            let (x, y) = (x * rx + dx / 2., y * ry + dy / 2.);
            let squared_distance = |x: f32, y: f32, dx: f32, dy: f32| {
                let t = ((x * dx + y * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
                (x - t * dx).powi(2) + (y - t * dy).powi(2)
            };
            let first = squared_distance(x, y, mx, my);
            let second = squared_distance(x - mx, y - my, dx - mx, dy - my);
            (first.min(second).sqrt() - 15.) / rx.min(ry)
        },
    );
    c.oval(head_x, head_y, 28., 24., [220, 250, 223], [130, 193, 159]);
    c.oval(
        head_x + 6.,
        head_y + 9.,
        20.,
        13.,
        [246, 249, 210],
        [219, 231, 176],
    );
    c.oval(
        head_x - 8.,
        head_y + 6.,
        4.,
        2.,
        [249, 192, 171],
        [241, 176, 157],
    );
    c.oval(
        head_x + 22.,
        head_y + 4.,
        3.,
        2.,
        [249, 192, 171],
        [241, 176, 157],
    );
    for (x, y) in [(head_x - 6., head_y - 1.), (head_x + 17., head_y - 4.)] {
        c.oval(x, y, 3.8, 5., ink, ink);
        c.oval(x - 1., y - 1.5, 1.2, 1.4, [255; 3], [255; 3]);
    }
    c.shape((head_x + 6., head_y + 5.), (5., 3.5), (ink, ink), |x, y| {
        (x.hypot(y) - 0.70).abs().max(-y + 0.12) - 0.18
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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
