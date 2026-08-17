use std::io::Cursor;

use anyhow::{Context, Result, bail};
use image::{ImageReader, Limits};
use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;

const DETECTION_MODEL: &[u8] = include_bytes!("../../../assets/sensitive/text-detection.rten");
const RECOGNITION_MODEL: &[u8] = include_bytes!("../../../assets/sensitive/text-recognition.rten");
const OCR_MAX_DIMENSION: u32 = 2_500;

pub struct Engine(OcrEngine);

impl Engine {
    pub fn load() -> Result<Self> {
        let detection_model =
            Model::load(DETECTION_MODEL.to_vec()).context("invalid OCR detection model")?;
        let recognition_model =
            Model::load(RECOGNITION_MODEL.to_vec()).context("invalid OCR recognition model")?;
        Ok(Self(OcrEngine::new(OcrEngineParams {
            detection_model: Some(detection_model),
            recognition_model: Some(recognition_model),
            ..Default::default()
        })?))
    }

    pub fn text(&self, bytes: &[u8], max_pixels: u64) -> Result<String> {
        let max_dimension = (max_pixels as f64).sqrt().ceil().min(f64::from(u32::MAX)) as u32;
        let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(max_dimension);
        limits.max_image_height = Some(max_dimension);
        limits.max_alloc = Some(max_pixels.saturating_mul(4));
        reader.limits(limits);
        let image = reader.decode().context("unsupported or invalid image")?;
        let pixels = u64::from(image.width()).saturating_mul(u64::from(image.height()));
        if pixels > max_pixels {
            bail!("image exceeds decoded pixel limit");
        }
        let image = if image.width() > OCR_MAX_DIMENSION || image.height() > OCR_MAX_DIMENSION {
            image.thumbnail(OCR_MAX_DIMENSION, OCR_MAX_DIMENSION)
        } else {
            image
        }
        .into_rgb8();
        let source = ImageSource::from_bytes(image.as_raw(), image.dimensions())?;
        let input = self.0.prepare_input(source)?;
        self.0.get_text(&input).context("OCR recognition failed")
    }
}
