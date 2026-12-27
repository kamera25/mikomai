#!/bin/bash

# Exit on error
set -e

echo "Starting document ingestion to SQLite RAG store..."

# Navigate to project root (where the script is located)
cd "$(dirname "$0")"

cargo run -p mikomai-cli -- rag-ingest nw-docs

echo "Done!"
