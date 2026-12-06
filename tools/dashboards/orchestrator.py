#!/usr/bin/env python3
"""Write ``deploy/dashboards/orchestrator.json``: is the orchestrator a bottleneck (ADR 0127).

Standard library only: a dashboard is data, and data belongs in a script a reviewer can read, not in a Grafana export a person dragged. Run
it, or ``sh tools/dashboards/regenerate.sh`` for all of them, and commit the result; the script also fails when a panel queries a metric the
orchestrator does not emit, so a renamed metric cannot leave a panel empty.

The panels read what ``GET /metrics`` writes (Prometheus text): the latency of each procedure, the orchestrator's own time per event and before
the agent is called, the agents' share kept apart, the streams in flight and the events a stream dropped, and the saturation the alerts watch
(dispatcher slots, database pool, the oldest due outbox row). The data source is a variable, so the dashboard reads whichever Prometheus-compatible
store scrapes the orchestrator.
"""

from __future__ import annotations

import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
DATASOURCE = {"type": "prometheus", "uid": "${datasource}"}

# Every metric a panel may query, as the orchestrator emits it: the `# TYPE` line of one of these files names it.
SOURCES = [
    "orchestrator/crates/api/src/metrics.rs",
    "orchestrator/crates/api/src/rpc_metrics.rs",
    "orchestrator/crates/ports/src/agent_metrics.rs",
]


def quantile(q, metric, by, selector=""):
    return f"histogram_quantile({q}, sum by ({by}, le) (rate({metric}_bucket{selector}[$__rate_interval])))"


PANELS = [
    ("Procedure latency, p95", "s", [(quantile(0.95, "orch_rpc_duration_seconds", "procedure"), "{{procedure}}", ["orch_rpc_duration_seconds"])],
     "How long each procedure takes, from the request in to the response out (the first byte, for a stream)."),
    ("Orchestrator's own time per event", "s", [
        (quantile(0.50, "orch_hop_added_seconds", "phase", '{phase="event"}'), "p50", ["orch_hop_added_seconds"]),
        (quantile(0.99, "orch_hop_added_seconds", "phase", '{phase="event"}'), "p99", ["orch_hop_added_seconds"]),
    ], "How long the orchestrator holds an event of an agent's stream before it asks for the next. Never contains the agent's time. The alert is p99 above 50 ms."),
    ("Orchestrator's time before it calls the agent", "s", [
        (quantile(0.50, "orch_hop_added_seconds", "phase", '{phase="first_byte"}'), "p50", ["orch_hop_added_seconds"]),
        (quantile(0.99, "orch_hop_added_seconds", "phase", '{phase="first_byte"}'), "p99", ["orch_hop_added_seconds"]),
    ], "From the outbox row being made to the agent call going out, at the first claim. The alert is p99 above 250 ms."),
    ("Agent share, p95", "s", [(quantile(0.95, "orch_agent_call_duration_seconds", "agent"), "{{agent}}", ["orch_agent_call_duration_seconds"])],
     "How long each agent takes, kept apart from the orchestrator's own time."),
    ("Streams in flight", "short", [
        ("sum(orch_agent_streams_open)", "agent streams", ["orch_agent_streams_open"]),
        ("sum(sse_subscribers_open)", "client streams", ["sse_subscribers_open"]),
    ], "Streams from agents and to clients, over all replicas."),
    ("Events dropped by a slow stream, per second", "ops", [("sum(rate(orch_stream_lagged_events_total[$__rate_interval]))", "dropped", ["orch_stream_lagged_events_total"])],
     "Wakeup events a stream's queue overflowed. The stream resynchronises from the store; a rate above zero is a stream that cannot keep up."),
    ("Dispatcher slots busy", "percentunit", [("sum(dispatcher_slots_in_use) / (sum(dispatcher_slots_configured) > 0)", "busy share", ["dispatcher_slots_in_use", "dispatcher_slots_configured"])],
     "The share of the dispatcher's slots in use. The alert is above 80 %."),
    ("Database pool in use", "percentunit", [('sum by (pool) (db_pool_connections{state="in_use"}) / (sum by (pool) (db_pool_max_connections) > 0)', "{{pool}}", ["db_pool_connections", "db_pool_max_connections"])],
     "The share of each pool's connections in use. The alert is above 80 %."),
    ("Oldest due outbox row", "s", [("max(orch_outbox_oldest_due_age_seconds)", "oldest", ["orch_outbox_oldest_due_age_seconds"])],
     "How long the oldest due row has waited."),
]


def panel(i, title, unit, targets, description):
    return {
        "id": i + 1,
        "type": "timeseries",
        "title": title,
        "description": description,
        "gridPos": {"h": 8, "w": 12, "x": 12 * (i % 2), "y": 8 * (i // 2)},
        "datasource": DATASOURCE,
        "fieldConfig": {
            "defaults": {
                "unit": unit,
                "min": 0,
                "custom": {"drawStyle": "line", "fillOpacity": 10, "lineInterpolation": "linear", "lineWidth": 2, "showPoints": "never", "spanNulls": False},
            },
            "overrides": [],
        },
        "options": {
            "legend": {"calcs": [], "displayMode": "list", "placement": "bottom", "showLegend": True},
            "tooltip": {"mode": "multi", "sort": "desc"},
        },
        "targets": [
            {
                "datasource": DATASOURCE,
                "editorMode": "code",
                "expr": expr,
                "legendFormat": legend,
                "range": True,
                "refId": chr(ord("A") + n),
                "metrics": metrics,
            }
            for n, (expr, legend, metrics) in enumerate(targets)
        ],
    }


def emitted():
    names = set()
    for source in SOURCES:
        text = (ROOT / source).read_text()
        text = text.split("#[cfg(test)]")[0]
        for line in text.splitlines():
            if "# TYPE " in line:
                names.add(line.split("# TYPE ", 1)[1].split()[0])
    return names


def main():
    known = emitted()
    for title, _, targets, _ in PANELS:
        for _, _, metrics in targets:
            for metric in metrics:
                if metric not in known:
                    raise SystemExit(f"panel {title!r} queries {metric}, which the orchestrator does not emit")
    dashboard = {
        "title": "Orchestrator: is it a bottleneck",
        "uid": "orchestrator-hop",
        "description": "ADR 0127: the latency the orchestrator adds, the agents' share, and its saturation.",
        "schemaVersion": 39,
        "version": 1,
        "editable": False,
        "refresh": "30s",
        "time": {"from": "now-6h", "to": "now"},
        "tags": ["orchestrator", "adr-0127"],
        "templating": {
            "list": [
                {"name": "datasource", "label": "Data source", "type": "datasource", "query": "prometheus", "current": {}, "hide": 0}
            ]
        },
        "panels": [panel(i, *p) for i, p in enumerate(PANELS)],
    }
    out = ROOT / "deploy" / "dashboards" / "orchestrator.json"
    out.write_text(json.dumps(dashboard, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
