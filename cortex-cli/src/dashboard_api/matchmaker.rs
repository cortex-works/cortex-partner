use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Deserialize)]
pub struct MatchmakerPlanRequest {
    pub task_summary: String,
    pub mode: Option<String>,
    pub privacy_mode: Option<String>,
    pub max_partners: Option<usize>,
    pub prefer_cheap: Option<bool>,
    pub require_tools: Option<bool>,
}

#[derive(Clone)]
pub struct MatchmakerPartnerSummary {
    pub partner_id: String,
    pub display_name: String,
    pub partner_kind: String,
    pub overall_score: Option<f64>,
    pub role_scores: MatchmakerRoleScores,
    pub confidence: String,
    pub recommended_use_cases: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy)]
pub struct MatchmakerRoleScores {
    pub coding: Option<f64>,
    pub tool_use: Option<f64>,
    pub reasoning: Option<f64>,
    pub safety: Option<f64>,
    pub compactness: Option<f64>,
}

pub struct MatchmakerSelectedPartner {
    pub partner_id: String,
    pub display_name: String,
    pub role: String,
    pub reason: String,
    pub confidence: String,
    pub expected_strengths: Vec<String>,
    pub warnings: Vec<String>,
}

pub struct MatchmakerRejectedPartner {
    pub partner_id: String,
    pub reason: String,
}

pub struct MatchmakerBuildResult {
    pub strategy: String,
    pub selected_partners: Vec<MatchmakerSelectedPartner>,
    pub rejected_partners: Vec<MatchmakerRejectedPartner>,
    pub steps: Vec<serde_json::Value>,
    pub warnings: Vec<String>,
    pub parallelizable: bool,
    pub requires_frontier_synthesis: bool,
    pub estimated_token_saving: String,
}

pub fn build_cache_key(
    hash_fn: impl Fn(&str) -> String,
    task_summary: &str,
    privacy_raw: &str,
    max_partners: usize,
    prefer_cheap: bool,
    require_tools: bool,
    mode: &str,
) -> String {
    let raw = format!(
        "plan:{}:{}:{}:{}:{}:{}",
        task_summary, privacy_raw, max_partners, prefer_cheap, require_tools, mode
    );
    format!("matchmaker_plan:{}", hash_fn(&raw))
}

pub fn privacy_is_local(privacy_mode: &str) -> bool {
    matches!(privacy_mode.trim(), "local_only")
}

pub fn build_plan(
    partners: Vec<MatchmakerPartnerSummary>,
    task_role: &str,
    role_for_scoring: &str,
    prefer_cheap: bool,
    privacy_local: bool,
    max_partners: usize,
) -> MatchmakerBuildResult {
    let mut filtered: Vec<MatchmakerPartnerSummary> = partners
        .into_iter()
        .filter(|item| {
            if privacy_local {
                item.partner_kind == "local_model" || item.partner_kind == "cli_engine"
            } else {
                true
            }
        })
        .collect();

    filtered.sort_by(|a, b| {
        role_weighted_score(b, role_for_scoring)
            .partial_cmp(&role_weighted_score(a, role_for_scoring))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.display_name.cmp(&b.display_name))
    });

    let selected_items: Vec<&MatchmakerPartnerSummary> =
        filtered.iter().take(max_partners).collect();
    let rejected_items: Vec<&MatchmakerPartnerSummary> =
        filtered.iter().skip(max_partners).collect();

    let strategy = strategy(task_role, prefer_cheap, privacy_local, selected_items.len());

    let selected_partners: Vec<MatchmakerSelectedPartner> = selected_items
        .iter()
        .enumerate()
        .map(|(rank, item)| {
            let role = role_for_partner(strategy, rank, task_role).to_string();
            let score = role_weighted_score(item, role_for_scoring);
            let reason =
                explain_selection(&item.partner_id, &role, strategy, rank, score, task_role);
            MatchmakerSelectedPartner {
                partner_id: item.partner_id.clone(),
                display_name: item.display_name.clone(),
                role,
                reason,
                confidence: item.confidence.clone(),
                expected_strengths: item.recommended_use_cases.clone(),
                warnings: item.warnings.clone(),
            }
        })
        .collect();

    let rejected_partners: Vec<MatchmakerRejectedPartner> = rejected_items
        .iter()
        .map(|item| MatchmakerRejectedPartner {
            partner_id: item.partner_id.clone(),
            reason: "below max_partners limit".to_string(),
        })
        .collect();

    let roles_for_plan: Vec<(&str, &str)> = selected_items
        .iter()
        .enumerate()
        .map(|(rank, item)| {
            (
                item.partner_id.as_str(),
                role_for_partner(strategy, rank, task_role),
            )
        })
        .collect();
    let steps = build_execution_plan_steps(strategy, &roles_for_plan);

    let mut warnings: Vec<String> = Vec::new();
    if privacy_local && selected_partners.is_empty() {
        warnings.push(
            "No local_only partners matched constraints. Add local_model or cli_engine partners."
                .to_string(),
        );
    }
    if selected_partners.is_empty() {
        warnings
            .push("No partners available. Seed partner profiles and scorecards first.".to_string());
    }

    MatchmakerBuildResult {
        strategy: strategy.to_string(),
        selected_partners,
        rejected_partners,
        steps,
        warnings,
        parallelizable: matches!(strategy, "specialist_split"),
        requires_frontier_synthesis: matches!(strategy, "two_partner_review" | "specialist_split"),
        estimated_token_saving: token_saving_hint(strategy).to_string(),
    }
}

