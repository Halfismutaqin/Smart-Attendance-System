#!/usr/bin/env bash
set -euo pipefail

BACKEND="${1:-yunet_sface}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODELS_DIR="${SCRIPT_DIR}/../storage/models"
mkdir -p "${MODELS_DIR}"

if [ "${BACKEND}" = "yunet_sface" ]; then
  echo "Downloading OpenCV Zoo YuNet (MIT) + SFace (Apache-2.0) ONNX models..."
  curl -fsSL -o "${MODELS_DIR}/face_detection_yunet_2023mar.onnx" \
    "https://github.com/opencv/opencv_zoo/raw/main/models/face_detection_yunet/face_detection_yunet_2023mar.onnx"
  curl -fsSL -o "${MODELS_DIR}/face_recognition_sface_2021dec.onnx" \
    "https://github.com/opencv/opencv_zoo/raw/main/models/face_recognition_sface/face_recognition_sface_2021dec.onnx"
  echo "Done! Models saved to ${MODELS_DIR}"
  echo "Ensure libonnxruntime.so / libonnxruntime.dylib is available or set ORT_DYLIB_PATH in .env."
else
  echo "NOTE: InsightFace SCRFD/ArcFace pretrained weights are non-commercial research only without a commercial license."
  echo "Place det_10g.onnx and w600k_r50.onnx in ${MODELS_DIR} and set FACE_MODEL_BACKEND=scrfd_arcface in .env."
fi
