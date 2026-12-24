//! Maquetado de lo visible. Nada de aquí recorre el documento completo.
//!
//! La unidad es el bloque: una línea, o un trozo de una línea larguísima.
//! La posición de desplazamiento es «bloque + píxeles», no una altura total: así no hay
//! que conocer la altura de lo que no se ve ni se pierde precisión en archivos enormes.

use super::{
    buffer::line_len,
    highlight::{self, is_deceptive, Kind},
    theme::Palette,
};
use crate::{
    core::lang::{self, Lang},
    platform,
    ui::fonts,
};
use iced::advanced::graphics::text::{
    cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping, Weight, Wrap},
    font_system, to_attributes, to_color,
};
use iced::{Color, Font, Point, Rectangle, Size};
use ropey::Rope;
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    sync::Arc,
};

/// Una línea más larga se parte en trozos de este tamaño (y siempre se ajusta al ancho).
pub const PIECE: usize = 2048;
const LINE_HEIGHT: f32 = 1.65;
const PAD_TOP: f32 = 18.0;
const PAD_BOTTOM: f32 = 40.0;
const PAD_LEFT: f32 = 10.0;
const PAD_RIGHT: f32 = 22.0;
const CACHE: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord)]
pub struct Block {
    pub line: usize,
    pub piece: usize,
}

struct Shaped {
    buffer: Arc<Buffer>,
    used: u64,
}

pub struct View {
    pub size: Size,
    pub font_size: f32,
    /// Píxeles físicos por píxel lógico.
    pub scale: f32,
    pub wrap: bool,
    pub numbers: bool,
    pub palette: Palette,
    pub lang: &'static Lang,
    top: Block,
    /// Píxeles del primer bloque que quedan por encima del borde.
    offset: f32,
    scroll_x: f32,
    content_width: f32,
    cache: HashMap<u64, Shaped>,
    frame: u64,
}

/// Un bloque visible y dónde va, relativo a la esquina del editor.
pub struct Visible {
    pub block: Block,
    pub y: f32,
    pub height: f32,
    pub chars: Range<usize>,
    pub text: Arc<Buffer>,
}

impl View {
    pub fn new(lang: &'static Lang, palette: Palette) -> Self {
        fonts::load();
        Self {
            size: Size::new(800.0, 600.0),
            font_size: 14.0,
            scale: 1.0,
            wrap: lang.family == lang::Family::Text,
            numbers: true,
            palette,
            lang,
            top: Block::default(),
            offset: -PAD_TOP,
            scroll_x: 0.0,
            content_width: 0.0,
            cache: HashMap::new(),
            frame: 0,
        }
    }

    /// Suelta el texto maquetado de una pestaña que ya no se ve.
    pub fn rest(&mut self) {
        self.cache = HashMap::new();
    }

    /// Siempre un número entero de píxeles físicos: todas las filas miden lo mismo.
    pub fn line_height(&self) -> f32 {
        (self.font_size * LINE_HEIGHT * self.scale).round() / self.scale
    }

    /// Distancia del borde superior de una fila a su línea base.
    ///
    /// Es la de la fuente principal: un emoji u otra fuente de reserva mueven la suya,
    /// y sin esto esa línea quedaría más alta o más baja que las demás.
    pub fn baseline(&mut self) -> f32 {
        let font = self.font();
        first_baseline(&self.label("x", self.font_size, font))
    }

    pub fn font(&self) -> Font {
        match self.lang.family {
            lang::Family::Text => fonts::UI,
            _ => fonts::MONO,
        }
    }

    pub fn gutter(&self, rope: &Rope) -> f32 {
        if !self.numbers {
            return PAD_LEFT;
        }
        let digits = rope.len_lines().ilog10() as f32 + 1.0;
        (digits * self.font_size * 0.88 * 0.6 + 26.0)
            .max(44.0)
            .round()
    }

    /// Borde izquierdo del texto, con el desplazamiento horizontal aplicado.
    pub fn text_x(&self, rope: &Rope) -> f32 {
        self.gutter(rope) + PAD_LEFT - self.scroll_x
    }

    fn text_width(&self, rope: &Rope) -> f32 {
        (self.size.width - self.gutter(rope) - PAD_LEFT - PAD_RIGHT).max(self.font_size * 4.0)
    }

    fn pieces(rope: &Rope, line: usize) -> usize {
        line_len(rope, line).div_ceil(PIECE).max(1)
    }

