//! Desplaza una lista lo justo para que se vea uno de sus elementos.

use iced::{
    advanced::widget::{
        operate,
        operation::{Outcome, Scrollable},
        Id, Operation,
    },
    widget::scrollable::AbsoluteOffset,
    Rectangle, Task, Vector,
};

struct Measure {
    list: Id,
    item: Id,
    /// Lo visible, el contenido y cuánto está desplazado.
    seen: Option<(Rectangle, Rectangle, Vector)>,
    target: Option<Rectangle>,
}

pub fn reveal<T: Send + 'static>(list: Id, item: Id) -> Task<T> {
    operate(Measure {
        list,
        item,
        seen: None,
        target: None,
    })
}

impl<T: Send + 'static> Operation<T> for Measure {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.item) {
            self.target = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        _: &mut dyn Scrollable,
    ) {
        if id == Some(&self.list) {
            self.seen = Some((bounds, content, translation));
        }
    }

    fn finish(&self) -> Outcome<T> {
        let (Some((view, content, moved)), Some(item)) = (self.seen, self.target) else {
            return Outcome::None;
        };
        let x = missing(item.x - content.x, item.width, moved.x, view.width);
        let y = missing(item.y - content.y, item.height, moved.y, view.height);
        if (x, y) == (0.0, 0.0) {
            return Outcome::None;
        }
        Outcome::Chain(Box::new(
            iced::advanced::widget::operation::scrollable::scroll_by(
                self.list.clone(),
                AbsoluteOffset { x, y },
            ),
        ))
    }
}

/// Cuánto falta para que `start..start + size` quede dentro de lo visible.
fn missing(start: f32, size: f32, scrolled: f32, view: f32) -> f32 {
    if start < scrolled {
        start - scrolled
    } else {
        (start + size - scrolled - view).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::missing;

    #[test]
    fn moves_only_what_is_needed() {
        assert_eq!(missing(10.0, 20.0, 0.0, 100.0), 0.0);
        assert_eq!(missing(90.0, 20.0, 0.0, 100.0), 10.0);
        assert_eq!(missing(10.0, 20.0, 50.0, 100.0), -40.0);
    }
}
