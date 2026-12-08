#!/bin/sh
# ArchGuard GitHub Action: generate the interactive offline HTML report
# (`archguard report --format html --out ...`).
#
# Environment:
#   ARCHGUARD_BIN               binary (default: archguard on PATH)
#   ARCHGUARD_PATH              project path (default: .)
#   ARCHGUARD_HTML_REPORT_FILE  HTML output file (required)
#   GITHUB_OUTPUT               step output: html-report-file
set -u

bin="${ARCHGUARD_BIN:-archguard}"
path="${ARCHGUARD_PATH:-.}"
out="${ARCHGUARD_HTML_REPORT_FILE:?ARCHGUARD_HTML_REPORT_FILE is required}"

mkdir -p "$(dirname "$out")" || exit 3
"$bin" report "$path" --format html --out "$out"
code=$?
if [ "$code" -ne 0 ]; then
    echo "::error title=ArchGuard::archguard report --format html failed with exit code $code"
    exit "$code"
fi
echo "html-report-file=$out" >> "${GITHUB_OUTPUT:-/dev/null}"
