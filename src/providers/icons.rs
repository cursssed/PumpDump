use super::{
    http::{Download, PATIENCE},
    *,
};
use image::{imageops, ImageFormat, ImageReader, Limits, RgbaImage};

use std::io::Cursor;

const ICON_LIMIT: usize = 256 * 1024;
pub(super) const ICON_SIDE: u32 = 48;
const ICON_MAX_DIMENSION: u32 = 2048;

impl Market {
    pub async fn icon(&self, mint: &str) -> Vec<u8> {
        if !valid_mint(mint) {
            return Vec::new();
        }
        const ACCEPT: &str = "image/png, image/jpeg, image/webp";
        if let Some(row) = STOCKS.iter().find(|row| row.0 == mint) {
            return match self
                .download(&self.stock_icons, row.3, ACCEPT, ICON_LIMIT, PATIENCE)
                .await
            {
                Some(Download::Body(data)) => decode_icon(&data).unwrap_or_default(),
                _ => Vec::new(),
            };
        }
        let path = format!("/tokens/solana/{mint}.png?format=png");
        let downloaded = self
            .download(&self.cdn, &path, ACCEPT, ICON_LIMIT, PATIENCE)
            .await;
        let downloaded = match downloaded {
            Some(Download::Redirect(location)) => {
                let allowed =
                    b"/?-_=&0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
                let path = location.strip_prefix(CDN).filter(|path| {
                    path.starts_with("/cms/images/") && path.bytes().all(|b| allowed.contains(&b))
                });
                match path {
                    Some(path) => {
                        self.download(&self.cdn, path, ACCEPT, ICON_LIMIT, PATIENCE)
                            .await
                    }
                    None => None,
                }
            }
            other => other,
        };
        match downloaded {
            Some(Download::Body(encoded)) => decode_icon(&encoded).unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}

fn decode_icon(encoded: &[u8]) -> Option<Vec<u8>> {
    if encoded.len() > ICON_LIMIT {
        return None;
    }
    let format = image::guess_format(encoded).ok()?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return None;
    }
    let mut reader = ImageReader::with_format(Cursor::new(encoded), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(ICON_MAX_DIMENSION);
    limits.max_image_height = Some(ICON_MAX_DIMENSION);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let mut image = reader.decode().ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    for pixel in image.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        let premultiply = |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
        pixel.0 = [
            premultiply(blue),
            premultiply(green),
            premultiply(red),
            alpha,
        ];
    }

    let longest = width.max(height);
    let target_side = |side: u32| ((side * ICON_SIDE + longest / 2) / longest).max(1);
    let (width, height) = (target_side(width), target_side(height));
    let scaled = imageops::resize(&image, width, height, imageops::FilterType::Triangle);
    let mut canvas = RgbaImage::new(ICON_SIDE, ICON_SIDE);
    imageops::replace(
        &mut canvas,
        &scaled,
        i64::from((ICON_SIDE - width) / 2),
        i64::from((ICON_SIDE - height) / 2),
    );
    Some(canvas.into_raw())
}
