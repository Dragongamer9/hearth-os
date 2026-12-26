# Model storage: your own copy of every AI model

The owner, Dec 20, 2026: "self host all the AI models". Every AI model file Hearth downloads can be kept in **your own
private Cloudflare R2 bucket** (`hearth-models`). It's for you only: the bucket is private, never public or shared.

## What it does

- **Every AI part asks your bucket first.** When Hearth Forge, Colibri, AI pictures' video (Wan 2.2), Ollama, Voice
  Studio or Hearth Listen needs a model file, it looks in your bucket. If the file is there, it comes from R2 (fast,
  and it stays there even if a maker takes their model down). If it isn't, it comes from its maker, as before.
- **Every file is still checked.** Whether it came from R2 or its maker, each file is checked against the hash its
  maker published (Hugging Face's SHA-256 or git hash, whisper.cpp's SHA-1, Ollama's digest, a maker's release
  SHA-256). A copy from R2 that doesn't match is thrown away and the file comes from its maker instead.
- **If R2 can't help, nothing breaks.** Not set up, R2 down, a wrong key, or the file isn't there yet: the file comes
  from its maker, and Settings › Hearth › AI › Model storage says why under "When your bucket couldn't help".
- **Upload what this PC has** sends every model file already on this PC that your bucket doesn't have yet (big files
  in parts; a stopped upload carries on where it stopped). **Keep uploading new ones** (off until you turn it on)
  sends each model after you get it. Uploads run in the background at low priority and **wait while a game runs**.

## Setting it up (the steps you're following)

1. In Cloudflare: **R2 › Create bucket** named `hearth-models`. Leave **public access off** (private).
2. **R2 › your bucket › Settings › S3 API** shows the endpoint: `https://<your account id>.r2.cloudflarestorage.com`.
3. **R2 › Manage API tokens › Create API token**: *Object Read & Write*, only for the `hearth-models` bucket. Cloudflare
   shows the **Access Key ID** and the **Secret Access Key** once.
4. On your PC: **Settings › Hearth › AI › Model storage › Use my Cloudflare R2**. Type the endpoint, the bucket
   (`hearth-models` is already filled in), the Access Key ID and the Secret, then **Connect**. Hearth tests it straight
   away and says Connected.
5. Press **Upload what this PC has**, and turn on **Keep uploading new ones** if you want new models sent too.

Your Access Key ID and Secret are kept in the system's password store (like Hearth Forge's Hugging Face and Tripo3D
keys), never in a file and never on a command line. **Test** checks the connection right now; **Remove** forgets the
endpoint and key on this PC (your bucket and what's in it stay).

## The cost

R2 charges only for what's stored: the first **10 GB are free**, then **$0.015 per GB a month**. Cloudflare has said
standard storage goes to **$0.0185 per GB a month from March 15, 2027** for existing pay-as-you-go accounts, so the page
shows both. Downloads from R2 cost nothing, and Hearth's uploads and downloads stay within R2's free monthly operations
for this use. Settings shows what's stored now and the monthly estimate, and what it will be after Upload what this PC
has. For example, 200 GB of models is about $2.85 a month now ($3.52 from March 2027).

## The model mirror (copying everything for you, from GitHub)

**Actions › Model mirror › Run workflow** (`.github/workflows/model-mirror.yml`) copies every model file every Hearth AI
part knows about straight from its maker (Hugging Face, a maker's GitHub release, ollama.com) into `hearth-models`, so
your PC doesn't have to download and upload them. Each file is streamed a part at a time (nothing kept on GitHub's
machine), checked against its maker's hash before the upload completes (a wrong one is never kept), and skipped when
it's already there. It runs only on GitHub's own machines, only writes to `hearth-models`, and never prints a secret.

- **models**: `all`, or a comma list: `forge`, `forge:hunyuan3d-2`, `listen`, `colibri`, `video`, `voices`, `ollama`,
  `imagine`, `ollama:qwen3:14b` …
- **dry_run** (on by default): lists what would be copied and copies nothing. Turn it off for the real copy.
- **shard_gb**: how much each job copies (each must finish in 6 hours).
- Secrets: `R2_ACCOUNT_ID`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY` (as the download site check uses), and `HF_TOKEN`
  for models that ask you to accept their licence on huggingface.co (without it they're skipped and listed).

## What's covered

| Part | Files | Key in your bucket |
| --- | --- | --- |
| Hearth Forge | every model's Hugging Face files, the repos its config names, a maker's GitHub release files | `hf/<repo>/<commit>/<path>`, `github/<owner>/<repo>/<tag>/<name>` |
| Colibri (uncensored GGUF builds) | each build's GGUF files | `hf/<repo>/<revision>/<path>` |
| AI pictures › Video (Wan 2.2) | the four 14B files and the two shared ones | `hf/<repo>/main/<path>` |
| AI pictures › Video with sound (LTX-2.5) | its five files | `hf/Lightricks/LTX-2.5/main/<path>` |
| Ollama (AI chat, Ithil) | every layer of the model, and its manifest | `ollama/<namespace>/<model>/<digest>`, `ollama/<namespace>/<model>/manifests/<tag>.json` |
| Voice Studio | OmniVoice and faster-whisper's large-v3 turbo | `hf/<repo>/<commit>/<path>` |
| Hearth Listen | whisper.cpp's models | `hf/ggerganov/whisper.cpp/main/ggml-<id>.bin` |
| Your picture models (Hearth Imagine, Hearth Forge: ComfyUI's models folders) | every checkpoint, LoRA, VAE, upscaler, ControlNet, text encoder… you put there | `comfy/<folder>/<sha256>/<name>` |

**Your picture models**: Hearth never downloads a picture model (you put them in `~/ComfyUI/models/…` yourself), so
there's no maker to copy them from. **Upload what this PC has** sends each one under its own SHA-256 (worked out once
per file), and on another PC **Your picture models › Put them on this PC** brings back the ones that aren't there, each
checked against that SHA-256; a file already there under the same name is never replaced. The model mirror's `imagine`
group is the ComfyUI models Hearth itself knows (AI pictures' Wan 2.2 video and Hearth Forge's Wan 2.2 5B).

Not covered yet: Hearth Forge's runner parts (its code and prebuilt GPU wheels: another change is reworking how those
install), Kokoro's voices (a container image Podman checks by digest), and hf.co/… names typed into Ollama (Ollama
gets those itself). When ollama.com can't be reached, Ollama can't finish a model even with its layers in R2 (it needs
its own registry for the model's list).

## Files

- `hosts/linux/desktop/shell/hearth_model_store.py`: the shared helper (S3 signing with Python's standard library,
  R2 first then the source, uploads, Settings' commands). Hearth Forge uses Mantel's copy (the Mantel this sign-in
  runs), so Forge asks your bucket once Mantel has this update.
- Settings: `hosts/linux/desktop/shell/SetAIModels.qml` (Mantel) and
  `hosts/hearth-ui/apps/settings/src/cats/models.rs` (Hearth Settings).
- Settings file: `~/.config/nimbus/model-storage.json` (endpoint, bucket, keepUploading). State and progress:
  `~/.local/state/hearth/model-storage/`.
- Tests: `hosts/linux/test/test_model_store.py`, `hosts/linux/test/test_model_mirror.py` (a stand-in R2,
  `fake_s3.py`). Pictures: `.github/scripts/hearth-apps-rust-shots.d/model-storage.sh`.
