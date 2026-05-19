FROM rust:1.82 as builder

# Встановлення FFmpeg
RUN apt-get update && apt-get install -y \
    ffmpeg \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Копіювання Cargo файлів
COPY Cargo.toml Cargo.lock* ./
COPY src ./src

# Побудова проекту
RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim

# Встановлення FFmpeg для runtime
RUN apt-get update && apt-get install -y \
    ffmpeg \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Копіювання бінарника з builder'а
COPY --from=builder /app/target/release/video_generator /app/video_generator

# Створення каталогів
RUN mkdir -p /app/output /app/tmp

# Встановлення точки входу
ENTRYPOINT ["/app/video_generator"]
CMD ["--help"]

# Примітки:
# docker build -t video-generator .
# docker run -e OPENAI_API_KEY=... -v ./output:/app/output video-generator --input "Your text"
