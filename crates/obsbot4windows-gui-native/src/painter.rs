use obsbot4windows_gui_core::model::RectF;
use obsbot4windows_gui_core::painter::{Painter, TextAlign, TextStyle};
use obsbot4windows_gui_core::theme::Color;
use std::collections::HashMap;
use std::ffi::c_void;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_ROUNDED_RECT, ID2D1Bitmap,
    ID2D1HwndRenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::w;
use windows_numerics::Vector2;

pub struct Direct2DPainter {
    rt: ID2D1HwndRenderTarget,
    dwrite: IDWriteFactory,
    brushes: HashMap<u32, ID2D1SolidColorBrush>,
    bitmap: Option<ID2D1Bitmap>,
    bitmap_seq: u64,
    bitmap_size: Option<(u32, u32)>,
    bgra: Vec<u8>,
    thumbnails: HashMap<String, (ID2D1Bitmap, u32, u32)>,
}

impl Direct2DPainter {
    pub fn new(rt: ID2D1HwndRenderTarget, dwrite: IDWriteFactory) -> Self {
        Self {
            rt,
            dwrite,
            brushes: HashMap::new(),
            bitmap: None,
            bitmap_seq: 0,
            bitmap_size: None,
            bgra: Vec::new(),
            thumbnails: HashMap::new(),
        }
    }

    fn brush(&mut self, color: Color) -> Option<ID2D1SolidColorBrush> {
        if let Some(existing) = self.brushes.get(&color.0) {
            return Some(existing.clone());
        }
        let (r, g, b) = color.channels();
        let value = D2D1_COLOR_F {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        };
        let brush = unsafe { self.rt.CreateSolidColorBrush(&value, None) }.ok()?;
        self.brushes.insert(color.0, brush.clone());
        Some(brush)
    }

    fn text_format(&self, style: TextStyle, align: TextAlign) -> Option<IDWriteTextFormat> {
        let format = unsafe {
            self.dwrite
                .CreateTextFormat(
                    w!("Segoe UI Variable Text"),
                    None,
                    DWRITE_FONT_WEIGHT(style.weight),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    style.size,
                    w!("en-us"),
                )
                .or_else(|_| {
                    self.dwrite.CreateTextFormat(
                        w!("Segoe UI"),
                        None,
                        DWRITE_FONT_WEIGHT(style.weight),
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        style.size,
                        w!("en-us"),
                    )
                })
        };
        let format = format.ok()?;
        let alignment: DWRITE_TEXT_ALIGNMENT = match align {
            TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
        };
        unsafe {
            let _ = format.SetTextAlignment(alignment);
            let _ = format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            let _ = format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        }
        Some(format)
    }

    fn rounded(rect: RectF, radius: f32) -> D2D1_ROUNDED_RECT {
        D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: rect.x,
                top: rect.y,
                right: rect.x + rect.w,
                bottom: rect.y + rect.h,
            },
            radiusX: radius,
            radiusY: radius,
        }
    }
}

