use serde::Serialize;

#[derive(Clone)]
pub struct DashboardRoute {
    pub method: &'static str,
    pub path: &'static str,
}

const ROUTES: &[DashboardRoute] = &[
    DashboardRoute {
        method: "GET",
        path: "/api/status",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/config/status",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/providers",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/cli-engines",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/cli-engines/validations",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/tools",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/partners",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/arena/runs",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/council/plans",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/benchmarks/partners",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/benchmarks/compare",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/cache/status",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/config/validate",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/cli-engines/probe",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/cache/refresh",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/benchmarks/recommend",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/matchmaker/plan",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/matchmaker/create-plan",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/matchmaker/plans",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/matchmaker/plans/{plan_id}",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/matchmaker/plans/{plan_id}/cancel",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/matchmaker/plans/{plan_id}/execute",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/setup/providers",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/setup/cli-engines",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/setup/config/validate",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/setup/cli-engines/probe",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/setup/cache/refresh",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/partner/plan",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/partner/budget",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/partner/route",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/context/query",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/context/ingest",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/partner/auto-select",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/partner/hybrid-plan",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/partner/token-report",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/partner/provider-parity",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/alpha/status",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/alpha/report",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/alpha/demo-data/status",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/alpha/demo-data/seed",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/alpha/demo-data/clear",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/alpha/demo-flow/preview",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/alpha/demo-flow/create-plan",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/alpha/demo-flow/execute-mock",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/tools/snapshots/status",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/tools/snapshots/recent",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/tools/snapshots/read",
    },
];

#[derive(Debug, Serialize)]
pub struct DashboardRouteLine {
    pub method: &'static str,
    pub path: &'static str,
}

pub fn registered_routes() -> &'static [DashboardRoute] {
    ROUTES
}

pub fn route_lines() -> Vec<DashboardRouteLine> {
    registered_routes()
        .iter()
        .map(|route| DashboardRouteLine {
            method: route.method,
            path: route.path,
        })
        .collect()
}
