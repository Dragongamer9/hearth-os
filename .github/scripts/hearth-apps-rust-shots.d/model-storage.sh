# Settings › Hearth › AI › Model storage (cats/models.rs, the same page as Mantel's SetAIModels.qml; docs/MODEL-STORAGE.md):
# what hearth_model_store.py would answer when it isn't set up yet, when it's connected with an upload running, when
# it's connected and done, and when the key is wrong, at 100 % and 150 %. Then: opening it saved nothing (red flag 9).
MS=/tmp/model-storage-shots; rm -rf "$MS"; mkdir -p "$MS/new" "$MS/up" "$MS/done" "$MS/bad" "$MS/home/.config/nimbus"
cat > "$MS/new/hearth_model_store.py-status.json" <<'JSON'
{"setUp": false, "endpoint": "", "bucket": "hearth-models", "keepUploading": false, "keyHint": "", "connected": false,
 "why": "Every model comes from its own maker, as before. Connect your bucket below", "upload": {}, "fallbacks": [], "freeGb": 10.0,
 "pricePerGbMonth": 0.015, "pricePerGbMonth2027": 0.0185, "local": {"files": 184, "bytes": 212400000000, "missing": 0, "missingBytes": 0}}
JSON
cat > "$MS/up/hearth_model_store.py-status.json" <<'JSON'
{"setUp": true, "endpoint": "https://0123456789abcdef0123456789abcdef.r2.cloudflarestorage.com", "bucket": "hearth-models",
 "keepUploading": true, "keyHint": "…7f3a", "connected": true, "why": "",
 "upload": {"running": true, "mode": "all", "done": 48300000000, "total": 131700000000, "files": 96, "sent": 31, "waiting": false,
            "current": "hf/tencent/Hunyuan3D-2/9cd649ba1d5a5a1d8e3d5c3a4b3e1a7b8c9d0e1f/hunyuan3d-paint-v2-0/unet/diffusion_pytorch_model.safetensors"},
 "fallbacks": [{"key": "hf/ggerganov/whisper.cpp/main/ggml-large-v3.bin", "why": "not in your bucket yet", "at": 1766268000}],
 "freeGb": 10.0, "pricePerGbMonth": 0.015, "pricePerGbMonth2027": 0.0185,
 "stored": {"objects": 412, "bytes": 80700000000, "gb": 80.7, "costMonth": 1.06, "costMonth2027": 1.31},
 "local": {"files": 508, "bytes": 212400000000, "missing": 65, "missingBytes": 83400000000},
 "afterUpload": {"gb": 164.1, "costMonth": 2.31, "costMonth2027": 2.85}, "ollama": 3,
 "pictures": {"inBucket": 9, "bytes": 38600000000, "notHere": 0, "notHereBytes": 0, "here": 14}, "restore": {}}
JSON
cat > "$MS/done/hearth_model_store.py-status.json" <<'JSON'
{"setUp": true, "endpoint": "https://0123456789abcdef0123456789abcdef.r2.cloudflarestorage.com", "bucket": "hearth-models",
 "keepUploading": false, "keyHint": "…7f3a", "connected": true, "why": "", "upload": {"running": false, "sent": 96, "files": 96},
 "fallbacks": [], "freeGb": 10.0, "pricePerGbMonth": 0.015, "pricePerGbMonth2027": 0.0185,
 "stored": {"objects": 508, "bytes": 212400000000, "gb": 212.4, "costMonth": 3.04, "costMonth2027": 3.74},
 "local": {"files": 508, "bytes": 212400000000, "missing": 0, "missingBytes": 0},
 "afterUpload": {"gb": 212.4, "costMonth": 3.04, "costMonth2027": 3.74}, "ollama": 0,
 "pictures": {"inBucket": 14, "bytes": 61200000000, "notHere": 5, "notHereBytes": 21400000000, "here": 9}, "restore": {}}
JSON
cat > "$MS/bad/hearth_model_store.py-status.json" <<'JSON'
{"setUp": true, "endpoint": "https://0123456789abcdef0123456789abcdef.r2.cloudflarestorage.com", "bucket": "hearth-models",
 "keepUploading": true, "keyHint": "…7f3a", "connected": false,
 "why": "R2 didn't take your key (SignatureDoesNotMatch): check the Access Key ID and Secret, and that the token can read and write the bucket. Until it's back, models come from their own sources",
 "upload": {}, "fallbacks": [{"key": "hf/QuantStack/Wan2.2-I2V-A14B-GGUF/main/HighNoise/Wan2.2-I2V-A14B-HighNoise-Q4_K_M.gguf", "why": "R2 didn't take your key (SignatureDoesNotMatch): check the Access Key ID and Secret", "at": 1766268000}],
 "freeGb": 10.0, "pricePerGbMonth": 0.015, "pricePerGbMonth2027": 0.0185, "local": {"files": 508, "bytes": 212400000000, "missing": 0, "missingBytes": 0}}
JSON
ME="HOME=$MS/home XDG_CONFIG_HOME=$MS/home/.config XDG_STATE_HOME=$MS/home/.local/state"
run model-storage-1-not-set-up hearth-settings 0 env $ME HEARTH_JOB_FIXTURES="$MS/new" "$BIN/hearth-settings-app" --page ai-models
run model-storage-2-uploading hearth-settings 0 env $ME HEARTH_JOB_FIXTURES="$MS/up" "$BIN/hearth-settings-app" --page ai-models
run model-storage-3-all-stored hearth-settings 0 env $ME HEARTH_JOB_FIXTURES="$MS/done" "$BIN/hearth-settings-app" --page ai-models
run model-storage-2b-uploads hearth-settings 0 env $ME HEARTH_JOB_FIXTURES="$MS/up" "$BIN/hearth-settings-app" --page ai-models --focus "Stop"
run model-storage-3b-uploads hearth-settings 0 env $ME HEARTH_JOB_FIXTURES="$MS/done" "$BIN/hearth-settings-app" --page ai-models --focus "Upload"
run model-storage-4-wrong-key hearth-settings 0 env $ME HEARTH_JOB_FIXTURES="$MS/bad" "$BIN/hearth-settings-app" --page ai-models
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run model-storage-5-uploading-150 hearth-settings 0 env $ME HEARTH_JOB_FIXTURES="$MS/up" "$BIN/hearth-settings-app" --page ai-models
run model-storage-5b-uploads-150 hearth-settings 0 env $ME HEARTH_JOB_FIXTURES="$MS/up" "$BIN/hearth-settings-app" --page ai-models --focus "Stop"
run model-storage-6-not-set-up-150 hearth-settings 0 env $ME HEARTH_JOB_FIXTURES="$MS/new" "$BIN/hearth-settings-app" --page ai-models
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3
[ -z "$(ls -A "$MS/home/.config/nimbus")" ] && echo "::notice title=model storage settings::opening it saved nothing" || echo "::error title=model storage settings::opening it wrote $(ls "$MS/home/.config/nimbus")"
