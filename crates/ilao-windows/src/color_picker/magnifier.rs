const CELLS: i32 = 13;
const CELL: f64 = 12.0;
const RING: f64 = 3.0;
const SHADOW: f64 = 12.0;
const GAP: f64 = 10.0;
const LABEL_WIDTH: f64 = 108.0;
const LABEL_HEIGHT: f64 = 30.0;
const LABEL_CORNER: f64 = 9.0;
const SWATCH: f64 = 14.0;
const LABEL_PADDING: f64 = 9.0;

const OFF_SCREEN: [u8; 3] = [32, 32, 35];
const LABEL: [u8; 3] = [28, 28, 31];
const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Part {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Part {
    pub(super) fn around(self, other: Part) -> Part {
        Part {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub(super) fn within(self, other: Part) -> Part {
        Part {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    fn grown(self, by: f64) -> Part {
        let by = by.ceil() as i32;
        Part { left: self.left - by, top: self.top - by, right: self.right + by, bottom: self.bottom + by }
    }
}

pub(super) struct Picture<'a> {
    pub width: i32,
    pub height: i32,
    pub pixels: &'a mut [u32],
}

impl Picture<'_> {
    pub(super) fn bounds(&self) -> Part {
        Part { left: 0, top: 0, right: self.width, bottom: self.height }
    }

    fn blend(&mut self, x: i32, y: i32, color: [u8; 3], cover: f64) {
        if cover <= 0.0 {
            return;
        }
        let at = (y * self.width + x) as usize;
        let under = rgb_of(self.pixels[at]);
        let cover = cover.min(1.0);
        let [r, g, b] = std::array::from_fn(|part| {
            (f64::from(under[part]) * (1.0 - cover) + f64::from(color[part]) * cover).round() as u32
        });
        self.pixels[at] = r << 16 | g << 8 | b;
    }
}

pub(super) fn rgb_of(pixel: u32) -> [u8; 3] {
    let [b, g, r, _] = pixel.to_le_bytes();
    [r, g, b]
}

pub(super) fn pixel_at(still: &[u32], bounds: Part, x: i32, y: i32) -> Option<[u8; 3]> {
    let inside = (bounds.left..bounds.right).contains(&x) && (bounds.top..bounds.bottom).contains(&y);
    inside.then(|| rgb_of(still[(y * bounds.right + x) as usize]))
}

pub(super) struct Magnifier {
    x: i32,
    y: i32,
    scale: f64,
    cell: i32,
    label: Part,
}

impl Magnifier {
    pub(super) fn at(x: i32, y: i32, scale: f64, monitor: Part) -> Self {
        let cell = (CELL * scale).round() as i32;
        let away = (f64::from(CELLS * cell) / 2.0 + (RING + GAP) * scale).round() as i32;
        let (width, height) = ((LABEL_WIDTH * scale).round() as i32, (LABEL_HEIGHT * scale).round() as i32);
        let fits_below = y + away + height <= monitor.bottom;
        let top = if fits_below { y + away } else { y - away - height };
        let left = (x - width / 2).min(monitor.right - width).max(monitor.left);
        Self { x, y, scale, cell, label: Part { left, top, right: left + width, bottom: top + height } }
    }

    fn radius(&self) -> f64 {
        f64::from(CELLS * self.cell) / 2.0
    }

    pub(super) fn covers(&self) -> Part {
        let here = Part { left: self.x, top: self.y, right: self.x + 1, bottom: self.y + 1 };
        let shadow = SHADOW * self.scale;
        here.grown(self.radius() + RING * self.scale + shadow).around(self.label.grown(shadow))
    }

    pub(super) fn text(&self) -> Part {
        let indent = (LABEL_PADDING * 2.0 + SWATCH) * self.scale;
        Part { left: self.label.left + indent.round() as i32, ..self.label }
    }

    pub(super) fn draw(&self, still: &[u32], onto: &mut Picture) {
        let all = onto.bounds();
        let covers = self.covers().within(all);
        for y in covers.top..covers.bottom {
            for x in covers.left..covers.right {
                self.draw_lens(still, all, onto, x, y);
                self.draw_label(still, all, onto, x, y);
            }
        }
    }

    fn draw_lens(&self, still: &[u32], all: Part, onto: &mut Picture, x: i32, y: i32) {
        let (across, down) = (x - self.x, y - self.y);
        let from_center = f64::from(across).hypot(f64::from(down));
        let (radius, ring) = (self.radius(), RING * self.scale);
        let outside = from_center - radius - ring;
        onto.blend(x, y, BLACK, shadow(outside, SHADOW * self.scale));
        onto.blend(x, y, BLACK, 0.35 * inside(outside - self.scale));
        onto.blend(x, y, WHITE, inside(outside));

        let half = CELLS * self.cell / 2;
        let (column, row) = ((across + half).div_euclid(self.cell), (down + half).div_euclid(self.cell));
        let (over, under) = ((across + half).rem_euclid(self.cell), (down + half).rem_euclid(self.cell));
        let (column, row) = (column - CELLS / 2, row - CELLS / 2);
        let shown = pixel_at(still, all, self.x + column, self.y + row).unwrap_or(OFF_SCREEN);
        let lens = inside(from_center - radius);
        onto.blend(x, y, shown, lens);
        if over == 0 || under == 0 {
            onto.blend(x, y, BLACK, 0.12 * lens);
        }
        let line = self.scale.round().max(1.0) as i32;
        let first = CELLS / 2 * self.cell - half;
        let beyond = |at: i32| (first - at).max(at - (first + self.cell - 1));
        let edge = beyond(across).max(beyond(down));
        if (1..=line).contains(&edge) {
            onto.blend(x, y, WHITE, 1.0);
        } else if (line + 1..=line * 2).contains(&edge) {
            onto.blend(x, y, BLACK, 0.55);
        }
    }

    fn draw_label(&self, still: &[u32], all: Part, onto: &mut Picture, x: i32, y: i32) {
        let scale = self.scale;
        let Part { left, top, right, bottom } = self.label;
        let (middle_x, middle_y) = (f64::from(left + right) / 2.0, f64::from(top + bottom) / 2.0);
        let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
        let corner = LABEL_CORNER * scale;
        let beyond_x = ((px - middle_x).abs() - f64::from(right - left) / 2.0 + corner).max(0.0);
        let beyond_y = ((py - middle_y).abs() - f64::from(bottom - top) / 2.0 + corner).max(0.0);
        let outside = beyond_x.hypot(beyond_y) - corner;
        onto.blend(x, y, BLACK, shadow(outside, SHADOW * scale));
        onto.blend(x, y, LABEL, inside(outside));

        let swatch_x = f64::from(left) + (LABEL_PADDING + SWATCH / 2.0) * scale;
        let from_swatch = (px - swatch_x).hypot(py - middle_y) - SWATCH / 2.0 * scale;
        let picked = pixel_at(still, all, self.x, self.y).unwrap_or(OFF_SCREEN);
        onto.blend(x, y, WHITE, 0.5 * inside(from_swatch - scale));
        onto.blend(x, y, picked, inside(from_swatch));
    }
}

fn inside(distance: f64) -> f64 {
    (0.5 - distance).clamp(0.0, 1.0)
}

fn shadow(distance: f64, reach: f64) -> f64 {
    let near = (1.0 - distance.max(0.0) / reach).max(0.0);
    0.22 * near * near
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: i32 = 400;
    const SCREEN: Part = Part { left: 0, top: 0, right: SIDE, bottom: SIDE };
    const RED: u32 = 0xff_00_00;
    const GREEN: u32 = 0x00_ff_00;

    fn drawn(at: (i32, i32), still: &[u32]) -> Vec<u32> {
        let mut pixels = still.to_vec();
        let mut picture = Picture { width: SIDE, height: SIDE, pixels: &mut pixels };
        Magnifier::at(at.0, at.1, 1.0, SCREEN).draw(still, &mut picture);
        pixels
    }

    fn at(pixels: &[u32], x: i32, y: i32) -> u32 {
        pixels[(y * SIDE + x) as usize]
    }

    fn still_with_a_green_pixel_at(x: i32, y: i32) -> Vec<u32> {
        let mut still = vec![RED; (SIDE * SIDE) as usize];
        still[(y * SIDE + x) as usize] = GREEN;
        still
    }

    #[test]
    fn the_pixel_under_the_mouse_fills_the_middle() {
        let pixels = drawn((200, 150), &still_with_a_green_pixel_at(200, 150));

        assert_eq!(at(&pixels, 200, 150), GREEN);
        assert_eq!(at(&pixels, 203, 153), GREEN);
        assert_eq!(at(&pixels, 200 + 24, 150), RED);
    }

    #[test]
    fn a_pixel_beside_the_mouse_is_a_whole_cell_beside_the_middle() {
        let pixels = drawn((200, 150), &still_with_a_green_pixel_at(203, 149));

        assert_eq!(at(&pixels, 200 + 3 * 12, 150 - 12), GREEN);
        assert_eq!(at(&pixels, 200, 150), RED);
    }

    #[test]
    fn nothing_changes_away_from_the_magnifier() {
        let still = still_with_a_green_pixel_at(0, 0);
        let pixels = drawn((200, 150), &still);
        let covers = Magnifier::at(200, 150, 1.0, SCREEN).covers();

        for (i, (now, before)) in pixels.iter().zip(&still).enumerate() {
            let (x, y) = (i as i32 % SIDE, i as i32 / SIDE);
            let inside = (covers.left..covers.right).contains(&x) && (covers.top..covers.bottom).contains(&y);
            assert!(inside || now == before, "{x}, {y}");
        }
    }

    #[test]
    fn it_can_be_drawn_in_every_corner() {
        let still = vec![RED; (SIDE * SIDE) as usize];
        for corner in [(0, 0), (SIDE - 1, 0), (0, SIDE - 1), (SIDE - 1, SIDE - 1)] {
            assert_eq!(at(&drawn(corner, &still), corner.0, corner.1), RED, "{corner:?}");
        }
    }

    #[test]
    fn the_label_stays_on_the_monitor() {
        let below = Magnifier::at(200, 150, 1.0, SCREEN);
        let above = Magnifier::at(SIDE - 1, SIDE - 1, 1.0, SCREEN);

        assert!(below.text().top > 150 && above.text().bottom < SIDE - 1);
        assert!(above.text().right <= SIDE);
    }
}
