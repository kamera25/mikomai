#!/bin/sh
set -eu
APP="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
exec sh "$APP/test-all.sh" execution-queue "$@"
