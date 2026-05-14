use super::*;

impl CortexHandlers {
    fn handle_cortex_submit(&self, request: &McpRequest, args: &Value) -> McpResponse {
        let tool = args
            .get("tool")
            .and_then(|value| value.as_str())
            .unwrap_or("worker.answer_simple");
        let text = args.get("text").and_then(|value| value.as_str()).unwrap_or("");

        if text.is_empty() {
            return McpResponse::error(request.id.clone(), -32602, "text is required");
        }

        if let Err(error) = self.ensure_db() {
            return McpResponse::error(request.id.clone(), -32603, &error);
        }

        let route_policy = args
            .get("route_policy")
            .and_then(|value| value.as_str())
            .unwrap_or("auto");
        let project_id = args
            .get("project_id")
            .and_then(|value| value.as_str())
            .unwrap_or("mcp-session");

        let job_id_str = match self.create_queued_job(tool, text, project_id, route_policy, None) {
            Ok(job_id) => job_id,
            Err(error) => return McpResponse::error(request.id.clone(), -32603, &error),
        };

        let (dispatch, poll_after_ms) = match self.dispatch_scheduler_job(job_id_str.clone()) {
            Ok(()) => ("enqueued", 100),
            Err(error) if error.contains("backpressure") => {
                let _ = self.with_db(|db| {
                    JobStore::new(db.conn())
                        .insert_job_event(
                            &uuid::Uuid::new_v4().to_string(),
                            &job_id_str,
                            "dispatch_deferred",
                            "Scheduler dispatch deferred by backpressure",
                            None,
                        )
                        .map_err(|err| err.to_string())?;
                    Ok(())
                });
                ("backpressure", 500)
            }
            Err(error) => return McpResponse::error(request.id.clone(), -32603, &error),
        };

        McpResponse::success(
            request.id.clone(),
            serde_json::json!({
                "job_id": job_id_str,
                "status": "queued",
                "dispatch": dispatch,
                "poll_after_ms": poll_after_ms,
                "do_not_retry": true,
            }),
        )
    }