    fn chars(rope: &Rope, b: Block) -> Range<usize> {
        let start = rope.line_to_char(b.line);
        let end = start + line_len(rope, b.line);
        (start + b.piece * PIECE).min(end)..(start + (b.piece + 1) * PIECE).min(end)
    }

    pub fn block_at(rope: &Rope, at: usize) -> Block {
        let line = rope.char_to_line(at);
        let piece = (at - rope.line_to_char(line)) / PIECE;
        Block {
            line,
            piece: piece.min(Self::pieces(rope, line) - 1),
        }
    }

    fn next(rope: &Rope, b: Block) -> Option<Block> {
        if b.piece + 1 < Self::pieces(rope, b.line) {
            return Some(Block {
                piece: b.piece + 1,
                ..b
            });
        }
        (b.line + 1 < rope.len_lines()).then_some(Block {
            line: b.line + 1,
            piece: 0,
        })
    }

    fn prev(rope: &Rope, b: Block) -> Option<Block> {
        if b.piece > 0 {
            return Some(Block {
                piece: b.piece - 1,
                ..b
            });
        }
        let line = b.line.checked_sub(1)?;
        Some(Block {
            line,
            piece: Self::pieces(rope, line) - 1,
        })
    }

    fn wraps(&self, rope: &Rope, line: usize) -> bool {
        self.wrap || line_len(rope, line) > PIECE
    }

    fn color(&self, kind: Kind) -> Color {
        let p = &self.palette;
        match kind {
            Kind::Keyword => p.keyword,
            Kind::Control => p.control,
            Kind::String => p.string,
            Kind::Number => p.number,
            Kind::Function => p.function,
            Kind::Property => p.property,
            Kind::Comment => p.comment,
            Kind::Heading | Kind::Strong => p.text,
            Kind::Danger => p.danger,
        }
    }

    /// Texto maquetado. La clave es el contenido: editar otra línea no invalida nada.
    pub fn shape(&mut self, rope: &Rope, b: Block) -> Arc<Buffer> {
        let text = rope.slice(Self::chars(rope, b)).to_string();
        let width = self.wraps(rope, b.line).then(|| self.text_width(rope));
        let mut hasher = DefaultHasher::new();
        (&text, width.map(f32::to_bits), self.font_size.to_bits()).hash(&mut hasher);
        self.scale.to_bits().hash(&mut hasher);
        (self.lang.id, self.palette.dark).hash(&mut hasher);
        let key = hasher.finish();
        if let Some(hit) = self.cache.get_mut(&key) {
            hit.used = self.frame;
            return hit.buffer.clone();
        }

        let spans = highlight::spans(self.lang, &text);
        // Los caracteres invisibles se sustituyen por otros del mismo tamaño en bytes.
        let shown: String = match text.contains(is_deceptive) {
            false => text,
            true => text
                .chars()
                .map(|c| match (is_deceptive(c), c.len_utf8()) {
                    (false, _) => c,
                    (_, 1) => '?',
                    (_, 2) => '¿',
                    _ => '\u{fffd}',
                })
                .collect(),
        };
        let base = to_attributes(self.font());
        let mut parts = Vec::with_capacity(spans.len() * 2 + 1);
        let mut at = 0;
        for (range, kind) in spans {
            parts.push((&shown[at..range.start], base.clone()));
            let mut attrs = base.clone().color(to_color(self.color(kind)));
            if matches!(kind, Kind::Heading | Kind::Strong) {
                attrs = attrs.weight(Weight::SEMIBOLD);
            }
            at = range.end;
            parts.push((&shown[range], attrs));
        }
        parts.push((&shown[at..], base.clone()));

        let metrics = Metrics::new(self.font_size, self.line_height());
        let wrap = match width {
            Some(_) => Wrap::WordOrGlyph,
            None => Wrap::None,
        };
        let buffer = shape(metrics, wrap, width, parts, &base);
        self.cache.insert(
            key,
            Shaped {
                buffer: buffer.clone(),
                used: self.frame,
            },
        );
        buffer
    }

    /// Número de línea del margen.
    pub fn number(&mut self, line: usize, active: bool) -> Arc<Buffer> {
        let font = match active {
            true => fonts::MONO_SEMIBOLD,
            false => fonts::MONO,
        };
        self.label(&(line + 1).to_string(), self.font_size * 0.88, font)
    }

