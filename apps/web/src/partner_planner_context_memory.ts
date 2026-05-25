import type {
  ContextIngestResponse,
  ContextQueryResponse,
  PartnerPlannerGuardrails,
} from "./types";

type PlannerTone = "neutral" | "accent" | "success" | "warning" | "danger";

type PlannerChip = {
  label: string;
  tone: PlannerTone;
  chip?: boolean;
};

export interface PartnerContextMemoryState {
  projectId: string;
  queryText: string;
  limit: number;
  ingestStatus: "idle" | "loading" | "success" | "error";
  queryStatus: "idle" | "loading" | "success" | "error";
  ingest?: ContextIngestResponse;
  query?: ContextQueryResponse;
  ingestError?: string;
  queryError?: string;
}

export interface PartnerContextMemoryApi {
  postContextIngest(
    workflowId: string,
    projectId: string,
    guardrails?: PartnerPlannerGuardrails,
  ): Promise<ContextIngestResponse>;
  getContextQuery(
    projectId: string,
    queryText: string,
    limit: number,
  ): Promise<ContextQueryResponse>;
}

export interface PartnerContextMemoryHelpers {
  renderCard(title: string, body: HTMLElement[]): HTMLElement;
  createText(tagName: string, text: string, className?: string): HTMLElement;
  createChipRow(items: PlannerChip[]): HTMLElement;
  createStatusLine(): HTMLElement;
  setStatusLine(target: HTMLElement, message: string, tone: PlannerTone): void;
  createMetricCard(
    label: string,
    value: string,
    detail?: string,
    tone?: PlannerTone,
  ): HTMLElement;
  createInfoGrid(pairs: Array<[string, string]>): HTMLElement;
  createListSection(title: string, items: string[], emptyText: string): HTMLElement;
  humanizeWorkflowId(workflow: string): string;
  summaryValue(value: string): string;
  formatPlannerError(error: unknown): string;
}

export interface RenderPartnerContextMemoryCardArgs {
  selectedWorkflow: string;
  getState: () => PartnerContextMemoryState;
  setState: (state: PartnerContextMemoryState) => void;
  getLoadVersion: () => number;
  api: PartnerContextMemoryApi;
  getGuardrails: () => PartnerPlannerGuardrails | undefined;
  helpers: PartnerContextMemoryHelpers;
}

