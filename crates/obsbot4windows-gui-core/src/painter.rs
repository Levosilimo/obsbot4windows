use crate::model::RectF;
use crate::theme::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Right,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: i32,
}

impl TextStyle {
    pub fn new(size: f32, weight: i32) -> Self {
        Self { size, weight }
    }
}

pub trait Painter {
    fn fill_round(&mut self, rect: RectF, radius: f32, color: Color);
    fn stroke_round(&mut self, rect: RectF, radius: f32, color: Color, width: f32);
    fn circle(&mut self, center: (f32, f32), radius: f32, color: Color);
    fn ring(&mut self, center: (f32, f32), radius: f32, color: Color, width: f32);
    fn line(&mut self, from: (f32, f32), to: (f32, f32), color: Color, width: f32);
    fn text(&mut self, rect: RectF, value: &str, style: TextStyle, color: Color, align: TextAlign);
    fn measure_text(&mut self, value: &str, style: TextStyle) -> (f32, f32);
    fn preview_frame(&mut self, pixels: &[u8], size: (u32, u32), seq: u64, rect: RectF);
    fn thumbnail(&mut self, path: &str, rect: RectF) {
        let _ = (path, rect);
    }
    fn push_clip(&mut self, rect: RectF);
    fn pop_clip(&mut self);
}
