#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    Closed,
    Open,
    HalfOpen,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CostProfile {
    pub provider_id: String,
    pub input_units_per_1k: u64,
    pub output_units_per_1k: u64,
    pub free_tier: bool,
}

#[allow(dead_code)]
impl CostProfile {
    pub fn for_provider(provider_id: &str, model_id: &str) -> Self {
        match provider_id {
            "ollama_local" => CostProfile {
                provider_id: provider_id.into(),
                input_units_per_1k: 0,
                output_units_per_1k: 0,
                free_tier: true,
            },
            "groq" => CostProfile {
                provider_id: provider_id.into(),
                input_units_per_1k: 1,
                output_units_per_1k: 1,
                free_tier: true,
            },
            "cerebras" => CostProfile {
                provider_id: provider_id.into(),
                input_units_per_1k: 1,
                output_units_per_1k: 1,
                free_tier: true,
            },
            "gemini" => {
                if model_id.contains("pro") {
                    CostProfile {
                        provider_id: provider_id.into(),
                        input_units_per_1k: 3,
                        output_units_per_1k: 10,
                        free_tier: false,
                    }
                } else {
                    CostProfile {
                        provider_id: provider_id.into(),
                        input_units_per_1k: 1,
                        output_units_per_1k: 2,
                        free_tier: true,
                    }
                }
            }
            _ => CostProfile {
                provider_id: provider_id.into(),
                input_units_per_1k: 1,
                output_units_per_1k: 1,
                free_tier: false,
            },
        }
    }

    pub fn estimate_cost_units(&self, prompt_tokens: u64, completion_tokens: u64) -> u64 {
        let input_cost =
            (prompt_tokens as f64 / 1000.0 * self.input_units_per_1k as f64).ceil() as u64;
        let output_cost =
            (completion_tokens as f64 / 1000.0 * self.output_units_per_1k as f64).ceil() as u64;
        input_cost + output_cost
    }
}
