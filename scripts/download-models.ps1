param(
    [ValidateSet("yunet_sface", "scrfd_arcface")]
    [string]$Backend = "yunet_sface"
)

$ErrorActionPreference = "Stop"
$ModelsDir = Join-Path $PSScriptRoot "..\storage\models"
New-Item -ItemType Directory -Force -Path $ModelsDir | Out-Null

if ($Backend -eq "yunet_sface") {
    Write-Host "Downloading OpenCV Zoo YuNet (MIT) + SFace (Apache-2.0) ONNX models..."
    $files = @(
        @{
            Name = "face_detection_yunet_2023mar.onnx"
            Url  = "https://github.com/opencv/opencv_zoo/raw/main/models/face_detection_yunet/face_detection_yunet_2023mar.onnx"
        },
        @{
            Name = "face_recognition_sface_2021dec.onnx"
            Url  = "https://github.com/opencv/opencv_zoo/raw/main/models/face_recognition_sface/face_recognition_sface_2021dec.onnx"
        }
    )

    foreach ($file in $files) {
        $dest = Join-Path $ModelsDir $file.Name
        Write-Host "  -> $($file.Name)"
        Invoke-WebRequest -Uri $file.Url -OutFile $dest
    }

    Write-Host "Done! Models saved to $ModelsDir"
    Write-Host "Also ensure ONNX Runtime (onnxruntime.dll) is on PATH or set ORT_DYLIB_PATH in .env."
} else {
    Write-Host "NOTE: Default InsightFace SCRFD/ArcFace weights (det_10g.onnx, w600k_r50.onnx) are licensed for non-commercial research use only unless you hold a commercial license from InsightFace."
    Write-Host "Place det_10g.onnx and w600k_r50.onnx in: $ModelsDir"
    Write-Host "Then set in .env:"
    Write-Host "  FACE_MODEL_BACKEND=scrfd_arcface"
    Write-Host "  FACE_MODEL_VERSION=scrfd_10g+arcface_r50:v1"
    Write-Host "  FACE_DETECTOR_MODEL_PATH=storage/models/det_10g.onnx"
    Write-Host "  FACE_RECOGNIZER_MODEL_PATH=storage/models/w600k_r50.onnx"
}
