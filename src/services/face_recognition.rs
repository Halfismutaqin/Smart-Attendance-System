use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat, Rgb, RgbImage};
use ndarray::Array4;
use ort::environment::Environment;
use ort::session::Session;
use ort::value::TensorRef;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::Semaphore;

use crate::config::attendance::AttendanceConfig;

pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MIN_IMAGE_DIM: u32 = 120;
pub const MAX_IMAGE_DIM: u32 = 4096;

const ARCFACE_REF_LANDMARKS: [(f32, f32); 5] = [
    (38.2946, 51.6963),
    (73.5318, 51.5014),
    (56.0252, 71.7366),
    (41.5493, 92.3655),
    (70.7299, 92.2041),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelBackend {
    YunetSface,
    ScrfdArcface,
}

impl ModelBackend {
    pub fn from_str_config(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "scrfd_arcface" | "scrfd+arcface" => Self::ScrfdArcface,
            _ => Self::YunetSface,
        }
    }

    pub fn model_name(self) -> &'static str {
        match self {
            Self::YunetSface => "yunet+sface",
            Self::ScrfdArcface => "scrfd+arcface",
        }
    }

    pub fn embedding_dim(self) -> usize {
        match self {
            Self::YunetSface => 128,
            Self::ScrfdArcface => 512,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundingBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedFace {
    pub bbox: BoundingBox,
    pub score: f32,
    pub landmarks: [(f32, f32); 5],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualityMetrics {
    pub sharpness: f64,
    pub mean_luma: f64,
    pub quality_score: f64,
    pub passed_liveness: bool,
}

#[derive(Debug, Clone)]
pub struct ExtractedFace {
    pub face: DetectedFace,
    pub embedding: Vec<f32>,
    pub quality: QualityMetrics,
    pub model_name: String,
    pub model_version: String,
}

#[derive(Debug, Clone)]
pub struct ExtractionOptions {
    pub detection_threshold: f32,
    pub reject_multiple_faces: bool,
    pub liveness_check_enabled: bool,
    pub liveness_min_sharpness: f64,
}

impl Default for ExtractionOptions {
    fn default() -> Self {
        Self {
            detection_threshold: 0.65,
            reject_multiple_faces: true,
            liveness_check_enabled: true,
            liveness_min_sharpness: 15.0,
        }
    }
}

#[derive(Debug, Error)]
pub enum FaceRecognitionError {
    #[error("Gambar kosong atau melebihi batas ukuran maksimum 5 MB.")]
    InvalidImageSize,
    #[error("Format gambar tidak valid; hanya JPEG, PNG, atau WebP yang didukung.")]
    UnsupportedImageFormat,
    #[error("Gagal mendekode gambar: {0}")]
    DecodeFailed(String),
    #[error("Resolusi gambar di luar rentang yang diizinkan (120x120 hingga 4096x4096).")]
    InvalidImageDimensions,
    #[error("Wajah tidak terdeteksi pada gambar.")]
    NoFaceDetected,
    #[error("Terdeteksi {0} wajah pada gambar; harap hanya satu wajah dalam frame.")]
    MultipleFacesDetected(usize),
    #[error("Pemeriksaan kualitas/liveness wajah gagal (sharpness={sharpness:.1}, luma={luma:.1}).")]
    LivenessCheckFailed { sharpness: f64, luma: f64 },
    #[error("Model ONNX tidak tersedia atau gagal dimuat: {0}")]
    ModelUnavailable(String),
    #[error("Inferensi ONNX gagal: {0}")]
    InferenceFailed(String),
}

pub trait FaceExtractorBackend: Send + Sync {
    fn model_name(&self) -> String;
    fn model_version(&self) -> String;
    fn extract_sync(
        &self,
        image_bytes: &[u8],
        options: &ExtractionOptions,
    ) -> Result<ExtractedFace, FaceRecognitionError>;
}

pub struct FaceRecognitionService {
    backend: Arc<dyn FaceExtractorBackend>,
    semaphore: Arc<Semaphore>,
}

impl FaceRecognitionService {
    pub fn from_config(config: &AttendanceConfig) -> Self {
        let concurrency = config.face_max_concurrency.max(1);
        let engine = OnnxFaceEngine::new(
            ModelBackend::from_str_config(&config.face_model_backend),
            config.face_model_version.clone(),
            PathBuf::from(&config.face_detector_model_path),
            PathBuf::from(&config.face_recognizer_model_path),
            config.ort_dylib_path.as_ref().filter(|s| !s.trim().is_empty()).map(PathBuf::from),
        );

        Self {
            backend: Arc::new(engine),
            semaphore: Arc::new(Semaphore::new(concurrency)),
        }
    }

    pub fn with_backend(backend: Arc<dyn FaceExtractorBackend>, concurrency: usize) -> Self {
        Self {
            backend,
            semaphore: Arc::new(Semaphore::new(concurrency.max(1))),
        }
    }

    pub fn model_name(&self) -> String {
        self.backend.model_name()
    }

    pub fn model_version(&self) -> String {
        self.backend.model_version()
    }

    pub async fn extract_face(
        &self,
        image_bytes: Vec<u8>,
        options: ExtractionOptions,
    ) -> Result<ExtractedFace, FaceRecognitionError> {
        let permit = self
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;

        let backend = self.backend.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            backend.extract_sync(&image_bytes, &options)
        })
        .await
        .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?
    }
}

struct LoadedOnnxSessions {
    _env: Environment,
    detector: Session,
    recognizer: Session,
}

pub struct OnnxFaceEngine {
    backend: ModelBackend,
    model_version: String,
    detector_path: PathBuf,
    recognizer_path: PathBuf,
    ort_dylib_path: Option<PathBuf>,
    sessions: Mutex<Option<LoadedOnnxSessions>>,
}

impl OnnxFaceEngine {
    pub fn new(
        backend: ModelBackend,
        model_version: String,
        detector_path: PathBuf,
        recognizer_path: PathBuf,
        ort_dylib_path: Option<PathBuf>,
    ) -> Self {
        Self {
            backend,
            model_version,
            detector_path,
            recognizer_path,
            ort_dylib_path,
            sessions: Mutex::new(None),
        }
    }

    fn ensure_loaded<'a>(
        &self,
        guard: &'a mut Option<LoadedOnnxSessions>,
    ) -> Result<&'a mut LoadedOnnxSessions, FaceRecognitionError> {
        if guard.is_none() {
            if !self.detector_path.exists() {
                return Err(FaceRecognitionError::ModelUnavailable(format!(
                    "Detector ONNX tidak ditemukan di '{}'. Jalankan scripts/download-models.ps1 terlebih dahulu.",
                    self.detector_path.display()
                )));
            }
            if !self.recognizer_path.exists() {
                return Err(FaceRecognitionError::ModelUnavailable(format!(
                    "Recognizer ONNX tidak ditemukan di '{}'. Jalankan scripts/download-models.ps1 terlebih dahulu.",
                    self.recognizer_path.display()
                )));
            }

            let env = match &self.ort_dylib_path {
                Some(path) => ort::init_from(path)
                    .map_err(|e| FaceRecognitionError::ModelUnavailable(e.to_string()))?
                    .build()
                    .map_err(|e| FaceRecognitionError::ModelUnavailable(e.to_string()))?,
                None => ort::init()
                    .build()
                    .map_err(|e| FaceRecognitionError::ModelUnavailable(e.to_string()))?,
            };

            let detector = Session::builder(&env)
                .map_err(|e| FaceRecognitionError::ModelUnavailable(e.to_string()))?
                .with_intra_threads(2)
                .map_err(|e| FaceRecognitionError::ModelUnavailable(e.to_string()))?
                .commit_from_file(&self.detector_path)
                .map_err(|e| FaceRecognitionError::ModelUnavailable(e.to_string()))?;

            let recognizer = Session::builder(&env)
                .map_err(|e| FaceRecognitionError::ModelUnavailable(e.to_string()))?
                .with_intra_threads(2)
                .map_err(|e| FaceRecognitionError::ModelUnavailable(e.to_string()))?
                .commit_from_file(&self.recognizer_path)
                .map_err(|e| FaceRecognitionError::ModelUnavailable(e.to_string()))?;

            *guard = Some(LoadedOnnxSessions {
                _env: env,
                detector,
                recognizer,
            });
        }

        Ok(guard.as_mut().expect("sessions initialized"))
    }
}

