"""Check the measured inputs and counters shipped with a desktop archive."""
from statistics import median

BASELINE = "c213a35a38c0050dbd76e58ee3b7999b692fc3ec"  # v0.21.0
OUTPUTS = {
    "events.txt": "c8c4a5b9262c8a4b26f5d5f2636daf6c2a8b88b837d8397e612c751b5e426c4c",
    "output.json": "4b0e973ab44208c2d4f5dd369ad73c35857be345a150d6638cc7366d97e4d1a3",
}
FIELDS = ("cpu_us", "peak_bytes", "allocations", "releases", "attempts", "exe_bytes", "threads")
PHASES = ("channels", "json", "http")


def summarize(data, sha, target):
    """Drop one warmup per build only after checking all eight samples."""
    def require(condition, message):
        if not condition:
            raise ValueError(f"{target} workload: {message}")

    require(isinstance(data, dict) and data.get("candidate") == sha and data.get("target") == target
            and data.get("baseline") == BASELINE, "unexpected build")
    require(data.get("outputs") == OUTPUTS and data.get("failure_stages") == [1, 2, 3],
            "incomplete output or failure checks")
    rows = data.get("trials")
    require(isinstance(rows, list) and len(rows) == 8, "expected eight trials")
    measured = {"baseline": [], "candidate": []}
    for i, row in enumerate(rows):
        trial = i // 2
        label = "candidate" if (i + trial) % 2 else "baseline"
        require(isinstance(row, dict) and row.get("build") == label and row.get("trial") == trial,
                "trial missing or out of order")
        require(all(type(row.get(k)) is int and row[k] >= (0 if k == "cpu_us" else 1)
                    for k in FIELDS), "invalid counter")
        require(row["allocations"] == row["releases"] <= row["attempts"], "unbalanced allocations")
        phases = row.get("phase_allocations")
        require(isinstance(phases, dict) and set(phases) == set(PHASES)
                and all(type(n) is int and n >= 0 for n in phases.values())
                and sum(phases.values()) == row["allocations"], "invalid phase totals")
        if trial:
            measured[label].append(row)
    return {build: {k: median(r[k] for r in group) for k in FIELDS} for build, group in measured.items()}
