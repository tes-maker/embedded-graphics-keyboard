//! Key geometry.

use embedded_graphics::{
    geometry::{Point, Size},
    primitives::Rectangle,
};

use crate::layout::{Layout, Page};

/// Key geometry shared by every page of a layout.
///
/// All pages use the same grid, so switching page never changes the key size.
#[derive(Debug, Clone, Copy)]
pub(super) struct Grid {
    /// Top-left corner of the grid.
    pub(super) origin: Point,
    /// Width of the widest row (= width of the action rows).
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) key_size: Size,
    pub(super) spacing: u32,
    pub(super) rows: u32,
}

impl Grid {
    /// Fits the largest grid of same-sized keys for `layout` inside `area`, centered.
    ///
    /// The integer key size may leave a few pixels unused (fewer than one per
    /// column or row): they are split evenly on both sides.
    pub(super) fn new(layout: &Layout, area: Rectangle, spacing: u32) -> Self {
        let pages = layout.pages.iter();
        let rows = pages
            .clone()
            .map(|p| p.rows.len())
            .max()
            .unwrap_or(0)
            .max(1) as u32;
        let columns = pages
            .flat_map(|p| p.rows.split_last().map_or(&[][..], |(_, rows)| rows))
            .map(|row| row.len())
            .max()
            .unwrap_or(0)
            .max(1) as u32;

        let gaps_w = spacing.saturating_mul(columns - 1);
        let gaps_h = spacing.saturating_mul(rows - 1);
        let key_size = Size::new(
            area.size.width.saturating_sub(gaps_w) / columns,
            area.size.height.saturating_sub(gaps_h) / rows,
        );

        // Never larger than `area`, so these cannot overflow.
        let width = key_size.width * columns + gaps_w.min(area.size.width);
        let height = key_size.height * rows + gaps_h.min(area.size.height);
        let origin = area.top_left
            + Point::new(
                (area.size.width.saturating_sub(width) / 2) as i32,
                (area.size.height.saturating_sub(height) / 2) as i32,
            );

        Self {
            origin,
            width,
            height,
            key_size,
            spacing,
            rows,
        }
    }

    pub(super) fn bounds(&self) -> Rectangle {
        Rectangle::new(self.origin, Size::new(self.width, self.height))
    }

    /// Bounds of the key at `row`, `col` of `page`.
    ///
    /// Regular rows are centered; the action row (last row of the page) is always
    /// drawn on the bottom grid row and spans the full grid width.
    pub(super) fn key_rect(&self, page: &Page, row: usize, col: usize) -> Rectangle {
        let is_action_row = row + 1 == page.rows.len();
        let grid_row = if is_action_row {
            self.rows - 1
        } else {
            row as u32
        };
        let pitch = self.key_size.height.saturating_add(self.spacing);
        let y = self.origin.y + grid_row.saturating_mul(pitch) as i32;

        if is_action_row {
            // Edges come from cumulative weights so rounding never leaves a gap.
            let keys = page.rows[row];
            let total: u32 = keys.iter().map(|k| k.weight()).sum();
            let gaps = self.spacing.saturating_mul(keys.len() as u32 - 1);
            let available = self.width.saturating_sub(gaps);
            let edge = |c: usize| {
                let weight: u32 = keys[..c].iter().map(|k| k.weight()).sum();
                // u64: `available * weight` may not fit in u32; the result does.
                (u64::from(available) * u64::from(weight) / u64::from(total)) as u32
            };
            let (start, end) = (edge(col), edge(col + 1));
            let x = self.origin.x
                + start.saturating_add((col as u32).saturating_mul(self.spacing)) as i32;
            Rectangle::new(
                Point::new(x, y),
                Size::new(end - start, self.key_size.height),
            )
        } else {
            let step = self.key_size.width.saturating_add(self.spacing);
            let count = page.rows[row].len() as u32;
            let row_w = step.saturating_mul(count).saturating_sub(self.spacing);
            let offset = (self.width.saturating_sub(row_w) / 2)
                .saturating_add((col as u32).saturating_mul(step));
            Rectangle::new(Point::new(self.origin.x + offset as i32, y), self.key_size)
        }
    }
}