impl FaceExtractorBackend for OnnxFaceEngine {
    fn model_name(&self) -> String {
        self.backend.model_name().to_owned()
    }

    fn model_version(&self) -> String {
        self.model_version.clone()
    }

    fn extract_sync(
        &self,
        image_bytes: &[u8],
        options: &ExtractionOptions,
    ) -> Result<ExtractedFace, FaceRecognitionError> {
        let rgb = validate_and_decode_image(image_bytes)?;

        let mut guard = self
            .sessions
            .lock()
            .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;
        let sessions = self.ensure_loaded(&mut guard)?;

        let mut faces = match self.backend {
            ModelBackend::YunetSface => {
                detect_yunet(&mut sessions.detector, &rgb, options.detection_threshold)?
            }
            ModelBackend::ScrfdArcface => {
                detect_scrfd(&mut sessions.detector, &rgb, options.detection_threshold)?
            }
        };

        if faces.is_empty() {
            return Err(FaceRecognitionError::NoFaceDetected);
        }

        if faces.len() > 1 && options.reject_multiple_faces {
            return Err(FaceRecognitionError::MultipleFacesDetected(faces.len()));
        }

        faces.sort_by(|a, b| {
            let area_a = a.bbox.width * a.bbox.height;
            let area_b = b.bbox.width * b.bbox.height;
            area_b.total_cmp(&area_a)
        });
        let primary = faces.remove(0);

        let quality = evaluate_passive_quality(&rgb, &primary.bbox, options.liveness_min_sharpness);
        if options.liveness_check_enabled && !quality.passed_liveness {
            return Err(FaceRecognitionError::LivenessCheckFailed {
                sharpness: quality.sharpness,
                luma: quality.mean_luma,
            });
        }

        let aligned = align_face_112x112(&rgb, &primary.landmarks);
        let embedding = extract_embedding(&mut sessions.recognizer, &aligned, self.backend)?;

        Ok(ExtractedFace {
            face: primary,
            embedding,
            quality,
            model_name: self.model_name(),
            model_version: self.model_version(),
        })
    }
}

