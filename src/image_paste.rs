use std::{
    sync::mpsc::{self, Receiver, SyncSender, TrySendError},
    thread::{self, JoinHandle},
};

use eframe::egui;
use image::ImageEncoder;

pub const MAX_IMAGES: usize = 4;
pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TOTAL_IMAGE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_DRAFT_IMAGES: usize = 16;
pub const MAX_DRAFT_IMAGE_BYTES: usize = 16 * 1024 * 1024;
const MAX_DIMENSION: usize = 8192;
const MAX_RGBA_BYTES: usize = 32 * 1024 * 1024;
const THUMBNAIL_SIZE: [u32; 2] = [136, 88];

#[derive(Debug)]
pub struct ClipboardImage {
    pub width: usize,
    pub height: usize,
    pub thumbnail: egui::ColorImage,
    pub png: Vec<u8>,
    pub base64: String,
}

struct Request {
    session_id: String,
}

pub struct ResultImage {
    pub session_id: String,
    pub result: Result<ClipboardImage, String>,
}

pub struct ImagePaste {
    request: SyncSender<Option<Request>>,
    result: Receiver<ResultImage>,
    _worker: JoinHandle<()>,
}

impl ImagePaste {
    pub fn new(ctx: egui::Context) -> Result<Self, String> {
        let (request, requests) = mpsc::sync_channel(1);
        let (results, result) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("pi-gui-image-clipboard".into())
            .spawn(move || clipboard_worker(requests, results, ctx))
            .map_err(|_| "Could not start clipboard image preparation.".to_owned())?;
        Ok(Self {
            request,
            result,
            _worker: worker,
        })
    }

    pub fn request(&self, session_id: String) -> Result<(), String> {
        match self.request.try_send(Some(Request { session_id })) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                Err("Clipboard image preparation is already running.".into())
            }
            Err(TrySendError::Disconnected(_)) => {
                Err("Clipboard image preparation is unavailable.".into())
            }
        }
    }

    pub fn poll(&self) -> Option<ResultImage> {
        self.result.try_recv().ok()
    }
}

impl Drop for ImagePaste {
    fn drop(&mut self) {
        let _ = self.request.try_send(None);
        // Clipboard access can wait for another Windows process; never join it on the UI thread.
    }
}

fn clipboard_worker(
    requests: Receiver<Option<Request>>,
    results: SyncSender<ResultImage>,
    ctx: egui::Context,
) {
    let mut clipboard = None;
    while let Ok(Some(request)) = requests.recv() {
        let result = capture_clipboard_image(&mut clipboard);
        if results
            .send(ResultImage {
                session_id: request.session_id,
                result,
            })
            .is_err()
        {
            return;
        }
        ctx.request_repaint();
    }
}

fn capture_clipboard_image(
    clipboard: &mut Option<arboard::Clipboard>,
) -> Result<ClipboardImage, String> {
    let clipboard = match clipboard {
        Some(clipboard) => clipboard,
        None => {
            *clipboard = Some(
                arboard::Clipboard::new()
                    .map_err(|error| format!("Could not open the Windows clipboard: {error}"))?,
            );
            clipboard.as_mut().expect("clipboard initialized")
        }
    };
    let image = clipboard
        .get_image()
        .map_err(|_| "Clipboard does not contain a readable image.".to_owned())?;
    encode_rgba(image.width, image.height, image.bytes.into_owned())
}

