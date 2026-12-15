//! Conservative text-generation admission. Recheck the resolved wire ID at each send,
//! so neither a misleading public name nor a cross-model fallback can generate media.
use regex::Regex;
use std::sync::LazyLock;

pub(crate) fn text_model(raw: &str) -> bool {
    static NON_TEXT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
        "image|imagine|imagen|imgn|banana|diffusion|pixel|t2i|i2i|video|music|audio|speech|voice|",
        "transcrib|whisper|realtime|translate|translator|(^|[-._/])(tts|asr|stt|live|ocr|sfx|omni)([-._:]|$)|",
        "embed|rank|retriev|guard|moderat|safety|shield|classifier|tokeniz|research|search|",
        "computer-use|robotics|customtools|with-tools|:batch|canvas-creator|recraft|upscal|",
        "inpaint|visual-gen|cogview|cogvideo|seedream|seedance|seededit|nova-(canvas|reel|sonic)|",
        "3d|upscale|text-to-|[-_/](?:sora|veo|flux|lyria|paint|draw|wanx|art)(?:[-._:]|$)|",
        "生成图片|生图|图像|绘画|视频|语音|向量|重排"
    )).unwrap()
    });
    static FAMILY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
        r"^(?:gpt-|chatgpt[-_]|o[1-9](?:-|$)|codex-|claude-|gemini-|gemma|grok-|",
        r"(?:nvidia-)?deepseek-|ds-v[0-9]|qwen|qwq-|kimi-|moonshot-|glm-|zai-glm-|minimax-(?:m|01)|",
        r"llama|meta-llama|muse-spark|mistral|codestral|devstral|ministral|mixtral|magistral|",
        r"seed-[0-9]|step-[0-9]|granite-|lfm|hy[0-9]|inkling|nemotron|nova-|sonar|perplexity-sonar|",
        r"command-|ernie-|hunyuan-|doubao-|mimo-|yi-|jamba-|aion-|agnes-|",
        r"apertus-|eurollm-|sea-lion-|allam-|magnum-|fuyu-|starcoder|c4ai-aya|",
        r"phi[0-9-]|olmo|reka-|internlm|internvl|falcon-|hermes-|dolphin-|",
        r"ling-|longcat-|baichuan|chat[-_]|babbage-|davinci-|deepcoder|",
        r"cu[0-9]|exaone-|pixtral-|rnj-|solar-|arcee-|trinity-|kat-coder|",
        r"codegemma-|recurrentgemma-|pearl-gemma-|codellama-|mythomax-|mercury-[0-9]|",
        r"muse-(?:glimmer|wonder)|nex-n[0-9]|north-mini-code|laguna-|tiny-aya-|palmyra-|",
        r"fugu-(?:max|ultra)|sakana-namazu|l3(?:[.]1)?-(?:lunaris|euryale)|cydonia-|skyfall-|",
        r"unslopnemo-|remm-slerp-|xing4[.]|dots-3-note|ternary-bonsai-|flint-v|beam-[0-9]|",
        r"pareto-(?:[0-9]|latest|code)|schematron-|ember-[0-9]|moondream3|u2-flash|",
        r"big-pickle$|[a-z0-9._-]+-instruct(?:[-.:]|$))"
    )).unwrap()
    });
    if raw.is_empty() || raw.len() > 256 || raw.contains('*') {
        return false;
    }
    let lower = raw.to_ascii_lowercase().replace('_', "-");
    let leaf = lower.rsplit('/').next().unwrap_or_default();
    if matches!(
        lower.as_str(),
        "diffusiongemma-26b-a4b-it"
            | "google/diffusiongemma-26b-a4b-it"
            | "models/diffusiongemma-26b-a4b-it"
    ) {
        return true;
    }
    !NON_TEXT.is_match(&lower) && FAMILY.is_match(leaf)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_only_including_provider_names_and_revisions() {
        for id in [
            "智谱/GLM-5.2",
            "deepseek-v4.1-flash-1017",
            "ds-v4-1-flash-261017",
            "openai/gpt-6.3-astra",
            "qwen3-vl",
            "google/gemini-3.1-pro",
            "claude-sonnet-5",
            "nvidia-deepseek-v4-1-flash-nvfp4",
            "writer/palmyra-x5",
            "meta/codellama-70b",
            "google/diffusiongemma-26b-a4b-it",
        ] {
            assert!(text_model(id), "{id}");
        }
        for id in [
            "gpt-image-2",
            "qwen3-embedding",
            "gpt-4o-mini-tts",
            "gemini-3-pro-image-preview",
            "grok-imagine-video",
            "claude-5:batch",
            "unknown",
            "gpt-realtime",
            "gemini-nano-banana-3",
            "llama-guard-4",
            "qwen3-reranker",
            "deepseek-search",
            "nova-reel",
            "gpt-*",
            "doubao-seededit-3.0",
            "hunyuan-3d",
            "video/diffusiongemma-26b-a4b-it",
            "image/diffusiongemma-26b-a4b-it",
            "embedding/diffusiongemma-26b-a4b-it",
        ] {
            assert!(!text_model(id), "{id}");
        }
    }
}