    fn label(&mut self, text: &str, size: f32, font: Font) -> Arc<Buffer> {
        let metrics = Metrics::new(size, self.line_height());
        let mut hasher = DefaultHasher::new();
        ("etiqueta", text, font).hash(&mut hasher);
        (size.to_bits(), metrics.line_height.to_bits()).hash(&mut hasher);
        let frame = self.frame;
        let entry = self.cache.entry(hasher.finish()).or_insert_with(|| {
            let base = to_attributes(font);
            Shaped {
                buffer: shape(metrics, Wrap::None, None, vec![(text, base.clone())], &base),
                used: frame,
            }
        });
        entry.used = frame;
        entry.buffer.clone()
    }

    fn height(&mut self, rope: &Rope, b: Block) -> f32 {
        let rows = match self.wraps(rope, b.line) {
            true => rows(&self.shape(rope, b)),
            false => 1,
        };
        rows as f32 * self.line_height()
    }

    /// Lo que hay que dibujar. Corrige antes la posición si el documento encogió.
    pub fn visible(&mut self, rope: &Rope) -> Vec<Visible> {
        self.frame += 1;
        if self.cache.len() > CACHE {
            let frame = self.frame;
            self.cache.retain(|_, s| s.used + 2 >= frame);
        }
        self.scroll(rope, 0.0, 0.0);
        let mut out = Vec::new();
        let mut y = -self.offset;
        let mut next = Some(self.top);
        let mut width = 0.0f32;
        while let Some(block) = next.filter(|_| y < self.size.height) {
            let text = self.shape(rope, block);
            width = text.layout_runs().fold(width, |w, r| w.max(r.line_w));
            let height = rows(&text) as f32 * self.line_height();
            out.push(Visible {
                block,
                y,
                height,
                chars: Self::chars(rope, block),
                text,
            });
            y += height;
            next = Self::next(rope, block);
        }
        self.content_width = width;
        out
    }

    pub fn scroll(&mut self, rope: &Rope, dx: f32, dy: f32) {
        let max_x = match self.wrap {
            true => 0.0,
            false => (self.content_width - self.text_width(rope)).max(0.0),
        };
        if dx != 0.0 || self.wrap {
            self.scroll_x = (self.scroll_x + dx).clamp(0.0, max_x.max(0.0));
        }
        let last = Self::block_at(rope, rope.len_chars());
        if self.top > last || self.top.piece >= Self::pieces(rope, self.top.line) {
            self.top = last.min(Self::block_at(
                rope,
                rope.line_to_char(self.top.line.min(last.line)),
            ));
            self.offset = 0.0;
        }
        self.offset += dy;
        while self.offset < 0.0 {
            match Self::prev(rope, self.top) {
                Some(prev) => {
                    self.top = prev;
                    self.offset += self.height(rope, prev);
                }
                None => {
                    self.offset = self.offset.max(-PAD_TOP);
                    break;
                }
            }
        }
        while self.offset > 0.0 {
            let height = self.height(rope, self.top);
            if self.offset < height {
                break;
            }
            match Self::next(rope, self.top) {
                Some(next) => {
                    self.top = next;
                    self.offset -= height;
                }
                None => break,
            }
        }
        self.stop_at_end(rope);
    }

    /// Si se ve el final, la última línea queda en el borde inferior.
    fn stop_at_end(&mut self, rope: &Rope) {
        let mut below = -self.offset;
        let mut block = Some(self.top);
        while let Some(b) = block {
            below += self.height(rope, b);
            if below > self.size.height {
                return;
            }
            block = Self::next(rope, b);
        }
        let mut missing = self.size.height - PAD_BOTTOM - below;
        while missing > 0.0 {
            if self.offset >= missing {
                self.offset -= missing;
                return;
            }
            match Self::prev(rope, self.top) {
                Some(prev) => {
                    missing -= self.offset;
                    self.top = prev;
                    self.offset = self.height(rope, prev);
                }
                None => {
                    self.offset = (self.offset - missing).max(-PAD_TOP);
                    return;
                }
            }
        }
    }

    /// Salta a una fracción del documento (barra de desplazamiento).
    pub fn scroll_to(&mut self, rope: &Rope, fraction: f64) {
        let fraction = fraction.clamp(0.0, 1.0);
        if fraction == 0.0 {
            self.top = Block::default();
            self.offset = -PAD_TOP;
            return;
        }
        // Por caracteres y no por líneas: un archivo puede ser una sola línea gigante.
        let at = (fraction * rope.len_chars() as f64) as usize;
        self.top = Self::block_at(rope, at);
        self.offset = 0.0;
        self.scroll(rope, 0.0, 0.0);
    }

