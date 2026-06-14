use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct ComfyUIClient {
    base_url: String,
}

impl ComfyUIClient {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.to_string(),
        }
    }

    pub fn generate_img2img(
        &self,
        prompt: &str,
        negative_prompt: &str,
        steps: u32,
        denoise: f32,
        checkpoint: &str,
        input_image: &str,
    ) -> Result<String, String> {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        let workflow =
            self.build_img2img_workflow(prompt, negative_prompt, steps, denoise, checkpoint, input_image, seed);

        let body = json!({ "prompt": workflow });
        let resp: Value = ureq::post(&format!("{}/prompt", self.base_url))
            .set("Content-Type", "application/json")
            .send_json(&body)
            .map_err(|e| format!("ComfyUI unreachable: {}", e))?
            .into_json()
            .map_err(|e| format!("Bad response: {}", e))?;

        let prompt_id = resp["prompt_id"]
            .as_str()
            .ok_or("No prompt_id in response")?
            .to_string();

        self.poll_until_done(&prompt_id)
    }

    pub fn generate(
        &self,
        prompt: &str,
        negative_prompt: &str,
        steps: u32,
        width: u32,
        height: u32,
        checkpoint: &str,
    ) -> Result<String, String> {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        let workflow = self.build_workflow(prompt, negative_prompt, steps, width, height, checkpoint, seed);

        let body = json!({ "prompt": workflow });
        let resp: Value = ureq::post(&format!("{}/prompt", self.base_url))
            .set("Content-Type", "application/json")
            .send_json(&body)
            .map_err(|e| format!("ComfyUI unreachable: {}", e))?
            .into_json()
            .map_err(|e| format!("Bad response: {}", e))?;

        let prompt_id = resp["prompt_id"]
            .as_str()
            .ok_or("No prompt_id in response")?
            .to_string();

        self.poll_until_done(&prompt_id)
    }

    fn poll_until_done(&self, prompt_id: &str) -> Result<String, String> {
        for _ in 0..120 {
            std::thread::sleep(std::time::Duration::from_secs(1));

            let history: Value =
                ureq::get(&format!("{}/history/{}", self.base_url, prompt_id))
                    .call()
                    .map_err(|e| format!("History fetch failed: {}", e))?
                    .into_json()
                    .map_err(|e| format!("Bad history response: {}", e))?;

            if let Some(outputs) = history[prompt_id]["outputs"].as_object() {
                for (_node_id, output) in outputs {
                    if let Some(images) = output["images"].as_array() {
                        if let Some(img) = images.first() {
                            let filename = img["filename"]
                                .as_str()
                                .unwrap_or("unknown.png");
                            let subfolder = img["subfolder"].as_str().unwrap_or("");
                            let img_type = img["type"].as_str().unwrap_or("output");

                            let url = if subfolder.is_empty() {
                                format!(
                                    "{}/view?filename={}&type={}",
                                    self.base_url, filename, img_type
                                )
                            } else {
                                format!(
                                    "{}/view?filename={}&subfolder={}&type={}",
                                    self.base_url, filename, subfolder, img_type
                                )
                            };

                            let img_bytes = ureq::get(&url)
                                .call()
                                .map_err(|e| format!("Image fetch failed: {}", e))?;

                            let local_path = format!("output/{}", filename);
                            let mut reader = img_bytes.into_reader();
                            let mut file = std::fs::File::create(&local_path)
                                .map_err(|e| format!("Cannot create {}: {}", local_path, e))?;
                            std::io::copy(&mut reader, &mut file)
                                .map_err(|e| format!("Cannot save image: {}", e))?;

                            return Ok(filename.to_string());
                        }
                    }
                }
            }
        }
        Err("Timeout waiting for image generation".to_string())
    }

    pub fn list_checkpoints(&self, comfyui_path: &str) -> Result<Vec<String>, String> {
        let dir = PathBuf::from(comfyui_path).join("models/checkpoints");
        let mut models = Vec::new();
        let entries = std::fs::read_dir(&dir)
            .map_err(|_| format!("Cannot read checkpoints dir: {}", dir.display()))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".safetensors") || name.ends_with(".ckpt") {
                models.push(name);
            }
        }
        Ok(models)
    }

    fn build_workflow(
        &self,
        prompt: &str,
        negative_prompt: &str,
        steps: u32,
        width: u32,
        height: u32,
        checkpoint: &str,
        seed: u64,
    ) -> Value {
        json!({
            "1": {
                "class_type": "CheckpointLoaderSimple",
                "inputs": { "ckpt_name": checkpoint }
            },
            "2": {
                "class_type": "CLIPTextEncode",
                "inputs": { "text": prompt, "clip": ["1", 1] }
            },
            "3": {
                "class_type": "CLIPTextEncode",
                "inputs": { "text": negative_prompt, "clip": ["1", 1] }
            },
            "4": {
                "class_type": "EmptyLatentImage",
                "inputs": { "width": width, "height": height, "batch_size": 1 }
            },
            "5": {
                "class_type": "KSampler",
                "inputs": {
                    "seed": seed,
                    "steps": steps,
                    "cfg": 7.0,
                    "sampler_name": "euler",
                    "scheduler": "normal",
                    "denoise": 1.0,
                    "model": ["1", 0],
                    "positive": ["2", 0],
                    "negative": ["3", 0],
                    "latent_image": ["4", 0]
                }
            },
            "6": {
                "class_type": "VAEDecode",
                "inputs": { "samples": ["5", 0], "vae": ["1", 2] }
            },
            "7": {
                "class_type": "SaveImage",
                "inputs": { "filename_prefix": "sd_gen", "images": ["6", 0] }
            }
        })
    }

    fn build_img2img_workflow(
        &self,
        prompt: &str,
        negative_prompt: &str,
        steps: u32,
        denoise: f32,
        checkpoint: &str,
        input_image: &str,
        seed: u64,
    ) -> Value {
        json!({
            "1": {
                "class_type": "CheckpointLoaderSimple",
                "inputs": { "ckpt_name": checkpoint }
            },
            "2": {
                "class_type": "CLIPTextEncode",
                "inputs": { "text": prompt, "clip": ["1", 1] }
            },
            "3": {
                "class_type": "CLIPTextEncode",
                "inputs": { "text": negative_prompt, "clip": ["1", 1] }
            },
            "4": {
                "class_type": "LoadImage",
                "inputs": { "image": input_image }
            },
            "5": {
                "class_type": "VAEEncode",
                "inputs": { "pixels": ["4", 0], "vae": ["1", 2] }
            },
            "6": {
                "class_type": "KSampler",
                "inputs": {
                    "seed": seed,
                    "steps": steps,
                    "cfg": 7.0,
                    "sampler_name": "euler",
                    "scheduler": "normal",
                    "denoise": denoise,
                    "model": ["1", 0],
                    "positive": ["2", 0],
                    "negative": ["3", 0],
                    "latent_image": ["5", 0]
                }
            },
            "7": {
                "class_type": "VAEDecode",
                "inputs": { "samples": ["6", 0], "vae": ["1", 2] }
            },
            "8": {
                "class_type": "SaveImage",
                "inputs": { "filename_prefix": "sd_gen", "images": ["7", 0] }
            }
        })
    }
}