pub fn validate_image_magic(bytes: &[u8]) -> Result<ImageFormat, FaceRecognitionError> {
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return Err(FaceRecognitionError::InvalidImageSize);
    }

    let format = image::guess_format(bytes).map_err(|_| FaceRecognitionError::UnsupportedImageFormat)?;
    match format {
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP => Ok(format),
        _ => Err(FaceRecognitionError::UnsupportedImageFormat),
    }
}

pub fn validate_and_decode_image(bytes: &[u8]) -> Result<RgbImage, FaceRecognitionError> {
    let format = validate_image_magic(bytes)?;
    let decoded = image::load_from_memory_with_format(bytes, format)
        .map_err(|e| FaceRecognitionError::DecodeFailed(e.to_string()))?;

    let (w, h) = decoded.dimensions();
    if !(MIN_IMAGE_DIM..=MAX_IMAGE_DIM).contains(&w) || !(MIN_IMAGE_DIM..=MAX_IMAGE_DIM).contains(&h)
    {
        return Err(FaceRecognitionError::InvalidImageDimensions);
    }

    Ok(decoded.to_rgb8())
}

pub fn evaluate_passive_quality(
    image: &RgbImage,
    bbox: &BoundingBox,
    min_sharpness: f64,
) -> QualityMetrics {
    let (img_w, img_h) = image.dimensions();
    let x0 = (bbox.x.max(0.0) as u32).min(img_w.saturating_sub(1));
    let y0 = (bbox.y.max(0.0) as u32).min(img_h.saturating_sub(1));
    let x1 = ((bbox.x + bbox.width).ceil().max(1.0) as u32).min(img_w);
    let y1 = ((bbox.y + bbox.height).ceil().max(1.0) as u32).min(img_h);

    let roi_w = x1.saturating_sub(x0).max(3);
    let roi_h = y1.saturating_sub(y0).max(3);

    let mut gray = vec![0.0_f64; (roi_w * roi_h) as usize];
    let mut luma_sum = 0.0_f64;

    for dy in 0..roi_h {
        for dx in 0..roi_w {
            let px = (x0 + dx).min(img_w - 1);
            let py = (y0 + dy).min(img_h - 1);
            let p = image.get_pixel(px, py);
            let y_val = 0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2]);
            gray[(dy * roi_w + dx) as usize] = y_val;
            luma_sum += y_val;
        }
    }

    let count = (roi_w * roi_h) as f64;
    let mean_luma = luma_sum / count;

    let mut lap_sum = 0.0_f64;
    let mut lap_sq_sum = 0.0_f64;
    let mut lap_count = 0.0_f64;

    for y in 1..roi_h.saturating_sub(1) {
        for x in 1..roi_w.saturating_sub(1) {
            let c = gray[(y * roi_w + x) as usize];
            let l = gray[(y * roi_w + (x - 1)) as usize];
            let r = gray[(y * roi_w + (x + 1)) as usize];
            let u = gray[((y - 1) * roi_w + x) as usize];
            let d = gray[((y + 1) * roi_w + x) as usize];
            let lap = -4.0 * c + l + r + u + d;
            lap_sum += lap;
            lap_sq_sum += lap * lap;
            lap_count += 1.0;
        }
    }

    let sharpness = if lap_count > 0.0 {
        let mean = lap_sum / lap_count;
        (lap_sq_sum / lap_count - mean * mean).max(0.0)
    } else {
        0.0
    };

    let exposure_ok = (25.0..=235.0).contains(&mean_luma);
    let size_ok = bbox.width >= 40.0 && bbox.height >= 40.0;
    let passed_liveness = sharpness >= min_sharpness && exposure_ok && size_ok;

    let sharpness_norm = (sharpness / (min_sharpness.max(1.0) * 4.0)).clamp(0.0, 1.0);
    let exposure_score = (1.0 - ((mean_luma - 128.0).abs() / 128.0)).clamp(0.0, 1.0);
    let quality_score = (0.7 * sharpness_norm + 0.3 * exposure_score).clamp(0.0, 1.0);

    QualityMetrics {
        sharpness,
        mean_luma,
        quality_score,
        passed_liveness,
    }
}

