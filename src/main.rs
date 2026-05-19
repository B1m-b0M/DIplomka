mod audio_generator;
mod config;
mod image_generator;
mod llm_processor;
mod models;
mod render_engine;
mod timing_calculator;

use clap::Parser;
use std::path::PathBuf;
use tokio::task::JoinHandle;
use tracing::info;
use tracing_subscriber;

use audio_generator::ElevenLabsClient;
use config::Config;
use image_generator::StabilityAiClient;
use llm_processor::OpenAiClient;
use models::{AppError, AppResult, MediaAsset, TimedAsset};
use render_engine::FfmpegRenderEngine;
use timing_calculator::FfprobeTimingCalculator;

#[derive(Parser)]
#[command(name = "Video Generator")]
#[command(about = "Генератор коротких відеороликів з текстового опису", long_about = None)]
struct Args {
    /// Текстовий опис для відео
    #[arg(short, long)]
    input: Option<String>,

    /// Шлях до файлу з текстовим описом
    #[arg(short, long)]
    file: Option<PathBuf>,

    /// Шлях до вихідного MP4 файлу
    #[arg(short, long, default_value = "./output/result.mp4")]
    output: PathBuf,
}

#[tokio::main]
async fn main() -> AppResult<()> {
    // Ініціалізація логування
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    info!("=== Video Generator запущений ===");

    // Парсимо аргументи CLI
    let args = Args::parse();

    // Отримуємо текстовий опис
    let description = if let Some(input) = args.input {
        input
    } else if let Some(file_path) = args.file {
        std::fs::read_to_string(&file_path)
            .map_err(|e| AppError::IoError(e))?
    } else {
        return Err(AppError::ValidationError(
            "Необхідно вказати --input або --file".to_string(),
        ));
    };

    // Крок 1: Ініціалізація - зчитуємо конфіг, перевіряємо FFmpeg
    info!("Крок 1: Ініціалізація...");
    let config = Config::from_env()?;
    FfmpegRenderEngine::verify_ffmpeg_available()?;
    info!("✓ Ініціалізація успішна");

    // Крок 2: Семантичне планування - запит до OpenAI
    info!("Крок 2: Генерація розкадровки...");
    let llm_client = OpenAiClient::new(
        config.openai_api_key.clone(),
        config.openai_model.clone(),
    );
    let scenes = llm_client.generate_storyboard(&description).await?;
    info!("✓ Розкадровка готова: {} сцен", scenes.len());

    // Крок 3: Паралельна генерація аудіо + зображень
    info!("Крок 3: Генерація медіа-активів...");
    let audio_client = ElevenLabsClient::new(config.elevenlabs_api_key.clone());
    let image_client = StabilityAiClient::new(config.stability_api_key.clone());

    let mut tasks: Vec<JoinHandle<AppResult<MediaAsset>>> = Vec::new();

    for scene in &scenes {
        let audio_client = audio_client.clone();
        let image_client = image_client.clone();
        let narration = scene.narration_text.clone();
        let image_prompt = scene.image_prompt.clone();
        let index = scene.index;
        let voice_id = config.elevenlabs_voice_id.clone();

        let task = tokio::spawn(async move {
            info!("  Генерація сцени {}...", index);

            // Паралельно генеруємо аудіо та зображення
            let (audio_result, image_result) = tokio::join!(
                audio_client.generate_audio(&narration, &voice_id),
                image_client.generate_image(&image_prompt)
            );

            let audio_bytes = audio_result?;
            let image_bytes = image_result?;

            Ok(MediaAsset {
                index,
                audio_bytes,
                image_bytes,
            })
        });

        tasks.push(task);
    }

    // Чекаємо всі задачі завершитися
    let media_assets = futures::future::try_join_all(tasks).await
        .map_err(|e| AppError::TaskError(format!("Task join error: {}", e)))?
        .into_iter()
        .collect::<AppResult<Vec<_>>>()?;

    info!("✓ Медіа-активи успішно згенеровані");

    // Крок 4: Збереження асетів у ./tmp/
    info!("Крок 4: Збереження асетів...");
    let mut timed_assets = Vec::new();

    for asset in media_assets {
        let audio_path = config.tmp_dir().join(format!("audio_{}.mp3", asset.index));
        let image_path = config.tmp_dir().join(format!("image_{}.png", asset.index));

        std::fs::write(&audio_path, &asset.audio_bytes)?;
        std::fs::write(&image_path, &asset.image_bytes)?;

        info!(
            "  ✓ Сцена {}: {}",
            asset.index,
            audio_path.display()
        );

        timed_assets.push(TimedAsset {
            index: asset.index,
            audio_path,
            image_path,
            duration: 0.0, // Заповнимо нижче
        });
    }

    info!("✓ Активи збережені");

    // Крок 5: Розрахунок таймінгів через ffprobe
    info!("Крок 5: Розрахунок тривалостей...");
    let timing_calculator = FfprobeTimingCalculator::new();
    let mut final_assets = Vec::new();

    for mut asset in timed_assets {
        let duration = timing_calculator
            .get_duration(asset.audio_path.to_str().unwrap())
            .await?;

        asset.duration = duration;
        info!(
            "  ✓ Сцена {}: {:.2}s",
            asset.index, duration
        );

        final_assets.push(asset);
    }

    info!("✓ Тривалості розраховані");

    // Крок 6-7: Zlиття та фінальний рендеринг
    info!("Крок 6-7: Рендеринг відео...");
    let render_engine = FfmpegRenderEngine::new();
    render_engine.render_video(&final_assets, &args.output).await?;

    info!("✓ Відео готово: {}", args.output.display());
    info!("=== Успішно завершено ===");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_args_parsing() {
        let args = Args::try_parse_from(vec!["prog", "--input", "Test"]);
        assert!(args.is_ok());

        let args = args.unwrap();
        assert_eq!(args.input, Some("Test".to_string()));
    }
}
