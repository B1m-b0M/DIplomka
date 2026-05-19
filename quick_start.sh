#!/bin/bash
# Quick Start Guide - Швидкий старт

echo "🎬 Video Generator - Інтелектуальна система генерації відеороликів"
echo "=========================================================="
echo ""

# Check dependencies
echo "1️⃣  Перевіряємо залежності..."

if ! command -v cargo &> /dev/null; then
    echo "❌ Rust не встановлений. Встановіть з https://rustup.rs/"
    exit 1
fi

if ! command -v ffmpeg &> /dev/null; then
    echo "❌ FFmpeg не встановлений. Встановіть FFmpeg."
    exit 1
fi

if ! command -v ffprobe &> /dev/null; then
    echo "❌ ffprobe не встановлений (частина FFmpeg)."
    exit 1
fi

echo "✅ Залежності OK"
echo ""

# Check .env
echo "2️⃣  Перевіряємо конфігурацію..."

if [ ! -f .env ]; then
    echo "⚠️  .env не знайдений. Копіюємо з .env.example..."
    if [ -f .env.example ]; then
        cp .env.example .env
        echo "⚡ Відредагуйте .env і додайте ваші API ключі:"
        echo "   - OPENAI_API_KEY"
        echo "   - ELEVENLABS_API_KEY"
        echo "   - ELEVENLABS_VOICE_ID"
        echo "   - STABILITY_API_KEY"
        exit 1
    fi
fi

echo "✅ .env знайдений"
echo ""

# Build
echo "3️⃣  Побудова проекту..."
cargo build --release

if [ $? -ne 0 ]; then
    echo "❌ Побудова не вдалась"
    exit 1
fi

echo "✅ Побудова успішна"
echo ""

# Run tests
echo "4️⃣  Запуск тестів..."
cargo test --bin video_generator -- --test-threads=1 --nocapture

echo ""
echo "✅ Все готово!"
echo ""
echo "Використання:"
echo "  ./target/release/video_generator --input \"Ваш текст\""
echo "  ./target/release/video_generator --file input.txt"
echo ""
echo "Результати збережено в: ./output/"
