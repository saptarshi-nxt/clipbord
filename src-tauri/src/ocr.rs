//! Windows.Media.Ocr integration for extracting searchable text from clipboard images.

#![cfg(windows)]

/// Run OCR over PNG bytes. Returns trimmed text, or an empty string when the
/// engine has no recognizer for the user's languages or finds nothing.
pub fn recognize_png(png: &[u8]) -> Result<String, String> {
    let img = image::load_from_memory(png).map_err(|e| format!("decode image for OCR: {e}"))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    // OcrEngine's SoftwareBitmap path expects BGRA8. Converting here (rather than
    // declaring Bgra8 over RGBA bytes) keeps the red and blue channels in the
    // right place: a straight mismatch silently swaps them, which corrupts
    // colour-dependent recognition and can also fail the buffer length check.
    let mut bgra = Vec::with_capacity(rgba.len());
    for px in rgba.pixels() {
        let [r, g, b, a] = px.0;
        bgra.extend_from_slice(&[b, g, r, a]);
    }
    recognize_bgra(&bgra, w, h)
}

fn recognize_bgra(bgra: &[u8], width: u32, height: u32) -> Result<String, String> {
    use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

    if width == 0 || height == 0 {
        return Ok(String::new());
    }
    // OcrEngine::MaxImageDimension caps the edge length it will accept.
    let max_dim = OcrEngine::MaxImageDimension().unwrap_or(2600);
    if width > max_dim || height > max_dim {
        return Ok(String::new());
    }
    // The buffer must hold exactly width * height * 4 bytes. A mismatch here is
    // what produces "Insufficient memory for response" (0xC00D7170) from
    // CreateCopyFromBuffer.
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|p| p.checked_mul(4))
        .ok_or_else(|| "image dimensions overflow".to_string())?;
    if bgra.len() != expected {
        return Err(format!(
            "pixel buffer is {} bytes but {}x{} BGRA8 needs {expected}",
            bgra.len(),
            width,
            height
        ));
    }

    let engine = match OcrEngine::TryCreateFromUserProfileLanguages() {
        Ok(e) => e,
        Err(_) => {
            // Fall back to any installed recognizer language.
            let langs = OcrEngine::AvailableRecognizerLanguages()
                .map_err(|e| format!("list OCR languages: {e}"))?;
            let n = langs.Size().map_err(|e| format!("count OCR languages: {e}"))?;
            if n == 0 {
                return Ok(String::new());
            }
            let mut found = None;
            for i in 0..n {
                if let Ok(l) = langs.GetAt(i) {
                    if let Ok(e) = OcrEngine::TryCreateFromLanguage(&l) {
                        found = Some(e);
                        break;
                    }
                }
            }
            match found {
                Some(e) => e,
                None => return Ok(String::new()),
            }
        }
    };

    // Stage the pixels in a WinRT buffer, then hand that buffer to the bitmap.
    //
    // The buffer is bound to a `let` so it outlives the CreateCopyFromBuffer
    // call, which copies `width * height * 4` bytes out of it. An earlier version
    // let the buffer drop at the end of an inner block and the call faulted with
    // an access violation (0xC0000005). The length is checked first, because a
    // short buffer is what produces the opaque
    // "Insufficient memory for response" (0xC00D7170) error.
    let stream = InMemoryRandomAccessStream::new().map_err(|e| format!("create stream: {e}"))?;
    let writer = DataWriter::CreateDataWriter(&stream).map_err(|e| format!("create writer: {e}"))?;
    writer.WriteBytes(bgra).map_err(|e| format!("write pixels: {e}"))?;
    let pixel_buffer = writer.DetachBuffer().map_err(|e| format!("detach buffer: {e}"))?;
    if pixel_buffer.Length().map_err(|e| format!("buffer length: {e}"))? as usize != expected {
        return Err("pixel buffer was truncated".into());
    }

    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &pixel_buffer,
        BitmapPixelFormat::Bgra8,
        width as i32,
        height as i32,
    )
    .map_err(|e| format!("create SoftwareBitmap: {e}"))?;

    // OcrEngine requires premultiplied alpha.
    let bitmap = SoftwareBitmap::ConvertWithAlpha(
        &bitmap,
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Premultiplied,
    )
    .map_err(|e| format!("convert bitmap: {e}"))?;

    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("start OCR: {e}"))?
        .get()
        .map_err(|e| format!("run OCR: {e}"))?;

    let text = result.Text().map_err(|e| format!("read OCR text: {e}"))?;
    Ok(text.to_string_lossy().trim().to_string())
}

/// True when at least one OCR recognizer language pack is installed.
pub fn available() -> bool {
    use windows::Media::Ocr::OcrEngine;
    match OcrEngine::AvailableRecognizerLanguages() {
        Ok(l) => l.Size().map(|n| n > 0).unwrap_or(false),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a PNG of the given size filled with one colour.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(width, height, image::Rgba([255, 255, 255, 255]));
        let mut out = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .expect("encode png");
        out
    }

    /// Recognize a generated image without faulting.
    ///
    /// This is the regression guard for the access violation: the previous
    /// implementation handed CreateCopyFromBuffer a buffer that had already been
    /// consumed, which faulted the process (0xC0000005) during OCR of a captured
    /// screenshot. It must complete for any valid image, whether or not a
    /// recognizer language pack happens to be installed.
    #[test]
    fn recognize_png_does_not_fault_on_a_valid_image() {
        let bytes = png(64, 48);
        let out = recognize_png(&bytes);
        assert!(out.is_ok(), "OCR returned an error: {out:?}");
    }

    #[test]
    fn recognize_png_handles_dimensions_above_the_engine_cap() {
        // OcrEngine::MaxImageDimension rejects larger edges; a blank result is
        // expected rather than a panic or a fault.
        let bytes = png(3000, 40);
        let out = recognize_png(&bytes);
        assert!(out.is_ok(), "OCR returned an error: {out:?}");
        assert_eq!(out.unwrap(), "");
    }

    #[test]
    fn recognize_png_rejects_garbage_without_faulting() {
        assert!(recognize_png(b"not a png").is_err());
        assert!(recognize_png(&[]).is_err());
    }
}
