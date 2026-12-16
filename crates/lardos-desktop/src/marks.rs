//! Small, stateless native marks. Cache their geometry and keep each mark in one widget.
use iced::{
    advanced::{layout, mouse, renderer, widget::Tree, Layout, Renderer as _, Widget},
    Length, Rectangle, Size, Theme,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Logo,
    Folder,
    Settings,
}

pub struct Mark {
    size: f32,
    rectangles: Arc<[Rectangle]>,
}

fn segment_distance(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((x - ax - t * dx).powi(2) + (y - ay - t * dy).powi(2)).sqrt()
}

fn inside(kind: Kind, x: f32, y: f32) -> bool {
    match kind {
        Kind::Logo => {
            let diamond = (x - 16.0).abs() / 13.0 + (y - 10.0).abs() / 7.0 <= 1.0;
            let strokes = [
                (3.0, 16.0, 16.0, 23.0),
                (16.0, 23.0, 29.0, 16.0),
                (3.0, 22.0, 16.0, 29.0),
                (16.0, 29.0, 29.0, 22.0),
            ];
            diamond
                || strokes
                    .iter()
                    .any(|&(a, b, c, d)| segment_distance(x, y, a, b, c, d) <= 1.6)
        }
        Kind::Folder | Kind::Settings => {
            let (x, y) = (x * 0.75, y * 0.75);
            let folder = [
                (3.0, 6.0),
                (10.0, 6.0),
                (12.0, 8.0),
                (21.0, 8.0),
                (21.0, 20.0),
                (3.0, 20.0),
                (3.0, 6.0),
            ];
            let gear = [
                (10.0, 3.0),
                (14.0, 3.0),
                (14.8, 6.0),
                (16.8, 6.9),
                (19.5, 5.4),
                (21.5, 8.9),
                (19.5, 11.0),
                (19.5, 13.0),
                (21.5, 15.1),
                (19.5, 18.6),
                (16.8, 17.1),
                (14.8, 18.0),
                (14.0, 21.0),
                (10.0, 21.0),
                (9.2, 18.0),
                (7.2, 17.1),
                (4.5, 18.6),
                (2.5, 15.1),
                (4.5, 13.0),
                (4.5, 11.0),
                (2.5, 8.9),
                (4.5, 5.4),
                (7.2, 6.9),
                (9.2, 6.0),
                (10.0, 3.0),
            ];
            let outline = if kind == Kind::Settings {
                &gear[..]
            } else {
                &folder[..]
            };
            outline
                .windows(2)
                .any(|p| segment_distance(x, y, p[0].0, p[0].1, p[1].0, p[1].1) <= 0.9)
                || (kind == Kind::Settings
                    && (((x - 12.0).powi(2) + (y - 12.0).powi(2)).sqrt() - 4.0).abs() <= 0.9)
        }
    }
}

type Cache = Mutex<HashMap<(Kind, u32), Arc<[Rectangle]>>>;
static GEOMETRY: OnceLock<Cache> = OnceLock::new();

impl Mark {
    pub fn new(kind: Kind, size: f32) -> Self {
        let n = size.round().max(1.0) as u32;
        let cache = GEOMETRY.get_or_init(Default::default);
        let mut cache = cache.lock().expect("mark geometry cache poisoned");
        let rectangles = Arc::clone(cache.entry((kind, n)).or_insert_with(|| {
            const X: u32 = 128;
            let mut rectangles = Vec::new();
            for iy in 0..n {
                let y = (iy as f32 + 0.5) * 32.0 / n as f32;
                let mut ix = 0;
                while ix < X {
                    if !inside(kind, (ix as f32 + 0.5) * 32.0 / X as f32, y) {
                        ix += 1;
                        continue;
                    }
                    let begin = ix;
                    while ix < X && inside(kind, (ix as f32 + 0.5) * 32.0 / X as f32, y) {
                        ix += 1;
                    }
                    rectangles.push(Rectangle {
                        x: begin as f32 / X as f32,
                        y: iy as f32 / n as f32,
                        width: (ix - begin) as f32 / X as f32,
                        height: 1.0 / n as f32,
                    });
                }
            }
            rectangles.into()
        }));
        Self { size, rectangles }
    }
}

impl<M> Widget<M, Theme, iced::Renderer> for Mark {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }

    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, self.size, self.size)
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut iced::Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let bounds = layout.bounds();
        for rect in self.rectangles.iter() {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x + rect.x * bounds.width,
                        y: bounds.y + rect.y * bounds.height,
                        width: rect.width * bounds.width,
                        height: rect.height * bounds.height,
                    },
                    ..Default::default()
                },
                iced::Color::from_rgb8(220, 224, 227),
            );
        }
    }
}

impl<'a, M: 'a> From<Mark> for iced::Element<'a, M> {
    fn from(mark: Mark) -> Self {
        Self::new(mark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_marks_share_geometry() {
        let a = Mark::new(Kind::Logo, 28.0);
        let b = Mark::new(Kind::Logo, 28.0);
        let c = Mark::new(Kind::Folder, 28.0);
        assert!(Arc::ptr_eq(&a.rectangles, &b.rectangles));
        assert!(!Arc::ptr_eq(&a.rectangles, &c.rectangles));
        assert!(!a.rectangles.is_empty());
    }
}
