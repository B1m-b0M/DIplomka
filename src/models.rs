use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Структура однієї сцени з розкадровки
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Scene {
    pub index: u32,
    pub narration_text: String,
    pub image_prompt: String,
    pub description: String,
}

/// Генеровані медіа-активи для однієї сцени (аудіо + зображення)
#[derive(Debug)]
pub struct MediaAsset {
    pub index: u32,
    pub audio_bytes: Vec<u8>,
    pub image_bytes: Vec<u8>,
}

/// Медіа з відомою тривалістю та шляхами до файлів
#[derive(Debug, Clone)]
pub struct TimedAsset {
    pub index: u32,
    pub image_path: PathBuf,
    pub audio_path: PathBuf,
    pub duration: f64,
}

/// Глобальна помилка застосунку
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("HTTP error: {0}")]
    HttpError(#[from] reqwest::Error),
    
    #[error("Parse error: {0}")]
    ParseError(String),
    
    #[error("Validation error: {0}")]
    ValidationError(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    
    #[error("Task error: {0}")]
    TaskError(String),
    
    #[error("Render error: {0}")]
    RenderError(String),
    
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
    
    #[error("Configuration error: {0}")]
    ConfigError(String),
}

impl AppError {
    #[allow(dead_code)]
    pub fn is_retryable(&self) -> bool {
        matches!(self, AppError::HttpError(_) | AppError::TaskError(_))
    }
}

/// Результат операції
pub type AppResult<T> = Result<T, AppError>;

/// Конфіг GPT-4o модель відповідь з розкадровкою
#[derive(Debug, Deserialize, Serialize)]
pub struct GptStoryboardResponse {
    pub scenes: Vec<Scene>,
}

/// ElevenLabs API відповідь для генерації голосу
#[derive(Debug, Serialize)]
pub struct ElevenLabsRequest {
    pub text: String,
    pub model_id: String,
    pub voice_settings: VoiceSettings,
}

#[derive(Debug, Serialize)]
pub struct VoiceSettings {
    pub stability: f32,
    pub similarity_boost: f32,
}

/// Stability AI запит для генерації зображень
#[derive(Debug)]
pub struct StabilityRequest {
    pub prompt: String,
    pub negative_prompt: String,
    pub aspect_ratio: String,
    pub output_format: String,
    #[allow(dead_code)]
    pub model: String,
}

impl Default for StabilityRequest {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            negative_prompt: "blurry, low quality, distorted".to_string(),
            aspect_ratio: "16:9".to_string(),
            output_format: "png".to_string(),
            model: "sd3-medium".to_string(),
        }
    }
}

/// Трейт для мок-тестування
#[allow(dead_code)]
#[async_trait::async_trait]
pub trait LlmClient: Send + Sync {
    async fn generate_storyboard(&self, prompt: &str) -> AppResult<Vec<Scene>>;
}

#[allow(dead_code)]
#[async_trait::async_trait]
pub trait AudioGenerator: Send + Sync {
    async fn generate_audio(&self, text: &str, voice_id: &str) -> AppResult<Vec<u8>>;
}

#[allow(dead_code)]
#[async_trait::async_trait]
pub trait ImageGenerator: Send + Sync {
    async fn generate_image(&self, prompt: &str) -> AppResult<Vec<u8>>;
}

#[allow(dead_code)]
#[async_trait::async_trait]
pub trait TimingCalculator: Send + Sync {
    async fn get_duration(&self, audio_path: &str) -> AppResult<f64>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scene_creation() {
        let scene = Scene {
            index: 1,
            narration_text: "Test narration".to_string(),
            image_prompt: "A test image".to_string(),
            description: "Test scene".to_string(),
        };
        assert_eq!(scene.index, 1);
    }

    #[test]
    fn test_app_error_retryable() {
        let err: AppError = AppError::TaskError("test".to_string());
        assert!(err.is_retryable());
        
        let err: AppError = AppError::ValidationError("test".to_string());
        assert!(!err.is_retryable());
    }

    #[test]
    fn test_stability_request_default() {
        let req = StabilityRequest::default();
        assert_eq!(req.aspect_ratio, "16:9");
        assert_eq!(req.output_format, "png");
    }
}