    /// Inicio y tamaño del indicador de desplazamiento, entre 0 y 1.
    pub fn scrollbar(&self, rope: &Rope, visible: &[Visible]) -> Option<(f32, f32)> {
        let (first, last) = (visible.first()?, visible.last()?);
        let total = (rope.len_chars() + 1) as f64;
        let at_end = last.chars.end >= rope.len_chars() && last.y + last.height <= self.size.height;
        if first.block == Block::default() && self.offset <= 0.0 && at_end {
            return None;
        }
        let part = (self.offset.max(0.0) / first.height) as f64;
        let start = (first.chars.start as f64 + part * first.chars.len() as f64) / total;
        let hidden = ((last.y + last.height - self.size.height) / last.height).clamp(0.0, 1.0);
        let end = (last.chars.end as f64 + 1.0 - hidden as f64 * last.chars.len() as f64) / total;
        let length = (end - start).clamp(0.0, 1.0) as f32;
        let min = (28.0 / self.size.height).min(1.0);
        let size = length.max(min);
        let travel = if length < 1.0 {
            start as f32 / (1.0 - length)
        } else {
            0.0
        };
        Some((travel.clamp(0.0, 1.0) * (1.0 - size), size))
    }

    /// Posición del cursor dentro de su bloque.
    fn place(&mut self, rope: &Rope, at: usize) -> (Block, usize, f32) {
        let block = Self::block_at(rope, at);
        let text = self.shape(rope, block);
        let start = Self::chars(rope, block).start;
        let byte = rope.char_to_byte(at) - rope.char_to_byte(start);
        let (row, x) = place_in(&text, byte);
        (block, row, x)
    }

    /// Carácter más cercano a un punto relativo a la esquina del editor.
    pub fn hit(&mut self, rope: &Rope, point: Point) -> usize {
        let mut y = -self.offset;
        let mut block = self.top;
        if point.y >= y {
            loop {
                let height = self.height(rope, block);
                match Self::next(rope, block) {
                    Some(next) if point.y >= y + height => {
                        y += height;
                        block = next;
                    }
                    _ => break,
                }
            }
        }
        let row = ((point.y - y) / self.line_height()).max(0.0) as usize;
        let x = point.x - self.text_x(rope);
        self.hit_row(rope, block, row, x)
    }

    fn hit_row(&mut self, rope: &Rope, block: Block, row: usize, x: f32) -> usize {
        let text = self.shape(rope, block);
        let start = rope.char_to_byte(Self::chars(rope, block).start);
        rope.byte_to_char(start + hit_in(&text, row, x))
    }

    /// Sube o baja `rows` filas visuales manteniendo la columna en píxeles.
    pub fn vertical(
        &mut self,
        rope: &Rope,
        at: usize,
        mut rows_left: isize,
        goal: Option<f32>,
    ) -> (usize, f32) {
        let (mut block, row, x) = self.place(rope, at);
        let x = goal.unwrap_or(x);
        let mut row = row as isize;
        loop {
            let count = (self.height(rope, block) / self.line_height()).round() as isize;
            let target = row + rows_left;
            if (0..count).contains(&target) {
                return (self.hit_row(rope, block, target as usize, x), x);
            }
            if target < 0 {
                match Self::prev(rope, block) {
                    Some(prev) => {
                        rows_left = target + 1;
                        block = prev;
                        row = (self.height(rope, block) / self.line_height()).round() as isize - 1;
                    }
                    None => return (0, x),
                }
            } else {
                match Self::next(rope, block) {
                    Some(next) => {
                        rows_left = target - count;
                        block = next;
                        row = 0;
                    }
                    None => return (rope.len_chars(), x),
                }
            }
        }
    }

    pub fn page_rows(&self) -> isize {
        ((self.size.height / self.line_height()) as isize - 2).max(1)
    }

    /// Inicio o fin de la fila visual del cursor.
    pub fn row_edge(&mut self, rope: &Rope, at: usize, end: bool) -> usize {
        let (block, row, _) = self.place(rope, at);
        if !end {
            let start = self.hit_row(rope, block, row, 0.0);
            // Inicio alterna entre la sangría y el borde.
            let line = rope.line_to_char(block.line);
            if start != line {
                return start;
            }
            let indent = rope
                .slice(line..line + line_len(rope, block.line))
                .chars()
                .take_while(|c| matches!(c, ' ' | '\t'))
                .count();
            return if at == line + indent {
                line
            } else {
                line + indent
            };
        }
        let text = self.shape(rope, block);
        let last_row = row + 1 == rows(&text);
        let edge = self.hit_row(rope, block, row, 1e5);
        let chars = Self::chars(rope, block);
        if last_row && chars.end == rope.line_to_char(block.line) + line_len(rope, block.line) {
            return chars.end;
        }
        // El límite entre dos filas pertenece a la siguiente.
        match self.place(rope, edge) {
            (b, r, _) if (b, r) == (block, row) => edge,
            _ => edge.saturating_sub(1),
        }
    }

