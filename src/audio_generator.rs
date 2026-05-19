use crate::models::{AppError, AppResult, AudioGenerator, ElevenLabsRequest, VoiceSettings};
use tokio_retry::{strategy::ExponentialBackoff, Retry};
use tracing::{debug, error, info};

#[derive(Clone)]
pub struct ElevenLabsClient {
    http_client: reqwest::Client,
    api_key: String,
}

impl ElevenLabsClient {
    pub fn new(api_key: String) -> Self {
        Self {
            http_client: reqwest::Client::new(),
            api_key,
        }
    }

    /// Синтезувати мовлення українською через ElevenLabs
    pub async fn generate_audio(&self, text: &str, voice_id: &str) -> AppResult<Vec<u8>> {
        info!("Генерація аудіо для: {} (voice_id: {})", text.len(), voice_id);

        // Retry стратегія: експоненціальний backoff 3 спроби
        let retry_strategy = ExponentialBackoff::from_millis(100)
            .take(3);

        let result = Retry::spawn(retry_strategy, || async {
            self.generate_audio_internal(text, voice_id).await
        })
        .await?;

        info!("Аудіо успішно згенеровано: {} байт", result.len());
        Ok(result)
    }

    async fn generate_audio_internal(&self, text: &str, voice_id: &str) -> AppResult<Vec<u8>> {
        let request = ElevenLabsRequest {
            text: text.to_string(),
            model_id: "eleven_multilingual_v2".to_string(),
            voice_settings: VoiceSettings {
                stability: 0.5,
                similarity_boost: 0.75,
            },
        };

        let url = format!(
            "https://api.elevenlabs.io/v1/text-to-speech/{}",
            voice_id
        );

        debug!("ElevenLabs запит: {}", url);

        let response = self
            .http_client
            .post(&url)
            .bearer_auth(&self.api_key)
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await?;

        let status = response.status();

        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            error!("ElevenLabs API помилка: {} - {}", status, error_text);
            return Err(AppError::TaskError(format!(
                "ElevenLabs API помилка: {}",
                status
            )));
        }

        let audio_bytes = response.bytes().await?.to_vec();
        Ok(audio_bytes)
    }
}

#[async_trait::async_trait]
impl AudioGenerator for ElevenLabsClient {
    async fn generate_audio(&self, text: &str, voice_id: &str) -> AppResult<Vec<u8>> {
        self.generate_audio(text, voice_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let client = ElevenLabsClient::new("test_key".to_string());
        assert_eq!(client.api_key, "test_key");
    }

    #[test]
    fn test_request_serialization() {
        let req = ElevenLabsRequest {
            text: "Test text".to_string(),
            model_id: "eleven_multilingual_v2".to_string(),
            voice_settings: VoiceSettings {
                stability: 0.5,
                similarity_boost: 0.75,
            },
        };

        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("Test text"));
        assert!(json.contains("eleven_multilingual_v2"));
    }

    #[tokio::test]
    async fn test_voice_settings() {
        let settings = VoiceSettings {
            stability: 0.5,
            similarity_boost: 0.75,
        };
        assert_eq!(settings.stability, 0.5);
    }
}
