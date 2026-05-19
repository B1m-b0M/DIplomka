use crate::models::{AppError, AppResult, GptStoryboardResponse, LlmClient, Scene};
use serde_json::{json, Value};
use tracing::{debug, error, info};

pub struct OpenAiClient {
    http_client: reqwest::Client,
    api_key: String,
    model: String,
}

impl OpenAiClient {
    pub fn new(api_key: String, model: String) -> Self {
        Self {
            http_client: reqwest::Client::new(),
            api_key,
            model,
        }
    }

    /// Генерувати розкадровку через OpenAI GPT-4o з JSON mode
    pub async fn generate_storyboard(&self, prompt: &str) -> AppResult<Vec<Scene>> {
        info!("Запит до GPT-4o для генерації розкадровки");

        let request_body = json!({
            "model": self.model,
            "messages": [
                {
                    "role": "user",
                    "content": self.build_system_prompt(prompt)
                }
            ],
            "response_format": {
                "type": "json_schema",
                "json_schema": {
                    "name": "Storyboard",
                    "schema": {
                        "type": "object",
                        "properties": {
                            "scenes": {
                                "type": "array",
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "index": { "type": "integer" },
                                        "narration_text": { "type": "string" },
                                        "image_prompt": { "type": "string" },
                                        "description": { "type": "string" }
                                    },
                                    "required": ["index", "narration_text", "image_prompt", "description"]
                                }
                            }
                        },
                        "required": ["scenes"]
                    }
                }
            },
            "temperature": 0.7,
            "max_tokens": 2048
        });

        let response = self
            .http_client
            .post("https://api.openai.com/v1/chat/completions")
            .bearer_auth(&self.api_key)
            .json(&request_body)
            .send()
            .await?;

        let status = response.status();
        let body: Value = response.json().await?;

        if !status.is_success() {
            let error_msg = body
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .unwrap_or("Unknown error");
            error!("OpenAI API помилка: {}", error_msg);
            return Err(AppError::ParseError(format!(
                "OpenAI API помилка: {}",
                error_msg
            )));
        }

        debug!("OpenAI відповідь: {:?}", body);

        let content = body
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .ok_or_else(|| AppError::ParseError("Invalid OpenAI response format".to_string()))?;

        let storyboard: GptStoryboardResponse = serde_json::from_str(content)
            .map_err(|e| AppError::ParseError(format!("Failed to parse storyboard: {}", e)))?;

        info!("Розкадровка згенерована: {} сцен", storyboard.scenes.len());

        if storyboard.scenes.is_empty() {
            return Err(AppError::ValidationError(
                "Розкадровка не містить жодної сцени".to_string(),
            ));
        }

        if storyboard.scenes.len() > 10 {
            return Err(AppError::ValidationError(
                "Занадто багато сцен (max 10)".to_string(),
            ));
        }

        Ok(storyboard.scenes)
    }

    fn build_system_prompt(&self, user_prompt: &str) -> String {
        format!(
            r#"You are a professional video scriptwriter. 
Your task is to create a concise storyboard for a short video (up to 60 seconds) based on the following description.

Instructions:
1. Break the description into 3-10 scenes
2. Each scene must have:
   - index: scene number (1-based)
   - narration_text: dialogue or narration for this scene (in Ukrainian)
   - image_prompt: detailed visual description in English (include style, camera angle, lighting)
   - description: brief scene description in Ukrainian

3. Image prompts must include:
   - Visual style (e.g., "cinematic photography")
   - Camera angle (e.g., "wide shot", "close-up")
   - Lighting (e.g., "golden hour", "soft light")
   - Negative aspects to avoid

4. Total video duration should be ~60 seconds

Description: {}

Return ONLY valid JSON with no additional text."#,
            user_prompt
        )
    }
}

#[async_trait::async_trait]
impl LlmClient for OpenAiClient {
    async fn generate_storyboard(&self, prompt: &str) -> AppResult<Vec<Scene>> {
        self.generate_storyboard(prompt).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_prompt_building() {
        let client = OpenAiClient::new("test_key".to_string(), "gpt-4o".to_string());
        let prompt = "Test prompt";
        let system_prompt = client.build_system_prompt(prompt);
        assert!(system_prompt.contains("Test prompt"));
        assert!(system_prompt.contains("Ukrainian"));
    }

    #[test]
    fn test_client_creation() {
        let client = OpenAiClient::new("test_key".to_string(), "gpt-4o".to_string());
        assert_eq!(client.api_key, "test_key");
        assert_eq!(client.model, "gpt-4o");
    }
}