impl Painter for Direct2DPainter {
    fn fill_round(&mut self, rect: RectF, radius: f32, color: Color) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let rounded = Self::rounded(rect, radius);
        unsafe {
            self.rt.FillRoundedRectangle(&rounded, &brush);
        }
    }

    fn stroke_round(&mut self, rect: RectF, radius: f32, color: Color, width: f32) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let rounded = Self::rounded(rect, radius);
        unsafe {
            self.rt.DrawRoundedRectangle(&rounded, &brush, width, None);
        }
    }

    fn circle(&mut self, center: (f32, f32), radius: f32, color: Color) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let ellipse = D2D1_ELLIPSE {
            point: Vector2 {
                X: center.0,
                Y: center.1,
            },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.rt.FillEllipse(&ellipse, &brush);
        }
    }

    fn ring(&mut self, center: (f32, f32), radius: f32, color: Color, width: f32) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let ellipse = D2D1_ELLIPSE {
            point: Vector2 {
                X: center.0,
                Y: center.1,
            },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.rt.DrawEllipse(&ellipse, &brush, width, None);
        }
    }

    fn line(&mut self, from: (f32, f32), to: (f32, f32), color: Color, width: f32) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        unsafe {
            self.rt.DrawLine(
                Vector2 {
                    X: from.0,
                    Y: from.1,
                },
                Vector2 { X: to.0, Y: to.1 },
                &brush,
                width,
                None,
            );
        }
    }

    fn text(&mut self, rect: RectF, value: &str, style: TextStyle, color: Color, align: TextAlign) {
        let (Some(format), Some(brush)) = (self.text_format(style, align), self.brush(color))
        else {
            return;
        };
        let utf16: Vec<u16> = value.encode_utf16().collect();
        let destination = D2D_RECT_F {
            left: rect.x,
            top: rect.y,
            right: rect.x + rect.w,
            bottom: rect.y + rect.h,
        };
        unsafe {
            self.rt.DrawText(
                &utf16,
                &format,
                &destination,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    fn measure_text(&mut self, value: &str, style: TextStyle) -> (f32, f32) {
        let Some(format) = self.text_format(style, TextAlign::Left) else {
            return (
                value.chars().count() as f32 * style.size * 0.55,
                style.size * 1.4,
            );
        };
        let utf16: Vec<u16> = value.encode_utf16().collect();
        let layout = unsafe {
            self.dwrite
                .CreateTextLayout(&utf16, &format, 1000.0, 1000.0)
        };
        if let Ok(layout) = layout {
            let mut metrics = DWRITE_TEXT_METRICS::default();
            let result = unsafe { layout.GetMetrics(&mut metrics) };
            if result.is_ok() {
                return (metrics.width, metrics.height);
            }
        }
        (
            value.chars().count() as f32 * style.size * 0.55,
            style.size * 1.4,
        )
    }

    fn push_clip(&mut self, rect: RectF) {
        let clip = D2D_RECT_F {
            left: rect.x,
            top: rect.y,
            right: rect.x + rect.w,
            bottom: rect.y + rect.h,
        };
        unsafe {
            self.rt
                .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
        }
    }

    fn pop_clip(&mut self) {
        unsafe {
            self.rt.PopAxisAlignedClip();
        }
    }

    fn preview_frame(&mut self, pixels: &[u8], size: (u32, u32), seq: u64, rect: RectF) {
        let (pw, ph) = size;
        if pw == 0 || ph == 0 || pixels.len() < (pw * ph * 4) as usize {
            return;
        }
        let properties = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        if self.bitmap.is_none() || self.bitmap_size != Some((pw, ph)) {
            let bitmap: Result<ID2D1Bitmap, _> = unsafe {
                self.rt.CreateBitmap(
                    D2D_SIZE_U {
                        width: pw,
                        height: ph,
                    },
                    None,
                    pw * 4,
                    &properties,
                )
            };
            if let Ok(bitmap) = bitmap {
                self.bitmap = Some(bitmap);
                self.bitmap_size = Some((pw, ph));
                self.bitmap_seq = 0;
            }
        }
        if self.bitmap_seq != seq {
            self.bgra.clear();
            self.bgra.reserve(pixels.len());
            for chunk in pixels.as_chunks::<4>().0 {
                self.bgra
                    .extend_from_slice(&[chunk[2], chunk[1], chunk[0], chunk[3]]);
            }
            if let Some(bitmap) = &self.bitmap {
                let _ = unsafe {
                    bitmap.CopyFromMemory(None, self.bgra.as_ptr() as *const c_void, pw * 4)
                };
                self.bitmap_seq = seq;
            }
        }
        if let Some(bitmap) = &self.bitmap {
            let destination = D2D_RECT_F {
                left: rect.x,
                top: rect.y,
                right: rect.x + rect.w,
                bottom: rect.y + rect.h,
            };
            unsafe {
                self.rt.DrawBitmap(
                    bitmap,
                    Some(&destination),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        }
    }

    fn thumbnail(&mut self, path: &str, rect: RectF) {
        if !self.thumbnails.contains_key(path) {
            let loaded = load_png(path).and_then(|(width, height, bgra)| {
                let properties = D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_IGNORE,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                };
                let bitmap: ID2D1Bitmap = unsafe {
                    self.rt
                        .CreateBitmap(D2D_SIZE_U { width, height }, None, width * 4, &properties)
                }
                .ok()?;
                unsafe {
                    bitmap
                        .CopyFromMemory(None, bgra.as_ptr() as *const c_void, width * 4)
                        .ok()?;
                }
                Some((bitmap, width, height))
            });
            if let Some((bitmap, width, height)) = loaded {
                self.thumbnails
                    .insert(path.to_string(), (bitmap, width, height));
            }
        }
        if let Some((bitmap, _, _)) = self.thumbnails.get(path) {
            let destination = D2D_RECT_F {
                left: rect.x,
                top: rect.y,
                right: rect.x + rect.w,
                bottom: rect.y + rect.h,
            };
            unsafe {
                self.rt.DrawBitmap(
                    bitmap,
                    Some(&destination),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        }
    }
}

fn load_png(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    let file = std::fs::File::open(path).ok()?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let pixels = &buffer[..info.buffer_size()];
    let mut bgra = Vec::with_capacity(pixels.len());
    for chunk in pixels.as_chunks::<4>().0 {
        bgra.extend_from_slice(&[chunk[2], chunk[1], chunk[0], chunk[3]]);
    }
    Some((info.width, info.height, bgra))
}