pub fn align_face_112x112(image: &RgbImage, landmarks: &[(f32, f32); 5]) -> RgbImage {
    let (a, b, tx, ty) = estimate_similarity_transform(&ARCFACE_REF_LANDMARKS, landmarks);
    let mut out = RgbImage::new(112, 112);
    let (w, h) = image.dimensions();

    for y in 0..112 {
        for x in 0..112 {
            let fx = x as f32;
            let fy = y as f32;
            let sx = a * fx - b * fy + tx;
            let sy = b * fx + a * fy + ty;
            let pixel = sample_bilinear(image, w, h, sx, sy);
            out.put_pixel(x, y, pixel);
        }
    }

    out
}

fn estimate_similarity_transform(src: &[(f32, f32); 5], dst: &[(f32, f32); 5]) -> (f32, f32, f32, f32) {
    let n = 5.0_f32;
    let (mut sx_m, mut sy_m, mut dx_m, mut dy_m) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..5 {
        sx_m += src[i].0;
        sy_m += src[i].1;
        dx_m += dst[i].0;
        dy_m += dst[i].1;
    }
    sx_m /= n;
    sy_m /= n;
    dx_m /= n;
    dy_m /= n;

    let mut denom = 0.0_f32;
    let mut num_a = 0.0_f32;
    let mut num_b = 0.0_f32;

    for i in 0..5 {
        let sx = src[i].0 - sx_m;
        let sy = src[i].1 - sy_m;
        let dx = dst[i].0 - dx_m;
        let dy = dst[i].1 - dy_m;
        denom += sx * sx + sy * sy;
        num_a += sx * dx + sy * dy;
        num_b += sx * dy - sy * dx;
    }

    if denom < 1e-6 {
        return (1.0, 0.0, dx_m - sx_m, dy_m - sy_m);
    }

    let a = num_a / denom;
    let b = num_b / denom;
    let tx = dx_m - (a * sx_m - b * sy_m);
    let ty = dy_m - (b * sx_m + a * sy_m);

    (a, b, tx, ty)
}

fn sample_bilinear(image: &RgbImage, w: u32, h: u32, x: f32, y: f32) -> Rgb<u8> {
    if x < 0.0 || y < 0.0 || x >= (w as f32) || y >= (h as f32) {
        return Rgb([0, 0, 0]);
    }

    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);

    let dx = x - x0 as f32;
    let dy = y - y0 as f32;

    let p00 = image.get_pixel(x0, y0);
    let p10 = image.get_pixel(x1, y0);
    let p01 = image.get_pixel(x0, y1);
    let p11 = image.get_pixel(x1, y1);

    let mut out = [0u8; 3];
    for c in 0..3 {
        let top = f32::from(p00[c]) * (1.0 - dx) + f32::from(p10[c]) * dx;
        let bot = f32::from(p01[c]) * (1.0 - dx) + f32::from(p11[c]) * dx;
        out[c] = (top * (1.0 - dy) + bot * dy).round().clamp(0.0, 255.0) as u8;
    }

    Rgb(out)
}

