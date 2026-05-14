use crate::*;

pub(crate) fn handle_action(action: MatchmakerAction) -> anyhow::Result<()> {
    match action {
        MatchmakerAction::Rank {
            role,
            max,
            budget,
            privacy,
        } => {
            let db = open_db()?;
            let (profiles, scorecards) = load_matchmaker_inputs(&db)?;
            let selected_role = parse_matchmaker_role(&role)?;
            let budget_mode = parse_budget_mode(&budget)?;
            let privacy_mode = parse_privacy_mode(&privacy)?;
            ensure_matchmaker_profiles(&profiles)?;

            let request = MatchmakerRequest {
                task_id: "cli-rank".to_string(),
                project_id: "cli".to_string(),
                prompt_preview: format!("role={role}"),
                role_hint: Some(selected_role.clone()),
                complexity_hint: Some(TaskComplexity::Simple),
                max_partners: max.max(1),
                budget_mode,
                privacy_mode,
                required_capabilities: vec![],
                forbidden_capabilities: vec![],
            };

            let result = score_matchmaker_request(
                &format!("mm-{}", uuid::Uuid::new_v4()),
                &request,
                &profiles,
                &scorecards,
            );

            println!("request_id: {}", result.request_id);
            println!("selected_role: {:?}", result.selected_role);
            println!(
                "recommended_partner: {}",
                result.recommended_partner_id.as_deref().unwrap_or("none")
            );
            println!(
                "fallbacks: {}",
                if result.fallback_partner_ids.is_empty() {
                    "-".to_string()
                } else {
                    result.fallback_partner_ids.join(",")
                }
            );
            if !result.warnings.is_empty() {
                println!("warnings: {}", result.warnings.join("|"));
            }

            for (idx, rank) in result.ranked_partners.iter().take(max.max(1)).enumerate() {
                println!(
                    "rank.{} partner={} score={:.3} confidence={:.2} reasons={} warnings={}",
                    idx + 1,
                    rank.partner_id,
                    rank.score,
                    rank.confidence,
                    list_or_dash(&rank.reasons),
                    list_or_dash(&rank.warnings),
                );
            }
        }
        MatchmakerAction::Suggest {
            task,
            task_file,
            role,
            max,
            budget,
            privacy,
        } => {
            let task_text = match (task, task_file) {
                (Some(_), Some(_)) => anyhow::bail!("use either --task or --task-file, not both"),
                (Some(task_text), None) => task_text,
                (None, Some(path)) => std::fs::read_to_string(&path).map_err(|error| {
                    anyhow::anyhow!("failed to read task file '{}': {}", path, error)
                })?,
                (None, None) => anyhow::bail!("provide --task or --task-file"),
            };
            if task_text.trim().is_empty() {
                anyhow::bail!("task input must not be empty");
            }

            let role_hint = role.as_deref().map(parse_matchmaker_role).transpose()?;
            let classification = classify_task(
                &task_text,
                role_hint.as_ref().map(|parsed| match parsed {
                    MatchmakerRole::AnswerSimple => "answer_simple",
                    MatchmakerRole::SummarizeLogs => "summarize_logs",
                    MatchmakerRole::ExtractErrors => "extract_errors",
                    MatchmakerRole::RankFiles => "rank_files",
                    MatchmakerRole::ReviewDiff => "review_diff",
                    MatchmakerRole::CompressContext => "compress_context",
                    MatchmakerRole::SafetyCheck => "safety_check",
                    MatchmakerRole::SchemaRepair => "schema_repair",
                    MatchmakerRole::Unknown => "unknown",
                }),
            );

            let db = open_db()?;
            let (profiles, scorecards) = load_matchmaker_inputs(&db)?;
            ensure_matchmaker_profiles(&profiles)?;

            let request = MatchmakerRequest {
                task_id: "cli-suggest".to_string(),
                project_id: "cli".to_string(),
                prompt_preview: task_text.chars().take(240).collect(),
                role_hint: Some(classification.role.clone()),
                complexity_hint: Some(classification.complexity.clone()),
                max_partners: max.max(1),
                budget_mode: parse_budget_mode(&budget)?,
                privacy_mode: parse_privacy_mode(&privacy)?,
                required_capabilities: vec![],
                forbidden_capabilities: vec![],
            };

            let result = score_matchmaker_request(
                &format!("mm-{}", uuid::Uuid::new_v4()),
                &request,
                &profiles,
                &scorecards,
            );

            println!("request_id: {}", result.request_id);
            println!("selected_role: {:?}", classification.role);
            println!("complexity: {:?}", classification.complexity);
            println!("classifier_confidence: {:.2}", classification.confidence);
            println!("classifier_signals: {}", list_or_dash(&classification.signals));
            println!(
                "recommended_partner: {}",
                result.recommended_partner_id.as_deref().unwrap_or("none")
            );
            if !result.fallback_partner_ids.is_empty() {
                println!("fallbacks: {}", result.fallback_partner_ids.join(","));
            }
            if !result.warnings.is_empty() {
                println!("warnings: {}", result.warnings.join("|"));
            }

            for (idx, rank) in result.ranked_partners.iter().take(max.max(1)).enumerate() {
                println!(
                    "rank.{} partner={} score={:.3} confidence={:.2} reasons={} warnings={}",
                    idx + 1,
                    rank.partner_id,
                    rank.score,
                    rank.confidence,
                    list_or_dash(&rank.reasons),
                    list_or_dash(&rank.warnings),
                );
            }
        }
        MatchmakerAction::Explain {
            partner_id,
            role,
            budget,
            privacy,
        } => {
            let db = open_db()?;
            let (profiles, scorecards) = load_matchmaker_inputs(&db)?;
            ensure_matchmaker_profiles(&profiles)?;
            let selected_role = parse_matchmaker_role(&role)?;
            let request = MatchmakerRequest {
                task_id: "cli-explain".to_string(),
                project_id: "cli".to_string(),
                prompt_preview: format!("explain partner={partner_id} role={role}"),
                role_hint: Some(selected_role.clone()),
                complexity_hint: Some(TaskComplexity::Simple),
                max_partners: profiles.len().max(1),
                budget_mode: parse_budget_mode(&budget)?,
                privacy_mode: parse_privacy_mode(&privacy)?,
                required_capabilities: vec![],
                forbidden_capabilities: vec![],
            };
            let result = score_matchmaker_request(
                &format!("mm-{}", uuid::Uuid::new_v4()),
                &request,
                &profiles,
                &scorecards,
            );

            let rank = result
                .ranked_partners
                .iter()
                .find(|rank| rank.partner_id == partner_id)
                .ok_or_else(|| {
                    anyhow::anyhow!("partner not found in ranked results: {}", partner_id)
                })?;

            println!("partner: {}", rank.partner_id);
            println!("role: {:?}", rank.role);
            println!("score: {:.3}", rank.score);
            println!("confidence: {:.2}", rank.confidence);
            println!("reasons: {}", list_or_dash(&rank.reasons));
            println!("warnings: {}", list_or_dash(&rank.warnings));
            println!(
                "source_scorecard_id: {}",
                rank.source_scorecard_id
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "none".to_string())
            );
            println!(
                "source_suite_id: {}",
                rank.source_suite_id.as_deref().unwrap_or("none")
            );
        }
    }

    Ok(())
}
