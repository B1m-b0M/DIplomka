# ARCHITECTURE.md - Архітектура Video Generator

## 📐 Загальна архітектура

```
┌─────────────────────────────────────────────────────────────┐
│                    CLI Interface (clap)                     │
│                    main.rs::Args::parse()                   │
└────────────────────────┬────────────────────────────────────┘
                         │
         ┌───────────────┴────────────────┐
         ▼                                ▼
    ┌─────────────┐              ┌─────────────────────┐
    │  --input    │              │  --file             │
    │  "текст"    │              │  input.txt          │
    └─────────────┘              └─────────────────────┘
         │                                │
         └────────────────┬───────────────┘
                          ▼
            ┌─────────────────────────────┐
            │  Step 1: Initialization     │
            │  - Config::from_env()       │
            │  - FFmpeg Verification      │
            └──────────────┬──────────────┘
                          ▼
            ┌─────────────────────────────┐
            │  Step 2: LLM Processing     │
            │  - OpenAiClient::           │
            │    generate_storyboard()    │
            │  - Output: Vec<Scene>       │
            └──────────────┬──────────────┘
                          ▼
            ┌─────────────────────────────┐
            │  Step 3: Parallel Media Gen │
            │  tokio::spawn x N scenes    │
            │  - ElevenLabs (audio)       │
            │  - Stability AI (image)     │
            │  - Output: Vec<MediaAsset>  │
            └──────────────┬──────────────┘
                          ▼
            ┌─────────────────────────────┐
            │  Step 4: Save to ./tmp/     │
            │  - audio_N.mp3              │
            │  - image_N.png              │
            └──────────────┬──────────────┘
                          ▼
            ┌─────────────────────────────┐
            │  Step 5: Timing calculation │
            │  - ffprobe for duration     │
            │  - Output: Vec<TimedAsset>  │
            └──────────────┬──────────────┘
                          ▼
            ┌─────────────────────────────┐
            │  Step 6: Audio Concat       │
            │  - FFmpeg concat protocol   │
            │  - Output: merged_audio.mp3 │
            └──────────────┬──────────────┘
                          ▼
            ┌─────────────────────────────┐
            │  Step 7: Final Rendering    │
            │  - FFmpeg composite         │
            │  - Output: result.mp4       │
            │  - Cleanup ./tmp/           │
            └─────────────────────────────┘
```

## 🗂️ Модулі та їх функції

### `models.rs` - Структури даних та трейти

```rust
pub struct Scene {           // Одна сцена розкадровки
    pub index: u32,
    pub narration_text: String,  // Текст мовлення (українська)
    pub image_prompt: String,    // Опис зображення (англійська)
    pub description: String,     // Опис сцени
}

pub struct MediaAsset {     // Генеровані медіа
    pub index: u32,
    pub audio_bytes: Vec<u8>,   // MP3 файл в байтах
    pub image_bytes: Vec<u8>,   // PNG файл в байтах
}

pub struct TimedAsset {     // Медіа з тривалістю
    pub index: u32,
    pub image_path: PathBuf,
    pub audio_path: PathBuf,
    pub duration: f64,      // Тривалість в секундах
}

pub enum AppError {         // Глобальна помилка
    HttpError(reqwest::Error),
    ParseError(String),
    ValidationError(String),
    IoError(std::io::Error),
    TaskError(String),
    RenderError(String),
    SerializationError(serde_json::Error),
    ConfigError(String),
}
```

### `config.rs` - Завантаження конфігурації

- **Завдання**: Зчитування змінних із `.env` та системного оточення
- **Основна функція**: `Config::from_env()`
- **Вихід**: `Config` структура з усіма API ключами та шляхами
- **Вимоги**: Перевірка обов'язкових змінних, створення каталогів

```rust
pub struct Config {
    pub openai_api_key: String,
    pub openai_model: String,      // За замовчуванням "gpt-4o"
    pub elevenlabs_api_key: String,
    pub elevenlabs_voice_id: String,
    pub stability_api_key: String,
    pub output_dir: PathBuf,
}
```

### `llm_processor.rs` - Робота з OpenAI API

