use std::num::NonZeroU32;

use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{AddBos, LlamaModel};
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::sampling::LlamaSampler;

use crate::world::axiom_set::AxiomSet;
use crate::world::domain::DomainModel;

const MAX_TOKENS: usize = 2048;
const CONTEXT_SIZE: u32 = 4096;

pub struct DomainDeriver {
    backend: LlamaBackend,
    model: LlamaModel,
}

impl DomainDeriver {
    pub fn load() -> Result<Self, DeriverError> {
        let backend = LlamaBackend::init()
            .map_err(|e| DeriverError::ModelLoad(format!("backend init: {e}")))?;

        let params = LlamaModelParams::default();

        // Release build — model embedded in binary
        #[cfg(not(debug_assertions))]
        let model_path = {
            static MODEL_BYTES: &[u8] =
                include_bytes!("../../models/domain-derive.gguf");

            let tmp = std::env::temp_dir().join("axiom-domain-derive.gguf");
            if !tmp.exists() {
                std::fs::write(&tmp, MODEL_BYTES)?;
            }
            tmp
        };

        // Dev build — load from file path, no embedding
        #[cfg(debug_assertions)]
        let model_path = {
            std::path::PathBuf::from(env!("MODEL_PATH"))
        };

        let model =
            LlamaModel::load_from_file(&backend, &model_path, &params)
                .map_err(|e| {
                    DeriverError::ModelLoad(format!(
                        "failed to load {}: {e}",
                        model_path.display()
                    ))
                })?;

        Ok(Self { backend, model })
    }

    pub fn derive(&self, axiom_set: &AxiomSet) -> DomainModel {
        match self.run_inference(axiom_set) {
            Ok(response) => {
                DomainModel::from_json(&response).unwrap_or_else(|e| {
                    eprintln!("  warning: SLM returned invalid JSON: {e}");
                    eprintln!("  raw response:\n{response}");
                    DomainModel::pending("inference produced invalid JSON")
                })
            }
            Err(e) => {
                eprintln!("  warning: inference failed: {e:?}");
                DomainModel::pending(&format!("inference failed: {e:?}"))
            }
        }
    }

    /// Complete an arbitrary prompt. Used by both domain model derivation
    /// and axiom derivation from code — same model, different prompts.
    pub fn complete_raw(&self, prompt: &str) -> Result<String, DeriverError> {
        let ctx_params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT_SIZE));

        let mut ctx =
            self.model
                .new_context(&self.backend, ctx_params)
                .map_err(|e| {
                    DeriverError::Inference(format!("context creation: {e}"))
                })?;

        // Tokenize prompt
        let tokens = self
            .model
            .str_to_token(prompt, AddBos::Always)
            .map_err(|e| {
                DeriverError::Inference(format!("tokenization: {e}"))
            })?;

        if tokens.len() >= CONTEXT_SIZE as usize {
            return Err(DeriverError::Inference(format!(
                "prompt too long: {} tokens exceeds context {}",
                tokens.len(),
                CONTEXT_SIZE
            )));
        }

        // Initial batch — feed prompt tokens
        let batch_size = tokens.len().max(256);
        let mut batch = LlamaBatch::new(batch_size, 1);

        for (i, &token) in tokens.iter().enumerate() {
            let is_last = i == tokens.len() - 1;
            batch
                .add(token, i as i32, &[0], is_last)
                .map_err(|e| {
                    DeriverError::Inference(format!("batch add: {e}"))
                })?;
        }

        // Decode prompt
        ctx.decode(&mut batch).map_err(|e| {
            DeriverError::Inference(format!("prompt decode: {e}"))
        })?;

        // Sampler — temperature 0.0 for deterministic output
        let mut sampler = LlamaSampler::chain_simple([
            LlamaSampler::temp(0.0),
            LlamaSampler::greedy(),
        ]);

        // Generation loop
        let mut output = String::new();
        let mut n_cur = tokens.len() as i32;
        let mut decoder = encoding_rs::UTF_8.new_decoder();

        for _ in 0..MAX_TOKENS {
            let token = sampler.sample(&ctx, batch.n_tokens() - 1);

            if self.model.is_eog_token(token) {
                break;
            }

            let piece = self
                .model
                .token_to_piece(token, &mut decoder, false, None)
                .map_err(|e| {
                    DeriverError::Inference(format!("token decode: {e}"))
                })?;
            output.push_str(&piece);

            // Feed generated token back
            batch.clear();
            batch.add(token, n_cur, &[0], true).map_err(|e| {
                DeriverError::Inference(format!("batch add: {e}"))
            })?;
            n_cur += 1;

            ctx.decode(&mut batch).map_err(|e| {
                DeriverError::Inference(format!("decode step: {e}"))
            })?;
        }

        Ok(output)
    }

    fn run_inference(
        &self,
        axiom_set: &AxiomSet,
    ) -> Result<String, DeriverError> {
        let prompt = self.build_prompt(axiom_set);
        self.complete_raw(&prompt)
    }

    fn build_prompt(&self, axiom_set: &AxiomSet) -> String {
        format!(
            r#"<|im_start|>system
You are a domain model builder.
Apply the rules exactly.
Return only valid JSON.
Never invent entities not present in the axiom set.
Never add fields not implied by the axioms.
<|im_end|>
<|im_start|>user
RULES:
entity       — noun appearing as subject or object in 2+ axioms with behavior attached
value_object — noun appearing only as property, never as actor, has constraints
aggregate    — entity at root of tight cascade dependency cluster
relationship — implied by behavior preconditions

AXIOMS:
{}

Return JSON matching this structure exactly. No explanation. No markdown. JSON only:
{{
  "entities": [
    {{"name": "string", "fields": ["string"], "constraints": ["string"]}}
  ],
  "value_objects": [
    {{"name": "string", "property_of": "string", "constraints": ["string"]}}
  ],
  "aggregates": [
    {{"root": "string", "contains": ["string"]}}
  ],
  "relationships": [
    {{"from": "string", "to": "string", "type": "has_many|belongs_to|has_one"}}
  ]
}}
<|im_end|>
<|im_start|>assistant
"#,
            axiom_set.to_prompt_format()
        )
    }
}

#[derive(Debug)]
pub enum DeriverError {
    ModelLoad(String),
    Inference(String),
    Io(std::io::Error),
}

impl std::fmt::Display for DeriverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeriverError::ModelLoad(s) => write!(f, "model load: {s}"),
            DeriverError::Inference(s) => write!(f, "inference: {s}"),
            DeriverError::Io(e) => write!(f, "io: {e}"),
        }
    }
}

impl From<std::io::Error> for DeriverError {
    fn from(e: std::io::Error) -> Self {
        DeriverError::Io(e)
    }
}