fn strategy(
    task_role: &str,
    prefer_cheap: bool,
    privacy_local: bool,
    partner_count: usize,
) -> &'static str {
    if partner_count == 0 {
        return "fallback";
    }
    if privacy_local {
        return "local_only";
    }
    if prefer_cheap {
        return "cheap_routine";
    }
    match task_role {
        "tool_use" => "specialist_split",
        "safety" => "specialist_split",
        "mixed" if partner_count >= 2 => "specialist_split",
        _ if partner_count >= 2 => "two_partner_review",
        _ => "single_partner",
    }
}

fn role_for_partner(strategy: &str, rank: usize, task_role: &str) -> &'static str {
    match (strategy, rank) {
        ("cheap_routine", _) => "cheap_worker",
        ("local_only", _) => "primary_worker",
        ("specialist_split", 0) => {
            if task_role == "tool_use" {
                "tool_specialist"
            } else if task_role == "safety" {
                "safety_checker"
            } else if task_role == "summarization" {
                "summarizer"
            } else {
                "primary_worker"
            }
        }
        ("specialist_split", _) => "reviewer",
        ("two_partner_review", 0) => "primary_worker",
        ("two_partner_review", _) => "reviewer",
        _ => "primary_worker",
    }
}

fn explain_selection(
    partner_id: &str,
    role: &str,
    strategy: &str,
    rank: usize,
    weighted_score: f64,
    task_role: &str,
) -> String {
    let _ = partner_id;
    match (strategy, rank) {
        ("fallback", _) => "No eligible partners after applying constraints.".to_string(),
        ("local_only", _) => {
            format!("Local-only mode: partner selected for {role} (score={weighted_score:.3})")
        }
        ("cheap_routine", _) => {
            format!(
                "Cheap-routine mode: budget partner for {task_role} (score={weighted_score:.3})"
            )
        }
        ("specialist_split", 0) => {
            format!("Specialist split: primary {role} for {task_role} (score={weighted_score:.3})")
        }
        ("specialist_split", _) => {
            format!("Specialist split: {role} review pass (score={weighted_score:.3})")
        }
        ("two_partner_review", 0) => {
            format!("Two-partner review: primary worker (score={weighted_score:.3})")
        }
        ("two_partner_review", _) => {
            format!("Two-partner review: reviewer pass (score={weighted_score:.3})")
        }
        _ => format!("Single partner for {task_role} (score={weighted_score:.3})"),
    }
}

fn build_execution_plan_steps(
    strategy: &str,
    selected_roles: &[(&str, &str)],
) -> Vec<serde_json::Value> {
    match strategy {
        "fallback" => vec![json!({
            "step": 1,
            "action": "fallback_no_partners",
            "description": "No partners available. Provide scorecards before planning.",
            "partner_id": null,
            "role": null,
        })],
        "cheap_routine" => selected_roles
            .iter()
            .enumerate()
            .map(|(i, (pid, role))| {
                json!({
                    "step": i + 1,
                    "action": "assign_cheap_worker",
                    "description": "Route to cheapest eligible partner.",
                    "partner_id": pid,
                    "role": role,
                })
            })
            .collect(),
        "local_only" | "single_partner" => selected_roles
            .iter()
            .enumerate()
            .map(|(i, (pid, role))| {
                json!({
                    "step": i + 1,
                    "action": "assign_primary",
                    "description": "Route task to primary partner.",
                    "partner_id": pid,
                    "role": role,
                })
            })
            .collect(),
        "two_partner_review" => {
            let mut steps = Vec::new();
            for (i, (pid, role)) in selected_roles.iter().enumerate() {
                let action = if i == 0 {
                    "primary_work"
                } else {
                    "review_pass"
                };
                let desc = if i == 0 {
                    "Primary partner executes task."
                } else {
                    "Reviewer partner evaluates output."
                };
                steps.push(json!({
                    "step": i + 1,
                    "action": action,
                    "description": desc,
                    "partner_id": pid,
                    "role": role,
                }));
            }
            steps
        }
        _ => {
            let mut steps = Vec::new();
            for (i, (pid, role)) in selected_roles.iter().enumerate() {
                steps.push(json!({
                    "step": i + 1,
                    "action": "specialist_assign",
                    "description": format!("Assign specialist role={role}."),
                    "partner_id": pid,
                    "role": role,
                }));
            }
            steps
        }
    }
}

fn token_saving_hint(strategy: &str) -> &'static str {
    match strategy {
        "cheap_routine" => "high: routes to cheapest eligible partner, minimal token spend",
        "single_partner" => "medium: single partner avoids synthesis overhead",
        "local_only" => "high: local-only execution, no cloud token spend",
        "two_partner_review" => "low: two-partner pass increases token usage",
        "specialist_split" => "medium: specialists may be cheaper per-domain than generalists",
        "fallback" => "none: no partners selected",
        _ => "unknown",
    }
}

fn role_weighted_score(item: &MatchmakerPartnerSummary, role: &str) -> f64 {
    let overall = item.overall_score.unwrap_or(0.0);
    let coding = item.role_scores.coding.unwrap_or(overall);
    let tool_use = item.role_scores.tool_use.unwrap_or(overall);
    let reasoning = item.role_scores.reasoning.unwrap_or(overall);
    let safety = item.role_scores.safety.unwrap_or(overall);
    let compactness = item.role_scores.compactness.unwrap_or(overall);

    match role {
        "coding" => 0.75 * coding + 0.25 * overall,
        "tool_use" => 0.75 * tool_use + 0.25 * overall,
        "reasoning" => 0.75 * reasoning + 0.25 * overall,
        "summarization" => 0.60 * compactness + 0.40 * reasoning,
        "safety" => 0.75 * safety + 0.25 * overall,
        "cheap_routine" => 0.55 * compactness + 0.45 * overall,
        _ => overall,
    }
}