    fn handle_cortex_status(&self, request: &McpRequest, args: &Value) -> McpResponse {
        let job_id = args.get("job_id").and_then(|value| value.as_str()).unwrap_or("");

        if job_id.is_empty() {
            return McpResponse::error(request.id.clone(), -32602, "job_id is required");
        }

        if let Err(error) = self.ensure_db() {
            return McpResponse::error(request.id.clone(), -32603, &error);
        }

        match self.with_db(|db| {
            let store = JobStore::new(db.conn());
            store.get_job(job_id).map_err(|error| error.to_string())
        }) {
            Ok(Some(job)) => {
                let compact = job.compact_summary.as_deref().unwrap_or("");
                let truncated = ContextFitter::truncate_middle(compact, 250);
                McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "job_id": job.job_id,
                        "state": job.state,
                        "progress": truncated,
                        "poll_after_ms": 250,
                        "do_not_retry": true,
                        "created_at": job.created_at,
                    }),
                )
            }
            Ok(None) => McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "error": "not_found",
                    "message": "No job found with that ID",
                }),
            ),
            Err(error) => error,
        }
    }

    fn handle_cortex_result(&self, request: &McpRequest, args: &Value) -> McpResponse {
        let job_id = args.get("job_id").and_then(|value| value.as_str()).unwrap_or("");
        let detail = args
            .get("detail")
            .and_then(|value| value.as_bool())
            .unwrap_or(false);

        if job_id.is_empty() {
            return McpResponse::error(request.id.clone(), -32602, "job_id is required");
        }

        if let Err(error) = self.ensure_db() {
            return McpResponse::error(request.id.clone(), -32603, &error);
        }

        let job = match self.with_db(|db| {
            let store = JobStore::new(db.conn());
            store.get_job(job_id).map_err(|error| error.to_string())
        }) {
            Ok(Some(job)) => job,
            Ok(None) => {
                return McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "error": "not_found",
                        "message": "No job found with that ID",
                    }),
                );
            }
            Err(error) => return error,
        };

        let job_state = job.state.clone();

        if job_state != "done" && job_state != "failed" {
            return McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "status": "not_ready",
                    "state": job_state,
                    "poll_after_ms": 250,
                    "do_not_retry": true,
                    "message": format!("Job is still {}. Poll status for progress.", job_state),
                }),
            );
        }

        match self.with_db(|db| {
            let store = ResultStore::new(db.conn());
            store.get_result_by_job_id(job_id).map_err(|error| error.to_string())
        }) {
            Ok(Some(result)) => {
                let output = if detail {
                    result
                        .full_output
                        .as_deref()
                        .unwrap_or(&result.compact_output)
                        .to_string()
                } else {
                    result.compact_output.clone()
                };
                McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "job_id": result.job_id,
                        "output": output,
                        "output_mode": result.output_mode,
                        "token_estimate": result.token_estimate,
                        "created_at": result.created_at,
                    }),
                )
            }
            Ok(None) => {
                if job_state == "failed" {
                    McpResponse::success(
                        request.id.clone(),
                        serde_json::json!({
                            "status": "failed",
                            "state": job_state,
                            "do_not_retry": true,
                            "message": job.compact_summary.unwrap_or_else(|| "Job failed".to_string()),
                        }),
                    )
                } else {
                    McpResponse::success(
                        request.id.clone(),
                        serde_json::json!({
                            "status": "not_ready",
                            "state": job_state,
                            "poll_after_ms": 250,
                            "do_not_retry": true,
                            "message": "Job is done but no result yet. Poll again shortly.",
                        }),
                    )
                }
            }
            Err(error) => error,
        }
    }

    fn handle_cortex_run(&self, request: &McpRequest, args: &Value) -> McpResponse {
        let tool = args
            .get("tool")
            .and_then(|value| value.as_str())
            .unwrap_or("worker.answer_simple");
        let text = args.get("text").and_then(|value| value.as_str()).unwrap_or("");

        if text.is_empty() {
            return McpResponse::error(request.id.clone(), -32602, "text is required");
        }

        if let Err(error) = self.ensure_db() {
            return McpResponse::error(request.id.clone(), -32603, &error);
        }

        let run_db = match Database::open(&self.resolved_db_path()) {
            Ok(db) => db,
            Err(error) => return McpResponse::error(request.id.clone(), -32603, &error.to_string()),
        };
        if let Err(error) = run_db.migrate() {
            return McpResponse::error(request.id.clone(), -32603, &error.to_string());
        }

        let input_hash = hash_input(text);
        let job_id = cortex_core::types::JobId::new();
        let job_id_str = job_id.to_string();
        let project_id = args
            .get("project_id")
            .and_then(|value| value.as_str())
            .unwrap_or("mcp-session");

        let run_result: Result<_, String> = (|| {
            let store = JobStore::new(run_db.conn());
            store
                .insert_job(
                    &job_id_str,
                    project_id,
                    tool,
                    &input_hash,
                    "running",
                    "normal",
                    None,
                    None,
                    Some("auto"),
                    Some(&serde_json::json!({"input": text}).to_string()),
                )
                .map_err(|error| error.to_string())?;

            store
                .insert_job_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &job_id_str,
                    "running",
                    "Sync run started",
                    None,
                )
                .map_err(|error| error.to_string())?;

            let registry = Self::runtime_registry(&run_db)?;
            let policy = Self::provider_execution_policy()?;
            let completed =
                WorkerRuntime::complete_single_with_registry(&run_db, &job_id_str, &registry, &policy);
            let job = store.get_job(&job_id_str).map_err(|error| error.to_string())?;
            let result = ResultStore::new(run_db.conn())
                .get_result_by_job_id(&job_id_str)
                .map_err(|error| error.to_string())?;

            Ok((completed, job, result))
        })();

        match run_result {
            Err(error) => McpResponse::error(request.id.clone(), -32603, &error),
            Ok((_, Some(job), Some(result))) => McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "job_id": job.job_id,
                    "output": result.compact_output,
                    "output_mode": result.output_mode,
                    "token_estimate": result.token_estimate,
                    "created_at": result.created_at,
                }),
            ),
            Ok((completed, Some(job), None)) if job.state == "failed" || !completed => {
                McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "job_id": job.job_id,
                        "status": "failed",
                        "state": job.state,
                        "do_not_retry": true,
                        "message": job.compact_summary.unwrap_or_else(|| "Job failed".to_string()),
                    }),
                )
            }
            Ok((_, Some(job), None)) => McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "job_id": job.job_id,
                    "status": "not_ready",
                    "state": job.state,
                }),
            ),
            Ok((_, None, _)) => {
                McpResponse::error(request.id.clone(), -32603, "job disappeared during sync run")
            }
        }
    }

    fn handle_cortex_batch(&self, request: &McpRequest, args: &Value) -> McpResponse {
        if let Some(batch_id) = args.get("batch_id").and_then(|value| value.as_str()) {
            if let Err(error) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &error);
            }

            match self.with_db(|db| Self::read_batch_aggregate(db, batch_id)) {
                Ok(payload) => return McpResponse::success(request.id.clone(), payload),
                Err(error) => return error,
            }
        }

        let jobs = match args.get("jobs").and_then(|value| value.as_array()) {
            Some(items) => items,
            None => {
                return McpResponse::error(request.id.clone(), -32602, "jobs array is required");
            }
        };

        if jobs.is_empty() {
            return McpResponse::error(request.id.clone(), -32602, "jobs array cannot be empty");
        }

        if jobs.len() > BATCH_MAX_ITEMS {
            return McpResponse::error(
                request.id.clone(),
                -32602,
                &format!("batch size exceeds cap of {}", BATCH_MAX_ITEMS),
            );
        }

        if let Err(error) = self.ensure_db() {
            return McpResponse::error(request.id.clone(), -32603, &error);
        }

        let project_id = args
            .get("project_id")
            .and_then(|value| value.as_str())
            .unwrap_or("mcp-session");
        let route_policy = args
            .get("route_policy")
            .and_then(|value| value.as_str())
            .unwrap_or("auto");
        let batch_id = cortex_core::types::JobId::new().to_string();

        let mut validated_jobs: Vec<(&str, &str, usize)> = Vec::new();
        for (index, job) in jobs.iter().enumerate() {
            let tool = job
                .get("tool")
                .and_then(|value| value.as_str())
                .unwrap_or("worker.answer_simple");
            let text = job
                .get("text")
                .and_then(|value| value.as_str())
                .unwrap_or("");
            if text.is_empty() {
                return McpResponse::error(
                    request.id.clone(),
                    -32602,
                    &format!("batch job {} text is required", index),
                );
            }
            validated_jobs.push((tool, text, index));
        }

        let parent_insert = self.with_db(|db| {
            let store = JobStore::new(db.conn());
            let metadata = serde_json::json!({
                "kind": "batch_parent",
                "batch_id": batch_id,
                "project_id": project_id,
                "child_job_ids": [],
            });
            store
                .insert_job(
                    &batch_id,
                    project_id,
                    "worker.batch",
                    &hash_input(&batch_id),
                    "batch_pending",
                    "normal",
                    None,
                    None,
                    Some(route_policy),
                    Some(&metadata.to_string()),
                )
                .map_err(|error| error.to_string())?;
            store
                .insert_job_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &batch_id,
                    "queued",
                    &format!("Batch accepted with {} jobs", validated_jobs.len()),
                    None,
                )
                .map_err(|error| error.to_string())?;
            Ok(())
        });

        if let Err(error) = parent_insert {
            return error;
        }

        let mut child_job_ids = Vec::new();
        for (tool, text, index) in validated_jobs {
            let job_id = match self.create_queued_job(
                tool,
                text,
                project_id,
                route_policy,
                Some(serde_json::json!({
                    "batch_id": batch_id,
                    "batch_index": index,
                })),
            ) {
                Ok(job_id) => job_id,
                Err(error) => {
                    let _ = self.with_db(|db| {
                        JobStore::new(db.conn())
                            .insert_job_event(
                                &uuid::Uuid::new_v4().to_string(),
                                &batch_id,
                                "dispatch_deferred",
                                &format!("Batch child insert stopped at index {}", index),
                                None,
                            )
                            .map_err(|err| err.to_string())?;
                        Ok(())
                    });
                    return McpResponse::error(request.id.clone(), -32603, &error);
                }
            };
            child_job_ids.push(job_id);
        }

        let parent_finalize = self.with_db(|db| {
            let store = JobStore::new(db.conn());
            let metadata = serde_json::json!({
                "kind": "batch_parent",
                "batch_id": batch_id,
                "project_id": project_id,
                "child_job_ids": child_job_ids.clone(),
            });
            store
                .update_job_metadata(&batch_id, &metadata.to_string())
                .map_err(|error| error.to_string())?;
            store
                .update_job_state(&batch_id, "batch_queued")
                .map_err(|error| error.to_string())?;
            store
                .update_job_compact_summary(
                    &batch_id,
                    &format!("Batch accepted with {} child jobs", child_job_ids.len()),
                )
                .map_err(|error| error.to_string())?;
            Ok(())
        });

        if let Err(error) = parent_finalize {
            return error;
        }

        for child_job_id in &child_job_ids {
            if let Err(error) = self.dispatch_scheduler_job(child_job_id.to_string()) {
                if error.contains("backpressure") {
                    let _ = self.with_db(|db| {
                        let store = JobStore::new(db.conn());
                        store
                            .insert_job_event(
                                &uuid::Uuid::new_v4().to_string(),
                                child_job_id,
                                "dispatch_deferred",
                                "Scheduler dispatch deferred by backpressure",
                                None,
                            )
                            .map_err(|err| err.to_string())?;
                        store
                            .insert_job_event(
                                &uuid::Uuid::new_v4().to_string(),
                                &batch_id,
                                "dispatch_deferred",
                                "One or more batch children deferred by scheduler backpressure",
                                None,
                            )
                            .map_err(|err| err.to_string())?;
                        Ok(())
                    });
                    continue;
                }
                return McpResponse::error(request.id.clone(), -32603, &error);
            }
        }

        let aggregate = match self.with_db(|db| Self::read_batch_aggregate(db, &batch_id)) {
            Ok(payload) => payload,
            Err(error) => return error,
        };

        McpResponse::success(
            request.id.clone(),
            serde_json::json!({
                "batch_id": batch_id,
                "child_job_ids": aggregate["child_job_ids"],
                "total": aggregate["total"],
                "poll_after_ms": 250,
                "status": aggregate["status"],
                "queued_count": aggregate["queued_count"],
                "running_count": aggregate["running_count"],
                "waiting_rate_limit_count": aggregate["waiting_rate_limit_count"],
                "other_count": aggregate["other_count"],
                "failed_count": aggregate["failed_count"],
                "done_count": aggregate["done_count"],
                "compact_summaries": aggregate["compact_summaries"],
            }),
        )
    }

    fn create_queued_job(
        &self,
        tool: &str,
        text: &str,
        project_id: &str,
        route_policy: &str,
        metadata_extra: Option<Value>,
    ) -> Result<String, String> {
        let job_id = cortex_core::types::JobId::new().to_string();
        let input_hash = hash_input(text);
        let metadata = match metadata_extra {
            Some(Value::Object(mut object)) => {
                object.insert("input".to_string(), serde_json::json!(text));
                Value::Object(object)
            }
            _ => serde_json::json!({"input": text}),
        };

        self.with_db(|db| {
            let store = JobStore::new(db.conn());
            store
                .insert_job(
                    &job_id,
                    project_id,
                    tool,
                    &input_hash,
                    "queued",
                    "normal",
                    None,
                    None,
                    Some(route_policy),
                    Some(&metadata.to_string()),
                )
                .map_err(|error| error.to_string())?;
            store
                .insert_job_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &job_id,
                    "queued",
                    "Job submitted",
                    None,
                )
                .map_err(|error| error.to_string())?;
            Ok(())
        })
        .map_err(|response| {
            response
                .error
                .as_ref()
                .map(|error| error.message.clone())
                .unwrap_or_else(|| "failed to insert job".to_string())
        })?;

        Ok(job_id)
    }

    fn read_batch_aggregate(db: &Database, batch_id: &str) -> Result<Value, String> {
        let store = JobStore::new(db.conn());
        let parent = store
            .get_job(batch_id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("batch not found: {}", batch_id))?;
        let metadata = parent
            .metadata
            .as_deref()
            .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
            .ok_or_else(|| format!("batch metadata missing: {}", batch_id))?;
        if metadata
            .get("kind")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            != "batch_parent"
        {
            return Err(format!("job is not a batch parent: {}", batch_id));
        }

        let child_job_ids: Vec<String> = metadata
            .get("child_job_ids")
            .and_then(|value| value.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|value| value.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();

        let mut done_count = 0usize;
        let mut failed_count = 0usize;
        let mut queued_count = 0usize;
        let mut running_count = 0usize;
        let mut waiting_rate_limit_count = 0usize;
        let mut other_count = 0usize;
        let mut compact_summaries = Vec::new();

        for child_job_id in &child_job_ids {
            if let Some(child) = store.get_job(child_job_id).map_err(|error| error.to_string())? {
                match child.state.as_str() {
                    "done" => done_count += 1,
                    "failed" => failed_count += 1,
                    "queued" => queued_count += 1,
                    "running" => running_count += 1,
                    "waiting_rate_limit" => waiting_rate_limit_count += 1,
                    _ => other_count += 1,
                }

                if compact_summaries.len() < BATCH_SUMMARY_LIMIT {
                    let summary = child
                        .compact_summary
                        .clone()
                        .filter(|value| !value.trim().is_empty())
                        .unwrap_or_else(|| {
                            child
                                .metadata
                                .as_deref()
                                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                                .and_then(|json| {
                                    json.get("input")
                                        .and_then(|value| value.as_str())
                                        .map(str::to_string)
                                })
                                .unwrap_or_else(|| "(no summary)".to_string())
                        });
                    compact_summaries.push(serde_json::json!({
                        "job_id": child.job_id,
                        "state": child.state,
                        "summary": ContextFitter::compact_result(&summary, 120),
                    }));
                }
            }
        }

        let total = child_job_ids.len();
        let status = if total > 0 && done_count == total {
            "done"
        } else if failed_count > 0
            && queued_count == 0
            && running_count == 0
            && waiting_rate_limit_count == 0
        {
            "failed"
        } else if running_count > 0 {
            "running"
        } else if waiting_rate_limit_count > 0 {
            "waiting_rate_limit"
        } else if queued_count > 0 {
            "queued"
        } else {
            "mixed"
        };

        let parent_state = match status {
            "queued" => "batch_queued",
            "running" => "batch_running",
            "waiting_rate_limit" => "batch_waiting_rate_limit",
            "failed" => "failed",
            "mixed" => "batch_mixed",
            _ => "done",
        };
        let summary = format!(
            "batch {}: done={} failed={} queued={} running={} waiting_rate_limit={} other={}",
            batch_id,
            done_count,
            failed_count,
            queued_count,
            running_count,
            waiting_rate_limit_count,
            other_count
        );
        let _ = store.update_job_state(batch_id, parent_state);
        let _ = store.update_job_compact_summary(
            batch_id,
            &ContextFitter::compact_result(&summary, 250),
        );

        Ok(serde_json::json!({
            "batch_id": batch_id,
            "child_job_ids": child_job_ids,
            "total": total,
            "poll_after_ms": 250,
            "do_not_retry": true,
            "status": status,
            "done_count": done_count,
            "failed_count": failed_count,
            "queued_count": queued_count,
            "running_count": running_count,
            "waiting_rate_limit_count": waiting_rate_limit_count,
            "other_count": other_count,
            "compact_summaries": compact_summaries,
        }))
    }

    fn handle_cortex_resume_context(&self, request: &McpRequest, args: &Value) -> McpResponse {
        let project_id = args
            .get("project_id")
            .and_then(|value| value.as_str())
            .unwrap_or("default");

        if let Err(error) = self.ensure_db() {
            return McpResponse::error(request.id.clone(), -32603, &error);
        }

        match self.with_db(|db| {
            let store = JobStore::new(db.conn());
            let jobs = store
                .list_jobs_by_project(project_id, None, 10)
                .map_err(|error| error.to_string())?;
            let brief = store
                .project_brief(project_id, 10, 800)
                .map_err(|error| error.to_string())?;
            let summary: Vec<serde_json::Value> = jobs
                .iter()
                .map(|job| {
                    serde_json::json!({
                        "job_id": job.job_id,
                        "tool": job.tool_id,
                        "state": job.state,
                        "compact": job.compact_summary,
                    })
                })
                .collect();
            Ok((project_id, brief, summary))
        }) {
            Ok((project_id, brief, summary)) => McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "project_id": project_id,
                    "brief": brief,
                    "recent_jobs": summary,
                    "message": format!("{} recent jobs found", summary.len()),
                }),
            ),
            Err(error) => error,
        }
    }
}
