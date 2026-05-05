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
    pub enabled: bool,
    pub supports_tools: bool,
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
    pub category: String,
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

pub struct MatchmakerBuildInput {
    pub partners: Vec<MatchmakerPartnerSummary>,
    pub mode: String,
    pub task_role: String,
    pub role_for_scoring: String,
    pub prefer_cheap: bool,
    pub require_tools: bool,
    pub privacy_local: bool,
    pub max_partners: usize,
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

pub fn build_plan(input: MatchmakerBuildInput) -> MatchmakerBuildResult {
    let mut eligible: Vec<MatchmakerPartnerSummary> = Vec::new();
    let mut rejected_partners: Vec<MatchmakerRejectedPartner> = Vec::new();

    for item in input.partners {
        if input.privacy_local
            && !(item.partner_kind == "local_model" || item.partner_kind == "cli_engine")
        {
            rejected_partners.push(MatchmakerRejectedPartner {
                partner_id: item.partner_id,
                reason: "excluded by privacy_mode=local_only".to_string(),
                category: "privacy".to_string(),
            });
            continue;
        }

        if !item.enabled {
            rejected_partners.push(MatchmakerRejectedPartner {
                partner_id: item.partner_id,
                reason: "partner is disabled".to_string(),
                category: "disabled".to_string(),
            });
            continue;
        }

        if item.overall_score.is_none() {
            rejected_partners.push(MatchmakerRejectedPartner {
                partner_id: item.partner_id,
                reason: "no scorecard available".to_string(),
                category: "insufficient_score".to_string(),
            });
            continue;
        }

        if input.require_tools && (item.role_scores.tool_use.is_none() || !item.supports_tools) {
            rejected_partners.push(MatchmakerRejectedPartner {
                partner_id: item.partner_id,
                reason: "require_tools=true but tool_use score/support is missing".to_string(),
                category: "insufficient_score".to_string(),
            });
            continue;
        }

        eligible.push(item);
    }

    eligible.sort_by(|a, b| {
        role_weighted_score(b, &input.role_for_scoring)
            .partial_cmp(&role_weighted_score(a, &input.role_for_scoring))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.display_name.cmp(&b.display_name))
    });

    let selected_items: Vec<&MatchmakerPartnerSummary> =
        eligible.iter().take(input.max_partners).collect();
    let overflow_items: Vec<&MatchmakerPartnerSummary> =
        eligible.iter().skip(input.max_partners).collect();

    let has_cheap_partner = selected_items
        .iter()
        .any(|item| item.role_scores.compactness.is_some());

    let strategy = strategy(
        &input.mode,
        &input.task_role,
        input.prefer_cheap,
        input.require_tools,
        input.privacy_local,
        selected_items.len(),
        has_cheap_partner,
    );

    let selected_partners: Vec<MatchmakerSelectedPartner> = selected_items
        .iter()
        .enumerate()
        .map(|(rank, item)| {
            let role =
                role_for_partner(strategy, rank, &input.task_role, input.require_tools).to_string();
            let score = role_weighted_score(item, &input.role_for_scoring);
            let reason = explain_selection(
                &item.partner_id,
                &role,
                strategy,
                rank,
                score,
                &input.task_role,
            );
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

    rejected_partners.extend(overflow_items.iter().map(|item| MatchmakerRejectedPartner {
        partner_id: item.partner_id.clone(),
        reason: "lower ranked than selected partners under max_partners".to_string(),
        category: "lower_ranked".to_string(),
    }));

    let roles_for_plan: Vec<(&str, &str)> = selected_items
        .iter()
        .enumerate()
        .map(|(rank, item)| {
            (
                item.partner_id.as_str(),
                role_for_partner(strategy, rank, &input.task_role, input.require_tools),
            )
        })
        .collect();
    let steps = build_execution_plan_steps(strategy, &roles_for_plan);

    let mut warnings: Vec<String> = Vec::new();
    if input.privacy_local && selected_partners.is_empty() {
        warnings.push(
            "No local_only partners matched constraints. Add local_model or cli_engine partners."
                .to_string(),
        );
    }
    if selected_partners.is_empty() {
        warnings
            .push("No partners available. Seed partner profiles and scorecards first.".to_string());
    }
    if input.require_tools && input.prefer_cheap {
        warnings.push(
            "require_tools was prioritized over prefer_cheap to preserve tool capability."
                .to_string(),
        );
    }
    if input.prefer_cheap && !has_cheap_partner && !selected_partners.is_empty() {
        warnings.push(
            "No compactness-scored cheap candidate was available; using standard strategy."
                .to_string(),
        );
    }
    if input.require_tools
        && rejected_partners
            .iter()
            .any(|r| r.reason.contains("tool_use score/support is missing"))
    {
        warnings.push(
            "Some partners were rejected because require_tools=true requires tool_use score and tool support."
                .to_string(),
        );
    }
    if rejected_partners
        .iter()
        .any(|r| r.reason == "no scorecard available")
    {
        warnings.push("Some partners were rejected because no scorecard is available.".to_string());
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
    mode: &str,
    task_role: &str,
    prefer_cheap: bool,
    require_tools: bool,
    privacy_local: bool,
    partner_count: usize,
    has_cheap_partner: bool,
) -> &'static str {
    // Priority 1: no eligible partners.
    if partner_count == 0 {
        return "fallback";
    }

    // Priority 3: require_tools cannot be overridden by cheap preference.
    if require_tools {
        return if partner_count >= 2 {
            "specialist_split"
        } else {
            "single_partner"
        };
    }

    // Priority 4: safety/privacy-sensitive tasks favor specialist split.
    if task_role == "safety" {
        return if partner_count >= 2 {
            "specialist_split"
        } else {
            "single_partner"
        };
    }

    // Priority 5: cheap strategy only when a cheap-eligible partner exists.
    if prefer_cheap && has_cheap_partner {
        return "cheap_routine";
    }

    // Priority 6: explicit mixed mode with >=2 partners.
    if mode == "mixed" && partner_count >= 2 {
        return "specialist_split";
    }

    // Priority 2: privacy local with available local partners.
    if privacy_local {
        return "local_only";
    }

    // Priority 7: coding/reasoning with >=2 partners.
    if (task_role == "coding" || task_role == "reasoning") && partner_count >= 2 {
        return "two_partner_review";
    }

    // Existing mixed fallback when enough partners are available.
    if task_role == "mixed" && partner_count >= 2 {
        return "specialist_split";
    }

    // Priority 8: default single partner.
    if partner_count == 1 {
        return "single_partner";
    }

    match task_role {
        "tool_use" if partner_count >= 2 => "specialist_split",
        _ if partner_count >= 2 => "two_partner_review",
        _ => "single_partner",
    }
}

fn role_for_partner(
    strategy: &str,
    rank: usize,
    task_role: &str,
    require_tools: bool,
) -> &'static str {
    match (strategy, rank) {
        ("cheap_routine", _) => "cheap_worker",
        ("local_only", _) => "primary_worker",
        ("single_partner", 0) if require_tools || task_role == "tool_use" => "tool_specialist",
        ("single_partner", 0) if task_role == "safety" => "safety_checker",
        ("specialist_split", 0) => {
            if require_tools || task_role == "tool_use" {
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