    /// Desplaza lo justo para que se vea el cursor.
    pub fn reveal(&mut self, rope: &Rope, at: usize) {
        let (block, row, x) = self.place(rope, at);
        let lh = self.line_height();
        let within = row as f32 * lh;
        let margin = (lh * 1.5).min(self.size.height / 4.0);

        // ¿Está en pantalla? Se busca solo en lo visible.
        let mut y = -self.offset;
        let mut b = Some(self.top).filter(|t| *t <= block);
        while let Some(current) = b.filter(|_| y < self.size.height) {
            if current == block {
                break;
            }
            y += self.height(rope, current);
            b = Self::next(rope, current);
        }
        let on_screen = b == Some(block) && y < self.size.height;
        if on_screen {
            let top = y + within;
            if top < margin {
                self.scroll(rope, 0.0, top - margin);
            } else if top + lh + margin > self.size.height {
                self.scroll(rope, 0.0, top + lh + margin - self.size.height);
            }
        } else {
            let above = block < self.top;
            let near = block.line.abs_diff(self.top.line) <= 2;
            self.top = block;
            self.offset = 0.0;
            let place = match (near, above) {
                (true, true) => margin,
                (true, false) => self.size.height - lh - margin,
                // Un salto lejano deja el cursor a media altura.
                _ => self.size.height * 0.4,
            };
            self.scroll(rope, 0.0, within - place);
        }

        if !self.wrap {
            let width = self.text_width(rope);
            let pad = self.font_size * 2.0;
            if x < self.scroll_x + pad {
                self.scroll_x = (x - pad).max(0.0);
            } else if x > self.scroll_x + width - pad {
                self.scroll_x = x - width + pad;
            }
        }
    }

    /// Rectángulo del cursor si está a la vista.
    pub fn caret(&mut self, rope: &Rope, visible: &[Visible], at: usize) -> Option<Rectangle> {
        let (block, row, x) = self.place(rope, at);
        let y = visible.iter().find(|v| v.block == block)?.y;
        let lh = self.line_height();
        let height = (self.font_size * 1.3).round();
        Some(Rectangle::new(
            Point::new(
                self.text_x(rope) + x,
                y + row as f32 * lh + ((lh - height) / 2.0).round(),
            ),
            Size::new(2.0, height),
        ))
    }

    /// Rectángulos que cubren un rango dentro de un bloque visible.
    pub fn cover(&self, rope: &Rope, v: &Visible, range: &Range<usize>) -> Vec<Rectangle> {
        let line_break = v.chars.end < range.end && v.chars.end >= range.start;
        if range.end <= v.chars.start && !line_break || range.start > v.chars.end {
            return Vec::new();
        }
        let base = rope.char_to_byte(v.chars.start);
        let clamp = |c: usize| rope.char_to_byte(c.clamp(v.chars.start, v.chars.end)) - base;
        let (from, to) = (clamp(range.start), clamp(range.end));
        let left = self.text_x(rope);
        let lh = self.line_height();
        let last = rows(&v.text) - 1;
        let mut out = Vec::new();
        for (i, run) in v.text.layout_runs().enumerate() {
            // En texto bidireccional un rango puede ocupar varios tramos.
            let mut span: Option<(f32, f32)> = None;
            for g in run.glyphs.iter().filter(|g| g.start < to && g.end > from) {
                let cluster = (g.end - g.start) as f32;
                let a = from.saturating_sub(g.start) as f32 / cluster;
                let b = (to.min(g.end) - g.start) as f32 / cluster;
                let (a, b) = match g.level.is_rtl() {
                    true => (g.x + g.w * (1.0 - b), g.x + g.w * (1.0 - a)),
                    false => (g.x + g.w * a, g.x + g.w * b),
                };
                match &mut span {
                    Some((_, end)) if (a - *end).abs() < 0.5 => *end = b,
                    Some((start, _)) if (b - *start).abs() < 0.5 => *start = a,
                    _ => {
                        out.extend(span.map(|s| (i, s)));
                        span = Some((a, b));
                    }
                }
            }
            if i == last && line_break {
                let space = self.font_size * 0.4;
                match &mut span {
                    Some((_, end)) => *end += space,
                    None => span = Some((run.line_w, run.line_w + space)),
                }
            }
            out.extend(span.map(|s| (i, s)));
        }
        out.into_iter()
            .map(|(row, (a, b))| {
                Rectangle::new(
                    Point::new(left + a, v.y + row as f32 * lh),
                    Size::new(b - a, lh),
                )
            })
            .collect()
    }
}

