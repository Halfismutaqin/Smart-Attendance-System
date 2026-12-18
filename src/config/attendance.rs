use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct AttendanceConfig {
    #[env("FACE_MODEL_BACKEND", default = "yunet_sface")]
    pub face_model_backend: String,

    #[env("FACE_MODEL_VERSION", default = "yunet_2023mar+sface_2021dec:v1")]
    pub face_model_version: String,

    #[env(
        "FACE_DETECTOR_MODEL_PATH",
        default = "storage/models/face_detection_yunet_2023mar.onnx"
    )]
    pub face_detector_model_path: String,

    #[env(
        "FACE_RECOGNIZER_MODEL_PATH",
        default = "storage/models/face_recognition_sface_2021dec.onnx"
    )]
    pub face_recognizer_model_path: String,

    #[env("ORT_DYLIB_PATH")]
    pub ort_dylib_path: Option<String>,

    #[env("FACE_SIMILARITY_THRESHOLD", default = 0.40)]
    pub face_similarity_threshold: f64,

    #[env("FACE_DETECTION_THRESHOLD", default = 0.65)]
    pub face_detection_threshold: f64,

    #[env("FACE_MAX_CONCURRENCY", default = 4)]
    pub face_max_concurrency: usize,

    #[env("ATTENDANCE_TIMEZONE", default = "Asia/Jakarta")]
    pub timezone: String,

    #[env("DEVICE_REPLAY_WINDOW_SECONDS", default = 300)]
    pub device_replay_window_seconds: i64,
}
