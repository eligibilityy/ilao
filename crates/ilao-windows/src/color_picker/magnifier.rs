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
pub(super) struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    pub(super) fn around(self, other: Area) -> Area {
        Area {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub(super) fn within(self, other: Area) -> Area {
        Area {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    fn grown(self, by: f64) -> Area {
        let by = by.ceil() as i32;
        Area { left: self.left - by, top: self.top - by, right: self.right + by, bottom: self.bottom + by }
    }
}

pub(super) struct Picture<'a> {
    pub width: i32,
    pub height: i32,
    pub pixels: &'a mut [u32],
}

impl Picture<'_> {
    pub(super) fn bounds(&self) -> Area {
        Area { left: 0, top: 0, right: self.width, bottom: self.height }
    }
}

pub(super) fn rgb_of(pixel: u32) -> [u8; 3] {
    let [b, g, r, _] = pixel.to_le_bytes();
    [r, g, b]
}

pub(super) fn pixel_at(still: &[u32], bounds: Area, x: i32, y: i32) -> Option<[u8; 3]> {
    let inside = (bounds.left..bounds.right).contains(&x) && (bounds.top..bounds.bottom).contains(&y);
    inside.then(|| rgb_of(still[(y * bounds.right + x) as usize]))
}

#[derive(Clone, Copy)]
struct Mix {
    under: f64,
    shown: f64,
    added: [f64; 3],
}

impl Mix {
    const NOTHING: Mix = Mix { under: 1.0, shown: 0.0, added: [0.0; 3] };

    fn fade(&mut self, cover: f64) -> f64 {
        let cover = cover.clamp(0.0, 1.0);
        self.under *= 1.0 - cover;
        self.shown *= 1.0 - cover;
        self.added = self.added.map(|part| part * (1.0 - cover));
        cover
    }

    fn blend(&mut self, color: [u8; 3], cover: f64) {
        let cover = self.fade(cover);
        self.added = std::array::from_fn(|part| self.added[part] + f64::from(color[part]) * cover);
    }

    fn blend_shown(&mut self, cover: f64) {
        self.shown += self.fade(cover);
    }
}

#[derive(Clone, Copy)]
struct Dot {
    under: u32,
    shown: u32,
    added: [u32; 3],
    cell: usize,
}

const ONE: f64 = 65536.0;

impl Dot {
    fn new(mix: Mix, cell: usize) -> Self {
        let part = |part: f64| (part * ONE).round() as u32;
        Self { under: part(mix.under), shown: part(mix.shown), added: mix.added.map(part), cell }
    }

    fn over(&self, under: u32, shown: [u8; 3]) -> u32 {
        let under = rgb_of(under);
        let part = |i: usize| {
            let sum = u32::from(under[i]) * self.under + u32::from(shown[i]) * self.shown + self.added[i];
            ((sum + (1 << 15)) >> 16).min(255)
        };
        part(0) << 16 | part(1) << 8 | part(2)
    }
}

struct Stencil {
    area: Area,
    dots: Vec<Dot>,
}

impl Stencil {
    fn new(area: Area, dot: impl Fn(i32, i32) -> Dot) -> Self {
        let dots = (area.top..area.bottom).flat_map(|y| (area.left..area.right).map(move |x| (x, y)));
        Self { area, dots: dots.map(|(x, y)| dot(x, y)).collect() }
    }

    fn draw(&self, left: i32, top: i32, cells: &[[u8; 3]], onto: &mut Picture) {
        let Area { left: from_x, top: from_y, right, bottom } = self.area;
        let all = Area { left: from_x + left, top: from_y + top, right: right + left, bottom: bottom + top };
        let seen = all.within(onto.bounds());
        if seen.left >= seen.right {
            return;
        }
        let wide = (seen.right - seen.left) as usize;
        for y in seen.top..seen.bottom {
            let first = ((y - all.top) * (all.right - all.left) + seen.left - all.left) as usize;
            let onto_first = (y * onto.width + seen.left) as usize;
            let row = &mut onto.pixels[onto_first..onto_first + wide];
            for (pixel, dot) in row.iter_mut().zip(&self.dots[first..first + wide]) {
                *pixel = dot.over(*pixel, cells[dot.cell]);
            }
        }
    }
}

pub(super) struct Look {
    scale: f64,
    cell: i32,
    label: (i32, i32),
    lens_stencil: Stencil,
    label_stencil: Stencil,
}

impl Look {
    pub(super) fn new(scale: f64) -> Self {
        let cell = (CELL * scale).round() as i32;
        let label = ((LABEL_WIDTH * scale).round() as i32, (LABEL_HEIGHT * scale).round() as i32);
        let radius = f64::from(CELLS * cell) / 2.0;
        let lens_area = Area { left: 0, top: 0, right: 1, bottom: 1 }.grown(radius + (RING + SHADOW) * scale);
        let label_area = Area { left: 0, top: 0, right: label.0, bottom: label.1 }.grown(SHADOW * scale);
        Self {
            scale,
            cell,
            label,
            lens_stencil: Stencil::new(lens_area, |across, down| lens_dot(scale, cell, across, down)),
            label_stencil: Stencil::new(label_area, |x, y| label_dot(scale, label, x, y)),
        }
    }

    pub(super) fn scale(&self) -> f64 {
        self.scale
    }
}

fn lens_dot(scale: f64, cell: i32, across: i32, down: i32) -> Dot {
    let mut mix = Mix::NOTHING;
    let from_center = f64::from(across).hypot(f64::from(down));
    let (radius, ring) = (f64::from(CELLS * cell) / 2.0, RING * scale);
    let outside = from_center - radius - ring;
    mix.blend(BLACK, shadow(outside, SHADOW * scale));
    mix.blend(BLACK, 0.35 * inside(outside - scale));
    mix.blend(WHITE, inside(outside));

    let half = CELLS * cell / 2;
    let (column, row) = ((across + half).div_euclid(cell), (down + half).div_euclid(cell));
    let (over, under) = ((across + half).rem_euclid(cell), (down + half).rem_euclid(cell));
    let lens = inside(from_center - radius);
    mix.blend_shown(lens);
    if over == 0 || under == 0 {
        mix.blend(BLACK, 0.12 * lens);
    }
    let line = scale.round().max(1.0) as i32;
    let first = CELLS / 2 * cell - half;
    let beyond = |at: i32| (first - at).max(at - (first + cell - 1));
    let edge = beyond(across).max(beyond(down));
    if (1..=line).contains(&edge) {
        mix.blend(WHITE, 1.0);
    } else if (line + 1..=line * 2).contains(&edge) {
        mix.blend(BLACK, 0.55);
    }
    let (column, row) = (column.clamp(0, CELLS - 1), row.clamp(0, CELLS - 1));
    Dot::new(mix, (row * CELLS + column) as usize)
}

fn label_dot(scale: f64, (width, height): (i32, i32), x: i32, y: i32) -> Dot {
    let mut mix = Mix::NOTHING;
    let (middle_x, middle_y) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
    let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
    let corner = LABEL_CORNER * scale;
    let beyond_x = ((px - middle_x).abs() - middle_x + corner).max(0.0);
    let beyond_y = ((py - middle_y).abs() - middle_y + corner).max(0.0);
    let outside = beyond_x.hypot(beyond_y) - corner;
    mix.blend(BLACK, shadow(outside, SHADOW * scale));
    mix.blend(LABEL, inside(outside));

    let swatch_x = (LABEL_PADDING + SWATCH / 2.0) * scale;
    let from_swatch = (px - swatch_x).hypot(py - middle_y) - SWATCH / 2.0 * scale;
    mix.blend(WHITE, 0.5 * inside(from_swatch - scale));
    mix.blend_shown(inside(from_swatch));
    Dot::new(mix, MIDDLE)
}

const MIDDLE: usize = (CELLS * CELLS / 2) as usize;

pub(super) struct Magnifier {
    x: i32,
    y: i32,
    scale: f64,
    cell: i32,
    label: Area,
}

impl Magnifier {
    pub(super) fn at(x: i32, y: i32, look: &Look, monitor: Area) -> Self {
        let (scale, cell, (width, height)) = (look.scale, look.cell, look.label);
        let away = (f64::from(CELLS * cell) / 2.0 + (RING + GAP) * scale).round() as i32;
        let fits_below = y + away + height <= monitor.bottom;
        let top = if fits_below { y + away } else { y - away - height };
        let left = (x - width / 2).min(monitor.right - width).max(monitor.left);
        Self { x, y, scale, cell, label: Area { left, top, right: left + width, bottom: top + height } }
    }

    pub(super) fn is_at(&self, x: i32, y: i32) -> bool {
        (self.x, self.y) == (x, y)
    }

    pub(super) fn covers(&self) -> Area {
        let here = Area { left: self.x, top: self.y, right: self.x + 1, bottom: self.y + 1 };
        let shadow = SHADOW * self.scale;
        let radius = f64::from(CELLS * self.cell) / 2.0;
        here.grown(radius + RING * self.scale + shadow).around(self.label.grown(shadow))
    }

    pub(super) fn text(&self) -> Area {
        let indent = (LABEL_PADDING * 2.0 + SWATCH) * self.scale;
        Area { left: self.label.left + indent.round() as i32, ..self.label }
    }

    pub(super) fn draw(&self, look: &Look, still: &[u32], onto: &mut Picture) {
        let all = onto.bounds();
        let cells: [[u8; 3]; (CELLS * CELLS) as usize] = std::array::from_fn(|i| {
            let (column, row) = (i as i32 % CELLS - CELLS / 2, i as i32 / CELLS - CELLS / 2);
            pixel_at(still, all, self.x + column, self.y + row).unwrap_or(OFF_SCREEN)
        });
        look.lens_stencil.draw(self.x, self.y, &cells, onto);
        look.label_stencil.draw(self.label.left, self.label.top, &cells, onto);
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
    const SCREEN: Area = Area { left: 0, top: 0, right: SIDE, bottom: SIDE };
    const RED: u32 = 0xff_00_00;
    const GREEN: u32 = 0x00_ff_00;

    fn drawn(at: (i32, i32), still: &[u32]) -> Vec<u32> {
        let mut pixels = still.to_vec();
        let mut picture = Picture { width: SIDE, height: SIDE, pixels: &mut pixels };
        let look = Look::new(1.0);
        Magnifier::at(at.0, at.1, &look, SCREEN).draw(&look, still, &mut picture);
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
        let covers = Magnifier::at(200, 150, &Look::new(1.0), SCREEN).covers();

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
        let below = Magnifier::at(200, 150, &Look::new(1.0), SCREEN);
        let above = Magnifier::at(SIDE - 1, SIDE - 1, &Look::new(1.0), SCREEN);

        assert!(below.text().top > 150 && above.text().bottom < SIDE - 1);
        assert!(above.text().right <= SIDE);
    }
}