fn detect_yunet(
    session: &mut Session,
    image: &RgbImage,
    threshold: f32,
) -> Result<Vec<DetectedFace>, FaceRecognitionError> {
    let input_size = 640u32;
    let (orig_w, orig_h) = image.dimensions();
    let resized = DynamicImage::ImageRgb8(image.clone())
        .resize_exact(input_size, input_size, FilterType::Triangle)
        .to_rgb8();

    let mut tensor = Array4::<f32>::zeros((1, 3, input_size as usize, input_size as usize));
    for y in 0..input_size as usize {
        for x in 0..input_size as usize {
            let p = resized.get_pixel(x as u32, y as u32);
            // YuNet expects BGR in [0, 255]
            tensor[[0, 0, y, x]] = f32::from(p[2]);
            tensor[[0, 1, y, x]] = f32::from(p[1]);
            tensor[[0, 2, y, x]] = f32::from(p[0]);
        }
    }

    let input_ref = TensorRef::from_array_view(&tensor)
        .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;
    let outputs = session
        .run(ort::inputs![input_ref])
        .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;

    let scale_x = orig_w as f32 / input_size as f32;
    let scale_y = orig_h as f32 / input_size as f32;
    let strides = [8usize, 16, 32];
    let mut candidates = Vec::new();

    // OpenCV Zoo YuNet outputs: cls_8, cls_16, cls_32, obj_8, obj_16, obj_32, bbox_8..32, kps_8..32
    if outputs.len() >= 12 {
        for (idx, &stride) in strides.iter().enumerate() {
            let (_, cls_data) = outputs[idx]
                .try_extract_tensor::<f32>()
                .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;
            let (_, obj_data) = outputs[idx + 3]
                .try_extract_tensor::<f32>()
                .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;
            let (_, bbox_data) = outputs[idx + 6]
                .try_extract_tensor::<f32>()
                .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;
            let (_, kps_data) = outputs[idx + 9]
                .try_extract_tensor::<f32>()
                .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;

            let cols = (input_size as usize) / stride;
            let rows = (input_size as usize) / stride;

            for r in 0..rows {
                for c in 0..cols {
                    let i = r * cols + c;
                    if i >= cls_data.len() || i >= obj_data.len() {
                        continue;
                    }
                    let score = (cls_data[i].clamp(0.0, 1.0) * obj_data[i].clamp(0.0, 1.0)).sqrt();
                    if score < threshold {
                        continue;
                    }

                    let b = i * 4;
                    let cx = (c as f32 + bbox_data[b]) * stride as f32;
                    let cy = (r as f32 + bbox_data[b + 1]) * stride as f32;
                    let w = bbox_data[b + 2].exp() * stride as f32;
                    let h = bbox_data[b + 3].exp() * stride as f32;

                    let k = i * 10;
                    let mut landmarks = [(0.0_f32, 0.0_f32); 5];
                    for lm in 0..5 {
                        let lx = (kps_data[k + lm * 2] + c as f32) * stride as f32 * scale_x;
                        let ly = (kps_data[k + lm * 2 + 1] + r as f32) * stride as f32 * scale_y;
                        landmarks[lm] = (lx, ly);
                    }

                    candidates.push(DetectedFace {
                        bbox: BoundingBox {
                            x: (cx - w * 0.5).max(0.0) * scale_x,
                            y: (cy - h * 0.5).max(0.0) * scale_y,
                            width: (w * scale_x).max(1.0),
                            height: (h * scale_y).max(1.0),
                        },
                        score,
                        landmarks,
                    });
                }
            }
        }
    }

    Ok(non_max_suppression(candidates, 0.35))
}

