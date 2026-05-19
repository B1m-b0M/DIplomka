use crate::models::{AppError, AppResult, ImageGenerator, StabilityRequest};
use tokio_retry::{strategy::ExponentialBackoff, Retry};
use tracing::{debug, error, info};

#[derive(Clone)]
pub struct StabilityAiClient {
    http_client: reqwest::Client,
    api_key: String,
}

impl StabilityAiClient {
    pub fn new(api_key: String) -> Self {
        Self {
            http_client: reqwest::Client::new(),
            api_key,
        }
    }

    /// Генерувати зображення через Stability AI (PNG 1024x576)
    pub async fn generate_image(&self, prompt: &str) -> AppResult<Vec<u8>> {
        info!("Генерація зображення для: {}", prompt.len());

        let retry_strategy = ExponentialBackoff::from_millis(100)
            .take(3);

        let result = Retry::spawn(retry_strategy, || async {
            self.generate_image_internal(prompt).await
        })
        .await?;

        info!("Зображення успішно згенеровано: {} байт", result.len());
        Ok(result)
    }

    async fn generate_image_internal(&self, prompt: &str) -> AppResult<Vec<u8>> {
        let request = StabilityRequest {
            prompt: prompt.to_string(),
            negative_prompt: "blurry, low quality, distorted".to_string(),
            aspect_ratio: "16:9".to_string(),
            output_format: "png".to_string(),
            model: "sd3-medium".to_string(),
        };

        debug!("Stability AI запит: {}", prompt);

        let form = reqwest::multipart::Form::new()
            .text("prompt", request.prompt)
            .text("negative_prompt", request.negative_prompt)
            .text("aspect_ratio", request.aspect_ratio)
            .text("output_format", request.output_format);

        let response = self
            .http_client
            .post("https://api.stability.ai/v2beta/stable-image/generate/core")
            .bearer_auth(&self.api_key)
            .multipart(form)
            .send()
            .await?;

        let status = response.status();

        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            error!("Stability AI API помилка: {} - {}", status, error_text);
            return Err(AppError::TaskError(format!(
                "Stability AI API помилка: {}",
                status
            )));
        }

        let image_bytes = response.bytes().await?.to_vec();

        if image_bytes.is_empty() {
            return Err(AppError::TaskError(
                "Порожня відповідь від Stability AI".to_string(),
            ));
        }

        Ok(image_bytes)
    }
}

#[async_trait::async_trait]
impl ImageGenerator for StabilityAiClient {
    async fn generate_image(&self, prompt: &str) -> AppResult<Vec<u8>> {
        self.generate_image(prompt).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let client = StabilityAiClient::new("test_key".to_string());
        assert_eq!(client.api_key, "test_key");
    }

    #[test]
    fn test_stability_request() {
        let req = StabilityRequest {
            prompt: "A beautiful sunset".to_string(),
            negative_prompt: "blurry, low quality".to_string(),
            aspect_ratio: "16:9".to_string(),
            output_format: "png".to_string(),
            model: "sd3-medium".to_string(),
        };

        assert_eq!(req.aspect_ratio, "16:9");
        assert_eq!(req.output_format, "png");
    }

    #[test]
    fn test_stability_request_default() {
        let req = StabilityRequest::default();
        assert_eq!(req.aspect_ratio, "16:9");
        assert_eq!(req.negative_prompt, "blurry, low quality, distorted");
    }
}