fn shape(
    metrics: Metrics,
    wrap: Wrap,
    width: Option<f32>,
    parts: Vec<(&str, Attrs)>,
    base: &Attrs,
) -> Arc<Buffer> {
    let mut fonts = font_system().write().expect("fuentes");
    let fonts = fonts.raw();
    let mut buffer = Buffer::new_empty(metrics);
    buffer.set_wrap(fonts, wrap);
    buffer.set_tab_width(fonts, super::buffer::TAB as u16);
    buffer.set_size(fonts, width, None);
    let emoji = parts.iter().any(|(text, _)| text.contains(VS16));
    match emoji {
        false => buffer.set_rich_text(fonts, parts, base, Shaping::Advanced, None),
        true => {
            let parts = parts
                .iter()
                .flat_map(|(text, attrs)| split_emoji(text, attrs));
            buffer.set_rich_text(fonts, parts, base, Shaping::Advanced, None);
        }
    }
    buffer.shape_until_scroll(fonts, false);
    Arc::new(buffer)
}

/// Pide la versión en color del carácter anterior: «❤» y «❤️» solo difieren en esto.
const VS16: char = '\u{fe0f}';

/// Inter trae su propio corazón y su ⚠, en un solo color. Si el texto pide el emoji,
/// ese carácter va con la fuente de emojis del sistema.
fn split_emoji<'a>(text: &'a str, attrs: &Attrs<'a>) -> Vec<(&'a str, Attrs<'a>)> {
    use unicode_segmentation::UnicodeSegmentation;
    let mut out = Vec::new();
    let mut at = 0;
    for (i, cluster) in text
        .grapheme_indices(true)
        .filter(|(_, c)| c.contains(VS16))
    {
        out.push((&text[at..i], attrs.clone()));
        let color = attrs.clone().family(Family::Name(platform::EMOJI_FONT));
        out.push((cluster, color));
        at = i + cluster.len();
    }
    out.push((&text[at..], attrs.clone()));
    out
}

/// Línea base de la primera fila.
pub fn first_baseline(text: &Buffer) -> f32 {
    text.layout_runs().next().map_or(0.0, |r| r.line_y)
}

fn rows(text: &Buffer) -> usize {
    text.layout_runs().count().max(1)
}

/// Fila y x de un byte del texto.
fn place_in(text: &Buffer, byte: usize) -> (usize, f32) {
    let mut end = (0, 0.0);
    for (row, run) in text.layout_runs().enumerate() {
        for g in run.glyphs {
            if (g.start..g.end).contains(&byte) {
                let part = (byte - g.start) as f32 / (g.end - g.start) as f32;
                let part = if g.level.is_rtl() { 1.0 - part } else { part };
                return (row, g.x + g.w * part);
            }
        }
        end = match run.glyphs.iter().max_by_key(|g| g.end) {
            Some(g) if g.level.is_rtl() => (row, g.x),
            Some(g) => (row, g.x + g.w),
            None => (row, 0.0),
        };
    }
    end
}

/// Byte más cercano a una x de una fila, siempre en el borde de un carácter visible.
fn hit_in(text: &Buffer, row: usize, x: f32) -> usize {
    use unicode_segmentation::UnicodeSegmentation;
    let Some(run) = text.layout_runs().nth(row.min(rows(text) - 1)) else {
        return 0;
    };
    let mut best = (f32::MAX, 0);
    let mut consider = |edge: f32, byte: usize| {
        let d = (edge - x).abs();
        if d < best.0 {
            best = (d, byte);
        }
    };
    for g in run.glyphs {
        // Una ligadura abarca varios caracteres.
        let cluster = &run.text[g.start..g.end];
        let edges = cluster.grapheme_indices(true).map(|(i, _)| i);
        for i in edges.chain([cluster.len()]) {
            let part = i as f32 / cluster.len() as f32;
            let part = if g.level.is_rtl() { 1.0 - part } else { part };
            consider(g.x + g.w * part, g.start + i);
        }
    }
    best.1
}
