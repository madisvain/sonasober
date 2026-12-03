#!/bin/bash
# Remove the per-user Estonian spelling service and the Sõnasõber menu bar app.
set -euo pipefail

app="${HOME}/Applications/Sonasober.app"
if [[ -x "${app}/Contents/MacOS/Sonasober" ]]; then
	"${app}/Contents/MacOS/Sonasober" --unregister || true
fi
if pgrep -x Sonasober >/dev/null 2>&1; then
	pkill -x Sonasober || true
fi
rm -rf "${app}"

dest="${HOME}/Library/Services/EstonianSpeller.service"
if pgrep -x EstonianSpeller >/dev/null 2>&1; then
	pkill -x EstonianSpeller || true
fi
rm -rf "${dest}"
/System/Library/CoreServices/pbs -update
echo "Removed ${dest}"
echo "Removed ${app}"