- **Клієнт**: `OpenAiClient`
- **Метод**: `generate_storyboard(&self, prompt: &str) -> AppResult<Vec<Scene>>`
- **API**: OpenAI GPT-4o з JSON mode
- **Запит**: Користувацький текст розбивається на 3-10 сцен
- **Вихід**: Vec<Scene> з розкадровкою

**Структура променту**:
```
Ви - професійний сценарист для відео. 
Розбийте опис на 3-10 сцен.
Кожна сцена повинна мати:
- narration_text: текст мовлення (українська)
- image_prompt: опис для генерації (англійська з стилем + ракурсом + освітленням)
```

### `audio_generator.rs` - Синтез мовлення

- **Клієнт**: `ElevenLabsClient`
- **Метод**: `generate_audio(&self, text: &str, voice_id: &str) -> AppResult<Vec<u8>>`
- **Модель**: `eleven_multilingual_v2`
- **Мова**: Українська
- **Вихід**: MP3 файл в вигляді Vec<u8>
- **Retry**: 3 спроби з exponential backoff

### `image_generator.rs` - Генерація зображень

- **Клієнт**: `StabilityAiClient`
- **Метод**: `generate_image(&self, prompt: &str) -> AppResult<Vec<u8>>`
- **Модель**: `sd3-medium`
- **Параметри**:
  - `aspect_ratio: "16:9"`
  - `output_format: "png"`
  - `negative_prompt: "blurry, low quality, distorted"`
- **Розмір**: 1024x576 пікселів (16:9)
- **Вихід**: PNG файл в вигляді Vec<u8>
- **Retry**: 3 спроби з exponential backoff

### `timing_calculator.rs` - Розрахунок тривалості

- **Клас**: `FfprobeTimingCalculator`
- **Метод**: `get_duration(&self, audio_path: &str) -> AppResult<f64>`
- **Утиліта**: `ffprobe` (системна утиліта)
- **Вихід**: Тривалість аудіо в секундах (f64)
- **Формат**: JSON окончик ffprobe

### `render_engine.rs` - Координація FFmpeg

#### Методи:

1. **`verify_ffmpeg_available()`** - Перевірка наявності FFmpeg/ffprobe в PATH

2. **`render_video(scenes: &[TimedAsset], output: &PathBuf)`** - Оркестрація рендеринга
   - Виклик `create_concat_list()` - створення concat_list.txt
   - Виклик `concat_audio_files()` - об'єднання MP3 файлів
   - Виклик `render_final_video()` - фінальний монтаж MP4
   - Виклик `cleanup_temp_files()` - видалення тимчасових файлів

3. **`create_concat_list()`** - Формування concat_list.txt
   ```
   file 'path/to/audio_1.mp3'
   file 'path/to/audio_2.mp3'
   ...
   ```

4. **`concat_audio_files()`** - FFmpeg concat демультиплексер
   ```bash
   ffmpeg -f concat -safe 0 -i concat_list.txt -c copy merged_audio.mp3
   ```

5. **`build_filter_graph()`** - Побудова фільтр-графіку для масштабування зображень
   ```
   scale=1920:1080:force_original_aspect_ratio=decrease,
   pad=1920:1080:(ow-iw)/2:(oh-ih)/2
   ```

6. **`render_final_video()`** - FFmpeg відео монтаж H.264 + AAC
   ```bash
   ffmpeg -framerate 30 -i image_1.png -i image_2.png ... 
          -i merged_audio.mp3 -c:v libx264 -c:a aac 
          -movflags +faststart result.mp4
   ```

### `main.rs` - Оркестрація та CLI

- **CLI Framework**: Clap 4.x derive макро
- **Аргументи**:
  ```
  --input "текст"          // Текстовий вхід
  --file input.txt         // Вхід з файлу
  --output result.mp4      // (опціонально) Вихідний файл
  ```

- **Оркестрація 7 кроків**:
  1. Ініціалізація - Config + FFmpeg
  2. LLM - розкадровка
  3. Паралельна генерація - tokio::spawn за сценою
  4. Збереження асетів
  5. Розрахунок таймінгів
  6. Об'єднання аудіо
  7. Фінальний рендеринг

