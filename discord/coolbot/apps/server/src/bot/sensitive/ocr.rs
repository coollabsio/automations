use std::io::Cursor;

use anyhow::{Context, Result, bail};
use image::{DynamicImage, ImageReader, Limits, imageops::FilterType};
use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;

const DETECTION_MODEL: &[u8] = include_bytes!("../../../assets/sensitive/text-detection.rten");
const RECOGNITION_MODEL: &[u8] = include_bytes!("../../../assets/sensitive/text-recognition.rten");
const OCR_MAX_DIMENSION: u32 = 2_500;
const OCR_TILE_SIZE: u32 = 1_000;
const OCR_TILE_STEP: u32 = 900;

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
        self.recognize(self.decode(bytes, max_pixels)?)
    }

    pub fn visit_detailed_text(
        &self,
        bytes: &[u8],
        max_pixels: u64,
        mut visit: impl FnMut(&str) -> bool,
    ) -> Result<()> {
        let image = self.decode(bytes, max_pixels)?;
        if image.width() <= OCR_TILE_SIZE && image.height() <= OCR_TILE_SIZE {
            let enlarged = image.resize(
                image.width().saturating_mul(2).min(OCR_MAX_DIMENSION),
                image.height().saturating_mul(2).min(OCR_MAX_DIMENSION),
                FilterType::CatmullRom,
            );
            visit(&self.recognize(enlarged)?);
            return Ok(());
        }
        let mut y = 0;
        while y < image.height() {
            let mut x = 0;
            while x < image.width() {
                let width = OCR_TILE_SIZE.min(image.width() - x);
                let height = OCR_TILE_SIZE.min(image.height() - y);
                let text = self.recognize(image.crop_imm(x, y, width, height))?;
                if !visit(&text) {
                    return Ok(());
                }
                if x + width == image.width() {
                    break;
                }
                x += OCR_TILE_STEP;
            }
            if y + OCR_TILE_SIZE >= image.height() {
                break;
            }
            y += OCR_TILE_STEP;
        }
        Ok(())
    }

    fn decode(&self, bytes: &[u8], max_pixels: u64) -> Result<DynamicImage> {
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
        Ok(
            if image.width() > OCR_MAX_DIMENSION || image.height() > OCR_MAX_DIMENSION {
                image.thumbnail(OCR_MAX_DIMENSION, OCR_MAX_DIMENSION)
            } else {
                image
            },
        )
    }

    fn recognize(&self, image: DynamicImage) -> Result<String> {
        let image = image.into_rgb8();
        let source = ImageSource::from_bytes(image.as_raw(), image.dimensions())?;
        let input = self.0.prepare_input(source)?;
        self.0.get_text(&input).context("OCR recognition failed")
    }
}