fn detect_scrfd(
    session: &mut Session,
    image: &RgbImage,
    threshold: f32,
) -> Result<Vec<DetectedFace>, FaceRecognitionError> {
    let input_size = 640u32;
    let (orig_w, orig_h) = image.dimensions();
    let scale = (input_size as f32 / orig_w as f32).min(input_size as f32 / orig_h as f32);
    let new_w = ((orig_w as f32 * scale).round() as u32).clamp(1, input_size);
    let new_h = ((orig_h as f32 * scale).round() as u32).clamp(1, input_size);

    let resized = DynamicImage::ImageRgb8(image.clone())
        .resize_exact(new_w, new_h, FilterType::Triangle)
        .to_rgb8();

    let mut tensor = Array4::<f32>::zeros((1, 3, input_size as usize, input_size as usize));
    for y in 0..new_h as usize {
        for x in 0..new_w as usize {
            let p = resized.get_pixel(x as u32, y as u32);
            tensor[[0, 0, y, x]] = (f32::from(p[0]) - 127.5) / 128.0;
            tensor[[0, 1, y, x]] = (f32::from(p[1]) - 127.5) / 128.0;
            tensor[[0, 2, y, x]] = (f32::from(p[2]) - 127.5) / 128.0;
        }
    }

    let input_ref = TensorRef::from_array_view(&tensor)
        .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;
    let outputs = session
        .run(ort::inputs![input_ref])
        .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;

    let strides = [8usize, 16, 32];
    let num_anchors = 2usize;
    let mut candidates = Vec::new();

    // Standard SCRFD 9 outputs: scores(3), bboxes(3), kps(3)
    if outputs.len() >= 9 {
        for (idx, &stride) in strides.iter().enumerate() {
            let (_, score_data) = outputs[idx]
                .try_extract_tensor::<f32>()
                .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;
            let (_, bbox_data) = outputs[idx + 3]
                .try_extract_tensor::<f32>()
                .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;
            let (_, kps_data) = outputs[idx + 6]
                .try_extract_tensor::<f32>()
                .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;

            let grid = (input_size as usize) / stride;
            for r in 0..grid {
                for c in 0..grid {
                    for a in 0..num_anchors {
                        let i = (r * grid + c) * num_anchors + a;
                        if i >= score_data.len() {
                            continue;
                        }
                        let score = score_data[i];
                        if score < threshold {
                            continue;
                        }
                        let anchor_x = (c * stride) as f32;
                        let anchor_y = (r * stride) as f32;

                        let b = i * 4;
                        let x1 = (anchor_x - bbox_data[b] * stride as f32) / scale;
                        let y1 = (anchor_y - bbox_data[b + 1] * stride as f32) / scale;
                        let x2 = (anchor_x + bbox_data[b + 2] * stride as f32) / scale;
                        let y2 = (anchor_y + bbox_data[b + 3] * stride as f32) / scale;

                        let k = i * 10;
                        let mut landmarks = [(0.0_f32, 0.0_f32); 5];
                        for lm in 0..5 {
                            let lx = (anchor_x + kps_data[k + lm * 2] * stride as f32) / scale;
                            let ly = (anchor_y + kps_data[k + lm * 2 + 1] * stride as f32) / scale;
                            landmarks[lm] = (lx, ly);
                        }

                        candidates.push(DetectedFace {
                            bbox: BoundingBox {
                                x: x1.max(0.0),
                                y: y1.max(0.0),
                                width: (x2 - x1).max(1.0),
                                height: (y2 - y1).max(1.0),
                            },
                            score,
                            landmarks,
                        });
                    }
                }
            }
        }
    }

    Ok(non_max_suppression(candidates, 0.4))
}

fn extract_embedding(
    session: &mut Session,
    aligned_112: &RgbImage,
    backend: ModelBackend,
) -> Result<Vec<f32>, FaceRecognitionError> {
    let mut tensor = Array4::<f32>::zeros((1, 3, 112, 112));
    for y in 0..112usize {
        for x in 0..112usize {
            let p = aligned_112.get_pixel(x as u32, y as u32);
            match backend {
                ModelBackend::YunetSface => {
                    // OpenCV Zoo SFace expects RGB in [0, 255] (normalization is inside the graph)
                    tensor[[0, 0, y, x]] = f32::from(p[0]);
                    tensor[[0, 1, y, x]] = f32::from(p[1]);
                    tensor[[0, 2, y, x]] = f32::from(p[2]);
                }
                ModelBackend::ScrfdArcface => {
                    // ArcFace expects RGB normalized via (v - 127.5) / 127.5
                    tensor[[0, 0, y, x]] = (f32::from(p[0]) - 127.5) / 127.5;
                    tensor[[0, 1, y, x]] = (f32::from(p[1]) - 127.5) / 127.5;
                    tensor[[0, 2, y, x]] = (f32::from(p[2]) - 127.5) / 127.5;
                }
            }
        }
    }

    let input_ref = TensorRef::from_array_view(&tensor)
        .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;
    let outputs = session
        .run(ort::inputs![input_ref])
        .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;

    let (_, data) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| FaceRecognitionError::InferenceFailed(e.to_string()))?;

    let normalized = l2_normalize(data);
    if normalized.is_empty() {
        return Err(FaceRecognitionError::InferenceFailed(
            "Model menghasilkan embedding kosong.".to_owned(),
        ));
    }

    Ok(normalized)
}

