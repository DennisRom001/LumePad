//! Cuadrícula tenue del fondo.

use iced::{
    advanced::{
        layout, mouse,
        renderer::{self, Quad},
        widget::Tree,
        Layout, Renderer as _, Widget,
    },
    Color, Element, Length, Point, Rectangle, Renderer, Size, Theme,
};

const CELL: f32 = 132.0;
const START: f32 = 48.0;

pub struct Grid(pub Color);

impl<M> Widget<M, Theme, Renderer> for Grid {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let mut line = |x: f32, y: f32, width: f32, height: f32| {
            let corner = Point::new(bounds.x + x, bounds.y + y);
            let quad = Quad {
                bounds: Rectangle::new(corner, Size::new(width, height)),
                ..Quad::default()
            };
            renderer.fill_quad(quad, self.0);
        };
        let steps = |length: f32| {
            (0..)
                .map(|i| START + CELL * i as f32)
                .take_while(move |at| *at < length)
        };
        for x in steps(bounds.width) {
            line(x, 0.0, 1.0, bounds.height);
        }
        for y in steps(bounds.height) {
            line(0.0, y, bounds.width, 1.0);
        }
    }
}

impl<'a, M: 'a> From<Grid> for Element<'a, M> {
    fn from(grid: Grid) -> Self {
        Element::new(grid)
    }
}