export function renderPartnerContextMemoryCard(
  args: RenderPartnerContextMemoryCardArgs,
): HTMLElement {
  const {
    selectedWorkflow,
    getState,
    setState,
    getLoadVersion,
    api,
    getGuardrails,
    helpers,
  } = args;

  const card = helpers.renderCard("Partner Memory Context", [
    helpers.createText(
      "p",
      "Persist compact workflow context into the local SQLite memory layer, then query bounded capsule hits without replaying raw tool output.",
      "panel-note",
    ),
    helpers.createChipRow([
      { label: "local SQLite", tone: "success" },
      { label: "bounded hits", tone: "success" },
      { label: "compact capsules only", tone: "success" },
      { label: "raw output avoided", tone: "success" },
    ]),
  ]);
  card.setAttribute("data-testid", "partner-planner-context-memory-card");

  const controls = document.createElement("div");
  controls.className = "routing-controls";

  const initialState = getState();

  const projectField = document.createElement("label");
  projectField.className = "control-field";
  projectField.appendChild(helpers.createText("span", "Project ID", "info-label"));
  const projectInput = document.createElement("input");
  projectInput.type = "text";
  projectInput.value = initialState.projectId;
  projectInput.placeholder = "default";
  projectInput.setAttribute("data-testid", "partner-planner-context-project");
  projectField.appendChild(projectInput);
  controls.appendChild(projectField);

  const queryField = document.createElement("label");
  queryField.className = "control-field";
  queryField.appendChild(helpers.createText("span", "Memory query", "info-label"));
  const queryInput = document.createElement("input");
  queryInput.type = "text";
  queryInput.value = initialState.queryText;
  queryInput.placeholder = "project";
  queryInput.setAttribute("data-testid", "partner-planner-context-query");
  queryField.appendChild(queryInput);
  controls.appendChild(queryField);

  const limitField = document.createElement("label");
  limitField.className = "control-field";
  limitField.appendChild(helpers.createText("span", "Hit limit", "info-label"));
  const limitSelect = document.createElement("select");
  limitSelect.setAttribute("data-testid", "partner-planner-context-limit");
  for (const value of [3, 5, 10]) {
    const option = document.createElement("option");
    option.value = String(value);
    option.textContent = String(value);
    if (initialState.limit === value) {
      option.selected = true;
    }
    limitSelect.appendChild(option);
  }
  limitField.appendChild(limitSelect);
  controls.appendChild(limitField);

  const actions = document.createElement("div");
  actions.className = "button-row";

  const ingestButton = document.createElement("button");
  ingestButton.type = "button";
  ingestButton.textContent = "Store Workflow Context";
  ingestButton.setAttribute("data-testid", "partner-planner-context-ingest");

  const queryButton = document.createElement("button");
  queryButton.type = "button";
  queryButton.textContent = "Search Memory";
  queryButton.setAttribute("data-testid", "partner-planner-context-query-run");

  actions.appendChild(ingestButton);
  actions.appendChild(queryButton);

  const memoryStatus = helpers.createStatusLine();
  memoryStatus.setAttribute("data-testid", "partner-planner-context-status");

  const memoryResults = document.createElement("div");
  memoryResults.setAttribute("data-testid", "partner-planner-context-results");

  const syncMemoryInputs = (): void => {
    const parsed = Number.parseInt(limitSelect.value, 10);
    setState({
      ...getState(),
      projectId: projectInput.value.trim() || "default",
      queryText: queryInput.value.trim(),
      limit: Number.isFinite(parsed) ? parsed : 5,
    });
  };

  const renderMemoryState = (): void => {
    const state = getState();
    const isBusy =
      state.ingestStatus === "loading" || state.queryStatus === "loading";
    ingestButton.disabled = isBusy;
    queryButton.disabled = isBusy;

    if (state.ingestStatus === "loading") {
      helpers.setStatusLine(
        memoryStatus,
        `Persisting compact ${helpers.humanizeWorkflowId(selectedWorkflow)} context for ${state.projectId}...`,
        "neutral",
      );
    } else if (state.queryStatus === "loading") {
      helpers.setStatusLine(
        memoryStatus,
        `Searching memory for \"${helpers.summaryValue(state.queryText || "project")}\"...`,
        "neutral",
      );
    } else if (state.queryError) {
      helpers.setStatusLine(memoryStatus, state.queryError, "danger");
    } else if (state.ingestError) {
      helpers.setStatusLine(memoryStatus, state.ingestError, "danger");
    } else if (state.query) {
      helpers.setStatusLine(
        memoryStatus,
        `Found ${state.query.hit_count} memory hit(s) for ${state.query.project_id}.`,
        "success",
      );
    } else if (state.ingest) {
      helpers.setStatusLine(
        memoryStatus,
        `Stored ${state.ingest.stored.selected_capsules} compact capsule(s) for ${helpers.humanizeWorkflowId(selectedWorkflow)} in ${state.ingest.project_id}.`,
        "success",
      );
    } else {
      helpers.setStatusLine(
        memoryStatus,
        "Store a compact workflow pack, then search the local memory layer.",
        "neutral",
      );
    }

    memoryResults.replaceChildren();

    if (!state.ingest && !state.query) {
      memoryResults.appendChild(
        helpers.createText(
          "p",
          "No memory context stored in this panel yet. Use the buttons above to persist a compact workflow pack and run a bounded retrieval query.",
          "panel-note",
        ),
      );
      return;
    }

    if (state.ingest) {
      const ingest = state.ingest;
      const metrics = document.createElement("div");
      metrics.className = "metric-grid";
      metrics.appendChild(
        helpers.createMetricCard(
          "Stored capsules",
          String(ingest.stored.selected_capsules),
          "Selected compact items persisted",
          "success",
        ),
      );
      metrics.appendChild(
        helpers.createMetricCard(
          "Omitted capsules",
          String(ingest.stored.omitted_capsules),
          "Trimmed from stored compact pack",
          ingest.stored.omitted_capsules > 0 ? "warning" : "neutral",
        ),
      );
      metrics.appendChild(
        helpers.createMetricCard(
          "Compact tokens",
          String(ingest.stored.compact_tokens_sent),
          "Stored prompt-sized context",
          "accent",
        ),
      );
      metrics.appendChild(
        helpers.createMetricCard(
          "Raw tokens avoided",
          String(ingest.stored.raw_tokens_avoided),
          "Avoided before memory persistence",
          ingest.stored.raw_tokens_avoided > 0 ? "success" : "neutral",
        ),
      );

      memoryResults.appendChild(
        helpers.renderCard("Stored Pack", [
          helpers.createInfoGrid([
            ["workflow_id", ingest.workflow_id],
            ["project_id", ingest.project_id],
            ["pack_id", ingest.stored.pack_id],
            ["trace_id", ingest.stored.trace_id],
          ]),
          metrics,
          helpers.createListSection(
            "Selected capsules",
            ingest.context_pack.selected_capsules.map(
              (item) =>
                `${helpers.summaryValue(item.capsule.summary)} · ${helpers.summaryValue(item.capsule.source_uri)}`,
            ),
            "No selected capsules stored.",
          ),
          helpers.createListSection(
            "Retrieval lanes",
            ingest.context_pack.trace.retrieval.map(
              (lane) => `${lane.lane}: ${lane.hits}`,
            ),
            "No retrieval lanes recorded.",
          ),
        ]),
      );
    }

    if (state.query) {
      const query = state.query;
      memoryResults.appendChild(
        helpers.renderCard("Query Results", [
          helpers.createInfoGrid([
            ["project_id", query.project_id],
            ["query", query.query],
            ["limit", String(query.limit)],
            ["hit_count", String(query.hit_count)],
          ]),
          helpers.createListSection(
            "Bounded hits",
            query.hits.map((hit) => {
              const summary = helpers.summaryValue(hit.summary ?? hit.source_uri);
              const preview = hit.preview
                ? ` · ${helpers.summaryValue(hit.preview)}`
                : "";
              return `${summary} [${hit.kind}] score=${hit.score} matched=${hit.matched_terms}${preview}`;
            }),
            "No memory hits yet.",
          ),
        ]),
      );
    }
  };

  ingestButton.addEventListener("click", () => {
    syncMemoryInputs();
    const actionLoad = getLoadVersion();
    setState({
      ...getState(),
      ingestStatus: "loading",
      ingestError: undefined,
    });
    renderMemoryState();

    void api
      .postContextIngest(selectedWorkflow, getState().projectId, getGuardrails())
      .then((response) => {
        if (actionLoad !== getLoadVersion()) {
          return;
        }
        setState({
          ...getState(),
          ingestStatus: "success",
          ingest: response,
          ingestError: undefined,
        });
        renderMemoryState();
      })
      .catch((error) => {
        if (actionLoad !== getLoadVersion()) {
          return;
        }
        setState({
          ...getState(),
          ingestStatus: "error",
          ingestError: `Context ingest failed: ${helpers.formatPlannerError(error)}`,
        });
        renderMemoryState();
      });
  });

  queryButton.addEventListener("click", () => {
    syncMemoryInputs();
    const state = getState();
    if (!state.queryText) {
      setState({
        ...state,
        queryStatus: "error",
        queryError: "Memory query text is required.",
      });
      renderMemoryState();
      return;
    }

    const actionLoad = getLoadVersion();
    setState({
      ...state,
      queryStatus: "loading",
      queryError: undefined,
    });
    renderMemoryState();

    void api
      .getContextQuery(getState().projectId, getState().queryText, getState().limit)
      .then((response) => {
        if (actionLoad !== getLoadVersion()) {
          return;
        }
        setState({
          ...getState(),
          queryStatus: "success",
          query: response,
          queryError: undefined,
        });
        renderMemoryState();
      })
      .catch((error) => {
        if (actionLoad !== getLoadVersion()) {
          return;
        }
        setState({
          ...getState(),
          queryStatus: "error",
          queryError: `Memory query failed: ${helpers.formatPlannerError(error)}`,
        });
        renderMemoryState();
      });
  });

  card.appendChild(controls);
  card.appendChild(actions);
  card.appendChild(memoryStatus);
  card.appendChild(memoryResults);
  renderMemoryState();
  return card;
}