pub fn encode_rgba(width: usize, height: usize, rgba: Vec<u8>) -> Result<ClipboardImage, String> {
    let Some(pixel_count) = width.checked_mul(height) else {
        return Err("Clipboard image dimensions are invalid.".into());
    };
    let Some(expected_bytes) = pixel_count.checked_mul(4) else {
        return Err("Clipboard image dimensions are invalid.".into());
    };
    if width == 0
        || height == 0
        || width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || expected_bytes > MAX_RGBA_BYTES
        || rgba.len() != expected_bytes
    {
        return Err(format!(
            "Clipboard image exceeds the {} × {} and {} MiB limits.",
            MAX_DIMENSION,
            MAX_DIMENSION,
            MAX_RGBA_BYTES / (1024 * 1024)
        ));
    }
    let width_u32 = u32::try_from(width).map_err(|_| "Clipboard image width is invalid.")?;
    let height_u32 = u32::try_from(height).map_err(|_| "Clipboard image height is invalid.")?;
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(
            &rgba,
            width_u32,
            height_u32,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|error| format!("Could not encode clipboard image as PNG: {error}"))?;
    if png.len() > MAX_IMAGE_BYTES {
        return Err(format!(
            "Clipboard image exceeds the {} MiB PNG limit.",
            MAX_IMAGE_BYTES / (1024 * 1024)
        ));
    }
    let pixels = image::RgbaImage::from_raw(width_u32, height_u32, rgba)
        .ok_or("Clipboard image pixels are invalid.")?;
    let thumbnail = if width_u32 > THUMBNAIL_SIZE[0] || height_u32 > THUMBNAIL_SIZE[1] {
        image::DynamicImage::ImageRgba8(pixels)
            .thumbnail(THUMBNAIL_SIZE[0], THUMBNAIL_SIZE[1])
            .to_rgba8()
    } else {
        pixels
    };
    let thumbnail = egui::ColorImage::from_rgba_unmultiplied(
        [thumbnail.width() as usize, thumbnail.height() as usize],
        thumbnail.as_raw(),
    );
    Ok(ClipboardImage {
        width,
        height,
        thumbnail,
        base64: encode_base64(&png),
        png,
    })
}

pub fn total_png_bytes(images: impl IntoIterator<Item = usize>) -> usize {
    images.into_iter().fold(0usize, usize::saturating_add)
}

pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or_default();
        let third = chunk.get(2).copied().unwrap_or_default();
        encoded.push(TABLE[(first >> 2) as usize] as char);
        encoded.push(TABLE[(((first & 0b11) << 4) | (second >> 4)) as usize] as char);
        encoded.push(if chunk.len() > 1 {
            TABLE[(((second & 0b1111) << 2) | (third >> 6)) as usize] as char
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            TABLE[(third & 0b111111) as usize] as char
        } else {
            '='
        });
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_encoding_matches_rfc_4648_vectors() {
        for (raw, encoded) in [
            (b"".as_slice(), ""),
            (b"f".as_slice(), "Zg=="),
            (b"fo".as_slice(), "Zm8="),
            (b"foo".as_slice(), "Zm9v"),
            (b"foobar".as_slice(), "Zm9vYmFy"),
        ] {
            assert_eq!(encode_base64(raw), encoded);
        }
    }

    #[test]
    fn rgba_image_is_encoded_as_png_and_respects_bounds() {
        let image = encode_rgba(1, 1, vec![255, 0, 127, 255]).unwrap();
        assert_eq!((image.width, image.height), (1, 1));
        assert_eq!(&image.png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(image::load_from_memory(&image.png).is_ok());
        assert_eq!(image.base64, encode_base64(&image.png));
        assert!(encode_rgba(0, 1, Vec::new()).is_err());
        assert!(encode_rgba(1, 1, Vec::new()).is_err());
        assert!(encode_rgba(MAX_DIMENSION + 1, 1, vec![0; (MAX_DIMENSION + 1) * 4]).is_err());
    }

    #[test]
    fn thumbnail_is_bounded_while_png_keeps_original_pixels() {
        let rgba = [16, 80, 200, 255].repeat(800 * 400);
        let prepared = encode_rgba(800, 400, rgba.clone()).unwrap();
        assert_eq!(prepared.thumbnail.size, [136, 68]);
        let decoded = image::load_from_memory(&prepared.png).unwrap().to_rgba8();
        assert_eq!((decoded.width(), decoded.height()), (800, 400));
        assert_eq!(decoded.into_raw(), rgba);
    }

    #[test]
    fn aggregate_byte_count_saturates() {
        assert_eq!(total_png_bytes([2, 3, 5]), 10);
        assert_eq!(total_png_bytes([usize::MAX, 1]), usize::MAX);
    }
}
