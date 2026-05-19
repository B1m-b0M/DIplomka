use crate::models::{AppError, AppResult, TimedAsset};
use std::path::PathBuf;
use std::process::Command;
use tracing::{debug, error, info};

pub struct FfmpegRenderEngine;

impl FfmpegRenderEngine {
    pub fn new() -> Self {
        Self
    }

    /// Перевірити наявність FFmpeg та ffprobe у PATH
    pub fn verify_ffmpeg_available() -> AppResult<()> {
        info!("Перевіряємо наявність FFmpeg...");

        let ffmpeg_check = Command::new("ffmpeg")
            .arg("-version")
            .output()
            .map_err(|_| AppError::RenderError("FFmpeg не знайдений в PATH".to_string()))?;

        if !ffmpeg_check.status.success() {
            return Err(AppError::RenderError("FFmpeg не доступний".to_string()));
        }

        let ffprobe_check = Command::new("ffprobe")
            .arg("-version")
            .output()
            .map_err(|_| AppError::RenderError("ffprobe не знайдений в PATH".to_string()))?;

        if !ffprobe_check.status.success() {
            return Err(AppError::RenderError("ffprobe не доступний".to_string()));
        }

        info!("FFmpeg і ffprobe доступні");
        Ok(())
    }

    /// Зібрати финальне відео з тайма контенту
    pub async fn render_video(
        &self,
        scenes: &[TimedAsset],
        output_path: &PathBuf,
    ) -> AppResult<()> {
        info!(
            "Починаємо рендеринг відео: {} сцен -> {}",
            scenes.len(),
            output_path.display()
        );

        // Крок 1: Звести аудіо разом у concat_list.txt
        let concat_list_path = PathBuf::from("./tmp/concat_list.txt");
        self.create_concat_list(scenes, &concat_list_path).await?;

        // Крок 2: Об'єднати всі MP3 в один файл
        let merged_audio_path = PathBuf::from("./tmp/merged_audio.mp3");
        self.concat_audio_files(&concat_list_path, &merged_audio_path).await?;

        // Крок 3: Створити фільтр граф для синхронізації зображень
        let filter_graph = self.build_filter_graph(scenes);

        // Крок 4: Рендерити финальне відео з H.264/AAC
        self.render_final_video(scenes, &merged_audio_path, &filter_graph, output_path)
            .await?;

        info!("Рендеринг завершено: {}", output_path.display());

        // Крок 5: Видалити тимчасові файли
        self.cleanup_temp_files(scenes, &concat_list_path, &merged_audio_path)
            .await?;

        Ok(())
    }

    async fn create_concat_list(
        &self,
        scenes: &[TimedAsset],
        concat_list_path: &PathBuf,
    ) -> AppResult<()> {
        info!("Створюємо concat_list.txt");

        let mut concat_content = String::new();
        for scene in scenes {
            let audio_path = scene.audio_path.to_string_lossy().replace('\\', "/");
            concat_content.push_str(&format!(
                "file '{}'\n",
                audio_path
            ));
        }

        std::fs::write(concat_list_path, &concat_content)
            .map_err(|e| AppError::IoError(e))?;

        debug!("concat_list.txt:\n{}", concat_content);
        Ok(())
    }

    async fn concat_audio_files(
        &self,
        concat_list_path: &PathBuf,
        output_path: &PathBuf,
    ) -> AppResult<()> {
        info!("Об'єднуємо аудіо файли...");

        let concat_list_str = concat_list_path.to_string_lossy();
        let output_str = output_path.to_string_lossy();

        let output = Command::new("ffmpeg")
            .arg("-y")
            .arg("-f")
            .arg("concat")
            .arg("-safe")
            .arg("0")
            .arg("-i")
            .arg(concat_list_str.as_ref())
            .arg("-c")
            .arg("copy")
            .arg(output_str.as_ref())
            .output()
            .map_err(|e| AppError::RenderError(format!("FFmpeg concat помилка: {}", e)))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            error!("FFmpeg concat помилка: {}", stderr);
            return Err(AppError::RenderError("Не вдалось об'єднати аудіо".to_string()));
        }