## 🔄 Паралелізм та асинхронність

### Токіо Runtime
- Використовується `#[tokio::main]` для запуску асинхронного виконавця
- Режим: `tokio::spawn` для кожної сцени в паралель

### Паралельна генерація медіа
```rust
let tasks: Vec<JoinHandle<AppResult<MediaAsset>>> = scenes
    .iter()
    .map(|scene| {
        tokio::spawn(async move {
            let (audio, image) = tokio::join!(
                audio_client.generate_audio(...),
                image_client.generate_image(...)
            );
            // Усе успішно => MediaAsset
        })
    })
    .collect();

let results = futures::future::try_join_all(tasks).await?;
```

## 🔁 Обробка помилок та повторні спроби

### Retry стратегія
```rust
let retry_strategy = ExponentialBackoff::builder()
    .max_retries(3)          // 3 спроби
    .build_with_max_wait();  // exponential backoff

Retry::spawn(retry_strategy, || async {
    // API запит тут
}).await?
```

### Типи помилок
- `HttpError` - Network помилки (retryable)
- `ParseError` - JSON парсинг (non-retryable)
- `ValidationError` - Бізнес-логіка помилки (non-retryable)
- `TaskError` - Токіо завдання помилки (retryable)
- `RenderError` - FFmpeg помилки (non-retryable)

## 📝 Логування

Використовується `tracing` крейт:
```rust
info!("Крок 1: Ініціалізація...");
debug!("OpenAI запит: {}", url);
error!("FFmpeg помилка: {}", stderr);
```

Конфіг в `main.rs`:
```rust
tracing_subscriber::fmt()
    .with_env_filter(
        tracing_subscriber::EnvFilter::from_default_env()
            .add_directive(tracing::Level::INFO.into())
    )
    .init();
```

## 🗄️ Файловая система

```
./
├── src/                    # Вихідний код
├── target/                 # Побудовані артефакти
├── .env                    # API ключи (не комітувати!)
├── .env.example            # Приклад .env
├── ./output/               # Вихідні MP4 файли
└── ./tmp/                  # Тимчасові файли (видаляються)
    ├── image_1.png
    ├── image_2.png
    ├── audio_1.mp3
    ├── audio_2.mp3
    ├── concat_list.txt
    └── merged_audio.mp3
```

## 🧪 Тестування

### Unit Тести
Кожен модуль містить `#[cfg(test)]` блоки:
- `models::tests` - тести структур даних
- `config::tests` - тести завантаження конфіга
- `llm_processor::tests` - тести системних промптів
- `audio_generator::tests` - тести серіалізації запитів
- `image_generator::tests` - тести стандартних параметрів
- `render_engine::tests` - тести фільтр-графіку

### Мок-об'єкти
Через `async_trait`:
```rust
#[async_trait::async_trait]
pub trait LlmClient: Send + Sync {
    async fn generate_storyboard(&self, prompt: &str) -> AppResult<Vec<Scene>>;
}
```

## 🎯 Вимоги якості

✅ **Модульність** - 8 окремих модулів з чітримо визначеними обов'язками
✅ **Асинхронність** - Токіо для паралельної генерації
✅ **Обробка помилок** - Повторні спроби + структурована обробка
✅ **Безпека** - API ключи только в .env
✅ **Логування** - Всі ключові кроки залогованы
✅ **Тестування** - Unit тести з мок-об'єктами
✅ **Документація** - Коментарі в коді + архітектурна документація

## 📊 Операції та їх таймінги

| Операція | Типовий час | Залежить від |
|----------|------------|---|
| GPT-4o розкадровка (1 запит) | 3-5s | Довжина промпту |
| ElevenLabs (1 голос) | 2-4s | Довжина тексту |
| Stability AI (1 зображення) | 5-15s | Складність промпту |
| ffprobe (1 файл) | 100-300ms | Розмір файлу |
| FFmpeg concat | 1-2s | Кількість файлів |
| FFmpeg render | 10-20s | Розмір зображень |
| **Загалом (5 сцен)** | **~60-80s** | Паралельно + retry |

---

**Документація**: Архітектура Video Generator v0.1.0
