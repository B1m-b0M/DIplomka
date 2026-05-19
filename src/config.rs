use crate::models::AppResult;
use std::path::PathBuf;

/// Конфіг програми, завантажений з .env
#[derive(Debug, Clone)]
pub struct Config {
    pub openai_api_key: String,
    pub openai_model: String,
    pub elevenlabs_api_key: String,
    pub elevenlabs_voice_id: String,
    pub stability_api_key: String,
    #[allow(dead_code)]
    pub output_dir: PathBuf,
}

impl Config {
    /// Завантажити конфіг з .env файлу та системного оточення
    pub fn from_env() -> AppResult<Self> {
        dotenv::dotenv().ok();

        let output_dir = PathBuf::from(
            std::env::var("OUTPUT_DIR").unwrap_or_else(|_| "./output".to_string())
        );
        
        // Створити output та tmp каталоги якщо їх нема
        std::fs::create_dir_all(&output_dir)
            .map_err(|e| crate::models::AppError::ConfigError(e.to_string()))?;
        
        let tmp_dir = PathBuf::from("./tmp");
        std::fs::create_dir_all(&tmp_dir)
            .map_err(|e| crate::models::AppError::ConfigError(e.to_string()))?;

        Ok(Self {
            openai_api_key: std::env::var("OPENAI_API_KEY")
                .map_err(|_| crate::models::AppError::ConfigError(
                    "OPENAI_API_KEY не встановлено".to_string()
                ))?,
            
            openai_model: std::env::var("OPENAI_MODEL")
                .unwrap_or_else(|_| "gpt-4o".to_string()),
            
            elevenlabs_api_key: std::env::var("ELEVENLABS_API_KEY")
                .map_err(|_| crate::models::AppError::ConfigError(
                    "ELEVENLABS_API_KEY не встановлено".to_string()
                ))?,
            
            elevenlabs_voice_id: std::env::var("ELEVENLABS_VOICE_ID")
                .map_err(|_| crate::models::AppError::ConfigError(
                    "ELEVENLABS_VOICE_ID не встановлено".to_string()
                ))?,
            
            stability_api_key: std::env::var("STABILITY_API_KEY")
                .map_err(|_| crate::models::AppError::ConfigError(
                    "STABILITY_API_KEY не встановлено".to_string()
                ))?,
            
            output_dir,
        })
    }

    pub fn tmp_dir(&self) -> PathBuf {
        PathBuf::from("./tmp")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tmp_dir() {
        let config = Config {
            openai_api_key: "test".to_string(),
            openai_model: "gpt-4o".to_string(),
            elevenlabs_api_key: "test".to_string(),
            elevenlabs_voice_id: "test".to_string(),
            stability_api_key: "test".to_string(),
            output_dir: PathBuf::from("./output"),
        };
        assert_eq!(config.tmp_dir(), PathBuf::from("./tmp"));
    }
}
