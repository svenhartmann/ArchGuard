import copy
from pathlib import Path
import re
import tomllib
import unittest

from check_architecture import ALLOWED, PREFIX, verify

ROOT = Path(__file__).resolve().parents[2]
DOGFOOD_CONFIG = ROOT / ".archguard/archguard.toml"
RULE_ID_RE = re.compile(r"^[a-z0-9][a-z0-9_-]*$")
WRITE_OR_ADMIN_RE = re.compile(
    r"\b(CREATE|DELETE|DETACH|SET|REMOVE|MERGE|DROP|ALTER|COPY|CALL)\b",
    re.IGNORECASE,
)


def glob_to_regex(pattern):
    parts = []
    i = 0
    while i < len(pattern):
        if pattern[i:i + 2] == "**":
            if i + 2 < len(pattern) and pattern[i + 2] == "/":
                parts.append("(?:.*/)?")
                i += 3
            else:
                parts.append(".*")
                i += 2
        elif pattern[i] == "*":
            parts.append("[^/]*")
            i += 1
        else:
            parts.append(re.escape(pattern[i]))
            i += 1
    return re.compile("^" + "".join(parts) + "$")


def matching_dependency_rules(rules, src, dst):
    matched = []
    for rule in rules:
        from_hit = any(glob_to_regex(p).match(src) for p in rule.get("from", []))
        to_hit = any(glob_to_regex(p).match(dst) for p in rule.get("to", []))
        if from_hit and to_hit:
            matched.append(rule["name"])
    return matched


def metadata():
    packages = []
    for source, targets in ALLOWED.items():
        name = PREFIX + source
        packages.append({
            "name": name, "id": name, "manifest_path": f"/workspace/{source}/Cargo.toml",
            "dependencies": [{"name": PREFIX + target, "kind": None} for target in sorted(targets)],
        })
    return {"workspace_members": [p["id"] for p in packages], "packages": packages}


class ArchitectureTests(unittest.TestCase):
    def test_real_allowlist_is_nonempty(self):
        self.assertEqual(verify(metadata()), 77)

    def test_forbidden_edges_of_every_kind_even_inactive_or_renamed(self):
        for kind in [None, "build", "dev"]:
            for optional in [False, True]:
                data = metadata()
                report = next(p for p in data["packages"] if p["name"] == "archguard-report")
                report["dependencies"].append({
                    "name": "archguard-extract", "rename": "scanner", "kind": kind,
                    "optional": optional, "target": "cfg(windows)", "path": "/workspace/extract",
                })
                with self.subTest(kind=kind, optional=optional), self.assertRaisesRegex(ValueError, "forbidden"):
                    verify(data)

    def test_missing_packages_and_empty_extraction_fail(self):
        for data in [{}, {"workspace_members": [], "packages": []}]:
            with self.assertRaises(ValueError):
                verify(data)
        data = metadata()
        data["packages"].pop()
        with self.assertRaises(ValueError):
            verify(data)
        data = copy.deepcopy(metadata())
        for package in data["packages"]:
            package["dependencies"] = []
        with self.assertRaisesRegex(ValueError, "no workspace edges"):
            verify(data)


class SubmoduleGuardTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.config = tomllib.loads(DOGFOOD_CONFIG.read_text(encoding="utf-8"))

    def test_submodule_dependency_rules_block_broken_back_edges_and_allow_lookalikes(self):
        rules = self.config.get("dependency_rules", [])
        self.assertTrue(rules, "expected [[dependency_rules]] in .archguard/archguard.toml")
        seen_names = set()
        for rule in rules:
            name = rule.get("name", "")
            self.assertTrue(name.strip(), f"empty rule name: {rule}")
            self.assertNotIn(name, seen_names, f"duplicate dependency rule: {name}")
            seen_names.add(name)
            self.assertEqual(rule.get("severity", "error"), "error", name)
            self.assertTrue(rule.get("message", "").strip(), f"empty message: {name}")
            self.assertTrue(rule.get("from"), f"empty from: {name}")
            self.assertTrue(rule.get("to"), f"empty to: {name}")

        forbidden_back_edges = [
            ("archguard-semantic/src/call_support.rs", "archguard-semantic/src/semantic_calls.rs"),
            ("archguard-semantic/src/call_support/disk.rs", "archguard-semantic/src/semantic_calls/memo.rs"),
            ("archguard-semantic/src/call_support/token_calls.rs", "archguard-semantic/src/csharp_calls.rs"),
            ("archguard-semantic/src/call_support/disk.rs", "archguard-semantic/src/php_calls.rs"),
            ("archguard-semantic/src/csharp_calls.rs", "archguard-semantic/src/semantic_calls/kotlin_calls.rs"),
            ("archguard-semantic/src/php_calls.rs", "archguard-semantic/src/semantic_calls.rs"),
            ("archguard-desktop/src/export.rs", "archguard-desktop/src/start_ui.rs"),
            ("archguard-desktop/src/export/graph.rs", "archguard-desktop/src/start_ui/view.rs"),
            ("archguard-desktop/src/quality_ui/cards.rs", "archguard-desktop/src/start_ui/kpis.rs"),
            ("archguard-desktop/src/calls_ui/view.rs", "archguard-desktop/src/architecture_ui/sequence.rs"),
            ("archguard-desktop/src/screens_ui/view.rs", "archguard-desktop/src/calls_ui/actions.rs"),
            ("archguard-desktop/src/services_ui/view.rs", "archguard-desktop/src/graph_ui/simulation.rs"),
            ("archguard-desktop/src/coverage_detail.rs", "archguard-desktop/src/start_ui/coverage_detail.rs"),
            ("archguard-desktop/src/sequence_diagram.rs", "archguard-desktop/src/architecture_ui/sequence.rs"),
            ("archguard-desktop/src/navigation_bridge.rs", "archguard-desktop/src/calls_ui/view.rs"),
            ("archguard-desktop/src/navigation_bridge.rs", "archguard-desktop/src/graph_ui/simulation.rs"),
            ("archguard-desktop/src/navigation_bridge.rs", "archguard-desktop/src/screens_ui/view.rs"),
            ("archguard-desktop/src/navigation_bridge.rs", "archguard-desktop/src/services_ui/view.rs"),
        ]
        for src, dst in forbidden_back_edges:
            with self.subTest(edge=f"{src} -> {dst}"):
                self.assertTrue(
                    matching_dependency_rules(rules, src, dst),
                    f"expected forbidden back-edge {src} -> {dst} to be blocked",
                )

        allowed_and_lookalike_edges = [
            ("archguard-semantic/src/semantic_calls/memo.rs", "archguard-semantic/src/call_support/disk.rs"),
            ("archguard-semantic/src/csharp_calls.rs", "archguard-semantic/src/call_support/token_calls.rs"),
            ("archguard-semantic/src/php_calls.rs", "archguard-semantic/src/call_support/disk.rs"),
            ("archguard-desktop/src/start_ui/view.rs", "archguard-desktop/src/export/graph.rs"),
            ("archguard-desktop/src/start_ui/kpis.rs", "archguard-desktop/src/quality_ui/cards.rs"),
            ("archguard-desktop/src/export_ui/view.rs", "archguard-desktop/src/start_ui/view.rs"),
            ("archguard-desktop/src/screens_ui/view.rs", "archguard-desktop/src/navigation_bridge.rs"),
            ("archguard-desktop/src/services_ui/view.rs", "archguard-desktop/src/navigation_bridge.rs"),
            ("archguard-desktop/src/calls_ui/view.rs", "archguard-desktop/src/sequence_diagram.rs"),
        ]
        for src, dst in allowed_and_lookalike_edges:
            with self.subTest(allowed=f"{src} -> {dst}"):
                self.assertEqual(
                    matching_dependency_rules(rules, src, dst),
                    [],
                    f"valid/lookalike edge {src} -> {dst} must not be blocked",
                )

    def test_submodule_cypher_rules_declared_with_rich_graph_and_report_on_unmeasured(self):
        cypher_rules = self.config.get("rules", {}).get("cypher", [])
        self.assertTrue(cypher_rules, "expected [[rules.cypher]] in .archguard/archguard.toml")
        seen_ids = set()
        combined_queries = []
        for rule in cypher_rules:
            rule_id = rule.get("id", "")
            self.assertRegex(rule_id, RULE_ID_RE)
            self.assertNotIn(rule_id, seen_ids, f"duplicate cypher rule id: {rule_id}")
            seen_ids.add(rule_id)
            self.assertEqual(rule.get("severity"), "error", rule_id)
            self.assertIs(rule.get("rich_graph"), True, rule_id)
            self.assertEqual(rule.get("on_unmeasured"), "report", rule_id)
            self.assertTrue(rule.get("message", "").strip(), f"empty message: {rule_id}")
            query = rule.get("query", "").strip()
            self.assertTrue(query.upper().startswith("MATCH"), f"{rule_id}: query must start with MATCH")
            self.assertIn("RETURN", query.upper(), rule_id)
            self.assertNotIn(";", query, rule_id)
            self.assertIsNone(WRITE_OR_ADMIN_RE.search(query), f"{rule_id}: write/admin keyword in query")
            for schema_token in (":file", ":declares_type", ":type", ":declares_method", ":method", ":calls"):
                self.assertIn(schema_token, query, f"{rule_id}: missing rich schema token {schema_token}")
            self.assertIn("AS file", query, f"{rule_id}: return file column for evidence")
            self.assertIn("AS line", query, f"{rule_id}: return line column for evidence")
            combined_queries.append(query)

        joined = "\n".join(combined_queries)
        for expected_prefix in (
            "crates/archguard-semantic/src/call_support",
            "crates/archguard-semantic/src/semantic_calls",
            "crates/archguard-semantic/src/csharp_calls",
            "crates/archguard-semantic/src/php_calls",
            "crates/archguard-desktop/src/export",
            "crates/archguard-desktop/src/quality_ui",
            "crates/archguard-desktop/src/start_ui",
            "crates/archguard-desktop/src/calls_ui",
            "crates/archguard-desktop/src/architecture_ui",
            "crates/archguard-desktop/src/screens_ui",
            "crates/archguard-desktop/src/services_ui",
            "crates/archguard-desktop/src/graph_ui",
            "crates/archguard-desktop/src/coverage_detail.rs",
            "crates/archguard-desktop/src/sequence_diagram.rs",
            "crates/archguard-desktop/src/navigation_bridge.rs",
        ):
            self.assertIn(expected_prefix, joined, f"missing Cypher guard for {expected_prefix}")


if __name__ == "__main__":
    unittest.main()