pub fn non_max_suppression(mut boxes: Vec<DetectedFace>, iou_threshold: f32) -> Vec<DetectedFace> {
    boxes.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut kept: Vec<DetectedFace> = Vec::new();

    for candidate in boxes {
        let overlaps = kept
            .iter()
            .any(|existing| bbox_iou(&existing.bbox, &candidate.bbox) > iou_threshold);
        if !overlaps {
            kept.push(candidate);
        }
    }

    kept
}

pub fn bbox_iou(a: &BoundingBox, b: &BoundingBox) -> f32 {
    let x1 = a.x.max(b.x);
    let y1 = a.y.max(b.y);
    let x2 = (a.x + a.width).min(b.x + b.width);
    let y2 = (a.y + a.height).min(b.y + b.height);

    let inter_w = (x2 - x1).max(0.0);
    let inter_h = (y2 - y1).max(0.0);
    let inter = inter_w * inter_h;
    let union = a.width * a.height + b.width * b.height - inter;

    if union <= 1e-6 {
        0.0
    } else {
        inter / union
    }
}

pub fn l2_normalize(vector: &[f32]) -> Vec<f32> {
    let norm = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm <= 1e-12 {
        return vec![0.0; vector.len()];
    }
    vector.iter().map(|v| v / norm).collect()
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return -1.0;
    }

    let mut dot = 0.0_f32;
    let mut norm_a = 0.0_f32;
    let mut norm_b = 0.0_f32;

    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += x * y;
        norm_a += x * x;
        norm_b += y * y;
    }

    let denom = norm_a.sqrt() * norm_b.sqrt();
    if denom <= 1e-12 {
        -1.0
    } else {
        (dot / denom).clamp(-1.0, 1.0)
    }
}

pub fn compute_centroid(embeddings: &[Vec<f32>]) -> Option<Vec<f32>> {
    let first = embeddings.first()?;
    let dim = first.len();
    if dim == 0 || embeddings.iter().any(|e| e.len() != dim) {
        return None;
    }

    let mut sum = vec![0.0_f32; dim];
    for emb in embeddings {
        let normalized = l2_normalize(emb);
        for (acc, v) in sum.iter_mut().zip(normalized.iter()) {
            *acc += *v;
        }
    }

    let count = embeddings.len() as f32;
    for v in &mut sum {
        *v /= count;
    }

    Some(l2_normalize(&sum))
}

#[derive(Debug, Clone)]
pub struct MatchCandidate<'a> {
    pub user_id: i64,
    pub model_version: &'a str,
    pub embedding: &'a [f32],
}

#[derive(Debug, Clone)]
pub struct FaceMatch {
    pub user_id: i64,
    pub similarity: f64,
}

pub fn find_best_match(
    probe: &[f32],
    probe_model_version: &str,
    candidates: &[MatchCandidate<'_>],
    threshold: f64,
) -> Option<FaceMatch> {
    let mut best: Option<FaceMatch> = None;

    for candidate in candidates {
        if candidate.model_version != probe_model_version {
            continue;
        }
        if candidate.embedding.len() != probe.len() {
            continue;
        }
        let sim = f64::from(cosine_similarity(probe, candidate.embedding));
        if sim >= threshold {
            let is_better = best.as_ref().is_none_or(|prev| sim > prev.similarity);
            if is_better {
                best = Some(FaceMatch {
                    user_id: candidate.user_id,
                    similarity: sim,
                });
            }
        }
    }

    best
}
