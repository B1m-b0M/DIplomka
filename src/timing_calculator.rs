use crate::models::{AppError, AppResult, TimingCalculator};
use serde_json::Value;
use std::process::Command;
use tracing::{debug, error, info};

pub struct FfprobeTimingCalculator;

impl FfprobeTimingCalculator {
    pub fn new() -> Self {
        Self
    }

    /// Отримати тривалість аудіо файлу через ffprobe (JSON mode)
    pub async fn get_duration(&self, audio_path: &str) -> AppResult<f64> {
        info!("Розраховуємо тривалість для: {}", audio_path);

        // Перевірити наявність ffprobe в PATH
        let output = Command::new("ffprobe")
            .arg("-v")
            .arg("quiet")
            .arg("-print_format")
            .arg("json")
            .arg("-show_format")
            .arg(audio_path)
            .output()
            .map_err(|e| {
                error!("ffprobe не знайдений або помилка: {}", e);
                AppError::RenderError("ffprobe не знайдений в PATH".to_string())
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            error!("ffprobe помилка: {}", stderr);
            return Err(AppError::RenderError(format!(
                "ffprobe помилка: {}",
                stderr
            )));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        debug!("ffprobe вихід: {}", stdout);

        let json: Value = serde_json::from_str(&stdout)
            .map_err(|e| AppError::ParseError(format!("ffprobe JSON parse error: {}", e)))?;

        let duration_str = json
            .get("format")
            .and_then(|f| f.get("duration"))
            .and_then(|d| d.as_str())
            .ok_or_else(|| AppError::ParseError("Duration not found in ffprobe output".to_string()))?;

        let duration: f64 = duration_str.parse()
            .map_err(|e| AppError::ParseError(format!("Failed to parse duration: {}", e)))?;

        info!("Тривалість: {:.2}s", duration);
        Ok(duration)
    }
}

#[async_trait::async_trait]
impl TimingCalculator for FfprobeTimingCalculator {
    async fn get_duration(&self, audio_path: &str) -> AppResult<f64> {
        self.get_duration(audio_path).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculator_creation() {
        let calc = FfprobeTimingCalculator::new();
        let _ = calc; // Use the value to avoid unused variable warning
    }

    #[test]
    fn test_default_impl() {
        let calc = FfprobeTimingCalculator::new();
        assert_eq!(std::mem::size_of_val(&calc), 0); // Zero-sized type
    }
}