        info!("Аудіо успішно об'єднано");
        Ok(())
    }

    fn build_filter_graph(&self, scenes: &[TimedAsset]) -> String {
        let mut filter = String::new();

        for (idx, _scene) in scenes.iter().enumerate() {
            if idx == 0 {
                filter.push_str(&format!(
                    "[{}:v]scale=1920:1080:force_original_aspect_ratio=decrease,pad=1920:1080:(ow-iw)/2:(oh-ih)/2[v{}]",
                    idx, idx
                ));
            } else {
                filter.push(';');
                filter.push_str(&format!(
                    "[{}:v]scale=1920:1080:force_original_aspect_ratio=decrease,pad=1920:1080:(ow-iw)/2:(oh-ih)/2[v{}]",
                    idx, idx
                ));
            }
        }

        filter
    }

    async fn render_final_video(
        &self,
        scenes: &[TimedAsset],
        merged_audio_path: &PathBuf,
        _filter_graph: &str,
        output_path: &PathBuf,
    ) -> AppResult<()> {
        info!("Рендеримо финальне відео...");

        let output_str = output_path.to_string_lossy();
        let merged_audio_str = merged_audio_path.to_string_lossy();

        let mut cmd = Command::new("ffmpeg");
        cmd.arg("-y").arg("-framerate").arg("30");

        // Додаємо всі зображення зі своїми тривалостями
        for (_idx, scene) in scenes.iter().enumerate() {
            let image_path = scene.image_path.to_string_lossy();
            cmd.arg("-i").arg(image_path.as_ref());
        }

        cmd.arg("-i")
            .arg(merged_audio_str.as_ref())
            .arg("-c:v")
            .arg("libx264")
            .arg("-preset")
            .arg("medium")
            .arg("-crf")
            .arg("23")
            .arg("-c:a")
            .arg("aac")
            .arg("-b:a")
            .arg("192k")
            .arg("-movflags")
            .arg("+faststart")
            .arg(output_str.as_ref());

        debug!("FFmpeg команда: {:?}", cmd);

        let output = cmd
            .output()
            .map_err(|e| AppError::RenderError(format!("FFmpeg render помилка: {}", e)))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            error!("FFmpeg render помилка: {}", stderr);
            return Err(AppError::RenderError("Не вдалось рендерити відео".to_string()));
        }

        info!("Відео успішно рендерено");
        Ok(())
    }

    async fn cleanup_temp_files(
        &self,
        scenes: &[TimedAsset],
        concat_list_path: &PathBuf,
        merged_audio_path: &PathBuf,
    ) -> AppResult<()> {
        info!("Видаляємо тимчасові файли...");

        // Видалити основні тимчасові файли
        for scene in scenes {
            if let Err(e) = std::fs::remove_file(&scene.audio_path) {
                debug!("Не вдалось видалити {}: {}", scene.audio_path.display(), e);
            }
            if let Err(e) = std::fs::remove_file(&scene.image_path) {
                debug!("Не вдалось видалити {}: {}", scene.image_path.display(), e);
            }
        }

        // Видалити concat_list
        if let Err(e) = std::fs::remove_file(concat_list_path) {
            debug!("Не вдалось видалити concat_list.txt: {}", e);
        }

        // Видалити об'єднане аудіо
        if let Err(e) = std::fs::remove_file(merged_audio_path) {
            debug!("Не вдалось видалити merged_audio.mp3: {}", e);
        }

        // Видалити tmp каталог якщо він порожній
        if let Err(e) = std::fs::remove_dir("./tmp") {
            debug!("Не вдалось видалити ./tmp: {}", e);
        }

        info!("Тимчасові файли видалені");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_engine_creation() {
        let engine = FfmpegRenderEngine::new();
        let _ = engine;
    }

    #[tokio::test]
    async fn test_filter_graph_building() {
        let engine = FfmpegRenderEngine::new();
        let scenes = vec![
            TimedAsset {
                index: 1,
                image_path: PathBuf::from("./tmp/image_1.png"),
                audio_path: PathBuf::from("./tmp/audio_1.mp3"),
                duration: 5.0,
            },
            TimedAsset {
                index: 2,
                image_path: PathBuf::from("./tmp/image_2.png"),
                audio_path: PathBuf::from("./tmp/audio_2.mp3"),
                duration: 5.0,
            },
        ];

        let filter = engine.build_filter_graph(&scenes);
        assert!(filter.contains("scale=1920:1080"));
        assert!(filter.contains("pad=1920:1080"));
    }
}
