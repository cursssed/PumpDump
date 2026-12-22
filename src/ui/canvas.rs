use super::{theme::*, PARGB32};
use std::ptr::null_mut;

use windows_sys::core::w;
use windows_sys::Win32::Graphics::GdiPlus::*;

pub(super) struct View {
    pub(super) graphics: *mut GpGraphics,
    family: *mut GpFontFamily,
    format: *mut GpStringFormat,
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteStringFormat(self.format);
            GdipDeleteFontFamily(self.family);
            GdipDeleteGraphics(self.graphics);
        }
    }
}

fn rounded_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> *mut GpPath {
    let mut path = null_mut();
    let diameter = 2. * radius;
    unsafe {
        GdipCreatePath(FillModeAlternate, &mut path);
        for (x, y, angle) in [
            (x, y, 180.),
            (x + w - diameter, y, 270.),
            (x + w - diameter, y + h - diameter, 0.),
            (x, y + h - diameter, 90.),
        ] {
            GdipAddPathArc(path, x, y, diameter, diameter, angle, 90.);
        }
        GdipClosePathFigure(path);
    }
    path
}

impl View {
    pub(super) fn new(bitmap: *mut GpBitmap) -> Self {
        let mut view = Self {
            graphics: null_mut(),
            family: null_mut(),
            format: null_mut(),
        };
        unsafe {
            GdipGetImageGraphicsContext(bitmap.cast(), &mut view.graphics);
            GdipCreateFontFamilyFromName(w!("Segoe UI"), null_mut(), &mut view.family);
            GdipCreateStringFormat(StringFormatFlagsNoWrap, 0, &mut view.format);
            GdipSetStringFormatLineAlign(view.format, StringAlignmentCenter);
            GdipSetStringFormatTrimming(view.format, StringTrimmingEllipsisCharacter);
            GdipSetSmoothingMode(view.graphics, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(view.graphics, TextRenderingHintAntiAliasGridFit);
            GdipGraphicsClear(view.graphics, color(BLACK));
        }
        view
    }

    pub(super) fn fill(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, rgb: u32) {
        unsafe {
            let mut brush = null_mut();
            GdipCreateSolidFill(color(rgb), &mut brush);
            if radius == 0. {
                GdipFillRectangle(self.graphics, brush.cast(), x, y, w, h);
            } else {
                let path = rounded_path(x, y, w, h, radius);
                GdipFillPath(self.graphics, brush.cast(), path);
                GdipDeletePath(path);
            }
            GdipDeleteBrush(brush.cast());
        }
    }

    pub(super) fn label(
        &self,
        value: impl AsRef<str>,
        x: f32,
        y: f32,
        w: f32,
        size: f32,
        rgb: u32,
        bold: bool,
        align: StringAlignment,
    ) {
        let value: Vec<u16> = value.as_ref().encode_utf16().collect();
        if value.is_empty() {
            return;
        }
        let bounds = RectF {
            X: x,
            Y: y,
            Width: w,
            Height: size * 1.65,
        };
        let mut font = null_mut();
        let mut brush = null_mut();
        unsafe {
            let style = if bold {
                FontStyleBold
            } else {
                FontStyleRegular
            };
            GdipCreateFont(self.family, size, style, UnitPixel, &mut font);
            GdipCreateSolidFill(color(rgb), &mut brush);
            GdipSetStringFormatAlign(self.format, align);
            GdipDrawString(
                self.graphics,
                value.as_ptr(),
                value.len() as i32,
                font,
                &bounds,
                self.format,
                brush.cast(),
            );
            GdipDeleteBrush(brush.cast());
            GdipDeleteFont(font);
        }
    }

    pub(super) fn ring(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        background: u32,
        accent: u32,
    ) {
        self.fill(x, y, w, h, radius, 0x243b33);
        self.fill(x + 1., y + 1., w - 2., h - 2., radius - 1., accent);
        self.fill(x + 2.6, y + 2.6, w - 5.2, h - 5.2, radius - 2.6, background);
    }

    pub(super) fn image(
        &self,
        pixels: &[u8],
        side: i32,
        x: f32,
        y: f32,
        size: f32,
        clip_radius: f32,
    ) {
        if pixels.len() != (side * side * 4) as usize {
            return;
        }
        let mut bitmap = null_mut();
        unsafe {
            if GdipCreateBitmapFromScan0(
                side,
                side,
                side * 4,
                PARGB32,
                pixels.as_ptr(),
                &mut bitmap,
            ) != Ok
            {
                return;
            }
            let mut state = 0;
            GdipSaveGraphics(self.graphics, &mut state);
            if clip_radius > 0. {
                let path = rounded_path(x, y, size, size, clip_radius);
                GdipSetClipPath(self.graphics, path, CombineModeReplace);
                GdipDeletePath(path);
            }
            GdipDrawImageRect(self.graphics, bitmap.cast(), x, y, size, size);
            GdipRestoreGraphics(self.graphics, state);
            GdipDisposeImage(bitmap.cast());
        }
    }
}
